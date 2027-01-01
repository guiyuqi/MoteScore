"""Small, offline windows of evidence. Never mix two JVM time origins.

Replay a raw live JSON or one or more Observer profile ZIPs. Keep clear
runs as denominators. No screenshots, paths, raw traces or process IDs
are copied into the portable report.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
import math
from pathlib import Path
import re
from zipfile import ZipFile

import incidents
from server_probe import STAGES
from transport_report import validate

FORMAT = "mcfx-anomaly-1"
RADIUS = 4
MAX_RAW = 32 << 20
STAGE_NAMES = dict(zip(STAGES, ("准备", "数据包函数", "世界更新", "连接处理",
                               "玩家更新", "服务端界面", "区块发送", "收尾"), strict=True))


def number(x):
    return type(x) in (int, float) and math.isfinite(x)


def peak(rows, name):
    return max((r[name] for r in rows if number(r.get(name)) and r[name] >= 0), default=None)


def inside(end, duration, a, b):
    return end > a and end-duration < b


def samples_by_tick(raw):
    samples = {}
    prior = -1
    for s in raw["samples"]:
        t = s["tick"]
        if type(t) is not int or not prior <= t < len(raw["fences"]):
            raise ValueError("客户端采样刻倒序或越界")
        prior = t
        for name in ("alive", "pending"):
            if type(s[name]) is not int or s[name] < 0:
                raise ValueError("在场或排队数量错误")
        samples.setdefault(t, []).append(s)
    return samples


def region(t, first, last, samples):
    """A missing sample is never evidence of an empty render queue."""
    if first is None:
        return "空场"
    if t < first:
        return "首发前"
    if t <= last:
        return "发射期"
    if t in samples:
        return "余辉或排队" if any(s["alive"] or s["pending"] for s in samples[t]) else "消散后"
    return "尾段缺测"


def intervals(fences, index):
    if index < 1:
        return {}
    prev, curr = fences[index-1:index+1]
    return {k:round(curr[k]-prev[k], 4) for k in incidents.CLOCKS
            if k in curr and k in prev and min(curr[k], prev[k]) >= 0}


def tick_slice(fences, n, samples):
    f = fences[n]
    row = dict(t=n, packets=f["packets"], sampleCount=len(samples.get(n, [])),
               alive=peak(samples.get(n, []), "alive"), pending=peak(samples.get(n, []), "pending"),
               intervals=intervals(fences,n))
    for name in ("tickCostMs","particleMs","commands","autoSaveMs","queueMs"):
        if number(f.get(name)) and f[name] >= 0:
            row[name] = f[name]
    if "main" in f:
        m = f["main"]
        row.update({key:m[key] for key in ("cpuMs","allocatedBytes","blockedMs","waitedMs") if number(m.get(key))})
        if "stages" in f:
            parts = f["stages"]
            if set(parts) != set(STAGES):
                raise ValueError("分段计时缺少阶段")
            for key, field in (("ms","tickCostMs"),("cpuMs","cpuMs")):
                v = [parts[k].get(key) for k in STAGES]
                if field == "cpuMs" and field not in row and all(x is None for x in v):
                    continue
                if (field not in row or not all(number(x) and x>=0 for x in v)
                        or abs(sum(v)-row[field]) > 0.0001):
                    raise ValueError("分段合计与服务端整刻不符")
            row["stages"]={k:{key:v for key,v in parts[k].items() if key in ("ms","cpuMs")} for k in STAGES}
    return row


def evidence(raw, kind, event, first, last, samples):
    fs = raw["fences"]
    t = event["tick"]
    if type(t) is not int or not -1 <= t < len(fs):
        raise ValueError("异常标记时刻不在播放中")
    i = max(0,t)
    lo, hi = max(0, i-RADIUS), min(len(fs), i+RADIUS+1)
    if kind=="receive":
        a, b = fs[i-1]["elapsedMs"], fs[i]["elapsedMs"]
    else:
        b = event["elapsedMs"]
        a = b-event["intervalMs"]
    near = [x for x in raw["frames"] if inside(x["elapsedMs"],x["intervalMs"],a,b)]
    diag = raw.get("diagnostics",{})
    host = [d for e,d in diag.get("host",[]) if inside(e,d,a,b)]
    pauses = [p for p in diag.get("pauses",[]) if inside(p["end"],p["ms"],a,b)]
    clocks = {}
    if "clientClock" in diag:
        import safepoint
        clocks["clockCoverage"] = safepoint.coverage(diag, fs, a, b)
        if clocks["clockCoverage"]["hostGapMs"] is None:
            host = []
    probe = raw.get("serverProbe",{})
    server = fs[i]
    # A stalled receive can also be caused by the preceding tick's tail.
    # Do not label this interval as a one-way transport time.
    s0 = fs[max(0, i-1)] if kind=="receive" else server
    low = s0.get("serverMs")
    high = server.get("serverMs")
    gc = None
    if high is not None and low is not None:
        high = max(high+server.get("tickCostMs",0),server.get("completeMs",high))
        if "gc" in probe:
            gc = max((p["ms"] for p in probe["gc"] if inside(p["endMs"],p["ms"],low,high)),default=0)
    rows = [tick_slice(fs,n,samples) for n in range(lo,hi)]
    anchor = rows[i-lo]
    prev = max((k for k in samples if k<t),default=None)
    after = min((k for k in samples if k>t),default=None)
    tags=[]
    if gc is not None and gc>=10:
        tags.append("服务端 GC 同窗")
    if clocks and (clocks["clockCoverage"]["clientGcMs"] or 0)>0:
        tags.append("客户端 GC 同窗")
    if peak(pauses,"ms") is not None:
        tags.append("客户端暂停同窗")
    if anchor.get("autoSaveMs",0)>10:
        tags.append("自动存档同刻")
    if anchor.get("tickCostMs",0)>50:
        tags.append("服务端整刻超时")
        if "stages" in anchor:
            stage=max(STAGES,key=lambda k: anchor["stages"][k]["ms"])
            tags.append("耗时最长 · "+STAGE_NAMES[stage])
        elif anchor.get("cpuMs",0) > 0.8*anchor["tickCostMs"]:
            tags.append("主线程 CPU 高，缺少分段")
    watchdog = peak(near,"watchdogMs")
    if watchdog is not None and watchdog>25 and max(host,default=0)>30:
        tags.append("宿主与客户端心跳同窗延迟")
    if kind=="frame" and event.get("swapMs",0)>0.65*(b-a):
        tags.append("窗口交换占较大部分")
    if kind=="receive" and server.get("queueMs",0)>50:
        tags.append("客户端排队")
    frame_keys = ("tick","elapsedMs","intervalMs","spawnMs","updateMs","swapMs","cpuMs",
                  "renderMs","watchdogMs","created")
    # Keep an actual threshold crossing visible after import in Studio.
    # A frame duration is measured directly. Avoid a subtraction at a much
    # larger timestamp losing the last significant digit.
    elapsed = b-a if kind=="receive" else event["intervalMs"]
    cutoff = incidents.GAP if kind=="receive" else incidents.FRAME
    rounded = round(elapsed,4)
    return dict(t=t,kind=kind,ms=rounded if rounded>cutoff else elapsed,phase=region(t,first,last,samples),direct=t in samples,
                previous=prev,following=after,alive=peak(samples.get(t,[]),"alive"),
                pending=peak(samples.get(t,[]),"pending"), tags=tags or ["待定位"],
                serverGcMs=gc,clientGcMs=(clocks["clockCoverage"]["clientGcMs"] if clocks else peak(pauses,"ms")),
                hostGapMs=max(host,default=None),**clocks,
                watchdogMs=watchdog,frame={k:event[k] for k in frame_keys if k in event} if kind=="frame" else None,
                frames=[{k:f[k] for k in frame_keys if k in f} for f in near[:64]],overlappingFrames=len(near),
                ticks=rows)


def link_client_intervals(fences, events):
    """Join incidents by time in *one* client JVM, independently of tick labels.

    A frame is tagged with the newest fence handled at its end. The observer
    measures total swap time inside that frame, not its start offset. For an
    intersection of length q in a frame of length f containing s ms of swap,
    the unknown overlap is bounded by max(0, q+s-f) and min(s, q).
    """
    frames = [(n,e) for n,e in enumerate(events) if e["kind"]=="frame"]
    for i, gap in enumerate(events):
        if gap["kind"]!="receive":
            continue
        t = gap["t"]
        lo, row = fences[t-1]["elapsedMs"], fences[t]
        hi, net, queue = row["elapsedMs"], row.get("networkMs"), row.get("queueMs")
        for j, event in frames:
            f = event["frame"]
            end, total, swap = f["elapsedMs"], f["intervalMs"], f.get("swapMs")
            common = min(end,hi) - max(end-total,lo)
            # Adjacent samples can touch because of JSON rounding.
            if common < 0.001:
                continue
            evidence = dict(overlapMs=round(common,4))
            if (number(net) and 0 <= net <= hi and number(queue) and queue >= 0
                    and abs(hi-net-queue) <= .001):
                q = max(0., min(end,hi)-max(end-total,net))
                evidence["queueInFrameMs"]=round(q,4)
                if number(swap) and 0 <= swap <= total:
                    # Widen slightly for stamps rounded by the recording.
                    evidence.update(swapMinMs=round(max(0.,q+swap-total-.001),4),
                                    swapMaxMs=round(min(q,swap)+.001,4) if q and swap else 0.)
            for a,b in ((i,j),(j,i)):
                other=events[b]
                events[a].setdefault("related",[]).append(
                    dict(index=b+1,kind=other["kind"],t=other["t"],**evidence))


def stage_reference(fences, events, phases):
    """Same JVM, same run and same emission phase, excluding all issue windows."""
    excluded = {point["t"] for e in events for point in e["ticks"]}
    result = {}
    for phase in dict.fromkeys(phases):
        rows = [f["stages"] for i, f in enumerate(fences) if i not in excluded and phases[i] == phase]
        count = len(rows)
        ref = dict(count=count)
        if count >= 20 and phase != "尾段缺测":
            per_stage = {k: sorted(row[k]["ms"] for row in rows) for k in STAGES}
            ref["p95"] = {key: times[math.ceil(count*.95)-1] for key, times in per_stage.items()}
            ref["median"] = {key: (times[(count-1)//2]+times[count//2])/2 for key,times in per_stage.items()}
        result[phase] = ref
    return result


def analyze(raw):
    if raw.get("error"):
        raise ValueError("不能把失败轮次当作完成的实测")
    validate(raw)
    samples=samples_by_tick(raw)
    fs=raw["fences"]
    emitted=[f["tick"] for f in fs if f["packets"]]
    first=emitted[0] if emitted else None
    last=emitted[-1] if emitted else None
    events=[]
    stages=0
    maxima={}
    for i,f in enumerate(fs):
        if "stages" in f:
            if not isinstance(f.get("main"),dict):
                raise ValueError("分段计时缺少主线程数据")
            stages+=1
            for key, part in tick_slice(fs,i,samples)["stages"].items():
                maxima[key]=max(maxima.get(key,0),part["ms"])
        if i and f["elapsedMs"]-fs[i-1]["elapsedMs"]>incidents.GAP:
            events.append(evidence(raw,"receive",f,first,last,samples))
    if stages not in (0,len(fs)) or raw.get("serverProbe",{}).get("stageClock") and not stages:
        raise ValueError("分段计时中断")
    previous = -math.inf
    for frame in raw["frames"]:
        if not number(frame["intervalMs"]) or frame["intervalMs"]<0 or not number(frame["elapsedMs"]) or frame["elapsedMs"]<previous:
            raise ValueError("帧时间无效")
        previous=frame["elapsedMs"]
        if frame["intervalMs"]>incidents.FRAME:
            events.append(evidence(raw,"frame",frame,first,last,samples))
    events.sort(key=lambda e:e["t"])
    link_client_intervals(fs,events)
    phases = [region(i,first,last,samples) for i in range(len(fs))]
    run = dict(first=first,last=last, ticks=len(fs),frames=len(raw["frames"]), stageTicks=stages,
               stagePeakMs=maxima, packets=sum(x["packets"] for x in fs),
               phaseTicks=dict(Counter(phases)), incidents=events)
    if "clientClock" in raw.get("diagnostics",{}):
        diag=raw["diagnostics"]
        clock=diag["clientClock"]
        run["clientClock"] = dict(version=clock["version"],gcPauses=len(clock["gc"]),
            logRead=clock["logRead"],skewMs=clock["skewMs"],hostIntervals=len(diag["host"]),
            counterSamples=sum(r.get("gcCount",-1)>=0 and r.get("gcMs",-1)>=0 for r in fs))
    if stages:
        run["stageReference"] = stage_reference(fs,events,phases)
        for event in events:
            for point in event["ticks"]:
                point["phase"] = phases[point["t"]]
    return run


def inputs(path):
    if path.suffix.lower()==".zip":
        with ZipFile(path) as z:
            for info in z.infolist():
                m=re.search(r"(?:^|/)(front|side|top|detail)/live-(\d+)/raw\.json$",info.filename)
                if not m and not info.filename.endswith("/raw.json") and info.filename!="raw.json":
                    continue
                if info.file_size > MAX_RAW:
                    raise ValueError("实测单轮过大")
                if m:
                    yield m[1],int(m[2]),z.read(info)
                else:
                    data=z.read(info)
                    if json.loads(data).get("plan",{}).get("mode")=="live":
                        yield "custom",1,data
    else:
        if path.stat().st_size>MAX_RAW:
            raise ValueError("实测单轮过大")
        yield "custom",1,path.read_bytes()


def report(paths):
    runs=[]
    seen=set()
    for j,path in enumerate(paths):
        count=0
        for view,trial,payload in inputs(path):
            raw=json.loads(payload)
            stamp=raw["plan"]["id"]
            if stamp in seen:
                raise ValueError("实时轮次重复")
            seen.add(stamp)
            d=raw.get("deployment",{})
            name=d.get("id","unknown")
            source=d.get("sourceSha256")
            if not re.fullmatch(r"[a-z0-9_]{1,48}",name) or source is not None and not re.fullmatch(r"[0-9a-f]{64}",source):
                raise ValueError("数据包标识无效")
            runs.append(dict(id=name, view=view, trial=trial, archive=j+1, pack=source,
                             raw=sha256(payload).hexdigest(), **analyze(raw)))
            count+=1
            if len(runs)>512:
                raise ValueError("报告最多包含 512 轮")
        if not count:
            raise ValueError(f"{path.name} 无实时播放记录")
    events=[e for r in runs for e in r["incidents"]]
    return dict(format=FORMAT,radius=RADIUS,receipts=len(runs),events=len(events),
                phases=dict(Counter(e["phase"] for e in events)),
                stageTicks=sum(r["stageTicks"] for r in runs),runs=runs)


def main(argv):
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives",type=Path,nargs="+")
    parser.add_argument("--out",type=Path,required=True)
    a=parser.parse_args(argv)
    data=report(a.archives)
    encoded=json.dumps(data,ensure_ascii=False,allow_nan=False,indent=2)
    with a.out.open("x",encoding="utf-8") as out:
        out.write(encoded+"\n")
    print(f"{data['receipts']} 轮，{data['events']} 项，按阶段汇总",data["phases"])


if __name__=="__main__":
    import sys
    main(sys.argv[1:])
