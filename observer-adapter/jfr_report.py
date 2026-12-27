"""Pair a lab JFR snapshot with its raw telemetry, offline and read-only.

python3 jfr_report.py .../lab.jfr .../capture-directory [another-raw.zip]
Only intervals in the server JVM are matched. No host/client wall subtraction.
"""
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
from zipfile import ZipFile


def samples(sources):
    for source in sources:
        if source.is_dir():
            for path in sorted(source.rglob("raw.json")):
                yield json.loads(path.read_bytes())
        elif source.suffix==".zip":
            with ZipFile(source) as z:
                for name in sorted(z.namelist()):
                    if name=="raw.json" or name.endswith("/raw.json"):
                        yield json.loads(z.read(name))
        else:
            yield json.loads(source.read_bytes())


def read_events(path):
    reader=Path(__file__).with_name("probe")/"JfrWindows.java"
    proc=subprocess.run(["java","-Xmx256m",str(reader),str(path.resolve())],
                        check=True,stdout=subprocess.PIPE,text=True,timeout=90)
    events=[]
    meta=None
    for line in proc.stdout.splitlines():
        start,end,scope,event,method = line.split("\t")
        if scope=="meta":
            meta=dict(startNs=int(start),endNs=int(end),pid=int(event),lostBytes=int(method))
        else:
            events.append((int(start),int(end),scope,event,method))
    if meta is None:
        raise ValueError("缺失 JFR 区间信息")
    return meta, events


def window(events,a,b):
    """Report correlated observations, not cumulative pause time or cause."""
    counts=Counter()
    peaks={}
    methods=Counter()
    for start,end,scope,event,method in events:
        if start>b or end<a:
            continue
        counts[event]+=1
        overlap=min(b,end)-max(a,start)
        if overlap:
            peaks[event]=max(peaks.get(event,0),round(overlap/1e6,3))
        if scope=="server" and method!="-":
            methods[(event,method)]+=1
    return dict(counts=dict(counts),maxOverlapMs=peaks,
                sites=[dict(event=k[0],method=k[1],count=count) for k,count in methods.most_common(8)])


def correlate(data,meta,events):
    raw=data["serverProbe"]
    pid=raw.get("processId")
    if pid is not None and meta["pid"]>0 and pid!=meta["pid"]:
        raise ValueError("实测与 JFR 的进程标识不符")
    # currentTimeMillis is quantized. Interpolate only on the server clock,
    # and reject a discontinuity instead of reporting a spurious correlation.
    offsets=[wall*1_000_000+500_000-(a+b)//2 for a,wall,b in raw.get("wallAnchors",[])
             if 0<=b-a<1_000_000]
    if not offsets:
        raise ValueError("该轮没有服务端 JFR 对时锚点")
    shift=int(statistics.median(offsets))
    spread=max(offsets)-min(offsets)
    fs=data["fences"]
    if len(fs)<2 or any(f["tick"]!=i for i,f in enumerate(fs)):
        raise ValueError("缺失或不连续的实测刻")
    t0=raw["originNs"]+shift
    end=t0+round(fs[-1]["completeMs"]*1e6)
    out=dict(id=data["plan"]["id"],startNs=t0,endNs=end,
             wallSpreadMs=round(spread/1e6,3),pidMatched=pid==meta["pid"],windows=[])
    if spread>3_000_000:
        return dict(out,status="clock-drift")
    if t0>meta["endNs"] or end<meta["startNs"]:
        return dict(out,status="not-recorded")
    out["status"]="full" if meta["startNs"]<=t0 and meta["endNs"]>=end else "partial"
    # Include the longest marker interval and the longest tick even in the
    # absence of an alert so comparison runs have usable control windows.
    idle=[0]+[b["elapsedMs"]-a["elapsedMs"] for a,b in zip(fs,fs[1:])]
    worst_gap=max(range(1,len(fs)),key=idle.__getitem__)
    worst_tick=max(range(len(fs)),key=lambda i:fs[i]["tickCostMs"])
    for i,f in enumerate(fs):
        kinds=[]
        if idle[i]>100: kinds.append("alert")
        if i==worst_gap: kinds.append("longestGap")
        if i==worst_tick: kinds.append("longestTick")
        if not kinds:continue
        pair_start=fs[i-1]["completeMs"] if i else f["serverMs"]
        start=t0+round(pair_start*1e6)
        finish=t0+round(f["completeMs"]*1e6)
        tick_start=t0+round(f["serverMs"]*1e6)
        tick_end=tick_start+round(f["tickCostMs"]*1e6)
        row=dict(tick=i,kind=kinds,main=f.get("main"),
                 intervalMs=round(idle[i],3) if i else None)
        for key,a,b in (("completions",start,finish),("wholeTick",tick_start,tick_end)):
            row[key]=window(events,a,b) if meta["startNs"]<=a<=b<=meta["endNs"] else None
        out["windows"].append(row)
    return out


