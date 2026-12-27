"""Dedicated client experiments. The regular Observer never opts in implicitly."""
import base64
from collections.abc import Sequence
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import time

import client

PRESETS = {"default": 512, "warm": 1024, "fixed": 2560, "latency": 512,
           "defer": 512, "generational": 1024}
_HEADER = r"""
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$game = Join-Path $env:LOCALAPPDATA 'MCFX-Observer\1.21.8'
"""
_IDENTITY = r"""
$file = Join-Path $game 'observer.pid'
if (!(Test-Path -LiteralPath $file)) { exit 0 }
$p = Get-Process -Id ([int](Get-Content -LiteralPath $file)) -ErrorAction SilentlyContinue
if (!$p) { exit 0 }
$start = [string]$p.StartTime.ToUniversalTime().Ticks
$cmd = (Get-CimInstance Win32_Process -Filter "ProcessId=$($p.Id)").CommandLine
if ($p.ProcessName -ne 'javaw' -or !$cmd -or
    !$cmd.Contains("-Djdk.net.unixdomain.tmpdir=$game\no-sockets") -or
    !$cmd.Contains("net.fabricmc.loader.impl.launch.knot.KnotClient --version 1.21.8 --gameDir . ") -or
    !$cmd.Contains("--username MCFXObserver ") -or $p.HasExited) {
    throw 'Not the dedicated Observer process'
}
$generation = 'legacy-' + $start
$preset = 'legacy'
if ($cmd -cmatch ' -Dmcfx\.observer\.generation=([a-f0-9]{32}) ') {
    $generation = $Matches[1]
    if ($cmd -cnotmatch ' -Dmcfx\.observer\.preset=([a-z]+) ') { throw 'Missing client preset' }
    $preset = $Matches[1]
}
$jcmd = Join-Path (Split-Path $p.Path) 'jcmd.exe'
$jfr = $cmd.Contains(' -XX:StartFlightRecording=name=mcfx_client,')
$detailed = $cmd.Contains("/$generation/mcfx-detail.log:")
"""
_STATUS = r"""
$version = @(& $jcmd $p.Id VM.version)
if ($LASTEXITCODE -ne 0) { throw 'VM.version unavailable' }
$flags = @(& $jcmd $p.Id VM.flags -all | Where-Object {
    $_ -match '^\s*\w+\s+(UseG1GC|UseZGC|ZGenerational|MaxGCPauseMillis|InitialHeapSize|MaxHeapSize|MinHeapSize|ClassUnloadingWithConcurrentMark|ClassUnloading|ParallelGCThreads|ConcGCThreads|G1HeapRegionSize|AlwaysPreTouch)\s+'
})
if ($LASTEXITCODE -ne 0 -or !$flags -or $p.HasExited) { throw 'VM.flags unavailable' }
@{ pid=$p.Id; start=$start; generation=$generation; preset=$preset; jfr=$jfr; detailed=$detailed;
   flags=$flags; version=($version[1..($version.Count-1)] -join ' ') } | ConvertTo-Json -Compress
"""
_CLOSE = r"""
if (!$p.CloseMainWindow()) { throw 'Observer did not accept a normal window close' }
if (!$p.WaitForExit(45000)) { throw 'Observer is still running, refusing to force quit' }
'closed'
"""


def _ps(script, timeout=60):
    payload = base64.b64encode((_HEADER + script).encode("utf-16-le")).decode("ascii")
    run = subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-EncodedCommand", payload],
                         capture_output=True, timeout=timeout)
    if run.returncode:
        raise RuntimeError("Observer 专用客户端检查失败 " + run.stderr.decode("utf-8", "replace")[:900])
    return run.stdout.decode("utf-8-sig").strip()


def status():
    """Read the PID file only. Never select a process by scanning Java windows."""
    raw = _ps(_IDENTITY + _STATUS)
    if not raw:
        return None
    vm = json.loads(raw)
    flags = {}
    for line in vm["flags"]:
        if m := re.match(r"\s*\w+\s+(\w+)\s+:?=\s+(\S+)", line):
            v = m[2]
            flags[m[1]] = int(v) if v.isdecimal() else {"true": True, "false": False}.get(v, v)
    vm["flags"] = flags
    return vm


