"""Repeat one live Observer shot on two isolated local copies of a stopped preview.

Both servers have private console pipes. No RCON, changes to existing server
settings or actions on a process found by PID. See windows_pair.md.
"""
import argparse
from contextlib import contextmanager
import fcntl
from hashlib import sha1, sha256
import json
import os
from pathlib import Path
import queue
import re
import secrets
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import uuid

import client
import client_jvm
import clocktrace
import lab
import sampling
import stalls

HOSTS = ("wsl", "windows")
PORT = 25567
VERSION = "1.21.8"
DISPLAY = ("width", "height", "maxFps", "vsync", "particles")
PROPS = {
    "server-ip": "127.0.0.1", "server-port": str(PORT),
    "online-mode": "false", "enforce-secure-profile": "false",
    "enable-rcon": "false", "enable-query": "false",
    "white-list": "true", "enforce-whitelist": "true",
    "max-players": "1", "gamemode": "spectator", "difficulty": "peaceful",
    "view-distance": "7", "simulation-distance": "5",
    "pause-when-empty-seconds": "0", "spawn-protection": "0",
    "use-native-transport": "false", "motd": "MCFX transport pair",
}


def save(path, data):
    temp = path.with_suffix(".tmp")
    with temp.open("x", encoding="utf-8") as stream:
        json.dump(data, stream, ensure_ascii=False, indent=2, allow_nan=False)
    temp.replace(path)


def checksum(path):
    with path.open("rb") as f:
        h = sha256()
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def fingerprint(root):
    hashes = []
    for p in sorted(root.rglob("*")):
        if p.is_symlink():
            raise ValueError(f"场地或控制包中含链接，拒绝复制 {p}")
        if p.is_file():
            hashes.append([p.relative_to(root).as_posix(), checksum(p)])
    return sha256(json.dumps(hashes, separators=(",", ":")).encode()).hexdigest()


def preflight(preview):
    world = preview / "world"
    files = [preview, world, world / "level.dat", preview / "lighting",
             preview / "eula.txt", preview / "usercache.json"]
    if any(p.is_symlink() or not p.exists() for p in files):
        raise ValueError("预览场地不完整或包含链接")
    if (preview / "lighting").read_text().strip() != "studio":
        raise ValueError("需要已停机的 studio 预览场地")
    if "eula=true" not in (preview / "eula.txt").read_text().splitlines():
        raise ValueError("需要本机已经接受 EULA 的预览服")
    players = [p for p in json.loads((preview / "usercache.json").read_text())
               if p.get("name") == client.PLAYER]
    if len(players) != 1:
        raise ValueError("预览场地尚无专用 Observer 玩家记录")
    return [{"name": client.PLAYER, "uuid": str(uuid.UUID(players[0]["uuid"]))}]


def prepare(root, pack, info):
    """One immutable initial tree (including one build of the Java clock agent)."""
    preview = lab.PREVIEW
    allow = preflight(preview)
    if lab.CONTROLS.is_symlink():
        raise ValueError("控制包入口不允许使用链接")
    fingerprint(lab.CONTROLS)
    world_hash = fingerprint(preview / "world")
    profile = lab.versions.profile(VERSION)
    jar = lab.TOOLS / ".research" / profile["server_jar"]
    if sha1(jar.read_bytes()).hexdigest() != profile["server_url"].split("/")[-2]:
        raise ValueError("官方 1.21.8 服务端校验失败")
    root.mkdir()
    shutil.copyfile(jar, root / "server.jar")
    shutil.copyfile(preview / "eula.txt", root / "eula.txt")
    (root / "server.properties").write_text("".join(f"{k}={v}\n" for k, v in PROPS.items()))
    save(root / "whitelist.json", allow)
    world = root / "world"
    shutil.copytree(preview / "world", world, ignore=shutil.ignore_patterns(
        "datapacks", "session.lock", "playerdata", "stats", "advancements"))
    if world_hash != fingerprint(preview / "world"):
        raise RuntimeError("复制时预览场地发生变化")
    dest = world / "datapacks"
    dest.mkdir()
    shutil.copytree(lab.CONTROLS, dest / "mcfx_lab")
    shutil.copyfile(pack, dest / "mcfx.zip")
    if lab.pack_info(dest / "mcfx.zip") != info:
        raise ValueError("装入镜像时数据包发生变化")
    probe = clocktrace.jvm_options(root, root / "server.jar")
    if probe[0] != "-javaagent:" + str(root / "probe/clock.jar"):
        raise RuntimeError("双端时钟插件入口不符")
    # Relative args are identical in both JVMs, including when %TEMP% has spaces.
    args = [*lab.JVM_PRESETS["default"], "-XX:+UseG1GC", "-XX:ActiveProcessorCount=4",
            "-Dfile.encoding=UTF-8", "-Djava.net.preferIPv4Stack=true", "-Djdk.net.unixdomain.tmpdir=.",
            "-javaagent:probe/clock.jar", *probe[1:], "-jar", "server.jar", "--nogui"]
    return dict(inputSha256=world_hash, treeSha256=fingerprint(root),
                pack=info, serverSha256=checksum(root / "server.jar"), args=args)


