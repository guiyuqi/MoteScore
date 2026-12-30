"""Optional local observer clocks. Never subtract clocks from separate VMs."""
import os
import re
import subprocess
from pathlib import Path
from zipfile import ZipFile
import time
import server_probe


def jvm_options(root, jar):
    cache = root / "probe"
    cache.mkdir(exist_ok=True)
    src = Path(__file__).with_name("probe")
    with ZipFile(jar) as server:
        (cache / "asm.jar").write_bytes(server.read("META-INF/libraries/org/ow2/asm/asm/9.6/asm-9.6.jar"))
    subprocess.run(["javac", "-cp", "asm.jar", "-d", ".", str(src / "LabAgent.java"), str(src / "Trace.java")],
                   cwd=cache, check=True)
    (cache / "manifest").write_text("Premain-Class: mcfx.lab.LabAgent\nBoot-Class-Path: trace.jar\nClass-Path: asm.jar\n")
    subprocess.run(["jar", "cf", "trace.jar", "mcfx/lab/Trace.class"], cwd=cache,check=True)
    hooks = sorted(str(p.relative_to(cache)) for p in (cache/"mcfx/lab").glob("LabAgent*.class"))
    subprocess.run(["jar", "cfm", "clock.jar", "manifest", *hooks], cwd=cache, check=True)
    options = ["-javaagent:"+str(cache/"clock.jar"), "-Xlog:gc,safepoint:file=mcfx-gc.log:uptimenanos:filesize=4M,filecount=2"]


    memory = os.getenv("MCFX_MEMORY") == "1"
    if memory:
        # Keep the terse fence log parseable. The detailed stream also covers
        # loading, warmup and teardown, outside the measured capture windows.
        options.append("-Xlog:gc*=info,gc+phases=debug,gc+alloc=debug,gc+ergo+cset=debug:"
                       "file=mcfx-memory.log:uptimenanos,tags:filesize=32M,filecount=2")
    if os.getenv("MCFX_MARKER_CONTROL") == "1":
        options.append("-Dmcfx.markerControl=true")
    if os.getenv("MCFX_PROBE_BASIC") == "1":
        options.append("-Dmcfx.basic=true")
    if os.getenv("MCFX_PHASES") == "1":
        if os.getenv("MCFX_PROBE_BASIC") == "1":
            raise ValueError("分段计时需要完整服务端时钟")
        options.append("-Dmcfx.phases=true")
    if os.getenv("MCFX_JFR") == "1":
        if os.getenv("MCFX_PROBE_BASIC") == "1":
            raise ValueError("JFR 需要主线程探针与时钟锚点")
        # Include startup, checks, per-round resets and reloads. Full JFR
        # coverage is still verified for every measured round after shutdown.
        window = "maxage=3h,maxsize=256m" if memory else "maxage=2m,maxsize=64m"
        if memory and os.getenv("MCFX_MEMORY_EXIT_DUMP") == "1":
            # Dedicated memory trials only, in their own fresh server cwd.
            window += ",dumponexit=true,filename=mcfx-exit.jfr"
        options.append("-XX:StartFlightRecording=name=mcfx,settings=profile,disk=true," + window)
    return options


def snapshot_jfr(root, name):
    """Archive once, immediately after a test, never inside a measured run."""
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,80}",name):
        raise ValueError("无效的 JFR 名称")
    root = root.resolve()
    path = root / ("mcfx-"+name+".jfr")
    if path.exists() or path.is_symlink():
        raise FileExistsError(path)
    with (root/"mcfx-clock.tsv").open() as f:
        if f.readline() != "clock 2\n":
            raise ValueError("需要新版服务端计时记录")
        tag,pid,kind = f.readline().split()
    if tag!="proc" or not pid.isdigit() or kind!="main1":
        raise ValueError("没有服务端进程标记")
    proc = Path("/proc",pid)
    command = (proc/"cmdline").read_bytes().decode().split("\0")
    if ((proc/"cwd").resolve(strict=True)!=root or "--nogui" not in command
            or "-javaagent:"+str(root/"probe/clock.jar") not in command
            or not any(s.startswith("-XX:StartFlightRecording=name=mcfx,") for s in command)):
        raise ValueError("需要当前专用实验服上的 mcfx 录制")
    subprocess.run(["jcmd",pid,"JFR.dump","name=mcfx","filename="+str(path)],
                   cwd=root, check=True, timeout=60, capture_output=True)
    path.chmod(0o600)
    with path.open("rb") as f:
        if f.read(4)!=b"FLR\0":
            raise ValueError("JFR 文件头无效")
    return path


