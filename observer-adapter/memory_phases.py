"""Keep G1 log phases, JVM counters and application clocks independently auditable."""
from bisect import bisect_left, bisect_right
import re

# JDK 21, -Xlog:gc*=info,gc+phases=debug:...:uptimenanos,tags
LOG = re.compile(r"^\[(\d+)ns\]\[(gc(?:,start|,phases)?)\s*\] GC\((\d+)\)\s+(.+)$")
START = re.compile(r"^Pause (Young|Full|Remark|Cleanup)\b")
END = re.compile(r" ([\d.]+)ms$")
PHASE = re.compile(r"^(Class Unloading|Phase 1: Class Unloading and Cleanup|G1 Complete Cleaning|Evacuate Collection Set):? ([\d.]+)ms$")
COPY = re.compile(r"^Object Copy \(ms\):.*?Max: ([\d.]+),")
FIELDS = {"Class Unloading":"classUnloadingMs", "Phase 1: Class Unloading and Cleanup":"fullCleanupMs",
          "G1 Complete Cleaning":"cleaningMs",
          "Evacuate Collection Set":"evacuationMs"}
METRICS = (*FIELDS.values(), "objectCopyMs")


def g1_pauses(text):
    """Remark and Cleanup share a cycle id. Require a *complete* individual pause."""
    active = {}
    results = []
    for line in text.splitlines():
        m = LOG.match(line)
        if not m:
            continue
        ns, tag, ident, body = int(m[1]), m[2], int(m[3]), m[4]
        kind = START.match(body)
        if tag == "gc,start" and kind:
            name = "Mixed" if body.startswith("Pause Young (Mixed)") else kind[1]
            active[ident] = (ns, body, dict(gcId=ident, kind=name))
        elif ident in active:
            begin, title, record = active[ident]
            if tag == "gc,phases":
                if p := PHASE.match(body):
                    record[FIELDS[p[1]]] = float(p[2])
                elif p := COPY.match(body):
                    # Max across workers. The sum can be many times the pause.
                    record["objectCopyMs"] = max(record.get("objectCopyMs", 0), float(p[1]))
            elif tag == "gc" and body.startswith(title+" ") and (p := END.search(body)):
                if ns < begin:
                    raise ValueError("GC 子阶段日志时间倒退")
                record.update(endNs=ns, ms=float(p[1]))
                results.append(record)
                del active[ident]
    return results


def matched_phases(pauses, data):
    """Align to uptime from the server monotonic clock, never a client timestamp."""
    probe = data["serverProbe"]
    start = probe["originNs"] - probe["offsetNs"]
    stop = start + round(data["fences"][-1]["completeMs"] * 1e6)
    found = []
    for p in pauses:
        end = p["endNs"]
        if end > start and end - p["ms"] * 1e6 < stop:
            found.append(dict(p, endMs=(end-start) / 1e6))
    # Both logs emit the same GC summary line independently. Reject a
    # foreign/truncated detailed stream even when the cycle number matches.
    if "gc" in probe:
        def matches(p, event):
            return (event["id"] == p["gcId"] and abs(event["ms"]-p["ms"]) < .002
                    and abs(event["endMs"]-(p["endNs"]-start)/1e6) < 1)
        for event in probe["gc"]:
            if re.search(r"\) Pause (Young|Full|Remark|Cleanup)\b",event["source"]):
                if not any(matches(p,event) for p in pauses):
                    raise ValueError("G1 详细日志与服务端回执的暂停事件不匹配")
        if any(not any(matches(p,e) for e in probe["gc"]) for p in found):
            raise ValueError("G1 详细日志缺少同进程回执")
    return found


def overlapping(phases, data, gap):
    """The server completion interval surrounding a late client marker."""
    i = gap["tick"]
    a, b = (f["completeMs"] for f in data["fences"][i-1:i+1])
    matches = []
    for event in phases:
        end = event["endMs"]
        overlap = min(b,end) - max(a,end-event["ms"])
        if overlap > 0:
            matches.append(dict(event, overlapMs=round(overlap,3)))
    return matches


def read_details(out):
    # Log rotation filenames are reused. Sort by uptime, not suffix/mtime.
    # An overwritten beginning must never be treated as a complete history.
    files = [out/"mcfx-memory.log", *out.glob("mcfx-memory.log.[0-9]*")]
    def first_ns(path):
        with path.open() as stream:
            head = stream.readline()
        match = re.match(r"^\[(\d+)ns\]", head)
        if not match:
            raise ValueError("GC 子阶段日志为空或缺少启动时钟")
        return int(match[1])
    if len(files) > 1 and min(map(first_ns, files)) > 10_000_000_000:
        raise ValueError("GC 子阶段日志轮转后缺少启动记录")
    return "\n".join(p.read_text() for p in sorted(files, key=first_ns))


def near_classes(classes, when):
    """Bounded sampling bracket. A change in it does not prove this GC caused it."""
    a = bisect_left(classes,(when,))
    if 0 < a < len(classes) and classes[a][0]-classes[a-1][0] <= 3_000_000_000:
        return classes[a][1] - classes[a-1][1]
    return None