def java_version(exe):
    run = subprocess.run([exe, "-version"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                         encoding="utf-8", errors="replace", timeout=20, check=True)
    version = next((s for s in run.stdout.splitlines() if 'version "' in s), "")
    if not re.search(r'version "21[."]', version):
        raise RuntimeError(f"需要两端均安装 Java 21，实际 {version}")
    return version


def windows_temp():
    folder = client_jvm._ps("[IO.Path]::GetTempPath()")
    if not re.match(r"^[A-Za-z]:\\", folder):
        raise ValueError("Windows 临时目录必须为本机盘符路径")
    path = Path(subprocess.check_output(["wslpath", "-u", folder], text=True).strip())
    if not path.is_dir() or not path.is_relative_to("/mnt"):
        raise ValueError("无法访问 Windows 临时目录")
    return path


def require_free():
    # A previous WSL localhost forward may briefly hold the Windows endpoint.
    # Only attempt a local bind. Do not connect to an unknown listener.
    client_jvm._ps(r"""
for ($i=0; $i -lt 300; $i++) {
    $s = [Net.Sockets.Socket]::new('InterNetwork','Stream','Tcp')
    try {
        $s.ExclusiveAddressUse = $true
        $s.Bind([Net.IPEndPoint]::new([Net.IPAddress]::Loopback,25567))
        break
    } catch {
        if ($i -eq 299 -or $_.Exception.InnerException.SocketErrorCode -ne 'AddressAlreadyInUse') { throw }
        Start-Sleep -Seconds 1
    } finally { $s.Dispose() }
}
""", timeout=315)


class Console:
    """Only command and stop the child launched through these private pipes."""

    def __init__(self, process):
        self.process = process
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        try:
            for line in self.process.stdout:
                self.lines.put(line.strip())
        finally:
            self.lines.put(None)

    def until(self, marker, timeout=15):
        deadline = time.monotonic() + timeout
        replies = []
        while time.monotonic() < deadline:
            try:
                line = self.lines.get(timeout=max(0, deadline-time.monotonic()))
            except queue.Empty:
                break
            if line is None:
                raise RuntimeError("镜像服已退出 " + "\n".join(replies[-4:]))
            if any(key in line for key in ("Failed to load", "Failed to parse", "Couldn't load",
                                           "Couldn't parse", "Unknown function", "OutOfMemoryError",
                                           "FAILED TO BIND", "/ERROR]")):
                raise RuntimeError("镜像服报错 " + line)
            if marker in line:
                return "\n".join(replies)
            replies.append(line)
        raise RuntimeError("镜像服等待超时 " + "\n".join(replies[-4:]))

    def command(self, line):
        if not line or "\n" in line or "\r" in line or self.process.poll() is not None:
            raise RuntimeError("无效的控制台命令或镜像服已停止")
        # A separate, ephemeral fake player marks the end of this command's
        # reply. Its score is never used by the control pack or the effects.
        marker = "mcfxpair_" + secrets.token_hex(6)
        self.process.stdin.write(f"{line}\nscoreboard players set {marker} mcfx_lab 1\n")
        self.process.stdin.flush()
        return self.until(marker)

    def close(self):
        if self.process.poll() is None:
            try:
                self.process.stdin.write("stop\n")
                self.process.stdin.flush()
            except BrokenPipeError:
                pass
        try:
            return self.process.wait(timeout=90)
        finally:
            self.process.stdin.close()
            if self.process.poll() is not None:
                self.process.stdout.close()


@contextmanager
def local_session(cwd, console):
    """Temporarily point the existing sampler at this child; no deploy/reload."""
    original = lab.ROOT, lab.command, client.ensure
    lab.ROOT, lab.command, client.ensure = cwd, console.command, client.Inspector
    try:
        yield
    finally:
        lab.ROOT, lab.command, client.ensure = original


def disconnected():
    deadline = time.monotonic() + 25
    while time.monotonic() < deadline:
        if not client.Inspector().state()["inWorld"]:
            return
        time.sleep(.5)
    raise RuntimeError("专用客户端仍然在世界内，取消切换")


def inspect_take(raw, camera, info):
    """Require the same actual trajectory and display, not merely two equal file names."""
    plan = dict(length=info["duration"]+80, shots=[])
    counts = stalls.trace(raw, "live", plan)
    packets = sum(n for n, requested in counts)
    if (any(f["packets"] != f["commands"] for f in raw["fences"])
            or packets != info["costs"]["particle_commands"]
            or raw["serverProbe"]["dropped"] != 0
            or raw["transport"]["version"] != 1 or not raw["transport"]["pulses"]):
        raise ValueError("镜像服命令、收包、时钟或网络采样不完整")
    intervals = stalls.intervals(raw["fences"], info["duration"])
    frames = [f["intervalMs"] for f in raw["frames"]]
    return dict(id=raw["plan"]["id"], packets=packets,
                countSha256=sha256(json.dumps(counts).encode()).hexdigest(),
                client={k:raw[k] for k in DISPLAY},
                camera={k:camera[k] for k in ("x", "y", "z", "yaw", "pitch", "dimension")},
                stalls=intervals["stalls"], maxFrameMs=max(frames),
                framesOver50=sum(x > 50 for x in frames),
                gcPauses=len(raw["serverProbe"]["gc"]),
                autoSaveMs=sum(f["autoSaveMs"] for f in raw["fences"]))


def equivalent(takes):
    ref = takes[0]
    if len({x["id"] for x in takes}) != len(takes):
        raise ValueError("存在重复采样编号")
    for take in takes:
        if any(take[k] != ref[k] for k in ("client", "camera", "countSha256")):
            raise ValueError("机位、显示参数或逐刻发射不同，不能合并统计")


def capture(server, info, results, runs, view, aim):
    server.until("Done (", timeout=150)
    # Existing preview saves may disable feedback. Enable it only in the
    # disposable copy before issuing any response-fenced console commands.
    lab.command("gamerule sendCommandFeedback true")
    lab.check_enabled()
    for setting in ("gamerule doDaylightCycle false", "gamerule doWeatherCycle false",
                    "gamerule doMobSpawning false", "time set noon", "weather clear",
                    "forceload add 0 0", "setworldspawn 0 -54 10 180", "gamerule spawnRadius 0"):
        lab.command(setting)
    lab.clear()
    lab.select(info)
    with client.visible_observer():
        client.Inspector().join()
        if "players online: " + client.PLAYER not in lab.command("list"):
            raise RuntimeError("镜像服未确认专用观察者，停止本次采集")
        takes = []
        for trial in range(1, runs+1):
            dest = results / f"live-{trial}"
            raw = sampling.capture_pass(view, aim, info, [], info["duration"]+80, dest, True)
            raw.update(effect=info["id"], view=view, transportHost=results.name)
            save(dest / "raw.json", raw)
            camera = json.loads((dest / "camera.json").read_text())
            take = inspect_take(raw, camera, info)
            take["rawSha256"] = checksum(dest / "raw.json")
            takes.append(take)
            equivalent(takes)
            print(results.name, dest.name, take["id"], take["packets"], "packets,",
                  len(take["stalls"]), "stalls", flush=True)
        return takes


def arm(host, base, java, template, setup, plan, results):
    require_free()
    results.mkdir()
    folder = Path(tempfile.mkdtemp(prefix="mcfx-pair-", dir=base))
    process = None
    try:
        shutil.copytree(template, folder, dirs_exist_ok=True)
        if fingerprint(folder) != setup["treeSha256"]:
            raise ValueError("两份初始场地未完全一致")
        print(host, "starting isolated 1.21.8 server", flush=True)
        process = subprocess.Popen([java, *setup["args"]], cwd=folder,
                                   start_new_session=True, stdin=subprocess.PIPE,
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                   text=True, encoding="utf-8", errors="replace")
        server = Console(process)
        try:
            with local_session(folder, server):
                takes = capture(server, setup["pack"], results, plan.runs, plan.view, plan.aim)
        finally:
            code = server.close()
        if code:
            raise RuntimeError(f"{host} 子进程以 {code} 退出，未保存该端成功回执")
        disconnected()
        receipt = dict(takes=takes, stopped=True)
        save(results / "verified.json", receipt)
        print(host, "server exited, client disconnected", flush=True)
        return receipt
    finally:
        if process is None or process.poll() is not None:
            try:
                # A failed startup can log its exception after the server has
                # already announced "unexpected exception" on stdout.
                log = folder / "logs/latest.log"
                if not (results / "verified.json").exists() and log.is_file():
                    shutil.copyfile(log, results / "startup.log")
                for name in ("mcfx-clock.tsv", "mcfx-gc.log", "mcfx-memory.log"):
                    if (folder / name).is_file():
                        shutil.copyfile(folder / name, results / name)
            finally:
                shutil.rmtree(folder)
        else:
            print("镜像未确认退出，保留本次临时文件并停止后续运行", folder, file=sys.stderr)


def previous_arm(output, current):
    """Accept only a stopped, complete first arm of the very same experiment."""
    previous = json.loads((output / "plan.json").read_text())
    host, next_host = current["order"]
    if previous.get("arms") or (output/"pair.json").exists() or (output/next_host).exists():
        raise ValueError("只续测尚未开始第二端的独立对照")
    if {k:v for k,v in previous.items() if k != "setup"} != {k:v for k,v in current.items() if k != "setup"}:
        raise ValueError("续测所用客户端、Java 或镜头设置不同")
    for k in ("inputSha256","serverSha256","pack","args"):
        if current["setup"][k] != previous["setup"].get(k):
            raise ValueError(f"续测场地、数据包或启动参数变化 {k}")
    receipt = json.loads((output/host/"verified.json").read_text())
    if receipt["stopped"] is not True or len(receipt["takes"]) != current["runs"]:
        raise ValueError("首端未停服或缺轮")
    for i,take in enumerate(receipt["takes"], 1):
        directory = output/host/f"live-{i}"
        raw = json.loads((directory/"raw.json").read_text())
        camera = json.loads((directory/"camera.json").read_text())
        refreshed = inspect_take(raw, camera, current["setup"]["pack"])
        refreshed["rawSha256"] = checksum(directory/"raw.json")
        if (take != refreshed or raw["view"] != current["view"] or raw["transportHost"] != host
                or raw["effect"] != current["setup"]["pack"]["id"]):
            raise ValueError(f"无法复核首端收据 {i}")
    equivalent(receipt["takes"])
    # A fresh jar build embeds timestamps. Keep both tree hashes, never
    # substitute the first hash for a regenerated clock agent or vice versa.
    current["resumed"] = dict(reusedHost=host, firstTreeSha256=previous["setup"]["treeSha256"],
                            newTreeSha256=current["setup"]["treeSha256"])
    current["arms"][host] = receipt
    return [next_host]


def run(plan):
    if (client.ADDRESS != "127.0.0.1:25567" or lab.VERSION != VERSION
            or lab.ROOT != lab.PREVIEW or lab.running() or client.shaders.active()):
        raise RuntimeError("需要已停机的 1.21.8 预览场地和未装光影的独立客户端")
    output = plan.output.resolve()
    if any(output.is_relative_to(p.resolve()) for p in (lab.PREVIEW, lab.HOME_LAB)):
        raise ValueError("不能把报告写入实验服目录")
    if not 1 <= plan.runs <= 8 or not -64 <= plan.aim <= 128:
        raise ValueError("范围为 1～8 轮，焦点高度 -64～128")
    info = lab.pack_info(plan.pack)
    if (info.get("battle") or info["loop"] or not info.get("duration")
            or not 1 <= info["duration"] <= 420 or not info["costs"].get("particle_commands")):
        raise ValueError("对照需要不超过 420 刻的非循环独立粒子包")
    java = {host:shutil.which(exe) for host,exe in zip(HOSTS, ("java", "java.exe"))}
    if not all(java.values()):
        raise RuntimeError("需要 WSL 与 Windows Java 21 均在 PATH 中")
    # WSL and Windows monotonic clocks are independent. The autosave scheduler
    # uses Linux time, so disable its prediction on both arms and keep save data.
    os.environ.update(MCFX_TIMING="1", MCFX_TRANSPORT="1", MCFX_AVOID_SAVE="0")
    for k in ("MCFX_JFR", "MCFX_PROBE_BASIC", "MCFX_MARKER_CONTROL", "JAVA_TOOL_OPTIONS",
              "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS"):
        if os.getenv(k):
            raise RuntimeError(f"运行对照前请清空 {k}")
    version = {host:java_version(exe) for host,exe in java.items()}
    bases = dict(wsl=output, windows=windows_temp())
    vm = client_jvm.status()
    if not vm or client.Inspector().state()["inWorld"]:
        raise RuntimeError("请先将普通 Observer 启动到主菜单")
    order = HOSTS if plan.first == HOSTS[0] else HOSTS[::-1]
    if not plan.resume:
        output.mkdir(parents=True)
    elif not output.is_dir() or not (output/"plan.json").is_file():
        raise ValueError("请指定原始未完成对照目录")
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        template = Path(tmp) / "template"
        setup = prepare(template, plan.pack, info)
        summary = dict(schema="mcfx-network-pair-v1", version=VERSION, jvms=version,
                       client=vm, order=list(order), view=plan.view, aim=plan.aim,
                       runs=plan.runs, setup=setup, arms={})
        todo = order
        if plan.resume:
            if fingerprint(lab.CONTROLS) != fingerprint(lab.PREVIEW / "world/datapacks/mcfx_lab"):
                raise ValueError("续测使用的控制包与已核对场地不符")
            todo = previous_arm(output, summary)
            print("Verified original arm; continuing at", todo[0], flush=True)
        else:
            save(output / "plan.json", summary)
        for host in todo:
            if client_jvm.status() != vm or client.Inspector().state()["inWorld"]:
                raise RuntimeError("客户端实例或初始状态改变，不能继续对照")
            summary["arms"][host] = arm(host, bases[host], java[host], template,
                                        setup, plan, output / host)
            if client_jvm.status() != vm or lab.running():
                raise RuntimeError("客户端或实验服状态变化，停止本次对照")
        equivalent([t for h in order for t in summary["arms"][h]["takes"]])
        if fingerprint(lab.PREVIEW / "world") != setup["inputSha256"]:
            raise RuntimeError("实验期间原预览场地发生变化")
        save(output / "pair.json", summary)
        print("Paired live receipts verified", output / "pair.json", flush=True)


def interrupted(*_):
    signal.signal(signal.SIGTERM, signal.SIG_DFL)
    raise SystemExit("停止采样并关闭当前临时镜像")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="新建的报告目录")
    parser.add_argument("--pack", type=Path, required=True, help="1.21.8 独立粒子数据包")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--resume", action="store_true", help="校验第一端全部收据后从未启动的第二端继续")
    parser.add_argument("--first", choices=HOSTS, default="wsl")
    parser.add_argument("--view", choices=lab.VIEWS, default="side")
    parser.add_argument("--aim", type=float, default=3.15)
    plan = parser.parse_args()
    os.umask(0o077)
    signal.signal(signal.SIGTERM, interrupted)
    # Share the regular Observer's reservation. Never initialize an original lab.
    with (lab.HOME_LAB / "lock").open("rb") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        with sampling.quiet_builds(True):
            run(plan)


if __name__ == "__main__":
    main()
