"""Read-only interpretation of a local memory trial, with machine-readable results."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile

import checkpoint
import jfr_report
import lab
import memory_lab
import memory_phases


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
    memory = dict(metaspace=[], heap=[], unloaded=[], copied={})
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
        elif kind in ("jdk.MetaspaceSummary", "jdk.GCHeapSummary"):
            memory[label].append((end, round(value/2**20, 3)))
        elif kind == "jdk.ClassLoadingStatistics":
            memory["unloaded"].append((end, value))
        elif kind == "jdk.EvacuationInformation":
            memory["copied"][ident] = round(value/2**20, 3)
        elif kind == "jdk.GCPhaseParallel":
            # Parallel workers overlap. Summing their durations overstates the pause.
            parallel[ident][label] = max(parallel[ident][label], value)
    for pause in pauses:
        key=pause["gcId"]
        pause.update(collector=cycles.get(key,"unknown"),
                     workerMaxMs={k:round(v/1e6,3) for k,v in parallel[key].most_common(4)})
    for key in ("metaspace","heap","unloaded"):
        memory[key].sort()
    return dict(sampleWeightBytes=dict(allocations), allocationSamples=samples, memory=memory,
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


def verified_length(out, plan, *, interrupted=False):
    """A sealed prefix is diagnostic only. It must never qualify as a completed run."""
    total=len(plan["sequence"])
    if plan["version"]!=lab.VERSION or not total:
        raise ValueError("游戏版本不匹配或没有播放计划")
    seal=out/"interrupted.json"
    done=out/"completed.json"
    if not interrupted:
        if seal.exists() or not done.is_file() or load(done)["plays"]!=total:
            raise ValueError("实验未完整结束，中断记录只能用 --interrupted 单独复核")
        return total
    if done.exists() or not seal.is_file() or seal.is_symlink():
        raise ValueError("请提供只有中断封存凭证的实验目录")
    count=load(seal)["plays"]
    if type(count) is not int or not 0<count<total:
        raise ValueError("中断凭证需包含未达目标的非空连续前缀")
    present={d.parent.name for d in out.glob("live-*/checked.json")}
    if present!={f"live-{i:03}" for i in range(count)}:
        raise ValueError("已核对轮次与中断凭证不符或不连续")
    return count


def audit(out, *, interrupted=False):
    """Recalculate entirely in memory, so archived 0.64.1 inputs remain immutable."""
    out = Path(out)
    vm,plan = load(out/"jvm.json"),load(out/"plan.json")
    count=verified_length(out,plan,interrupted=interrupted)
    if (vm["args"] != plan["args"] or plan["args"] != list(lab.JVM_PRESETS[plan["jvm"]])
            or plan["mode"] not in ("clean","existing","reload")):
        raise ValueError("实验进程启动参数与计划不匹配")
    paths=[out/f"source-{i}.zip" for i in range(len(plan["packs"]))]
    # Rebuild a historical schedule independently of the currently deployed lab pack.
    expected=memory_lab.plan_for(paths,plan["jvm"],"clean",plan["minutes"],
                                 plan["view"],plan["aim"],plan["tail"])
    if (dict(plan,mode="clean",existing=None)!=expected
            or (plan["mode"]=="reload" and len(paths)!=1)
            or bool(plan["existing"])!=(plan["mode"]=="existing")):
        raise ValueError("时长、轮次、原始包或环境与计划不一致")
    deployed=load(out/"deployment.json")["sha256"]
    if (vm["seed"] != (plan["existing"] or {}).get("sha256",deployed)
            or deployed != checkpoint.sha(out/"resident.zip" if len(paths)>1 else paths[0])):
        raise ValueError("采集时的数据包部署指纹不一致")
    refs=load(out/"reference.json")
    if len(refs)!=len(paths):
        raise ValueError("缺少逐刻基准")
    manifests=[]
    for i,path in enumerate(paths):
        with ZipFile(path) as archive:
            stats=json.loads(archive.read("mcfx-manifest.json")).get("stats",{})
        info=plan["packs"][i]
        trace=refs[i]
        if (len(trace)!=plan["length"] or any(a or b for a,b in trace[info["duration"]:])
                or sum(a for a,b in trace)!=info["costs"]["particle_commands"]
                or max(a for a,b in trace)!=info["costs"]["peak_sites"]):
            raise ValueError("逐刻回执与清单不一致")
        fingerprint=hashlib.sha256(json.dumps(trace,separators=(",",":")).encode()).hexdigest()
        manifests.append(dict(id=info["id"],sha256=info["sha256"],countsSha256=fingerprint,
                              compact="compact" in stats,stored=stats.get("stored_particle_commands")))
    meta,events=jfr_report.read_events(out/"lab.jfr")
    details=memory_phases.read_details(out)
    pauses=memory_phases.g1_pauses(details)
    background=concurrent_gc(details)
    rows, windows, process, gaps, frames = [],[],[],[],[]
    nonces=set()
    alloc, tick_count, emitted=0,0,0
    for n,i in enumerate(plan["sequence"][:count]):
        folder=out/f"live-{n:03}"
        data=load(folder/"raw.json")
        row=memory_lab.checked(data,plan,i,refs[i])
        if row != load(folder/"checked.json") or row["nonce"] in nonces:
            raise ValueError("重复任务或原始凭证与采样时核对结果不一致")
        nonces.add(row["nonce"])
        r=data["serverProbe"]
        if r["processId"]!=int(vm["pid"]):
            raise ValueError("检测到服务端进程切换")
        receipt=data["deployment"]
        forced=plan["mode"]=="reload"
        if (receipt["sha256"]!=deployed or receipt["id"]!=row["id"] or receipt["changed"]
                or receipt["reloaded"]!=forced or receipt["force"]!=forced
                or (receipt["reloadMs"] is not None)!=forced):
            raise ValueError("逐轮重载策略或作品包不符合计划")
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
        selected=memory_phases.matched_phases(pauses,data)
        for g in row["stalls"]:
            win=next(w for w in pair["windows"] if w["tick"]==g["tick"])
            events_during_tick=win["wholeTick"]
            gaps.append(dict(play=n,art=row["id"],clientOverlap=client_overlap(data,g),
                             concurrent=concurrent_overlap(background,data,g["tick"]),
                             pauses=memory_phases.overlapping(selected,data,g),
                             jitEvents=(events_during_tick["counts"].get("jdk.Compilation",0)
                                        if events_during_tick is not None else None), **g))
        frames.extend(dict(play=n,art=row["id"],**g) for g in row["clientFrames"]["incidents"])
        rows.append(dict(play=n,id=row["id"],packets=row["packets"],
                         reloadMs=receipt["reloadMs"],pauses=selected,
                         uptimeStartNs=start-r["offsetNs"],uptimeEndNs=end-r["offsetNs"],
                         longestMs=row["longest"]["elapsedMs"],maxFrameMs=row["clientFrames"]["worst"],
                         maxSaveMs=row["maxSaveMs"],maxTickMs=row["maxTickMs"],maxProbe=row["serverProbe"],
                         gc=[x["source"] for x in r["gc"]],jfrMatches=pair["windows"]))
    records=[json.loads(line) for line in (out/"host.jsonl").read_text().splitlines()]
    host=host_report(records,process[0][0],process[-1][1],vm)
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
    for key,cycles in grouped.items():
        cpu=phases.get(key,[])
        if len(cpu)==len(cycles):
            for item,row in zip(sorted(cycles,key=lambda r:r["startNs"]),cpu):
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
    summary["stability"]=memory_phases.enrich(jfr,windows,process,records,rows,gaps,frames,pauses,
                                               summary["nominalSeconds"])
    allocation=jfr["sampleWeightBytes"].get("live",{})
    total=sum(allocation.values())
    weight=allocation.get("probe",0)
    summary["stability"].update(probeLiveMiB=round(weight/2**20,3) if total else None,
                                probeWeightPercent=round(100*weight/total,3) if total else None)
    return dict(summary=summary,rows=rows,gaps=gaps,frames=frames,jfr=jfr,manifests=manifests)


def summarize(out):
    report=audit(out)
    checkpoint.save(Path(out)/"summary.json",report)
    return report["summary"]


NAMES={"defer":"G1 延后类卸载","default":"默认 G1","fixed":"固定堆","warm":"较大初始堆","latency":"G1 40 ms",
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


def publish(base, groups, *, recheck=False, interrupted=False):
    """Only measured counts and bounded labels go into the portable report."""
    if interrupted and (not recheck or len(groups)!=1):
        raise ValueError("中断前缀只能单独只读复核")
    selected=[]
    for d in groups:
        if not interrupted and (d/"interrupted.json").exists():
            raise ValueError("不能将中断前缀混入完整结果")
        data=audit(d,interrupted=interrupted) if recheck else load(d/"summary.json")
        s=data["summary"]
        mode={"existing":"原包启动","clean":"纯净","reload":"逐轮重载"}[s["mode"]]
        plan=load(d/"plan.json")
        packs=data.get("manifests") or [dict(id=p["id"],sha256=p["sha256"]) for p in plan["packs"]]
        export=" · 轻量" if any(p.get("compact") for p in packs) else ""
        label=f'{mode} · {NAMES[s["preset"]]}{export} · {plan["minutes"]} 分钟'
        if interrupted:
            label=f'中断诊断 · {mode} · {NAMES[s["preset"]]}{export} · {s["runs"]}/{len(plan["sequence"])} 轮'
        def picked(row, keys):
            return {k:row[k] for k in keys.split()}
        rows=[picked(row,"play id packets longestMs maxFrameMs pauseMs maxTickMs") for row in data["rows"]]
        for raw,row in zip(data["rows"],rows):
            for k in ("rssMiB","heapMiB","metaspaceMiB","reloadMs"):
                row[k]=raw.get(k)
            row["pauses"]=memory_phases.public_pauses(raw.get("pauses",[]))
        gaps=[]
        for row in data["gaps"]:
            gap=picked(row,"play art tick phase stage intervals completionGapMs serverPauseMs clientOverlap catchUp")
            gap.update(concurrent=row.get("concurrent"),jitEvents=row.get("jitEvents"),
                       pauses=memory_phases.public_pauses(row.get("pauses",[])))
            if row.get("main"):
                gap["main"]=picked(row["main"],"tickMs cpuMs commands")
            gaps.append(gap)
        frames=[picked(row,"play art tick phase ms stage arrivals") for row in data["frames"]]
        for raw,frame in zip(data["frames"],frames):
            frame.update(parts=raw.get("parts"),gcMs=raw.get("gcMs"),cpuMs=raw.get("cpuMs"))
        selected.append(dict(label=label,summary=s,rows=rows,gaps=gaps,frames=frames,
                             view=plan["view"],aim=plan["aim"],tail=plan["tail"],
                             phases=phase_details(data.get("jfr",{}),s["preset"]),
                             packs=packs))
    if not selected:
        raise ValueError("没有可发布的内存实验")
    result=dict(schema=1,groups=selected)
    if interrupted:
        # The Studio ranking loader accepts only completed schema 1 matrices.
        result.update(schema=2,interrupted=True,plannedRuns=len(plan["sequence"]),
                      verifiedRuns=selected[0]["summary"]["runs"],plannedMinutes=plan["minutes"])
    if recheck:
        base.mkdir(parents=True,exist_ok=False)
    checkpoint.save(base/"summary.json",result)
    template=Path(__file__).with_name("memory.html").read_text()
    encoded=json.dumps(result,ensure_ascii=False,allow_nan=False,separators=(",",":")).replace("<","\\u003c")
    with checkpoint.staged(base/"index.html") as stream:
        stream.write(template.replace("__JSON__",encoded).encode("utf-8"))
    return result


def inspect_tick(out, target):
    """Single-window read-only investigation. Never include stacks in a portable report."""
    if not re.fullmatch(r"[1-9][0-9]*:[0-9]+",target):
        raise ValueError("需要 1 起算轮次和 0 起算刻号，例如 6:146")
    play,tick=map(int,target.split(":"))
    plan=load(out/"plan.json")
    if not 1<=play<=len(plan["sequence"]) or not 0<=tick<plan["length"]:
        raise ValueError("诊断时间超出本次计划")
    i=plan["sequence"][play-1]
    dest=out/f"live-{play-1:03}"
    raw=load(dest/"raw.json")
    vm=load(out/"jvm.json")
    if (memory_lab.checked(raw,plan,i,load(out/"reference.json")[i])!=load(dest/"checked.json")
            or raw["serverProbe"]["processId"]!=int(vm["pid"])):
        raise ValueError("指定轮次与原始凭证不匹配")
    path=out/"lab.jfr"
    meta,events=jfr_report.read_events(path)
    pair=jfr_report.correlate(raw,meta,events)
    if pair["status"]!="full" or not pair["pidMatched"] or meta["lostBytes"]:
        raise ValueError("JFR 缺失、未覆盖本轮或存在时钟漂移")
    f=raw["fences"][tick]
    start=pair["startNs"]+round(f["serverMs"]*1e6)
    end=start+round(f["tickCostMs"]*1e6)
    if meta["endNs"]<end:
        raise ValueError("JFR 不覆盖整刻")
    host=[json.loads(line) for line in (out/"host.jsonl").read_text().splitlines()]
    if any(r["start"]!=vm["start"] for r in host):
        raise ValueError("系统采样进程不符")
    return dict(play=play,tick=tick,main=f["main"],clockSpreadMs=pair["wallSpreadMs"],
                events=jfr_report.window(events,start,end),
                stacks=jfr_report.server_stacks(path,start,end),
                shoulderCoverageMs=[round(min(1e9,start-meta["startNs"])/1e6,3),
                                    round(min(1e9,meta["endNs"]-end)/1e6,3)],
                context=memory_phases.tick_context(raw,tick,host),
                concurrent=concurrent_overlap(concurrent_gc(memory_phases.read_details(out)),raw,tick))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description="复核每个实验 JVM 及逐轮回执")
    parser.add_argument("groups",nargs="+",type=Path,help="含 plan.json、lab.jfr 的单组目录")
    mode=parser.add_mutually_exclusive_group()
    mode.add_argument("--inspect",metavar="PLAY:TICK",help="只读提取单轮服务端栈与周边计数，本机诊断")
    mode.add_argument("--interrupted",type=Path,help="独立复核中断组连续前缀，输出仅供诊断的全新目录")
    mode.add_argument("--compare",type=Path,help="只读复算至全新目录，生成脱敏摘要和离线对照页")
    options=parser.parse_args()
    if options.inspect:
        if len(options.groups)!=1:
            parser.error("单刻诊断要求一个实验组")
        print(json.dumps(inspect_tick(options.groups[0],options.inspect),indent=2,ensure_ascii=False))
    elif options.compare or options.interrupted:
        base=options.compare or options.interrupted
        if base.exists():
            parser.error("复核目录必须为全新路径")
        if len({p.resolve() for p in options.groups})!=len(options.groups):
            parser.error("同一实验组不能重复计入")
        result=publish(base,options.groups,recheck=True,interrupted=bool(options.interrupted))
        print(base/"index.html",len(result["groups"]))
    else:
        for source in options.groups:
            print(json.dumps(summarize(source),ensure_ascii=False))
