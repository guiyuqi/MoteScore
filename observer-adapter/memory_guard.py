"""Pause only between passes. Never sample Windows counters inside a frame."""
from contextlib import contextmanager
import json
import os
import sys
import time


def read():
    import client_jvm
    info = json.loads(client_jvm._ps(r"""
$m=Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory -ErrorAction Stop
if ($null -eq $m -or $null -eq $m.AvailableMBytes) {throw 'Memory counters unavailable'}
@{availableMiB=[int]$m.AvailableMBytes;commitFreeMiB=[int](($m.CommitLimit-$m.CommittedBytes)/1048576);
pagesRead=[int]$m.PagesInputPersec;pagesOut=[int]$m.PagesOutputPersec}|ConvertTo-Json -Compress
"""))
    with open("/proc/meminfo") as stream:
        info["guestMiB"] = next(int(line.split()[1]) // 1024 for line in stream if line.startswith("MemAvailable:"))
    info["epochMs"] = time.time_ns() // 1000000
    return info


class PressureError(RuntimeError):
    """Stop cleanly. Do not run a camera retry after a memory alarm."""


def check_signal():
    """Optional file created by an external monitor, never by the game itself."""
    path = os.getenv("MCFX_MEMORY_STOP_FILE")
    if path and os.path.exists(path):
        raise PressureError("外部内存监测请求安全退出，当前轮不记分，请保留批次并用 --resume 续测")


def gate(*, starting=False, timeout=120):
    """Hysteresis avoids repeated starts during rapid page faults."""
    until = time.monotonic() + timeout
    waiting = starting
    stable = 0
    while True:
        check_signal()
        info = read()
        available = info["availableMiB"]
        # File-backed input (including opening an archive) can be high even
        # when no memory is being paged out. Treat sustained writes earlier.
        paging = (info["pagesOut"] > (1800 if waiting else 4096)
                  or info["pagesRead"] > (8192 if waiting else 16384))
        # On a small host free memory alone is not a measure of active paging.
        physical, commit, guest = ((768, 6144, 3200) if starting else
                                   (384, 2048, 1536) if waiting else (192, 1536, 1024))
        pressure = (available < physical or info["commitFreeMiB"] < commit or info["guestMiB"] < guest
                    or (available < 1536 and paging))
        if pressure:
            stable = 0
            waiting = True
        else:
            stable += 1
        ready = not waiting or stable >= 2
        item = dict(**info, startup=starting, paused=not ready, resumed=waiting and ready)
        print("Observer 轮间内存", json.dumps(item, separators=(",", ":")), file=sys.stderr, flush=True)
        if ready:
            return item
        left = until - time.monotonic()
        if left <= 0:
            raise PressureError("内存压力持续，已在下一轮开始前暂停，请保留批次目录并用 --resume 续测")
        time.sleep(min(10, left))


def require_live_clock():
    if os.getenv("MCFX_CLIENT_OFFLINE") == "1" or os.getenv("MCFX_ISOLATED") != "1":
        raise ValueError("独立时钟实测需要 MCFX_ISOLATED=1，并关闭 MCFX_CLIENT_OFFLINE")


@contextmanager
def protect(plan):
    """Restore the original collection policy, never downgrade a live study to offline."""
    if plan.get("clientClock"):
        require_live_clock()
    options = {"clientClock": "MCFX_CLIENT_CLOCK", "memoryGuard": "MCFX_MEMORY_GUARD"}
    original = {key: os.getenv(key) for flag, key in options.items() if plan.get(flag)}
    try:
        os.environ.update({key: "1" for key in original})
        yield
    finally:
        for key, value in original.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
