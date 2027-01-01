"""Main-thread frame intervals are not server tick intervals or GPU timings."""
import json
import math
from pathlib import Path
import zipfile


def stats(values):
    v = sorted(values)
    if not v or not all(math.isfinite(x) and x > 0 for x in v):
        raise ValueError("帧间隔为空或非法")
    def pct(q):
        return round(v[math.ceil(len(v)*q)-1],3)
    slow = v[-math.ceil(len(v)*.01):]
    return dict(count=len(v),seconds=round(sum(v)/1000,3),fps=round(1000*len(v)/sum(v),2),
                p95=pct(.95),p99=pct(.99),p999=pct(.999),worst=pct(1),
                low=round(1000*len(slow)/sum(slow),2),
                over=[sum(x>n for x in v) for n in (50,100,200)])


def report(data,duration):
    trace = data.get("diagnostics")
    if not trace:
        return None
    host, load = trace["host"], trace["load"]
    frames = data["frames"]
    result = stats([f["intervalMs"] for f in frames])
    incidents = []
    fences = data["fences"]
    for i,f in enumerate(frames):
        if f["intervalMs"] <= 50:
            continue
        b = f["elapsedMs"]
        a = b-f["intervalMs"]
        nearby = [s for t,s in host if t>=a and t-s<=b]
        # Heartbeat emits at 1 Hz too. Do not infer host activity from missing data.
        covered = any(abs(t-b)<1200 for t,_ in host)
        host_ms = max([0,*nearby]) if covered else None
        window = [x for x in fences if a<=x["elapsedMs"]<=b]
        before = next((x for x in reversed(fences) if x["elapsedMs"]<a),None)
        after = next((x for x in fences if x["elapsedMs"]>=b),None)
        gc = (after["gcMs"]-before["gcMs"]) if before and after and before.get("gcMs",-1)>=0 else None
        if "clientClock" in trace:
            import safepoint
            measured = safepoint.coverage(trace, fences, a, b)
            host_ms = measured["hostGapMs"]
            gc = measured["clientGcMs"]
        phases = {"渲染":f["renderMs"],"窗口交换":f["swapMs"],"建粒":f["spawnMs"],"粒子更新":f["updateMs"]}
        # Local replay is injected *inside* render entry. Never sum nested timings.
        if data["plan"].get("treatment")=="local":
            phases["渲染"]=max(0,phases["渲染"]-phases["建粒"])
        overlaps = [(min(b,p["end"])-max(a,p["end"]-p["ms"]),p["name"]) for p in trace.get("pauses",[])]
        pause, label = max(overlaps,default=(0,None))
        phase = max(phases,key=phases.get)
        if (host_ms or 0) >= 0.6*f["intervalMs"] and f["watchdogMs"]>=.6*f["intervalMs"]:
            stage="双心跳同期延迟"
        elif pause>=.5*f["intervalMs"]:
            stage=f"{label} 重合 {pause:.1f} ms"
        elif f["watchdogMs"]>=.6*f["intervalMs"]:
            stage="JVM 心跳同期延迟"
        elif phases[phase] >= .5*f["intervalMs"]:
            stage=phase+"区间"
        else:
            stage="其他或混合"
        incidents.append(dict(index=i,tick=max(0,f["tick"]),ms=round(f["intervalMs"],3),
            phase="起始" if f["tick"]<0 else "播放" if f["tick"]<duration else "尾段",
            stage=stage,hostMs=host_ms,gcMs=gc,watchdogMs=round(f["watchdogMs"],2),
            cpuMs=round(f["cpuMs"],2),parts={k:round(v,3) for k,v in phases.items()},
            arrivals=len(window),elapsedMs=round(b,2)))
    result.update(incidents=incidents,hostSamples=len(host),heapMiB=round(max(
        (s["heapBytes"] for s in load),default=0)/1048576,1))
    return result


def summarize(root):
    import clocktrace
    summary, all_frames = {}, []
    import safepoint
    log = root/"safepoints.log"
    lines = log.read_text().splitlines() if log.is_file() else []
    for path in sorted(root.glob("*.zip")):
        with zipfile.ZipFile(path) as z:
            data = json.loads(z.read("raw.json"))
            setup = json.loads(z.read("setup.json"))
        if lines:
            safepoint.attach(data,lines)
        ticks = len(data["fences"])-40
        row = report(data,ticks)
        fs = data["fences"]
        row.update(peak=max(f["requested"] for f in fs), total=sum(f["requested"] for f in fs),
            evictions=sum(s["evicted"] for s in data["samples"]),
            alive=max(s["alive"] for s in data["samples"]), epoch=data["diagnostics"]["startEpochMs"],
            source=setup["pack"]["sha256"], clocks=None if path.stem=="local" else clocktrace.replay(data,ticks))
        if row["clocks"]:
            row["clocks"].pop("clientFrames",None)
        summary[path.stem] = row
        if path.stem.startswith("play-"):
            all_frames.extend(f["intervalMs"] for f in data["frames"])
    if all_frames:
        summary["endurance"] = stats(all_frames)
    (root/"summary.json").write_text(json.dumps(summary,indent=2,ensure_ascii=False))
    return summary


if __name__=="__main__":
    import sys
    results = summarize(Path(sys.argv[1]))
    for name,row in results.items():
        if not name.startswith("play-") or row["over"][0]:
            print(name,row.get("peak"),row.get("evictions"),row["over"],row["worst"],row["low"])