def join(path, plan, fences, data=None):
    if not path.exists():
        return False
    prefix = plan["id"] + "|"
    expected = set(range(len(fences)))
    for attempt in range(20):
        rows, ends, completed, main, stages = {}, {}, {}, {}, {}
        # The asynchronous writer can be between two records at EOF.
        content = path.read_text()
        modern = content.startswith("clock 2\n")
        detailed = modern and content.startswith("clock 2\nproc ")
        lines = (content.rpartition("\n")[0] if modern else content).splitlines()
        phased = "stages 1" in lines[:3]
        for line in lines:
            if not line.startswith(prefix):
                continue
            seq, kind, *values = line[len(prefix):].split()
            result = {"write":rows, "end":ends, "complete":completed,"main":main,"stages":stages}.get(kind)
            if result is None or int(seq) in result:
                raise ValueError("重复或未知的服务端时钟标记")
            result[int(seq)] = list(map(int, values))
        # A subsequent non-instrumented JVM may leave an old version-2 TSV
        # untouched. Absence of this nonce is distinct from a partial capture.
        if not rows and not ends and not completed and not main and not stages and (not modern or attempt == 19):
            return False
        if (set(rows) == set(ends) == expected and (not modern or set(completed)==expected)
                and (set(stages)==expected if phased else not stages)
                and (set(main)==expected if detailed else not main)):
            break
        time.sleep(.025)
    else:
        raise ValueError("服务端计时不完整")
    origin=rows[0][0]
    for i,f in enumerate(fences):
        tick, funcs, particle, count, queued, write=rows[i]
        if not (0 < tick <= funcs <= queued <= write and ends[i][0]>=queued):
            raise ValueError("服务端计时顺序异常")
        f.update(serverMs=(tick-origin)/1e6, functionToFenceMs=(queued-funcs)/1e6,
                 particleMs=particle/1e6, commands=count, enqueueMs=(queued-origin)/1e6,
                 writeMs=(write-origin)/1e6, tickCostMs=(ends[i][0]-tick)/1e6)
        if detailed:
            f["main"] = server_probe.main_thread(rows[i],ends[i],main[i])
            if phased:
                f["stages"] = server_probe.tick_stages(stages[i],ends[i][0]-tick,main[i][0])
        if modern:
            done, success = completed[i]
            if success != 1 or done < write or (i and done < completed[i-1][0]):
                raise ValueError("Netty 完成回调失败或时序异常")
            f["completeMs"] = (done-origin)/1e6
        if len(ends[i]) == 2:
            if not 0 <= ends[i][1] <= ends[i][0]-tick:
                raise ValueError("自动存档计时异常")
            f['autoSaveMs'] = ends[i][1]/1e6
    if modern and data is not None:
        end=max(completed[len(fences)-1][0],ends[len(fences)-1][0])
        data["serverProbe"]=server_probe.extract(lines,path.with_name("mcfx-gc.log"),origin,end)
        if detailed:
            data["serverProbe"]["mainThread"]=1
            if phased:
                data["serverProbe"]["stageClock"]=1
            data["serverProbe"]["processId"]=int(lines[1].split()[1])
    return True


def remaining(path):
    """Only a fresh heartbeat from this Linux host is suitable for planning."""
    try:
        with path.open("rb") as stream:
            stream.seek(max(0,stream.seek(0,2)-8192))
            for line in reversed(stream.read().splitlines()):
                if line.startswith(b"next "):
                    _, when, ticks = line.split()
                    if 0 <= time.monotonic_ns()-int(when) <= 1_500_000_000:
                        return int(ticks)
                    break
    except (FileNotFoundError,ValueError):
        pass
    return None


def wait_window(path, length):
    """Delay arming, never slow down playback or suppress world saves."""
    start = time.monotonic()
    until = remaining(path)
    if until is None or length > 500:
        return dict(status="unavailable")
    if until > length+40:
        return dict(status="clear", before=until)
    import sys
    print(f"约 {until} 刻后自动存档，等待下一播放窗口", file=sys.stderr, flush=True)
    while time.monotonic()-start < min(30, 4+until/20):
        time.sleep(.25)
        after = remaining(path)
        if after is not None and after > length+40:
            return dict(status="waited", before=until, after=after,
                        seconds=round(time.monotonic()-start,2))
    return dict(status="timeout", before=until)


