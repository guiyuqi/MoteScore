"""Verify per-process archives and correlate client frames with JVM intervals offline."""
import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re

import checkpoint
import client_jvm as cj
import client_study as study
import clocktrace
import frames
import lab
import jfr_report
import memory_phases
import sampling
import stalls


def load(path):
    return json.loads(path.read_bytes())


def overlap(a, b, event):
    end = event["epochMs"]
    return max(0., min(end, b) - max(end - event["ms"], a))


def nearest(a, b, events):
    top = max(events, key=lambda e: overlap(a, b, e), default=None)
    if top and (ms := overlap(a, b, top)) > 0:
        keys = ["ms", "name", "gcId", "kind", "thread", "site", "atMs", "reachMs", "remarkStages", *memory_phases.METRICS]
        return dict(overlapMs=round(ms, 4), **{k: top[k] for k in keys if k in top})


def explain(a, b, diag, flight):
    """Log pause, safepoint and JFR child times frequently nest. Never add them."""
    gc = nearest(a, b, diag["clientGc"])
    safe = nearest(a, b, diag["clientSafepoints"])
    phases, waiting, jfr = [], None, None
    if flight:
        waiting = nearest(a, b, flight["waits"])
        if gc:
            jfr = nearest(a, b, (r for r in flight["pauses"] if r["gcId"] == gc["gcId"]))
            phases = [dict(name=e["name"], level=e["level"], ms=round(e["ms"], 4))
                      for e in sorted(flight["phases"], key=lambda p: -p["ms"])
                      if e["gcId"] == gc["gcId"] and overlap(a, b, e)][:6]
    match = "无主要 JVM 暂停重合"
    if gc and gc["overlapMs"] >= .5*(b-a):
        match = "GC " + gc["kind"] + (" · JFR 同期" if jfr else " · 日志同期")
    elif safe and safe["overlapMs"] >= .5*(b-a):
        match = "安全点同期"
    return dict(match=match, gc=gc, safepoint=safe, jfr=jfr, phases=phases, wait=waiting)


def windows(rows):
    starts = [a for a, b in rows]
    if any(a >= b or (n and rows[n-1][1] > a) for n, (a, b) in enumerate(rows)):
        raise ValueError("客户端采样窗口倒退或重复")

    def contains(t):
        i = bisect_right(starts, t) - 1
        return i >= 0 and t < rows[i][1]
    return contains


def flight_summary(flight, contains):
    if not flight:
        return None
    if flight["lostBytes"]:
        raise ValueError("客户端 JFR 数据有缺失，拒绝对照")
    totals = Counter()
    for row in flight["allocations"]:
        if contains(row["epochMs"]):
            totals[row["thread"], row["type"], row["site"]] += row["bytes"]
    metrics = {}
    for key in ("heap", "metaspace"):
        values = [v for stamp, v in flight[key] if contains(stamp)]
        metrics[key] = dict(first=values[0], peak=max(values), last=values[-1]) if values else None
    return dict(**metrics, threads=flight["threads"],
                unloaded=sum(n for t, n in flight["classUnloads"] if contains(t)),
                allocationMiB=round(totals.total()/2**20, 2),
                sites=[dict(thread=k[0], type=k[1], site=k[2], mib=round(v/2**20, 3))
                       for k, v in totals.most_common(8)])


def server_trace(session):
    path = session/"lab.jfr"
    if checkpoint.sha(path) != load(session/"archive.json")["sha256"]:
        raise ValueError("服务端 JFR 已变化")
    meta, events = jfr_report.read_events(path)
    if meta["lostBytes"] or meta["pid"] != int(load(session/"jvm.json")["pid"]):
        raise ValueError("服务端 JFR 丢失事件或进程不匹配")
    return meta, events


