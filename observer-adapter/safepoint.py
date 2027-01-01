"""Optional GC pause evidence from the dedicated Windows client, never the server."""
import datetime
import os
import re
import shutil
import subprocess
import shaders


def extract(lines, epoch, duration):
    result = []
    for line in lines:
        m = re.match(r'\[([^\]]+)\].*?Safepoint "([a-zA-Z0-9_]+)".*?Total: (\d+) ns',line)
        if not m:
            continue
        try:
            end = round(datetime.datetime.fromisoformat(m[1]).timestamp()*1000) - epoch
        except ValueError:
            continue
        ms = int(m[3])/1e6
        if end >= 0 and end-ms <= duration and ms >= 1:
            result.append(dict(end=end,ms=round(ms,3),name=m[2]))
    return sorted(result,key=lambda x:x["end"])


def read(tail=True, *, clocks=False):
    script = r"""$d=Join-Path $env:LOCALAPPDATA 'MCFX-Observer\1.21.8'
Get-Content -LiteralPath "$d\mcfx-gc.log" TAIL | Where-Object { $_ -match 'Safepoint' }
"""
    if clocks:
        script = script.replace(" | Where-Object { $_ -match 'Safepoint' }", "")
    if not shutil.which("powershell.exe"):
        return []
    try:
        return subprocess.run(["powershell.exe","-NoProfile","-NonInteractive","-Command",
            shaders.directory(script).replace("TAIL","-Tail 300" if tail else "")],capture_output=True,
            timeout=10,check=True).stdout.decode("ascii","replace").splitlines()
    except (OSError,subprocess.SubprocessError):
        return []


def attach(data, lines=None):
    if lines is None and os.getenv("MCFX_CLIENT_OFFLINE") == "1":
        return
    d = data.get("diagnostics")
    if (d and data["frames"] and data.get("plan", {}).get("mode") == "live"
            and os.getenv("MCFX_CLIENT_CLOCK") == "1" and shaders.isolated()):
        # Read only after the last measured frame. Do not spawn a helper
        # process or force JVM collection inside the playback window.
        lines = read(clocks=True) if lines is None else lines
        end = data["frames"][-1]["elapsedMs"]
        gc, skew = align_gc(lines, d["startEpochMs"], end)
        d["clientClock"] = dict(version=1, gc=gc, skewMs=skew, logRead=bool(lines))
        d["pauses"] = extract(lines, d["startEpochMs"], end)
    elif d and any(f["intervalMs"]>50 for f in data["frames"]):
        d["pauses"]=extract(read() if lines is None else lines,d["startEpochMs"],
                            data["frames"][-1]["elapsedMs"])

def align_gc(lines, epoch, duration):
    """Parse only this client's pause records. Drop epochs with wall-clock jumps."""
    from client_jvm import _CLOCK, _PAUSE
    pauses = []
    origins = []
    for line in lines:
        m = _CLOCK.match(line)
        if not m:
            continue
        try:
            offset = round(datetime.datetime.fromisoformat(m[1]).timestamp()*1000)-epoch
        except (ValueError, OverflowError):
            continue
        if -1200 <= offset <= duration+1200:
            origins.append(offset-int(m[2])/1e6)
        pause = _PAUSE.match(m[3])
        if pause and 0 <= offset <= duration+float(pause[3]):
            pauses.append(dict(end=offset, ms=float(pause[3]), gcId=int(pause[1])))
    skew = round(max(origins)-min(origins),3) if len(origins)>1 else None
    if skew is not None and skew>4:
        return [], skew
    return pauses, skew


def coverage(trace, fences, a, b):
    """Never fill a sparse heartbeat with zero. Collection deltas bracket a frame,
    while the client log records individual pauses on a millisecond wall clock.
    """
    rows = [(e,d) for e,d in trace["host"] if d>0 and e>a and e-d<b]
    host = None
    if (rows and rows[0][0]-rows[0][1]<=a+2 and rows[-1][0]>=b-2 and
            all(e>prior and abs((e-prior)-d)<=4 for (prior,_),(e,d) in zip(rows,rows[1:]))):
        host = max(d for e,d in rows)
    left = next((f for f in reversed(fences) if f["elapsedMs"]<=a),None)
    right = next((f for f in fences if f["elapsedMs"]>=b),None)
    count = elapsed = None
    if (left and right and all(0<=left.get(k,-1)<=right.get(k,-1) for k in ("gcMs","gcCount"))):
        count = right["gcCount"]-left["gcCount"]
        elapsed = right["gcMs"]-left["gcMs"]
    matched = [p for p in trace["clientClock"]["gc"] if a<p["end"] and p["end"]-p["ms"]<b]
    # A zero is defensible only when the counter pair agrees that no
    # collection elapsed. A pause near the timestamp edge stays ambiguous.
    gc = max((p["ms"] for p in matched),default=None)
    if (gc is None and count==0 and elapsed==0
            and not any(a-2<p["end"] and p["end"]-p["ms"]<b+2 for p in trace["clientClock"]["gc"])):
        gc=0
    return dict(hostGapMs=host,clientGcMs=gc,bracketGcCount=count,bracketGcMs=elapsed,
                hostIntervals=len(rows),gcPauseIds=[p["gcId"] for p in matched])