def replay(data, duration, threshold=100):
    """Rebuild the original sealed report. New independent audits call analyze."""
    return analyze(data, duration, threshold, legacy_labels=data.get("frameJoin", 1) == 1)


def overlap_ms(start, end, frame):
    """Intersection in client elapsed time. The final tick tag may be several ticks late."""
    last = frame["elapsedMs"]
    return max(0, min(end, last) - max(start, last - frame["intervalMs"]))


def analyze(data, duration, threshold=100, *, legacy_labels=False):
    """Attribute a late marker to the largest new delay; never label it packet loss."""
    import math
    fs = data["fences"]
    if data["plan"]["mode"] != "live" or len(fs)<2:
        return None
    if [f["tick"] for f in fs] != list(range(len(fs))) or not math.isfinite(threshold) or threshold<=0:
        raise ValueError("无效的时钟序列或停顿阈值")
    server = all("writeMs" in f for f in fs)
    client = all(f.get("queueMs",-1)>=0 for f in fs)
    clocks = (["serverMs","enqueueMs","writeMs"] if server else []) + (["networkMs"] if client else []) + ["elapsedMs"]
    names = ["服务端推进","发射与调度","服务端写包","写包至网络回调","客户端排队"]
    gaps=[]
    gc = all(f.get("gcMs",-1)>=0 and f.get("gcCount",-1)>=0 for f in fs)
    max_gc = 0
    longest=dict.fromkeys(clocks,0)
    for i,(a,b) in enumerate(zip(fs,fs[1:]),1):
        diff = [b[name]-a[name] for name in clocks]
        if not all(math.isfinite(ms) and ms>=0 for ms in diff):
            raise ValueError("计时倒退或无效")
        for name, delta in zip(clocks,diff):
            longest[name]=max(longest[name], round(delta,3))
        if gc:
            delta_gc = b["gcMs"] - a["gcMs"]
            delta_count = b["gcCount"] - a["gcCount"]
            if min(delta_gc,delta_count) < 0:
                raise ValueError("客户端 GC 计数倒退")
            max_gc = max(max_gc,delta_gc)
        if diff[-1]<=threshold:
            continue
        where = "证据不足"
        if server and client:
            delay=[diff[0]-50]+[y-x for x,y in zip(diff,diff[1:])]
            where=names[delay.index(max(delay))]
            if where == "服务端推进" and a.get("autoSaveMs",0) >= max(25,delay[0]/2):
                where="服务端自动存档"
        # Keep tick matching only for frozen receipts and clients without timestamps.
        matched = [r for r in data["frames"] if (
            r["tick"] == i-1 if legacy_labels or "elapsedMs" not in r or "intervalMs" not in r
            else overlap_ms(a["elapsedMs"], b["elapsedMs"], r) > 0)]
        longest_frame = max((r.get("intervalMs", 0) for r in matched), default=0)
        if where=="写包至网络回调" and longest_frame>=100:
            where+="（同刻长帧）"
        gaps.append(dict(tick=i, phase="播放" if i<duration else "尾段",stage=where,
                         intervals=dict(zip(clocks,map(lambda x:round(x,3),diff))),
                         clientGcMs=delta_gc if gc else None,clientGcCount=delta_count if gc else None,
                         longestFrameMs=round(longest_frame,3),
                         autoSaveMs=round(a["autoSaveMs"],3) if "autoSaveMs" in a else None,
                         catchUp=sum(f["elapsedMs"]-b["elapsedMs"]<=20 for f in fs[i+1:]),
                         frames=len(matched)))
    import frames
    result = dict(server=server,network=client,longest=longest,stalls=gaps,clientFrames=frames.report(data,duration),
                window=data.get("saveWindow"),maxGcMs=max_gc if gc else None,
                maxSaveMs=round(max(f["autoSaveMs"] for f in fs),3) if all("autoSaveMs" in f for f in fs) else None,
                maxQueueMs=round(max(f["queueMs"] for f in fs),3) if client else None,
                maxTickMs=round(max(f["tickCostMs"] for f in fs),3) if server else None)
    if "deployment" in data:
        result["deployment"]=data["deployment"]
    if "serverProbe" in data:
        result["serverProbe"] = server_probe.analyze(data["serverProbe"], fs, gaps)
        if data["serverProbe"].get("mainThread")==1:
            result["serverProbe"]["main"] = server_probe.summarize_main(
                fs,data["frames"],gaps,data["serverProbe"].get("schedule",[]))
    return result
