"""Reconcile sealed client JVM and allocation studies without mixing their clocks."""
import argparse
from bisect import bisect_left, bisect_right
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re

import allocation_report
import checkpoint
import client_report
import client_study
import lab


MIB = 1 << 20
STATES = ("unknown", "hidden", "minimized", "background", "foreground")


def load(path):
    return json.loads(path.read_bytes())


def peak(values):
    return max((x for x in values if x is not None), default=None)


def delta(before, after):
    if after < before:
        raise ValueError("I/O 采样计数倒退")
    return after - before


def bracket(items, key, a, b):
    """Cover the whole interval with the closest exterior readings, never extrapolate."""
    i = bisect_right(items, a, key=key) - 1
    j = bisect_left(items, b, key=key)
    if i < 0 or j >= len(items) or a >= b:
        return []
    return items[i:j+1]


def storage_span(hosts, origin, first, duration):
    a = origin + round(first * 1e6)
    b = a + round(duration * 1e6)
    rows = bracket(hosts, lambda x: x["monotonicNs"], a, b)
    if not rows:
        return None
    left, right = rows[0], rows[-1]
    result = dict(spanMs=round((right["monotonicNs"] - left["monotonicNs"]) / 1e6, 3),
                  samples=len(rows), ioFullMs=None, ioSomeMs=None, readMiB=None, writeMiB=None)
    for source, name in (("io.full", "ioFullMs"), ("io.some", "ioSomeMs")):
        if all(source in r["pressureUs"] for r in rows):
            result[name] = delta(left["pressureUs"][source], right["pressureUs"][source]) / 1000
    if all(r.get("processIo") is not None for r in rows):
        p, q = left["processIo"], right["processIo"]
        counts = {k: delta(p[k], q[k]) for k in ("read_bytes", "write_bytes", "cancelled_write_bytes",
                                                 "syscr", "syscw", "rchar", "wchar")}
        result.update(process=counts, readMiB=round(counts["read_bytes"] / MIB, 6),
                      writeMiB=round(counts["write_bytes"] / MIB, 6))
    return result


def read_display(path, receipt, vm):
    """Verify the exact helper stream. Older studies did not sample the window."""
    if receipt is None:
        if path.exists():
            raise ValueError("存在无凭证窗口记录")
        return [], "旧批次未采集窗口状态"
    if receipt["generation"] != vm["generation"]:
        raise ValueError("窗口记录的客户端代次不匹配")
    if receipt.get("sha256") is not None and checkpoint.sha(path) != receipt["sha256"]:
        raise ValueError("窗口采样指纹不匹配")
    if receipt.get("error"):
        return [], "采样未完整结束，已排除窗口记录"
    if not receipt.get("sha256"):
        raise ValueError("窗口记录缺少指纹")
    with path.open(encoding="ascii") as f:
        if f.readline().strip() != f'window 1 {vm["pid"]} {vm["start"]}':
            raise ValueError("窗口记录混入其他进程")
        rows = []
        for line in f:
            at, elapsed, state, width, height, reads, writes = map(int, line.split())
            if (min(at, elapsed, width, height) < 0 or state not in range(len(STATES))
                    or min(reads, writes) < -1 or (reads < 0) != (writes < 0)):
                raise ValueError("窗口记录格式有误")
            if rows and elapsed <= rows[-1][1]:
                raise ValueError("窗口采样时钟倒退")
            rows.append((at, elapsed, state, width, height, reads, writes))
    if len(rows) != receipt["count"] or len(rows) < 2:
        raise ValueError("窗口样本数不匹配")
    # The helper and the JVM share Windows epoch time, but an NTP jump can
    # invalidate its relationship to the in-game monotonic frame offsets.
    offsets = [r[0]-r[1] for r in rows]
    if max(offsets) - min(offsets) > 50 or any(l[0] >= r[0] for l, r in zip(rows, rows[1:])):
        return [], "Windows 墙钟偏移不稳定，已排除窗口记录"
    return rows, None


def display_span(samples, a, b):
    rows = bracket(samples, lambda x: x[0], a, b)
    if not rows:
        return None
    left, right = rows[0], rows[-1]
    # Mark the endpoint states as context. They may both lie outside a short frame.
    states = [STATES[r[2]] for r in rows]
    inside = [STATES[r[2]] for r in rows if a <= r[0] < b]
    result = dict(spanMs=right[0]-left[0], samples=len(rows), inside=len(inside),
                  insideStates=dict(Counter(inside)), before=states[0], after=states[-1],
                  longestSampleMs=max(y[0]-x[0] for x, y in zip(rows, rows[1:])),
                  transitions=sum(s != t for s, t in zip(states, states[1:])),
                  sizes=[list(size) for size in sorted({(r[3], r[4]) for r in rows if r[2]})],
                  readMiB=None, writeMiB=None)
    if all(r[5] >= 0 for r in rows):
        result.update(readMiB=round(delta(left[5], right[5]) / MIB, 6),
                      writeMiB=round(delta(left[6], right[6]) / MIB, 6))
    return result