def _guard(vm):
    generation = vm["generation"]
    if (type(vm["pid"]) is not int or not re.fullmatch("[0-9]+", vm["start"]) or
            not re.fullmatch("[a-f0-9]{32}|legacy-[0-9]+", generation)):
        raise ValueError("专用客户端进程标识无效")
    return _IDENTITY + f"""
if ($p.Id -ne {vm["pid"]} -or $start -cne '{vm["start"]}' -or $generation -cne '{generation}') {{
    throw 'Observer generation changed, refusing to operate'
}}
"""


def stop(vm):
    """Only request a normal close on the exact, verified observer window."""
    if _ps(_guard(vm) + _CLOSE, timeout=55) != "closed":
        raise RuntimeError("专用客户端已退出，未请求关闭")


def _verify(vm, spec):
    flags = vm["flags"]
    mode = spec["preset"]
    wanted = {"InitialHeapSize": PRESETS[mode] << 20, "MaxHeapSize": 2560 << 20}
    if mode == "generational":
        wanted.update(UseZGC=True, ZGenerational=True)
    else:
        wanted.update(UseG1GC=True, ClassUnloadingWithConcurrentMark=mode != "defer")
    if mode == "latency":
        wanted.update(MaxGCPauseMillis=40)
    if any(vm[k] != v for k, v in spec.items()) or any(flags.get(k) != v for k, v in wanted.items()):
        raise RuntimeError(f"客户端实际 JVM 参数与试验要求不一致 {vm}")


def supports_generational():
    """Probe only the Windows JDK that starts javaw, before collecting evidence."""
    result = _ps(r"""
$java = Join-Path (Split-Path (Get-Command javaw.exe).Source) 'java.exe'
$ErrorActionPreference = 'Continue'
& $java -Xms64M -Xmx256M -XX:+UseZGC -XX:+ZGenerational -version 2>&1 | Out-Null
if ($LASTEXITCODE -eq 0) { 'yes' } else { 'no' }
""")
    return result == "yes"


def launch(preset="default", *, jfr=True, detailed=True, playback=False):
    if type(playback) is not bool or playback and (jfr or detailed):
        raise ValueError("日常观察模式不能附加试验录制")
    if preset not in PRESETS or type(jfr) is not bool or type(detailed) is not bool:
        raise ValueError("客户端 JVM 试验配置无效")
    if status() is not None:
        raise RuntimeError("请先归档并关闭已运行的专用客户端")
    if preset == "generational" and not supports_generational():
        raise RuntimeError("当前 Windows JDK 不支持分代 ZGC")
    spec = dict(generation=secrets.token_hex(16), preset=preset, jfr=jfr, detailed=detailed)
    try:
        return _start(spec, playback=True) if playback else _start(spec)
    except BaseException as error:
        # Inspector may never come up. Check the process marker without
        # attaching jcmd to a stalled or otherwise unrelated JVM.
        try:
            _ps(_IDENTITY + f"if ($generation -cne '{spec['generation']}') {{ exit 0 }}\n" +
                _CLOSE, timeout=55)
        except Exception as failure:
            error.add_note(f"未能正常关闭该代专用端，请检查观察窗口 {failure}")
        raise


def _start(spec, *, playback=False):
    old_mask = os.umask(0o077)
    try:
        client.launch(experiment=dict(spec, playback=True) if playback else spec)
    finally:
        os.umask(old_mask)
    until = time.monotonic() + 120
    while time.monotonic() < until:
        time.sleep(1)
        try:
            inspector = client.Inspector()
            state = inspector.state()
            if state["inWorld"] or state["screen"]:
                vm = status()
                if not vm:
                    raise RuntimeError("专用客户端已退出")
                _verify(vm, spec)
                return vm
        except (FileNotFoundError, ConnectionError, TimeoutError):
            continue
    raise RuntimeError("专用客户端未就绪，请查看 Windows 专属实例 logs/latest.log")


