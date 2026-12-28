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


def read(tail=True):
    script = r"""$d=Join-Path $env:LOCALAPPDATA 'MCFX-Observer\1.21.8'
Get-Content -LiteralPath "$d\mcfx-gc.log" TAIL | Where-Object { $_ -match 'Safepoint' }
"""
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
    if d and any(f["intervalMs"]>50 for f in data["frames"]):
        d["pauses"]=extract(read() if lines is None else lines,d["startEpochMs"],
                            data["frames"][-1]["elapsedMs"])