def gc_overlap(entry):
    return (entry["gc"] or {}).get("overlapMs", 0.0)


def frame_details(run, frames, gaps, raw, display, digest):
    """Only client-local markers and frame spans are comparable in milliseconds."""
    start = raw["diagnostics"]["startEpochMs"]
    markers = raw["fences"]
    rows = []
    for event in frames:
        i = event["index"]
        f = raw["frames"][i]
        b = f["elapsedMs"]
        a = b - f["intervalMs"]
        if f["intervalMs"] <= 50 or round(f["intervalMs"], 3) != event["ms"]:
            raise ValueError("长帧索引与原始记录不符")
        match = [k for k in sorted(gaps) if a < markers[k]["elapsedMs"] and b > markers[k-1]["elapsedMs"]]
        rows.append(dict(kind="frame", run=run, tick=event["tick"], index=i, mode=event["mode"],
                         phase=event["phase"], stage=event["stage"], slow=False, gapMs=None,
                         frameMs=event["ms"], swapMs=event["parts"]["窗口交换"],
                         swapDominant=f["swapMs"] * 2 >= f["intervalMs"],
                         parts=event["parts"], clientGcMs=gc_overlap(event), match=event["match"],
                         relatedGaps=match, window=display_span(display, start+a, start+b), raw=digest))
    return rows


def tick_details(run, ticks, gaps, raw, hosts, display, digest):
    if not ticks:
        return []
    origin = raw["serverProbe"]["originNs"]
    start = raw["diagnostics"]["startEpochMs"]
    markers = raw["fences"]
    rows = []
    for t in ticks:
        i = t["tick"]
        if t["raw"] != digest or t["tickMs"] != markers[i]["tickCostMs"]:
            raise ValueError("慢刻与实测来源不符")
        gap = gaps.get(i)
        if (gap is not None) != (t["gapMs"] is not None) or (
                gap and (i == 0 or t["gapMs"] != gap["intervals"]["elapsedMs"])):
            raise ValueError("服务端和客户端收包窗口不一致")
        tick_io = storage_span(hosts, origin, t["startMs"], t["tickMs"])
        complete_io = display_io = None
        if gap:
            complete = t["completion"]
            complete_io = storage_span(hosts, origin, complete["startMs"], complete["durationMs"])
            display_io = display_span(display, start + markers[i-1]["elapsedMs"], start + markers[i]["elapsedMs"])
        rows.append(dict(kind="tick", run=run, tick=i, mode=t["mode"], phase=t["phase"],
                         stage=t["stage"] or "仅整刻超时", slow=t["tickMs"] > 50,
                         gapMs=t["gapMs"], tickMs=t["tickMs"], mainPageMs=t["mainPageMs"],
                         cpuMs=t["main"]["cpuMs"], particleMs=t["main"]["particleMs"], commands=t["commands"],
                         mainBeforeParticleMs=t["main"].get("beforeParticleMs"),
                         gcMs=t["gcMs"], safepointMs=t["safepointMs"], safepoints=t["safepoints"],
                         pageMatches=t["pages"], completion=t["completion"], completionIo=complete_io,
                         linux=t.get("linux"), tickIo=tick_io, window=display_io, raw=digest,
                         intervals=gap["intervals"] if gap else None,
                         clientGcMs=gc_overlap(gap) if gap else None,
                         **{k: (tick_io or {}).get(k) for k in ("ioFullMs", "readMiB", "writeMiB")}))
    return rows


def by_run(rows):
    indexed = defaultdict(list)
    for row in rows:
        indexed[row["run"]].append(row)
    return indexed