_DUMP = r"""
$cut = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$dumped = $false
if ($jfr) {
    $relative = "diagnostics/$generation/snapshot.jfr"
    if (!(Test-Path -LiteralPath "$game\$relative")) {
        try {
            $null = & $jcmd $p.Id JFR.stop name=mcfx_client "filename=$relative" 2>&1
            $dumped = ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath "$game\$relative"))
        } catch {}
    }
}
@{endEpochMs=$cut; snapshot=$dumped} | ConvertTo-Json -Compress
"""
_EXPORT = r"""
$src = Join-Path $game "diagnostics\$generation"
$hashes = @{}
$files = Get-ChildItem -LiteralPath $src -File | Where-Object {
    $_.Name -cmatch '^(mcfx-(gc|detail)\.log(\.[0-9]+)?|snapshot\.jfr|exit\.jfr)$'
}
foreach ($item in $files) {
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unsafe source' }
    $target = [IO.Path]::Combine($out, $item.Name)
    [IO.File]::Copy($item.FullName, $target, $false)
    $hashes[$item.Name] = (Get-FileHash -Algorithm SHA256 -LiteralPath $item.FullName).Hash.ToLowerInvariant()
}
$hashes | ConvertTo-Json -Compress
"""
_CLEAN = r"""
$src = Join-Path $game "diagnostics\$generation"
if (!(Test-Path -LiteralPath $src)) { '0'; exit 0 }
$cleaned = 0
foreach ($dir in @((Join-Path $game 'diagnostics'), $src)) {
    if ((Get-Item -LiteralPath $dir).Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw 'Unsafe diagnostic folder'
    }
}
foreach ($item in $verified.PSObject.Properties) {
    $file = Join-Path $src $item.Name
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { continue }
    if ((Get-Item -LiteralPath $file).Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
    $archived = [IO.Path]::Combine($out, $item.Name)
    if ([IO.Path]::GetFullPath($archived) -eq [IO.Path]::GetFullPath($file)) { throw 'Same source and target' }
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archived).Hash -eq $item.Value -and
        (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash -eq $item.Value) {
        [IO.File]::Delete($file)
        $cleaned++
    }
}
if (!(Get-ChildItem -LiteralPath $src -Force)) { [IO.Directory]::Delete($src) }
$cleaned
"""
_NAME = re.compile(r"(?:mcfx-(?:gc|detail)\.log(?:\.[0-9]+)?|snapshot\.jfr|exit\.jfr)")


def _digest(path):
    import hashlib
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def _check_files(root, vm, hashes):
    for name, digest in hashes.items():
        path = root / name
        if (not _NAME.fullmatch(name) or path.is_symlink() or not path.is_file() or
                _digest(path) != digest):
            raise ValueError("专用客户端证据清单与文件不匹配")
    if not hashes.keys() >= ({"mcfx-gc.log", "mcfx-detail.log"} if vm["detailed"] else {"mcfx-gc.log"}):
        raise ValueError("专用客户端缺少 GC 日志")
    if {p.name for p in root.iterdir() if _NAME.fullmatch(p.name)} != hashes.keys():
        raise ValueError("专用客户端证据目录中存在未登记文件")
    if vm["jfr"]:
        from memory_lab import intact_jfr
        for name in ("snapshot.jfr", "exit.jfr"):
            if name in hashes and intact_jfr(root / name):
                return name
        raise ValueError("专用客户端缺少有效 JFR 记录")
    if any(name.endswith(".jfr") for name in hashes):
        raise ValueError("未开启录制的客户端不应包含 JFR")


def _discard(copy, hashes):
    return int(_ps(copy + "$verified = '" + json.dumps(hashes) + "' | ConvertFrom-Json\n" + _CLEAN,
                   timeout=120))


def cleanup(out):
    """Prune verified Windows duplicates only, without JVM tooling or live sampling."""
    out = Path(out)
    root = out / "client-jvm"
    if (out.is_symlink() or root.is_symlink() or (root / "manifest.json").is_symlink() or
            (out / "startup.json").is_symlink()):
        raise ValueError("拒绝通过符号链接清理")
    manifest = json.loads((root / "manifest.json").read_bytes())
    vm, hashes = manifest["vm"], manifest["files"]
    if (vm != json.loads((out / "startup.json").read_bytes()) or
            not re.fullmatch("[0-9a-f]{32}", vm["generation"]) or
            manifest["recording"] != _check_files(root, vm, hashes)):
        raise ValueError("客户端归档与启动标识不一致")
    win_path = subprocess.check_output(["wslpath", "-w", str(root.resolve())], text=True).strip()
    if not win_path.lower().startswith(("\\\\wsl.localhost\\", "\\\\wsl$\\")):
        raise ValueError("仅允许使用 WSL 中的独立实验归档")
    copy = "$generation = '" + vm["generation"] + "'\n$out = '" + win_path.replace("'", "''") + "'\n"
    return _discard(copy, hashes)


