"""Read-only interpretation of a local memory trial, with machine-readable results."""
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import subprocess
import sys

import checkpoint
import jfr_report
import lab
import memory_lab


def load(file):
    return json.loads(file.read_bytes())


def read_memory(path):
    reader = Path(__file__).with_name("probe") / "JfrMemory.java"
    result = subprocess.run(["java", "-Xmx256m", str(reader), str(path.resolve())],
                            check=True, stdout=subprocess.PIPE, text=True, timeout=120)
    for line in result.stdout.splitlines():
        name, start, end, id_, label, value = line.split("\t")
        yield name, int(start), int(end), int(id_), label, int(value)


def classify(events, windows):
    """Each allocation sample is weighted, not the size of a surviving object."""
    samples = Counter()
    allocations = defaultdict(Counter)
    cycles = {}
    parallel = defaultdict(Counter)
    pauses, waits = [], []
    for kind, start, end, ident, label, value in events:
        scope = ("before" if end < windows[0][0] else "after" if start > windows[-1][1]
                 else "live" if any(start <= b and end >= a for a,b in windows)
                 else "between")
        if kind == "jdk.ObjectAllocationSample":
            allocations[scope][label] += value
            samples[scope] += 1
        elif kind == "jdk.GarbageCollection":
            cycles[ident] = label
        elif kind == "jdk.GCPhasePause":
            pauses.append(dict(scope=scope, gcId=ident, name=label, startNs=start, endNs=end, ms=round(value/1e6,3)))
        elif kind == "jdk.ZAllocationStall":
            waits.append(dict(scope=scope, ms=round(value/1e6,3)))
        elif kind == "jdk.GCPhaseParallel":
            # Parallel workers overlap. Summing their durations overstates the pause.
            parallel[ident][label] = max(parallel[ident][label], value)
    for pause in pauses:
        key=pause["gcId"]
        pause.update(collector=cycles.get(key,"unknown"),
                     workerMaxMs={k:round(v/1e6,3) for k,v in parallel[key].most_common(4)})
    return dict(sampleWeightBytes=dict(allocations), allocationSamples=samples,
                pauses=pauses, allocationStalls=waits)


def host_report(records, start, end, vm):
    """Linux process counters and system-wide PSI. Neither measures Windows frame time."""
    if any(rec["start"] != vm["start"] for rec in records):
        raise ValueError("进程启动标识与主机采样不匹配")
    before = [r for r in records if r["monotonicNs"] <= start]
    after = [r for r in records if r["monotonicNs"] >= end]
    if not before or not after:
        raise ValueError("主机采集未覆盖实测时段")
    left,right = before[-1],after[0]
    values = [x for x in records if left["monotonicNs"] <= x["monotonicNs"] <= right["monotonicNs"]]
    def delta(key):
        return right[key]-left[key]
    if len(values)<2 or any(b["monotonicNs"]<=a["monotonicNs"] for a,b in zip(values, values[1:])):
        raise ValueError("主机计时残缺或倒退")
    return dict(samples=len(values), minorFaults=delta("minorFaults"), majorFaults=delta("majorFaults"),
                cpuSeconds=round(delta("cpuTicks")/vm["clockTicksPerSecond"],3),
                seconds=round(delta("monotonicNs")/1e9,3),
                pollGapMs=round(max(b["monotonicNs"]-a["monotonicNs"] for a,b in zip(values,values[1:]))/1e6,3),
                peakRssMiB=round(max(v["memoryKiB"]["VmRSS"] for v in values)/1024,2),
                peakSwapMiB=round(max(v["memoryKiB"]["VmSwap"] for v in values)/1024,2),
                minAvailableMiB=round(min(v["memoryKiB"]["MemAvailable"] for v in values)/1024,2),
                pressureMs={key:round((right["pressureUs"][key]-v)/1000,3)
                            for key,v in left["pressureUs"].items() if key in right["pressureUs"]})


def gc_cpu(text):
    """Do not add GC work across parallel workers, nor to wall time."""
    rows={}
    pattern=r"GC\((\d+)\) User=([\d.]+)s Sys=([\d.]+)s Real=([\d.]+)s"
    for m in re.finditer(pattern,text):
        rows.setdefault(int(m[1]),[]).append(dict(userSeconds=float(m[2]),systemSeconds=float(m[3]),realSeconds=float(m[4])))
    return rows


def concurrent_gc(text):
    """Completed GC phases on the JVM uptime clock, excluding stop-the-world lines."""
    pattern=(r"^\[(\d+)ns\]\[gc,(?:phases|marking)\s*\] GC\((\d+)\) "
             r"((?:[YOyo]: )?Concurrent [^\r\n]{1,90}?) ([\d.]+)ms$")
    values=[]
    for match in re.finditer(pattern,text,re.M):
        stop=int(match[1])
        values.append((stop-round(float(match[4])*1e6),stop,int(match[2]),match[3]))
    return values


