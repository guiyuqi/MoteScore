"""Read-only server allocation study. Every measurement comes from a sealed process."""
import argparse
from bisect import bisect_left
from collections import defaultdict
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import re
import subprocess

import allocation_pages
import checkpoint
import client_jvm
import client_study as study
import clocktrace
import jfr_report
import lab
import memory_lab
import memory_report
import sampling
import stalls

MIB = 1 << 20


def load(path):
    return json.loads(path.read_bytes())


@dataclass(frozen=True)
class Sample:
    at: int
    weight: int
    thread: str
    type: str
    category: str
    origin: str
    stack: tuple


def read_flight(folder, plan):
    path = folder/"lab.jfr"
    digest = checkpoint.sha(path)
    vm = load(folder/"jvm.json")
    receipt = load(folder/"archive.json")
    if "hostSha256" in receipt and checkpoint.sha(folder/"host.jsonl") != receipt["hostSha256"]:
        raise ValueError("主机 I/O 或内存采样指纹不符")
    if digest != receipt["sha256"] or vm["args"] != plan["args"]:
        raise ValueError("服务端录制已变化或 JVM 参数不符")
    reader = Path(__file__).with_name("probe")/"AllocationSites.java"
    result = subprocess.run(["java", "-Xmx256m", str(reader), str(path.resolve())],
                            check=True, stdout=subprocess.PIPE, text=True, timeout=180)
    samples, pauses, stalls_z, meta = [], [], [], None
    recording = allocation_pages.Recording()
    for line in result.stdout.splitlines():
        kind, *fields = line.split("\t")
        if kind == "meta":
            start, end, pid, lost = map(int, fields)
            meta = dict(startNs=start, endNs=end, pid=pid, lostBytes=lost, sha256=digest)
        elif kind == "sample":
            at, weight, thread, cls, category, origin, stack = fields
            if int(weight) <= 0:
                raise ValueError("分配权重异常")
            samples.append(Sample(int(at), int(weight), thread, cls, category, origin,
                                  tuple(stack.split("|")) if stack else ()))
        elif kind in ("jdk.GCPhasePause", "jdk.ZAllocationStall"):
            a, b = map(int, fields)
            (pauses if kind == "jdk.GCPhasePause" else stalls_z).append((a, b))
        elif kind in ("page", "relocate"):
            recording.read(kind, fields)
        else:
            raise ValueError("未知 JFR 记录")
    if (not meta or meta["pid"] != int(vm["pid"]) or meta["lostBytes"]
            or meta["endNs"] <= meta["startNs"]):
        raise ValueError("JFR 进程不符、范围异常或发生丢失")
    recording.attach(folder, vm)
    return meta, sorted(samples, key=lambda s: s.at), pauses, stalls_z, recording


def cut(rows, a, b):
    """Half-open spans; don't count a sample in two adjacent windows."""
    if b < a:
        raise ValueError("采样窗口倒退")
    lo = bisect_left(rows, a, key=lambda s: s.at)
    hi = bisect_left(rows, b, lo=lo, key=lambda s: s.at)
    return rows[lo:hi]


def overlaps(events, a, b):
    # Only top-level pauses. Neither add nested phases nor use concurrent GC duration.
    return [(min(y, b)-max(x, a))/1e6 for x, y in events if min(y, b) > max(x, a)]


def weighted(rows, seconds=None):
    size = sum(s.weight for s in rows)
    squares = sum(s.weight**2 for s in rows)
    ess = size**2/squares if squares else 0
    missing = sum(not s.stack for s in rows)
    state = ("none" if not rows else "missing" if missing == len(rows)
             else "sparse" if ess < 20 else "partial" if missing else "sampled")
    result = dict(samples=len(rows), weightBytes=size, weightMiB=round(size/MIB, 4),
                  effectiveSamples=round(ess, 2), missingStacks=missing, evidence=state)
    if seconds is not None:
        result.update(seconds=round(seconds, 6), rateMiBs=round(size/MIB/seconds, 4) if seconds else 0.)
    return result


def sites(rows, limit):
    grouped = defaultdict(list)
    for s in rows:
        grouped[s.category, s.thread, s.type, s.origin, s.stack].append(s)
    values = []
    for (cat, thread, cls, origin, stack), matches in grouped.items():
        stats = weighted(matches)
        values.append(dict(category=cat, thread=thread, type=cls, origin=origin, stack=stack,
                           site=stack[0] if stack else "unknown", mib=stats["weightMiB"], **stats))
    return sorted(values, key=lambda v: -v["weightBytes"])[:limit]