def archive(vm, out):
    """Archive after the last measured frame, before another client can reuse the PID."""
    if vm.get("preset") not in PRESETS or not re.fullmatch("[0-9a-f]{32}", vm["generation"]):
        raise ValueError("只能归档本次试验创建的专用客户端")
    guard = _guard(vm)
    root = Path(out) / "client-jvm"
    try:
        root.mkdir(mode=0o700, parents=True, exist_ok=False)
        win_path = subprocess.check_output(["wslpath", "-w", str(root.resolve())], text=True).strip()
        cut = _ps(guard + _DUMP, timeout=90)
        if not cut:
            raise RuntimeError("专用客户端在归档前退出")
        stamp = json.loads(cut)
    finally:
        # Even failed snapshots or a full disk must release this generation.
        # stop rechecks the PID, creation time and random generation first.
        stop(vm)
    copy = "$generation = '" + vm["generation"] + "'\n$out = '" + win_path.replace("'", "''") + "'\n"
    hashes = json.loads(_ps(copy + _EXPORT, timeout=180))
    recording = _check_files(root, vm, hashes)
    manifest = dict(vm=vm, files=hashes, recording=recording, **stamp)
    with (root / "manifest.json").open("x", encoding="utf-8") as f:
        json.dump(manifest, f, ensure_ascii=False, indent=2)
        f.flush()
        os.fsync(f.fileno())
    # Only this fresh generation and only files verified at *both* ends.
    # Cleanup is optional: never lose a completed study to a locked file.
    try:
        _discard(copy, hashes)
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        import warnings
        warnings.warn(f"归档完成，未能移除已校验的 Windows 临时副本 {error}", RuntimeWarning)
    return manifest


class AllocationSamples(Sequence):
    """Columnar allocation samples, with a small repeated-label dictionary.

    A 30-minute recording can have over half a million samples. Keep the
    measured epoch and weight, not hundreds of thousands of separate dicts.
    """
    def __init__(self):
        from array import array
        self._at = array("Q")
        self._weights = array("Q")
        self._labels = array("I")
        self._codes = {}
        self._names = []

    def append(self, at, weight, thread, type_, site):
        key = (thread, type_, site)
        code = self._codes.setdefault(key, len(self._names))
        if code == len(self._names):
            self._names.append(key)
        self._at.append(at)
        self._weights.append(weight)
        self._labels.append(code)

    def sort(self):
        from array import array
        order = sorted(range(len(self)), key=self._at.__getitem__)
        for key in ("_at", "_weights", "_labels"):
            src = getattr(self, key)
            setattr(self, key, array(src.typecode, (src[i] for i in order)))

    def __len__(self):
        return len(self._at)

    def __getitem__(self, index):
        if isinstance(index, slice):
            return [self[i] for i in range(*index.indices(len(self)))]
        thread, type_, site = self._names[self._labels[index]]
        return dict(epochMs=self._at[index], bytes=self._weights[index], thread=thread, type=type_, site=site)

    def window(self, start, end):
        from bisect import bisect_left, bisect_right
        return (self[i] for i in range(bisect_left(self._at, start), bisect_right(self._at, end)))