def summarize(root, plan, index, servers, *, inspect=None):
    ok = load(root/f"ok-{index:02}.json")
    if (not re.fullmatch(r"session-\d{3}", ok["session"])
            or ok["plan"] != checkpoint.sha(root/"plan.json")):
        raise ValueError("客户端实验计划已变化")
    session = root/ok["session"]
    out = session/f"client-{index:02}"
    preset = plan["jvm"]
    if (preset not in lab.JVM_PRESETS or list(lab.JVM_PRESETS[preset]) != plan["args"]
            or load(session/"jvm.json")["args"] != plan["args"]):
        raise ValueError("服务端 JVM 预设与采集时的记录不符")
    if not (session/"archive.json").is_file() or checkpoint.sha(session/"resident.zip") != plan["resident"]:
        raise ValueError("缺少服务端封存凭证或常驻包不匹配")
    if session not in servers:
        servers[session] = server_trace(session)
    meta, server_events = servers[session]
    report = cj.read(out)
    vm, flight = report["vm"], report["flight"]
    spec = plan["clients"][index]
    if (vm != load(out/"startup.json") or vm["generation"] != ok["generation"]
            or any(vm[k] != v for k, v in spec.items())):
        raise ValueError("客户端进程与配置不匹配")
    cj._verify(vm, {**spec, "generation": vm["generation"]})
    ref = load(out/"reference.json")
    for i, p in enumerate(plan["packs"]):
        trace = stalls.trace(load(out/f"exact-{i}/raw.json"), "exact", plan)
        if (trace != [tuple(x) for x in ref[i]] or sum(a for a,b in trace) != p["costs"]["particle_commands"]
                or max(a for a,b in trace) != p["costs"]["peak_sites"]
                or any(a or b for a,b in trace[p["duration"]:])):
            raise ValueError("精确逐刻基准不符")
    modes = defaultdict(list)
    intervals, events, gaps, effective, receipts = [], [], [], [], []
    peak_heap, max_gap, longest_queue = 0., 0., 0.
    dimensions = camera = None
    runs = []
    for n, mode in enumerate(["warmup", *plan["sequence"]]):
        path = out/f"live-{n:03}"
        data = load(path/"raw.json")
        c = load(path/"camera.json")
        pos = [c[k] for k in ("x","y","z","yaw","pitch")]
        size = [data["width"], data["height"]]
        if camera and (any(abs(x-y) > .1 for x,y in zip(camera, pos)) or size != dimensions):
            raise ValueError("采集机位或分辨率变化")
        camera, dimensions = pos, size
        checked = load(path/"checked.json")
        source, treatment = study.treatment_for(mode)
        pack = plan["packs"][source]
        plan0 = dict(id=data["plan"]["id"], mode="live", length=plan["length"], shots=[])
        if treatment:
            plan0["treatment"] = treatment
        sampling.validate(plan0, data)
        stats = study.check(data, treatment or mode, ref[source])
        if (checked != dict(mode=mode, source=pack["sha256"], stats=stats, raw=checkpoint.sha(path/"raw.json"))
                or (treatment != "local" and data.get("deployment", {}).get("sourceSha256") != pack["sha256"])):
            raise ValueError("实时采样指纹、来源或模式不符")
        receipts.append(checked["raw"])
        cj.attach(data, report)
        diag = data["diagnostics"]
        start = diag["startEpochMs"]
        clock = clocktrace.replay(data, pack["duration"]) if treatment != "local" else None
        if clock:
            receipt = data["deployment"]
            if (receipt["changed"] or receipt["reloaded"] or receipt["sha256"] != plan["resident"]
                    or receipt["id"] != pack["id"]):
                raise ValueError("常驻包或部署边界变化")
            pair = jfr_report.correlate(data, meta, server_events if clock["stalls"] else [])
            if not pair["pidMatched"] or pair["status"] != "full":
                raise ValueError("服务端录制未覆盖本轮或时钟漂移过大")
        frames0 = frames.report(data, pack["duration"])
        if inspect is not None:
            inspect(n, mode, data, stats, frames0["incidents"], clock, checked["raw"])
        if n == 0:
            warmup = dict(stats=stats, incidents=frames0["incidents"], gaps=clock["stalls"])
            continue
        effective.append((start, start + data["frames"][-1]["elapsedMs"]))
        values = [f["intervalMs"] for f in data["frames"]]
        intervals.extend(values)
        modes[mode].extend(values)
        peak_heap = max(peak_heap, frames0["heapMiB"])
        runs.append(dict(n=n, mode=mode, fps=stats["fps"], worst=stats["worst"], over=stats["over"],
                         gc=len(diag["clientGc"]), maxGap=clock["longest"]["elapsedMs"] if clock else None,
                         gaps=len(clock["stalls"]) if clock else None))
        for entry in frames0["incidents"]:
            f = data["frames"][entry["index"]]
            b = start + f["elapsedMs"]
            events.append(dict(run=n, mode=mode, **entry, **explain(b-f["intervalMs"], b, diag, flight)))
        if clock:
            max_gap = max(max_gap, clock["longest"]["elapsedMs"])
            longest_queue = max(longest_queue, clock["maxQueueMs"])
            for entry in clock["stalls"]:
                i = entry["tick"]
                a, b = (start+data["fences"][j]["elapsedMs"] for j in [i-1,i])
                server = next(w for w in pair["windows"] if w["tick"] == i)
                gaps.append(dict(run=n, mode=mode, **entry, server=server, **explain(a, b, diag, flight)))
    contains = windows(effective)
    pauses = [r for r in report["gc"] if contains(r["epochMs"])]
    stats = frames.stats(intervals)
    spec_name = vm["preset"] + ("" if flight else "-light")
    if preset != "default":
        spec_name += " · 服务端 " + preset
    if len(events) != stats["over"][0]:
        raise ValueError("长帧数与逐帧事件不匹配")
    return dict(label=f'{spec_name} · {plan["minutes"]} min', flags=vm["flags"], jdk=vm["version"],
                batch=root.name, session=session.name, index=index, spec=spec, camera=pos, size=size,
                resident=plan["resident"], id=plan["packs"][1]["id"], sha256=plan["packs"][1]["sha256"],
                fingerprints=dict(raw=hashlib.sha256("".join(receipts).encode()).hexdigest(),
                                  archive=checkpoint.sha(out/"client-jvm/manifest.json")),
                stats=stats, warmup=warmup, runs=runs, modes={k:frames.stats(v) for k,v in modes.items()},
                incidents=events, gaps=gaps, maxGap=max_gap, maxQueue=longest_queue, peakHeapMiB=peak_heap,
                gcCount=len(pauses), gcKinds=dict(Counter(p["kind"] for p in pauses)),
                gcMax=max((p["ms"] for p in pauses), default=None),
                gcOverlap=sum(e["match"].startswith("GC ") for e in events),
                gcParts={k:max((p[k] for p in pauses if p.get(k) is not None),default=None)
                         for k in memory_phases.METRICS},
                flight=flight_summary(flight, contains))