def audit(path, sources):
    meta,events=read_events(path)
    rows={}
    for sample in samples(sources):
        if sample["plan"]["mode"]!="live":continue
        row=correlate(sample,meta,events)
        if row["id"] in rows:
            raise ValueError("重复任务")
        rows[row["id"]]=row
    if not rows:
        raise ValueError("缺少实时样本")
    with path.open("rb") as src:
        sha=hashlib.file_digest(src,"sha256").hexdigest()
    report=dict(recording=meta,sha256=sha,runs=list(rows.values()))
    output=path.with_suffix(".evidence.json")
    output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
    return output,report


def server_stacks(path, begin, end):
    """Inspect in-window sample *starts*. Retain a one-second shoulder on either side."""
    reader=Path(__file__).with_name("probe")/"JfrWindows.java"
    result=subprocess.run(["java","-Xmx256m",str(reader),str(path.resolve()),str(begin),str(end)],
                          check=True,stdout=subprocess.PIPE,text=True,timeout=120)
    return stack_windows(result.stdout.splitlines(),begin,end)


def stack_windows(lines, begin, end):
    groups={name:Counter() for name in ("before","within","after")}
    samples=Counter()
    earliest={}
    for line in lines:
        timestamp,kind,frames=line.split("\t")
        t=int(timestamp)
        if not begin-1_000_000_000<=t<end+1_000_000_000:
            raise ValueError("JFR 栈采样超出诊断窗口")
        segment="before" if t<begin else "after" if t>=end else "within"
        if kind in ("jdk.ExecutionSample","jdk.NativeMethodSample"):
            samples[segment]+=1
        frames=re.sub(r"0x[0-9a-fA-F]{6,}", "hidden", frames)
        label=(segment,kind,frames)
        earliest[label]=min(earliest.get(label,t),t)
        groups[segment][(kind,frames)]+=1
    return {key:dict(samples=samples[key],events=sum(items.values()),
                     examples=[dict(type=k[0],methods=k[1].split(" > ") if k[1] else [],count=count,
                                    firstOffsetMs=round((earliest[(key,)+k]-begin)/1e6,3))
                               for k,count in items.most_common(8)])
            for key,items in groups.items()}


if __name__=="__main__":
    if len(sys.argv)==3 and sys.argv[1]=="--snapshot":
        import lab
        import clocktrace
        if not lab.running():
            raise SystemExit("专用实验服未运行")
        print(clocktrace.snapshot_jfr(lab.ROOT,sys.argv[2]))
        raise SystemExit(0)
    if len(sys.argv)<3:
        raise SystemExit("python3 jfr_report.py lab.jfr <原始记录目录、ZIP 或 raw.json> ...")
    destination,report=audit(Path(sys.argv[1]),list(map(Path,sys.argv[2:])))
    print(destination,dict(Counter(r["status"] for r in report["runs"])),
          "lost bytes",report["recording"]["lostBytes"])