def _flight_events(lines):
    from collections import Counter
    result = {k: [] for k in ("heap", "metaspace", "unloaded", "pauses", "phases", "waits")}
    result["allocations"] = AllocationSamples()
    threads = Counter()
    sites = Counter()
    unloads = Counter()
    for line in lines:
        kind, stamp, *info = line.rstrip("\r\n").split("\t")
        at = int(stamp)
        if kind == "phase":
            ns, ident, level, name = info
            phase = dict(epochMs=at, gcId=int(ident), level=int(level), name=name, ms=int(ns)/1e6)
            result["pauses" if level == "0" else "phases"].append(phase)
        elif kind in ("heap", "metaspace", "unloaded"):
            value = int(info[0])
            result[kind].append([at, value if kind == "unloaded" else round(value / 2**20, 4)])
        elif kind == "unload":
            unloads[at] += 1
        elif kind == "allocation":
            weight, thread, type_, site = info
            result["allocations"].append(at, int(weight), thread, type_, site)
        elif kind == "wait":
            ns, thread, name, site = info
            result["waits"].append(dict(epochMs=at, ms=int(ns)/1e6, name=name, thread=thread, site=site))
        elif kind == "sample":
            thread, site = info
            threads[thread] += 1
            sites[thread, site] += 1
        elif kind == "meta":
            end, pid, boot, lost, named = info
            result.update(startEpochMs=at, endEpochMs=int(end), pid=int(pid), bootEpochMs=int(boot),
                          lostBytes=int(lost), named=named == "true")
        else:
            raise ValueError("未知的客户端 JFR 记录")
    if "pid" not in result or result["lostBytes"] or result["startEpochMs"] > result["endEpochMs"]:
        raise ValueError("客户端 JFR 缺失、乱序或有丢失")
    result.update(threads=dict(threads), classUnloads=sorted(map(list, unloads.items())),
                  sampleSites=[dict(thread=t, site=s, count=n) for (t,s),n in sites.most_common(40)])
    for key in ("heap", "metaspace", "unloaded"):
        result[key].sort()
    result["allocations"].sort()
    for key in ("pauses", "phases", "waits"):
        result[key].sort(key=lambda e: e["epochMs"])
    return result


def read_flight(path):
    """No jcmd or live client needed. Discard the reader's output after parsing."""
    import tempfile
    reader = Path(__file__).with_name("probe") / "ClientFlight.java"
    with tempfile.TemporaryFile(mode="w+t", encoding="utf-8") as stream:
        subprocess.run(["java", "-Xmx256m", str(reader), str(Path(path).resolve(strict=True))],
                       check=True, stdout=stream, timeout=180)
        stream.seek(0)
        return _flight_events(stream)


_CLOCK = re.compile(r"^\[([^]]+)\]\[(\d+)ns\](.*)$")
_PAUSE = re.compile(r"^ GC\((\d+)\)\s+(?:[yYoO]:\s+)?Pause (.+) ([\d.]+)ms$")
_SAFE = re.compile(r'^ Safepoint "([^"]+)".*?Total: (\d+) ns')


def _stream(root, basename):
    """Rotation indices wrap. The first uptime sample determines file order."""
    from datetime import datetime

    paths = [root / basename, *root.glob(basename+".[0-9]*")]
    def first(path):
        with path.open(encoding="ascii", errors="replace") as f:
            match = _CLOCK.match(f.readline())
        if not match:
            raise ValueError("客户端日志缺失启动时钟")
        return int(match[2])
    ordered = sorted((p for p in paths if p.stat().st_size), key=first)
    if not ordered or first(ordered[0]) > 10_000_000_000:
        raise ValueError("客户端日志轮转后缺少进程启动记录")
    for path in ordered:
        with path.open(encoding="ascii", errors="replace") as f:
            for line in f:
                if not (match := _CLOCK.match(line.rstrip())):
                    raise ValueError("客户端 GC 日志格式异常")
                yield (round(datetime.fromisoformat(match[1]).timestamp()*1000), int(match[2]), match[3])


def _gc(records):
    pauses, safepoints = [], []
    origin = None
    for at, ns, text in records:
        if origin is None:
            origin = at
        if m := _PAUSE.match(text):
            name = m[2]
            if name.startswith("Young (Mixed)"):
                kind = "Mixed"
            elif name.startswith(("Mark ", "Relocate ", "Roots ")):
                kind = name.split(" (",1)[0]
            else:
                kind = name.split()[0]
            pauses.append(dict(epochMs=at, endNs=ns, ms=float(m[3]), gcId=int(m[1]), kind=kind, name=name))
        elif m := _SAFE.match(text):
            def timing(label):
                part = re.search(label+r": (\d+) ns", text)
                return int(part[1])/1e6 if part else None
            safepoints.append(dict(epochMs=at, endNs=ns, ms=int(m[2])/1e6, name=m[1],
                                  reachMs=timing("Reaching safepoint"), atMs=timing("At safepoint")))
        elif text.startswith(' Safepoint "') or re.match(r"^ GC\(\d+\) Pause ", text):
            raise ValueError("客户端暂停日志截断")
    return origin, pauses, safepoints