def enrich(jfr, windows, process, hosts, rows, gaps, frames, pauses, seconds):
    """Expose one row per play and small aggregate counts. Do not add nested phases."""
    # JFR samples use epoch nanoseconds; Linux RSS samples use CLOCK_MONOTONIC.
    rss = [(v["monotonicNs"], v["memoryKiB"]["VmRSS"] / 1024) for v in hosts]
    def last_rss(t):
        i = bisect_right(rss,(t,float("inf"))) - 1
        if i < 0:
            raise ValueError("缺少本轮开始前的进程内存样本")
        return rss[i][1]

    start, end = windows[0][0], windows[-1][1]
    def between(items):
        return [(t, v) for t,v in items if start <= t <= end]

    def change(items):
        return round(items[-1][1] - items[0][1], 3) if len(items) >= 2 else None

    memory = jfr["memory"]
    meta, heap = between(memory["metaspace"]), between(memory["heap"])
    classes = between(memory["unloaded"])
    for row, (a,b), (_,stop) in zip(rows, windows, process, strict=True):
        row["rssMiB"] = round(last_rss(stop), 2)
        row["metaspaceMiB"] = next((v for t,v in reversed(meta) if a <= t <= b),None)
        row["heapMiB"] = next((v for t,v in reversed(heap) if a <= t <= b),None)

    # Keep each detected pause separate, including when a server interval has
    # multiple occurrences. No wall timestamps, raw logs or frames in exports.
    remark = {p["gcId"]: p for p in jfr["pauses"] if p["name"]=="Pause Remark"}
    copied = memory["copied"]
    for r in rows:
        for p in r["pauses"]:
            ident = p["gcId"]
            if p["kind"]=="Remark" and ident in remark:
                p["nearbyUnloaded"] = near_classes(memory["unloaded"], remark[ident]["endNs"])
            if ident in copied and p["kind"] in ("Young", "Mixed"):
                p["copiedMiB"] = copied[ident]
    by_play = {r["play"]: r["pauses"] for r in rows}
    for g in gaps:
        for p in g["pauses"]:
            match = next(q for q in by_play[g["play"]] if q["endNs"]==p["endNs"])
            p.update(match)

    measured = [p for r in rows for p in r["pauses"]]
    peaks = {key:max((p[key] for p in measured if key in p), default=None) for key in METRICS}
    # Full GC also matters during resets. Count it over the entire experiment
    # span using uptime, excluding initial calibration and shutdown.
    before = [p["ms"] for p in pauses if p["kind"]=="Full" and p["endNs"]<=rows[0]["uptimeStartNs"]]
    full = sum(p["kind"]=="Full" and p["endNs"]>rows[0]["uptimeStartNs"]
               and p["endNs"]-p["ms"]*1e6 < rows[-1]["uptimeEndNs"] for p in pauses)
    return dict(**peaks, fullGc=full, startupFullGc=len(before),worstStartupFullGcMs=max(before,default=None),
                liveFullGc=sum(p["kind"]=="Full" for p in measured),
                gapsPerHour=round(len(gaps)*3600/seconds,3),
                longFramesPerHour=round(len(frames)*3600/seconds,3),
                maxCatchUp=max((g["catchUp"] for g in gaps), default=0),
                maxTicksPerFrame=max(r["maxProbe"]["main"]["maxTicksPerFrame"] for r in rows),
                reloads=sum(r["reloadMs"] is not None for r in rows),
                reloadMs=round(sum(r["reloadMs"] or 0 for r in rows),3),
                rssDeltaMiB=round(last_rss(process[-1][1])-last_rss(process[0][0]),2),
                metaspaceDeltaMiB=change(meta), heapDeltaMiB=change(heap),
                peakMetaspaceMiB=max((v for _,v in meta),default=None),
                unloadedDelta=change(classes), classSamples=len(classes),
                metaspaceSamples=len(meta), heapSamples=len(heap))


def public_pauses(items):
    keys = ("gcId","kind","ms","overlapMs","nearbyUnloaded","copiedMiB",*METRICS)
    return [{key:p[key] for key in keys if key in p} for p in items]


def tick_context(data, tick, hosts):
    """Bracketing host counters cover a wider interval. Keep it explicit."""
    f=data["fences"][tick]
    probe=data["serverProbe"]
    a=f["serverMs"]
    b=a+f["tickCostMs"]
    result={}
    points=probe.get("schedule",[])
    left=next((v for v in reversed(points) if v[0]<=a),None)
    right=next((v for v in points if v[0]>=b),None)
    if left and right:
        result["scheduler"]=dict(spanMs=round(right[0]-left[0],3),
            runtimeMs=round((right[1]-left[1])/1e6,3),waitMs=round((right[2]-left[2])/1e6,3),
            slices=right[3]-left[3])
    a_ns=probe["originNs"]+round(a*1e6)
    b_ns=probe["originNs"]+round(b*1e6)
    x=next((v for v in reversed(hosts) if v["monotonicNs"]<=a_ns),None)
    y=next((v for v in hosts if v["monotonicNs"]>=b_ns),None)
    if x and y:
        result["linux"]=dict(spanMs=round((y["monotonicNs"]-x["monotonicNs"])/1e6,3),
            minorFaults=y["minorFaults"]-x["minorFaults"],majorFaults=y["majorFaults"]-x["majorFaults"],
            systemPressureMs={k:round((y["pressureUs"][k]-v)/1000,3)
                               for k,v in x["pressureUs"].items() if k in y["pressureUs"]})
    return result
