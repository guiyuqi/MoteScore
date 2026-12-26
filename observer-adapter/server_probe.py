"""Evidence on the lab server's monotonic timeline, independent of the client."""
import re
import statistics

SAFETY = re.compile(r'^\[(\d+)ns\] Safepoint "([^"]+)".*?Total: (\d+) ns')
GC = re.compile(r'^\[(\d+)ns\] GC\((\d+)\) Pause .*? ([\d.]+)ms$')


def extract(lines, log, origin, end):
    """Keep the bracketing timestamps so the alignment can be audited offline."""
    anchors, heartbeats, loops = [], [], []
    for line in lines:
        if line.startswith("anchor "):
            _, begin, uptime, finish, dropped = line.split()
            if origin-1_000_000_000 <= int(begin) <= end+1_000_000_000:
                anchors.append([int(begin), int(uptime), int(finish), int(dropped)])
        elif line.startswith(("beat ", "loop ")):
            kind, begin, finish = line.split()
            a, b = int(begin), int(finish)
            if origin <= a <= b <= end:
                (loops if kind == "loop" else heartbeats).append([(a-origin)/1e6,(b-a)/1e6])
    if not anchors or any(drops or b<a for a, _, b, drops in anchors):
        raise ValueError("服务端时钟锚点缺失、异常或记录队列溢出")
    # getUptime truncates to integer milliseconds. Exclude samples spanning a
    # suspension, then use the median midpoint; alignment is not sub-ms exact.
    offsets = [(a+b)//2 - ms*1_000_000 - 500_000 for a, ms, b, _ in anchors if b-a<1_000_000]
    if not offsets:
        raise ValueError("服务端时钟锚点精度不足")
    offset = round(statistics.median(offsets))
    safepoints, gc = [], []
    if not log.is_file() or not log.stat().st_size:
        raise ValueError("服务端安全点日志缺失")
    for line in log.read_text().splitlines():
        match = SAFETY.match(line) or GC.match(line)
        if not match:
            continue
        is_gc = match.re is GC
        finish = int(match[1])+offset
        duration = float(match[3]) if is_gc else int(match[3])/1e6
        if finish >= origin and finish-duration*1e6 <= end:
            item = dict(endMs=(finish-origin)/1e6, ms=duration, source=line)
            if is_gc:
                gc.append(dict(item, id=int(match[2])))
            else:
                safepoints.append(dict(item, name=match[2]))
    return dict(version=2, originNs=origin, offsetNs=offset, anchors=anchors,
                heartbeats=heartbeats, loops=loops, safepoints=safepoints, gc=gc,
                dropped=max(a[3] for a in anchors))


def analyze(raw, fences, stalls):
    """Classify overlap only. Network callbacks use a different JVM's clock."""
    pauses = raw["safepoints"]
    for gap in stalls:
        tick = gap["tick"]
        a, b = fences[tick-1:tick+1]
        start, end = a["completeMs"], b["completeMs"]
        evidence = []
        overlap = 0
        for pause in pauses:
            stop = pause["endMs"]
            span = min(end,stop)-max(start,stop-pause["ms"])
            if span > 0:
                overlap += span
                evidence.append(f'服务端安全点 {pause["name"]} 重叠 {span:.3f} ms')
        for key, label in (("heartbeats","记录线程心跳间隔"), ("loops","Netty 任务排队")):
            peak=max((cost for when,cost in raw[key] if when<end and when+cost>start),default=0)
            if peak>50:
                evidence.append(f"{label} {peak:.3f} ms")
        if b["completeMs"]-b["writeMs"]>50:
            evidence.append("Netty 提交至完成回调超过 50 ms")
        gap.update(completionGapMs=round(end-start,3),serverPauseMs=round(overlap,3),
                   evidence=evidence)
    return dict(maxWriteMs=round(max(f["completeMs"]-f["writeMs"] for f in fences),3),
                maxHeartbeatMs=round(max((x[1] for x in raw["heartbeats"]),default=0),3),
                maxLoopMs=round(max((x[1] for x in raw["loops"]),default=0),3),
                maxSafepointMs=round(max((x["ms"] for x in pauses),default=0),3),
                maxGcMs=round(max((x["ms"] for x in raw["gc"]),default=0),3),
                dropped=raw["dropped"])