def split(rows, key):
    grouped = defaultdict(list)
    for row in rows:
        grouped[getattr(row, key)].append(row)
    return sorted([{key: k, **weighted(v)} for k, v in grouped.items()], key=lambda v: -v["weightBytes"])


class Window:
    """JFR weights cover all threads. Probe counters describe entire main-thread ticks."""
    def __init__(self):
        self.samples = []
        self.ticks = self.ns = self.commands = self.gaps = self.runs = 0
        self.tick_bytes = []
        self.pauses = []
        self.stalls = []

    def add(self, flight, fs, a, b, gaps):
        _, rows, pauses, stalls_z = flight[:4]
        self.samples.extend(cut(rows, a, b))
        self.ns += b-a
        self.ticks += len(fs)
        self.commands += sum(f["commands"] for f in fs)
        self.tick_bytes.extend(f["main"]["allocatedBytes"] for f in fs if "allocatedBytes" in f["main"])
        self.gaps += gaps
        self.runs += 1
        self.pauses.extend(overlaps(pauses, a, b))
        self.stalls.extend(overlaps(stalls_z, a, b))

    def summary(self):
        sizes = self.tick_bytes
        valid = len(sizes) == self.ticks > 0 and min(sizes) >= 0
        return dict(**weighted(self.samples, self.ns/1e9), ticks=self.ticks, commands=self.commands,
                    runs=self.runs, gaps=self.gaps, measuredTicks=len(sizes),
                    mainBytes=sum(sizes) if valid else None,
                    mainKiBTick=round(sum(sizes)/1024/self.ticks, 3) if valid else None,
                    mainP95KiB=round(sorted(sizes)[(95*len(sizes)-1)//100]/1024, 3) if valid else None,
                    maxPauseMs=round(max(self.pauses, default=0.), 4), gcPauses=len(self.pauses),
                    zStalls=len(self.stalls), maxZStallMs=round(max(self.stalls, default=0.), 4))


def incident(n, mode, gap, fs, flight, start):
    _, samples, pauses, stalls_z = flight[:4]
    i = gap["tick"]
    a, b = [start+round(fs[t]["completeMs"]*1e6) for t in (i-1, i)]
    inside = cut(samples, a, b)
    before = cut(samples, max(start, a-10**9), a)
    ms = gap["intervals"]["elapsedMs"]
    gc = max(overlaps(pauses, a, b), default=0.)
    return dict(run=n, mode=mode, stage=gap["stage"], tick=i, phase=gap["phase"], ms=ms,
                serverMs=round((b-a)/1e6, 4), gcOverlapMs=round(gc, 4), gcMatched=gc >= ms*.5,
                zStallMs=round(max(overlaps(stalls_z, a, b), default=0.), 4),
                **weighted(inside), sites=sites(inside, 3),
                before=dict(**weighted(before, min(1., (a-start)/1e9)), sites=sites(before, 3)))


def analyze(flight, runs):
    meta = flight[0]
    pages = allocation_pages.Analysis(flight[4]) if len(flight) > 4 else None
    whole, modes, phases = Window(), defaultdict(Window), defaultdict(Window)
    incidents, receipts, spans, trend = [], set(), [], []
    gap_peak = spread = 0.
    for n, mode, data, pack in runs:
        nonce = data["plan"]["id"]
        if nonce in receipts:
            raise ValueError("采样重复")
        receipts.add(nonce)
        if mode == "local":
            modes[mode].runs += 1
            continue
        fs = data["fences"]
        pair = jfr_report.correlate(data, meta, [])
        a, b = pair["startNs"], pair["endNs"]
        spread = max(spread, pair["wallSpreadMs"])
        if (not pair["pidMatched"] or pair["status"] != "full" or a >= b
                or spans and spans[-1][1] > a):
            raise ValueError("服务端录制未覆盖本轮、进程不符、窗口重叠或时钟漂移")
        spans.append((a, b))
        clock = clocktrace.analyze(data, pack["duration"])
        gap_peak = max(gap_peak, clock["longest"]["elapsedMs"])
        gaps = clock["stalls"]
        if pages:
            pages.add(n, mode, data, pack["duration"], pair, meta, flight[2], flight[3], gaps)
        whole.add(flight, fs, a, b, len(gaps))
        modes[mode].add(flight, fs, a, b, len(gaps))
        playback = Window()
        playback.add(flight, fs, a, b, len(gaps))
        trend.append(dict(run=n, mode=mode, maxGapMs=clock["longest"]["elapsedMs"], **playback.summary()))
        # Split by tick starts, not sub-ms command boundaries below wall clock precision.
        index = pack["duration"]
        mid = a+round(fs[index]["serverMs"]*1e6) if index < len(fs) else b
        phases["play"].add(flight, fs[:index], a, mid, sum(g["tick"] < index for g in gaps))
        if index < len(fs):
            phases["tail"].add(flight, fs[index:], mid, b, sum(g["tick"] >= index for g in gaps))
        incidents.extend(incident(n, mode, g, fs, flight, a) for g in gaps)
    if not spans:
        raise ValueError("缺少可供服务端对齐的实测轮次")
    rows = whole.samples
    result = whole.summary()
    if pages:
        result["pages"] = pages.summary()
    result.update(serverRuns=whole.runs, runs=len(receipts), maxGapMs=gap_peak, maxWallSpreadMs=spread,
                  recording=meta["sha256"], receipts=hashlib.sha256(json.dumps(sorted(receipts)).encode()).hexdigest(),
                  gcMatched=sum(g["gcMatched"] for g in incidents), incidents=incidents, trend=trend,
                  sites=sites(rows, 20), categories=split(rows, "category"), threads=split(rows, "thread"),
                  modes=[dict(mode=name, **win.summary(), sites=sites(win.samples, 6)) for name, win in modes.items()],
                  phases=[dict(phase=name, **win.summary(), sites=sites(win.samples, 6)) for name, win in phases.items()])
    return result, spans


def client_runs(folder, plan, shared):
    refs = load(folder/"reference.json")
    for i, pack in enumerate(plan["packs"]):
        trace = stalls.trace(load(folder/f"exact-{i}/raw.json"), "exact", plan)
        if (trace != [tuple(x) for x in refs[i]]
                or sum(a for a, _ in trace) != pack["costs"]["particle_commands"]
                or max(a for a, _ in trace) != pack["costs"]["peak_sites"]
                or any(a or b for a, b in trace[pack["duration"]:])):
            raise ValueError("逐刻基准与清单不符")
    for n, mode in enumerate(["warmup", *plan["sequence"]]):
        dest = folder/f"live-{n:03}"
        data = load(dest/"raw.json")
        camera = load(dest/"camera.json")
        pos = tuple(camera[k] for k in ("x", "y", "z", "yaw", "pitch"))
        shared.add((plan["packs"][0]["sha256"], plan["view"], pos, data["width"], data["height"]))
        i = int(mode != "blank")
        pack = plan["packs"][i]
        expected = dict(id=data["plan"]["id"], mode="live", length=plan["length"], shots=[])
        if mode in ("record", "local", "receive"):
            expected["treatment"] = mode
        sampling.validate(expected, data)
        check = dict(mode=mode, source=pack["sha256"], stats=study.check(data, mode, refs[i]),
                     raw=checkpoint.sha(dest/"raw.json"))
        if load(dest/"checked.json") != check:
            raise ValueError("样本指纹、模式或计数不符")
        if mode != "local":
            d = data["deployment"]
            if (d["sha256"] != plan["resident"] or d["sourceSha256"] != pack["sha256"]
                    or d["id"] != pack["id"] or d["changed"] or d["reloaded"]):
                raise ValueError("实测发生换包、重载或部署来源不符")
        if n:
            data["_rawSha256"] = check["raw"]
            yield n, mode, data, pack


def client_groups(root, shared, excluded):
    plan = study.resume(root)
    flights, used = {}, set()
    pack = plan["packs"][1]
    for index, spec in enumerate(plan["clients"]):
        if not study.finished(root, index):
            raise ValueError("客户端实验缺少完整封存，不能用中断前缀补足")
        ok = load(root/f"ok-{index:02}.json")
        session = root/ok["session"]
        folder = session/f"client-{index:02}"
        used.add(folder)
        vm = load(folder/"startup.json")
        if vm != load(folder/"client-jvm/manifest.json")["vm"]:
            raise ValueError("客户端 JVM 启动凭证不符")
        client_jvm._verify(vm, {**spec, "generation": ok["generation"]})
        if session not in flights:
            if (checkpoint.sha(session/"resident.zip") != plan["resident"]
                    or load(session/"jvm.json")["seed"] != plan["resident"]):
                raise ValueError("采集时的常驻包指纹不符")
            flights[session] = read_flight(session, plan)
        stats, spans = analyze(flights[session], client_runs(folder, plan, shared))
        client = spec["preset"] + ("" if spec["detailed"] else "-light")
        label = f'{pack["id"]} · 服务端 {plan["jvm"]} · 客户端 {client} · {plan["minutes"]} min'
        yield dict(label=label, batch=root.name, session=session.name, index=index,
                   id=pack["id"], sha256=pack["sha256"], resident=plan["resident"],
                   serverJVM=plan["jvm"], clientJVM=client, **stats), spans
    for folder in sorted(root.glob("session-*/client-*")):
        if folder.is_dir() and folder not in used and re.fullmatch(r"client-\d{2}", folder.name):
            count = sum(1 for p in folder.glob("live-*/checked.json") if p.parent.name != "live-000")
            excluded.append(dict(batch=root.name, session=folder.parent.name, index=int(folder.name[-2:]),
                                 checked=count, planned=len(plan["sequence"])))


def memory_groups(root):
    plans, _ = memory_lab.matrix_load(root)
    for i, plan in enumerate(plans):
        folder, sealed = memory_lab.attempt(root, i, plan)
        if not sealed:
            raise ValueError("只接受完整内存实验，请单独复核中断前缀")
        # Existing verifier checks source, reference, deployment, PID and every receipt.
        memory_report.audit(folder)
        flight = read_flight(folder, plan)
        packs = plan["packs"]
        # Memory archives start at live-000. UI and portable run IDs start at one.
        def runs():
            for n, k in enumerate(plan["sequence"]):
                raw = (folder/f"live-{n:03}/raw.json").read_bytes()
                data = json.loads(raw)
                data["_rawSha256"] = hashlib.sha256(raw).hexdigest()
                yield n+1, "play" if len(packs) == 1 else packs[k]["id"], data, packs[k]
        stats, spans = analyze(flight, runs())
        ids = "+".join(p["id"] for p in packs)
        resident = load(folder/"deployment.json")["sha256"]
        label = f'{ids} · {plan["mode"]} · 服务端 {plan["jvm"]} · {plan["minutes"]} min'
        yield dict(label=label, batch=root.name, session=folder.name, index=i, id=ids,
                   sha256=resident, resident=resident, serverJVM=plan["jvm"], clientJVM="",
                   **stats), spans


def build(roots, *, memory=False):
    groups, excluded, shared, spans, fingerprints = [], [], set(), defaultdict(list), set()
    for root in roots:
        source = memory_groups(root) if memory else client_groups(root, shared, excluded)
        for group, windows in source:
            if group["receipts"] in fingerprints:
                raise ValueError("重复采样")
            fingerprints.add(group["receipts"])
            spans[group["recording"]].extend(windows)
            groups.append(group)
    if not groups or len(shared) > 1:
        raise ValueError("请提供同一空场、机位和分辨率下的完整实验组")
    for windows in spans.values():
        windows.sort()
        if any(a[1] > b[0] for a, b in zip(windows, windows[1:])):
            raise ValueError("同一服务端窗重复计入")
    return dict(schema="server-allocation-1", version=lab.VERSION, groups=groups, excludedAttempts=excluded)


def publish(summary, dest):
    template = Path(__file__).with_name("allocation.html").read_text()
    payload = json.dumps(summary, ensure_ascii=False, allow_nan=False).replace("<", r"\u003c")
    dest.mkdir(parents=True, exist_ok=True)
    with checkpoint.staged(dest/"index.html") as stream:
        stream.write(template.replace("__ALLOCATION__", payload).encode())
    checkpoint.save(dest/"summary.json", summary)


def main(argv):
    parser = argparse.ArgumentParser(description="离线复算服务端分配与停顿，输入一个或多个封存批次编号")
    parser.add_argument("batch", nargs="+")
    parser.add_argument("--memory", action="store_true", help="改用 memory 试验批次")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args(argv)
    base = lab.HOME_LAB/"memory" if args.memory else study.ROOT
    if (any(not re.fullmatch(r"\d{8}-\d{6}-\d{6}", key) for key in args.batch)
            or len(set(args.batch)) != len(args.batch)):
        raise ValueError("无效或重复的实验批次编号")
    if args.out.resolve().is_relative_to(lab.HOME_LAB):
        raise ValueError("请在实验库以外保存报告")
    summary = build([base/key for key in args.batch], memory=args.memory)
    publish(summary, args.out)
    return dict(groups=len(summary["groups"]), report=str(args.out/"index.html"))


if __name__ == "__main__":
    import sys
    print(main(sys.argv[1:]))
