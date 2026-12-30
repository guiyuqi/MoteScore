"""Evidence on the lab server's monotonic timeline, independent of the client."""
import re
import statistics

SAFETY = re.compile(r'^\[(\d+)ns\] Safepoint "([^"]+)".*?Total: (\d+) ns')
GC = re.compile(r'^\[(\d+)ns\] GC\((\d+)\) Pause .*? ([\d.]+)ms$')


STAGES = ("setup", "functions", "worlds", "connections", "players", "gui", "chunks", "finish")


def tick_stages(row, tick_ns, cpu_ns):
    """Local deltas only. Fail closed when a provider has changed the marker sequence."""
    if len(row) != 15 or row[0] != 7:
        raise ValueError("服务端阶段边界与 1.21.8 不符")
    out = {}
    for label, values in (("ms", [*row[1::2],tick_ns]), ("cpuMs", [*row[2::2],cpu_ns])):
        if label == "cpuMs" and all(t == -1 for t in values):
            continue
        prev = 0
        for section, cur in zip(STAGES, values, strict=True):
            if cur < prev:
                raise ValueError("分段计时倒退或缺失")
            out.setdefault(section, {})[label] = (cur-prev)/1e6
            prev = cur
    return out


def main_thread(write, end, main):
    """Thread counters cover the whole server tick, not just particle commands."""
    tick, funcs, particle, count, queued, _ = write
    cpu, allocated, blocked, waited, marker, first, last = main
    if (not funcs <= marker <= queued or min(cpu,allocated,blocked,waited)<-1
            or count<0 or particle < 0):
        raise ValueError("主线程计数或标记函数顺序异常")
    result=dict(tickMs=(end[0]-tick)/1e6,beforeMarkerMs=(marker-funcs)/1e6,
                markerMs=(queued-marker)/1e6,particleMs=particle/1e6,commands=count)
    if count:
        if not funcs <= first <= last <= marker or particle > last-first:
            raise ValueError("粒子命令起止顺序异常")
        result.update(beforeParticleMs=(first-funcs)/1e6,particleSpanMs=(last-first)/1e6,
                      afterParticleMs=(marker-last)/1e6)
    elif first or last or particle:
        raise ValueError("无发射刻的粒子计数异常")
    if cpu>=0:
        result["cpuMs"]=cpu/1e6
    for key,value in (("allocatedBytes",allocated),("blockedMs",blocked),("waitedMs",waited)):
        if value>=0:
            result[key]=value
    return result


def extract(lines, log, origin, end):
    """Keep the bracketing timestamps so the alignment can be audited offline."""
    anchors, heartbeats, loops, wall, schedule = [], [], [], [], []
    for line in lines:
        if line.startswith("anchor "):
            _, begin, uptime, finish, dropped = line.split()
            if origin-1_000_000_000 <= int(begin) <= end+1_000_000_000:
                anchors.append([int(begin), int(uptime), int(finish), int(dropped)])
        elif line.startswith("sched "):
            _,when,runtime,wait,slices = line.split()
            if origin<=int(when)<=end:
                sample=[(int(when)-origin)/1e6,int(runtime),int(wait),int(slices)]
                if schedule and any(a>b for a,b in zip(schedule[-1],sample)):
                    raise ValueError("主线程调度记录倒退")
                schedule.append(sample)
        elif line.startswith("wall "):
            _,begin,epoch,finish = line.split()
            if origin-1_000_000_000 <= int(begin) <= end+1_000_000_000:
                wall.append([int(begin),int(epoch),int(finish)])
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
                **({"wallAnchors":wall} if wall else {}),
                **({"schedule":schedule} if schedule else {}),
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
        samples=raw.get("schedule",[])
        # A cumulative counter updates on scheduling in. The increment can
        # cover time before the measured window, so never subtract it.
        if len(samples)>1:
            delay=sum(y[2]-x[2] for x,y in zip(samples,samples[1:]) if start<y[0]<=end)/1e6
            if delay>=5:
                evidence.append(f"Linux 主线程就绪排队累计值增加 {delay:.3f} ms")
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


def summarize_main(fences, frames, stalls, schedule=()):
    """Summarize the live thread counters, keeping absent counters absent.

    Client frame timestamps use the same origin as the client's elapsedMs.
    Render intervals are open on the left, closed on the right. A marker
    before/after the recorded intervals does not count toward a frame.
    """
    import bisect
    import math
    events = {g["tick"]:g for g in stalls}
    clocks = [f["elapsedMs"] for f in fences]
    counters = [f["main"] for f in fences]
    required = ("tickMs","beforeMarkerMs","markerMs","particleMs","commands")
    stats={}
    if len(schedule)>1:
        stats["runQueueMs"]=round((schedule[-1][2]-schedule[0][2])/1e6,3)
        stats["maxRunQueueMs"]=round(max(y[2]-x[2] for x,y in zip(schedule,schedule[1:]))/1e6,3)
    for f,sample in zip(fences,counters,strict=True):
        if (any(name not in sample for name in required)
                or any(not math.isfinite(v) or v<0 for v in sample.values())
                or sample["commands"] != f["commands"]
                or abs(sample["tickMs"] - f["tickCostMs"]) > .0001
                or abs(sample["particleMs"]-f["particleMs"]) > .0001
                or abs(sample["beforeMarkerMs"]+sample["markerMs"]-f["functionToFenceMs"]) > .0001):
            raise ValueError("主线程计数未通过逐刻核对")
    for key in ("cpuMs","allocatedBytes","blockedMs","waitedMs","beforeMarkerMs","markerMs","particleMs"):
        if all(key in s for s in counters):
            value=max(s[key] for s in counters)
            stats["max"+key[0].upper()+key[1:]]=round(value,3)
    peak=0
    previous=None
    for frame in frames:
        if "elapsedMs" not in frame or "intervalMs" not in frame:
            continue
        end=frame["elapsedMs"]
        if previous is None:
            previous=end-frame["intervalMs"]
        if not math.isfinite(end) or previous>end:
            raise ValueError("主线程帧时间倒退")
        start=bisect.bisect_right(clocks,previous)
        stop=bisect.bisect_right(clocks,end)
        previous=end
        peak=max(peak,stop-start)
        for tick in range(start,stop):
            if tick in events:
                events[tick]["ticksInFrame"]=stop-start
    if previous is not None:
        stats["maxTicksPerFrame"]=peak
    for gap in stalls:
        gap["main"]=counters[gap["tick"]]
    return stats