def group(root, server, client):
    if any(server[k] != client[k] for k in ("batch", "session", "index", "sha256", "resident", "id")):
        raise ValueError("服务端、客户端来源或封存批次不匹配")
    session = root/server["session"]
    folder = session/f'client-{server["index"]:02}'
    receipt = load(root/f'ok-{server["index"]:02}.json').get("presentation")
    display, issue = read_display(folder/"presentation.tsv", receipt, load(folder/"startup.json"))
    pages = server["pages"]
    hosts = []
    if pages["sources"].get("host"):
        host_file = session/"host.jsonl"
        if pages["sources"]["host"] != checkpoint.sha(host_file):
            raise ValueError("对照期间服务端主机采样已变化")
        hosts = [json.loads(line) for line in host_file.read_text().splitlines()]
    events = by_run(client["incidents"])
    ticks = by_run(pages["windows"])
    gaps = by_run(client["gaps"])
    rows, trend = [], []
    receipts = [checkpoint.sha(folder/"live-000/raw.json")]
    for r in client["runs"]:
        n = r["n"]
        payload = (folder/f"live-{n:03}/raw.json").read_bytes()
        digest = hashlib.sha256(payload).hexdigest()
        receipts.append(digest)
        raw = json.loads(payload)
        fs = raw["frames"]
        if len(fs) < 1 or any(f["swapMs"] < 0 for f in fs):
            raise ValueError("缺少客户端窗口交换证据")
        alert = {g["tick"]: g for g in gaps[n]}
        frames = frame_details(n, events[n], alert, raw, display, digest)
        times = tick_details(n, ticks[n], alert, raw, hosts, display, digest)
        rows.extend(times + frames)
        # Exclude idle, warmup and local replay from server totals. Per-run
        # brackets may overlap each other and must not be summed across runs.
        host = None
        if r["mode"] != "local":
            last = raw["fences"][-1]
            host = storage_span(hosts, raw["serverProbe"]["originNs"], 0,
                                max(last["completeMs"], last["serverMs"] + last["tickCostMs"]))
        start = raw["diagnostics"]["startEpochMs"]
        window = display_span(display, start, start + fs[-1]["elapsedMs"])
        trend.append(dict(run=n, mode=r["mode"], raw=digest, frames=len(fs), gaps=len(alert),
                          slowTicks=sum(w["slow"] for w in times), longFrames=len(frames),
                          maxFrameMs=r["worst"], maxSwapMs=round(max(f["swapMs"] for f in fs), 4),
                          maxGapMs=r["maxGap"], storage=host, window=window))
    if (hashlib.sha256("".join(receipts).encode()).hexdigest() != client["fingerprints"]["raw"]
            or len(trend) != server["runs"] or sum(t["frames"] for t in trend) != client["stats"]["count"]
            or sum(t["longFrames"] for t in trend) != client["stats"]["over"][0]
            or sum(t["slowTicks"] for t in trend) != pages["all"]["slow"]
            or sum(w["gapMs"] is not None for w in rows) != server["gaps"]):
        raise ValueError("双端来源指纹或逐轮异常计数不符")
    ids = {p["id"] for w in pages["windows"] for p in w["pages"]}
    meta = {k: server[k] for k in ("label", "id", "batch", "session", "index", "serverJVM", "clientJVM",
                                    "sha256", "resident", "runs", "serverRuns", "ticks", "commands", "gaps",
                                    "maxGapMs", "recording", "receipts")}
    return dict(**meta, size=client["size"], slowTicks=pages["all"]["slow"], maxTickMs=pages["all"]["maxMs"],
                longFrames=client["stats"]["over"][0], frames=client["stats"]["count"],
                maxFrameMs=client["stats"]["worst"], swapFrames=sum(w.get("swapDominant", False) for w in rows),
                maxSwapMs=peak(t["maxSwapMs"] for t in trend), peakMainPageMs=pages["peakMainMs"],
                peakIoFullMs=peak(w.get("ioFullMs") for w in rows),
                peakReadMiB=peak(w.get("readMiB") for w in rows),
                peakWriteMiB=peak(w.get("writeMiB") for w in rows),
                hasProcessIo=any((t["storage"] or {}).get("process") is not None for t in trend),
                hasWindow=any((t["window"] or {}).get("sizes") for t in trend),
                pages=[p for p in pages["events"] if p["id"] in ids], trend=trend, windows=rows,
                sources=dict(server=pages["sources"], client=client["fingerprints"],
                             presentation=(receipt or {}).get("sha256")), windowIssue=issue)


def build(roots):
    # Reuse both independent archive verifiers, never merge previously exported HTML.
    allocation = allocation_report.build(roots)
    clients = client_report.build(roots)
    lookup = {r.name: r for r in roots}
    groups = [group(lookup[s["batch"]], s, c) for s, c in zip(allocation["groups"], clients["groups"], strict=True)]
    return dict(schema="io-presentation-1", version=lab.VERSION, groups=groups,
                excludedAttempts=allocation["excludedAttempts"])


def publish(summary, dest):
    dest.mkdir(parents=True, exist_ok=True)
    template = Path(__file__).with_name("io-report.html").read_text(encoding="utf-8")
    payload = json.dumps(summary, ensure_ascii=False, allow_nan=False).replace("<", r"\u003c")
    with checkpoint.staged(dest/"index.html") as stream:
        stream.write(template.replace("__IO_REPORT__", payload).encode())
    checkpoint.save(dest/"summary.json", summary)


def main(argv):
    parser = argparse.ArgumentParser(description="离线复核 client-study 的进程 I/O、系统压力与窗口交换")
    parser.add_argument("batch", nargs="+")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args(argv)
    if (any(not re.fullmatch(r"\d{8}-\d{6}-\d{6}", k) for k in args.batch)
            or len(set(args.batch)) != len(args.batch)):
        raise ValueError("无效或重复的客户端批次编号")
    if args.out.resolve().is_relative_to(lab.HOME_LAB):
        raise ValueError("报告应保存在实验库以外")
    result = build([client_study.ROOT/key for key in args.batch])
    publish(result, args.out)
    return dict(groups=len(result["groups"]), report=str(args.out/"index.html"))