def concurrent_overlap(phases,data,tick):
    """A concurrent phase is context. Its wall time is not a measured pause."""
    raw=data["serverProbe"]
    f=data["fences"][tick]
    start=raw["originNs"]-raw["offsetNs"]+round(f["serverMs"]*1e6)
    end=start+round(f["tickCostMs"]*1e6)
    duration,key,label=max(((min(b,end)-max(a,start),i,name) for a,b,i,name in phases),
                           default=(0,0,""))
    if duration<=0:
        return None
    return dict(gcId=key,phase=label,overlapMs=round(duration/1e6,3))


def client_overlap(data, gap):
    """Catch-up renders may be labelled by the *last* of many ticks in one frame."""
    i = gap["tick"]
    start = data["fences"][i-1]["elapsedMs"]
    stop = data["fences"][i]["elapsedMs"]
    overlap, frame = max(
        ((min(stop,f["elapsedMs"])-max(start,f["elapsedMs"]-f["intervalMs"]),f)
         for f in data["frames"]), key=lambda pair: pair[0], default=(0,None))
    if overlap<=0:
        return None
    return dict(overlapMs=round(overlap,3), frameTick=frame["tick"], frameMs=round(frame["intervalMs"],3))


def summarize(out):
    out = Path(out)
    vm,plan = load(out/"jvm.json"),load(out/"plan.json")
    if (plan["version"]!=lab.VERSION or not plan["sequence"]
            or load(out/"completed.json")["plays"]!=len(plan["sequence"])):
        raise ValueError("版本冲突或长测未完成")
    for i,info in enumerate(plan["packs"]):
        if lab.pack_info(out/f"source-{i}.zip")!=info:
            raise ValueError("原始数据包与记录不一致")
    refs=load(out/"reference.json")
    meta,events=jfr_report.read_events(out/"lab.jfr")
    details=(out/"mcfx-memory.log").read_text()
    background=concurrent_gc(details)
    rows, windows, process, gaps, frames = [],[],[],[],[]
    nonces=set()
    alloc, tick_count, emitted=0,0,0
    for n,i in enumerate(plan["sequence"]):
        folder=out/f"live-{n:03}"
        data=load(folder/"raw.json")
        row=memory_lab.checked(data,plan,i,refs[i])
        if row != load(folder/"checked.json") or row["nonce"] in nonces:
            raise ValueError("重复任务或原始凭证与采样时核对结果不一致")
        nonces.add(row["nonce"])
        r=data["serverProbe"]
        if r["processId"]!=int(vm["pid"]):
            raise ValueError("检测到服务端进程切换")
        pair=jfr_report.correlate(data,meta,events)
        if pair["status"]!="full" or not pair["pidMatched"] or meta["lostBytes"]:
            raise ValueError("JFR 缺失、未覆盖本轮或存在时钟漂移")
        windows.append((pair["startNs"],pair["endNs"]))
        fs=data["fences"]
        start=r["originNs"]
        end=start+int(fs[-1]["completeMs"]*1e6)
        if process and process[-1][1] >= start:
            raise ValueError("实时采样重复或乱序")
        process.append((start,end))
        tick_count+=len(fs)
        emitted+=row["packets"]
        alloc+=sum(f["main"]["allocatedBytes"] for f in fs)
        for g in row["stalls"]:
            win=next(w for w in pair["windows"] if w["tick"]==g["tick"])
            events_during_tick=win["wholeTick"]
            gaps.append(dict(play=n,art=row["id"],clientOverlap=client_overlap(data,g),
                             concurrent=concurrent_overlap(background,data,g["tick"]),
                             jitEvents=(events_during_tick["counts"].get("jdk.Compilation",0)
                                        if events_during_tick is not None else None), **g))
        frames.extend(dict(play=n,art=row["id"],**g) for g in row["clientFrames"]["incidents"])
        rows.append(dict(play=n,id=row["id"],packets=row["packets"],
                         longestMs=row["longest"]["elapsedMs"],maxFrameMs=row["clientFrames"]["worst"],
                         maxSaveMs=row["maxSaveMs"],maxTickMs=row["maxTickMs"],maxProbe=row["serverProbe"],
                         gc=[x["source"] for x in r["gc"]],jfrMatches=pair["windows"]))
    host=host_report([json.loads(line) for line in (out/"host.jsonl").read_text().splitlines()],
                     process[0][0],process[-1][1],vm)
    jfr=classify(read_memory(out/"lab.jfr"),windows)
    for row,(a,b) in zip(rows, windows, strict=True):
        peaks=[item["ms"] for item in jfr["pauses"] if item["endNs"]>=a and item["startNs"]<=b]
        row["pauseMs"]=max(peaks,default=None)
    phases=gc_cpu(details)
    grouped=defaultdict(list)
    for item in jfr["pauses"]:
        grouped[item["gcId"]].append(item)
    # G1 reuses a single gcId for both Remark and Cleanup. Only attach
    # counters if all pause lines survived logging, in chronological order.
    for key,records in grouped.items():
        cpu=phases.get(key,[])
        if len(cpu)==len(records):
            for item,row in zip(sorted(records,key=lambda r:r["startNs"]),cpu):
                item["cpu"]=row
    live=[p for p in jfr["pauses"] if p["scope"]=="live"]
    summary=dict(mode=plan["mode"],preset=plan["jvm"],version=lab.VERSION,
                 bootMs=vm["startupMs"],reloadMs=load(out/"deployment.json")["reloadMs"],
                 runs=len(rows),ticks=tick_count,packets=emitted,
                 nominalSeconds=tick_count/20,mainAllocatedBytes=alloc,
                 allocationSamples=jfr["allocationSamples"].get("live",0),
                 loadAllocationWeightMiB=round(sum(jfr["sampleWeightBytes"].get("before",{}).values())/2**20,2),
                 liveAllocationWeightMiB=round(sum(jfr["sampleWeightBytes"].get("live",{}).values())/2**20,2),
                 mainMiBPerSecond=round(alloc/2**20/sum((b-a)/1e9 for a,b in process),3),
                 gcPauses=len(live),worstGcMs=max((p["ms"] for p in live),default=None),
                 g1PrepareMixed=sum("Prepare Mixed" in gc for row in rows for gc in row["gc"]),
                 maxTickMs=max(r["maxTickMs"] for r in rows),longestMs=max(r["longestMs"] for r in rows),
                 worstFrameMs=max(r["maxFrameMs"] for r in rows), gaps=len(gaps),longFrames=len(frames),
                 maxSaveMs=max(r["maxSaveMs"] for r in rows),
                 serverGcIntersections=sum(any(win.get("completions",{}).get("maxOverlapMs",{}).get(
                      "jdk.GCPhasePause",0)>0 for win in rows[g["play"]]["jfrMatches"] if win["tick"]==g["tick"])
                      for g in gaps),
                 host=host)
    checkpoint.save(out/"summary.json",dict(summary=summary,rows=rows,gaps=gaps,frames=frames,jfr=jfr))
    return summary