def _phases(records, gc, zgc):
    import memory_phases

    # ZGC emits its pause lines under gc+phases. Do not interpret concurrent
    # cycle durations as stop-the-world time.
    if zgc:
        rows = ((at, ns, re.sub(r"^\[gc,phases\s*\]", "", line))
                for at,ns,line in records if "Pause " in line and line.startswith("[gc,phases"))
        return _gc(rows)[1]
    clocks, remark, active = {}, {}, {}
    detail = []
    for at,ns,line in records:
        if not line.startswith(("[gc,start", "[gc,phases", "[gc ", "[gc]")):
            continue
        if m := re.match(r"^\[gc,start\s*\] GC\((\d+)\) Pause Remark", line):
            active[m[1]] = {}
        if m := re.match(r"^\[gc\s*\] GC\((\d+)\) Pause ", line):
            clocks[ns] = at
            if m[1] in active:
                remark[ns] = active.pop(m[1])
        if line.startswith("[gc,phases"):
            if active and (m := re.match(r"^\[gc,phases\s*\] GC\((\d+)\)\s+(.+?) ([\d.]+)ms$", line)):
                if m[1] in active:
                    active[m[1]][m[2]] = float(m[3])
            if "Object Copy (ms)" in line:
                # HotSpot pads worker statistics differently on Windows.
                line = re.sub(r"Max:\s+", "Max: ", line)
            elif not line.endswith("ms"):
                continue
        elif " Pause " not in line:
            continue
        detail.append(f"[{ns}ns]{line}")
    phases = memory_phases.g1_pauses("\n".join(detail))
    if len(gc) != len(phases):
        raise ValueError("客户端 G1 暂停与详细日志数量不匹配")
    for pause, event in zip(phases, gc, strict=True):
        pause["epochMs"] = clocks[pause["endNs"]]
        if pause["endNs"] in remark:
            event["remarkStages"] = pause["remarkStages"] = remark[pause["endNs"]]
        if (any(pause[k] != event[k] for k in ("gcId", "kind", "ms")) or
                abs(pause["endNs"] - event["endNs"]) > 5_000_000):
            raise ValueError("客户端 G1 暂停与详细日志时钟、类型或耗时不匹配")
        for key in memory_phases.METRICS:
            if key in pause:
                event[key] = pause[key]
    return phases


def read(out):
    root = Path(out) / "client-jvm"
    manifest = json.loads((root / "manifest.json").read_bytes())
    vm = manifest["vm"]
    _verify(vm, {k: vm[k] for k in ("generation", "preset", "jfr", "detailed")})
    recording = _check_files(root, vm, manifest["files"])
    if recording != manifest["recording"]:
        raise ValueError("客户端 JFR 记录选择不匹配")
    start, gc, safepoints = _gc(_stream(root, "mcfx-gc.log"))
    coverage = dict(startEpochMs=start, endEpochMs=manifest["endEpochMs"])
    if start is None or coverage["endEpochMs"] <= start:
        raise ValueError("客户端 GC 日志时段无效")
    phases = []
    if vm["detailed"]:
        zgc = vm["preset"] == "generational"
        phases = _phases(_stream(root, "mcfx-detail.log"), gc, zgc)
        if zgc and not gc:
            gc = phases.copy()
    flight = None
    if recording:
        flight = read_flight(root / recording)
        if flight["pid"] != vm["pid"] or not flight["named"] or abs(flight["bootEpochMs"] - start) > 10000:
            raise ValueError("JFR 与专用客户端启动证据不匹配")
    return dict(vm=vm, gc=gc, safepoints=safepoints, phases=phases, flight=flight, coverage=coverage)


def attach(data, report):
    """All live plays, even with no slow frames. Keep absolute and relative end times."""
    d = data["diagnostics"]
    start = d["startEpochMs"]
    stop = start + data["frames"][-1]["elapsedMs"]
    for source in (report["coverage"], report.get("flight")):
        if source and not (source["startEpochMs"] <= start <= stop <= source["endEpochMs"]):
            raise ValueError("客户端 GC 日志或 JFR 未完整覆盖该轮播放")
    def matches(items):
        return [dict(e, end=e["epochMs"] - start) for e in items
                if e["epochMs"] >= start and e["epochMs"] - e["ms"] <= stop]
    d["clientGc"] = matches(report["gc"])
    d["clientSafepoints"] = matches(report["safepoints"])
    d["pauses"] = [dict(end=p["end"], ms=round(p["ms"], 3), name=p["name"])
                   for p in d["clientSafepoints"] if p["ms"] >= 1]
    return data