def build(roots):
    groups = []
    for root in roots:
        plan = load(root/"plan.json")
        if plan.get("protocol") != "client-1" or plan["version"] != lab.VERSION or any(
                checkpoint.sha(root/f"source-{i}.zip") != p["sha256"] for i,p in enumerate(plan["packs"])):
            raise ValueError("计划或来源不符")
        servers = {}
        for i in range(len(plan["clients"])):
            groups.append(summarize(root, plan, i, servers))
    if len({(g["resident"],tuple(g["size"]),tuple(g["camera"]),g["jdk"]) for g in groups}) != 1:
        raise ValueError("只可对照同一常驻包、分辨率、机位和 JDK")
    if len({g["fingerprints"]["raw"] for g in groups}) != len(groups):
        raise ValueError("重复计算了同一份采样")
    return dict(schema="client-jvm-1", groups=groups)


def publish(summary, dest):
    dest.mkdir(parents=True, exist_ok=True)
    template = Path(__file__).with_name("client-study.html").read_text()
    payload = json.dumps(summary, ensure_ascii=False, allow_nan=False).replace("<", r"\u003c")
    with checkpoint.staged(dest/"index.html") as f:
        f.write(template.replace("__STUDY__", payload).encode())
    checkpoint.save(dest/"summary.json", summary)


def main(argv):
    parser = argparse.ArgumentParser(description="离线重算客户端停顿，输入一个或多个封存批次编号")
    parser.add_argument("batch", nargs="+")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args(argv)
    if any(not re.fullmatch(r"\d{8}-\d{6}-\d{6}", k) for k in args.batch):
        raise ValueError("无效的客户端批次编号")
    summary = build([study.ROOT/key for key in args.batch])
    publish(summary, args.out)
    return dict(groups=len(summary["groups"]), report=str(args.out/"index.html"))