NAMES={"default":"默认 G1","fixed":"固定堆","warm":"较大初始堆","latency":"G1 40 ms",
       "generational":"分代 ZGC","zgc":"普通 ZGC","pretouch":"预触碰 G1"}


def phase_details(jfr, preset):
    """Portable counters only. A missing collector-specific metric is not zero."""
    weights=jfr.get("sampleWeightBytes",{})
    result={phase+"ParserMiB":round(weights.get(phase,{}).get("brigadier",0)/2**20,2)
            for phase in ("before","live")}
    if preset in ("generational","zgc") and "allocationStalls" in jfr:
        stalls=[event["ms"] for event in jfr["allocationStalls"] if event["scope"]=="live"]
        result.update(zStalls=len(stalls),worstZStallMs=max(stalls,default=None))
    return result


def publish(base, groups):
    """Only measured counts and bounded labels go into the portable report."""
    selected=[]
    for d in groups:
        data=load(d/"summary.json")
        s=data["summary"]
        mode="原包启动" if s["mode"]=="existing" else "纯净"
        plan=load(d/"plan.json")
        label=f'{mode} · {NAMES[s["preset"]]} · {plan["minutes"]} 分钟'
        def picked(row, keys):
            return {k:row[k] for k in keys.split()}
        rows=[picked(row,"play id packets longestMs maxFrameMs pauseMs maxTickMs") for row in data["rows"]]
        gaps=[]
        for row in data["gaps"]:
            gap=picked(row,"play art tick phase stage intervals completionGapMs serverPauseMs clientOverlap catchUp")
            gap.update(concurrent=row.get("concurrent"),jitEvents=row.get("jitEvents"))
            if row.get("main"):
                gap["main"]=picked(row["main"],"tickMs cpuMs commands")
            gaps.append(gap)
        frames=[picked(row,"play art tick phase ms stage arrivals") for row in data["frames"]]
        selected.append(dict(label=label,summary=s,rows=rows,gaps=gaps,frames=frames,
                             phases=phase_details(data.get("jfr",{}),s["preset"]),
                             packs=[picked(pack,"id sha256") for pack in plan["packs"]]))
    if not selected:
        raise ValueError("没有可发布的内存实验")
    result=dict(schema=1,groups=selected)
    checkpoint.save(base/"summary.json",result)
    template=Path(__file__).with_name("memory.html").read_text()
    encoded=json.dumps(result,ensure_ascii=False,allow_nan=False,separators=(",",":")).replace("<","\\u003c")
    with checkpoint.staged(base/"index.html") as stream:
        stream.write(template.replace("__JSON__",encoded).encode("utf-8"))
    return result


if __name__=="__main__":
    for source in sys.argv[1:]:
        print(json.dumps(summarize(Path(source)),ensure_ascii=False))
