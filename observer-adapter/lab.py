"""Persistent, loopback-only vanilla particle lab. Independent of server_test and pixel."""
import hashlib
import os
import clocktrace
import json
import math
from pathlib import Path
import re
import secrets
import shlex
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import zipfile

from client import TOOLS, VERSION, ADDRESS, PLAYER, versions

HOME_LAB = TOOLS / ".research" / f"particle-lab-{VERSION}"
PREVIEW = TOOLS / ".research" / f"particle-preview-{VERSION}"
ROOT = PREVIEW if os.getenv("MCFX_PREVIEW") == "1" else HOME_LAB
PACK = ROOT / "world/datapacks/mcfx.zip"
LOG = ROOT / "console.log"
DIST = TOOLS / "particle-engine/dist"
sys.path.insert(0, str(DIST.parent))
import observer_accord
sys.path.pop(0)
TMUX = ["tmux", "-L", "mcfx-lab"]
RCON = ("127.0.0.1", 25568)
CONTROLS = Path(__file__).resolve().with_name("controls")
VIEWS = {"front": (0, -55.4, 8), "side": (-14, -55.4, 0),
         "far": (0, -55.4, 24), "wide": (0, -53, 16), "top": (0, -39, 0),
         "detail": (0, -55, 6), "outside": (0, -55.4, 32)}


def pack_info(path, scene=None):
    with zipfile.ZipFile(path) as z:
        names = z.namelist()
        if len(names) != len(set(names)) or sum(i.file_size for i in z.infolist()) > 512 << 20:
            raise ValueError("包包含重复条目或解压超过 512 MiB")
        m = json.loads(z.read("mcfx-manifest.json"))
        fmt = versions.profile(VERSION)["data_format"]
        if (m["minecraft_version"] != VERSION or m["pack_format"] != fmt
                or json.loads(z.read("pack.mcmeta"))["pack"]["pack_format"] != fmt
                or m["generator"] != "mcfx/baked-v1"):
            raise ValueError("仅支持当前版本的 MCFX Baked 包")
        if set(names) != set(m["outputs"]) | {"mcfx-manifest.json"}:
            raise ValueError("ZIP 与清单文件列表不符")
        for name, digest in m["outputs"].items():
            if hashlib.sha256(z.read(name)).hexdigest() != digest:
                raise ValueError(f"清单校验失败：{name}")
        source = None
        if m["backend"] == "lab-resident":
            entries = [s for s in m["members"] if not scene or s["id"] == scene]
            if len(entries) != 1:
                raise ValueError("临时常驻包需指定唯一作品 ID")
            source = entries[0]["sourceSha256"]
            if not re.fullmatch(r"[a-f0-9]{64}", source):
                raise ValueError("常驻包源校验值无效")
            m = dict(entries[0], backend="baked")
        if m["backend"] == "scene-bundle":
            entries = [s for s in m["scenes"] if not scene or s["id"] == scene]
            if len(entries) != 1:
                raise ValueError("请用 --scene 选择唯一的发布场景")
            item = entries[0]
            key, score = item["id"], item["scoreboard"]
            fn = f"{m['namespace']}:mcfx/scenes/{key}/spawn"
            if item["spawn"] != f"/function {fn}":
                raise ValueError("发布入口不一致")
        elif m["backend"] in ("scene", "baked"):
            key, score = m["id"], m["namespace"]
            fn = score + ":spawn"
            if scene and key != scene:
                raise ValueError("场景 ID 不匹配")
        else:
            raise ValueError("请使用独立效果、独立场景或按场景发布的 ZIP")
        if not all(re.fullmatch(r"[a-z0-9_.-]+", s) for s in (key, score, m["namespace"])):
            raise ValueError("无效入口")
        if "data/" + fn.replace(":", "/function/") + ".mcfunction" not in names:
            raise ValueError("包缺少 spawn")
        stats = item if m["backend"] == "scene-bundle" else m.get("stats", {})
        costs = {k: stats[k] for k in ("particle_commands", "peak_sites", "peak_per_queue", "peak_per_tick")
                 if isinstance(stats.get(k), int)}
        info = dict(id=key, function=fn, score=score, duration=m.get("duration_ticks"), costs=costs,
                    loop=m.get("loop"), sha256=hashlib.sha256(path.read_bytes()).hexdigest())
        if source:
            info["sourceSha256"] = source
        arena = stats.get("battle")
        if isinstance(arena, dict) and arena.get("version") == 1:
            if (m["backend"] != "scene" or not re.fullmatch(r"[a-z0-9_]{1,9}", score)
                    or arena.get("mode") not in ("full", "static", "dynamic")
                    or type(stats.get("instances")) is not int or not 1 <= stats["instances"] <= 32):
                raise ValueError("无效的并发战斗配置")
            info["battle"] = dict(mode=arena["mode"], instances=stats["instances"])
            if arena.get("trial") is True:
                info["trial"] = True
            if arena.get("melee") is True:
                info["melee"] = True
                if arena.get("guides") is True:
                    info["guides"] = True
            if "accord" in arena:
                observer_accord.configure(info, arena["accord"])
            if arena.get("flight") is True:
                rounds = arena.get("rounds")
                if type(rounds) is not int or not 1 <= rounds <= 80:
                    raise ValueError("飞行批次数无效")
                info["battle"].update(flight=True, rounds=rounds)
                if arena.get("skill") is True:
                    info["battle"]["skill"] = True
                    if arena.get("areas") is True:
                        codes = arena.get("decisions")
                        if (not isinstance(codes, list) or len(codes) > 4096 or
                                any(type(v) is not int or not 0 <= v < 2300*49152 for v in codes)):
                            raise ValueError("无效的区域判定预演记录")
                        info["battle"]["areas"] = True
                        info["predicted"] = sorted(codes)
                if arena.get("chain") is True:
                    info["battle"]["chain"] = True
            if arena.get("anchors") is True:
                info["battle"]["anchors"] = True
            if arena.get("guard") is True:
                info["battle"]["guard"] = True
        return info


def running():
    # start() prepares files before creating a session. An inaccessible socket
    # must not be interpreted as permission to reinitialize a running lab.
    # The last session can exit between connecting and reading has-session.
    # Require a fresh, conclusive response before considering the lab stopped.
    for attempt in range(2):
        result = subprocess.run([*TMUX, "has-session", "-t", "=lab"],
                                capture_output=True, text=True, env=dict(os.environ, LC_ALL="C"))
        if attempt or result.returncode == 0 or result.stderr.strip() not in (
                "server exited unexpectedly", "no current target"):
            break
        time.sleep(.2)
    if result.returncode == 0:
        return True
    error = result.stderr.strip()
    if (error.startswith(("no server running on ", "can't find session: ")) or
            (error.startswith("error connecting to ") and
             error.endswith((" (No such file or directory)", " (Connection refused)")))):
        return False
    raise RuntimeError(f"无法确认专用实验服的 tmux 会话状态，已跳过启动与文件初始化。{error}")


def stop():
    if not running():
        return "已停止"
    reply = command("stop")
    for _ in range(150):
        if not running():
            return reply
        time.sleep(.2)
    raise RuntimeError(f"等待存档超时，请检查 {LOG}")


def command(line):
    # One short request per connection. Never expose arbitrary commands via MCP.
    def send(seq, kind, body):
        payload = struct.pack("<ii", seq, kind) + body.encode() + b"\0\0"
        conn.sendall(struct.pack("<i", len(payload)) + payload)
        size = stream.read(4)
        if len(size) != 4:
            raise RuntimeError("RCON 未响应")
        length, = struct.unpack("<i", size)
        if not 10 <= length <= 65536:
            raise RuntimeError("RCON 报文长度异常")
        reply = stream.read(length)
        if len(reply) != length or struct.unpack_from("<i", reply)[0] != seq:
            raise RuntimeError("RCON 身份或请求 ID 错误")
        return reply[8:-2].decode()
    with socket.create_connection(RCON, timeout=15) as conn, conn.makefile("rb") as stream:
        # A large pack can stall the server thread during reload. Wait for
        # that one request instead of racing it with a rollback reload.
        if line == "reload" or line == "datapack list enabled":
            conn.settimeout(180)
        send(1, 3, (ROOT / "secret").read_text())
        return send(2, 2, line)


def wait_log(offset, pattern, timeout=180):
    end = time.monotonic() + timeout
    with LOG.open("rb") as f:
        f.seek(offset)
        while time.monotonic() < end:
            line = f.readline()
            if not line:
                if not running():
                    break
                time.sleep(0.15)
                continue
            if re.search(rb"Failed to (load|parse)|Couldn't (load|parse)|Unknown function|/ERROR\]|Reload failed|OutOfMemoryError", line):
                raise RuntimeError(line.decode(errors="replace").strip() + f" ({LOG})")
            if re.search(pattern, line):
                return
    raise RuntimeError(f"服务端未就绪，检查 {LOG}")


# Opt-in experiment treatments. Never rewrite global Java options.
JVM_PRESETS = {
    "default": ("-Xms512M", "-Xmx3072M"),
    "lean": ("-Xms384M", "-Xmx1280M", "-XX:+UseG1GC", "-XX:MinHeapFreeRatio=20", "-XX:MaxHeapFreeRatio=40"),
    "defer": ("-Xms512M", "-Xmx3072M", "-XX:-ClassUnloadingWithConcurrentMark"),
    "warm": ("-Xms1536M", "-Xmx3072M"),
    "fixed": ("-Xms3072M", "-Xmx3072M"),
    "latency": ("-Xms512M", "-Xmx3072M", "-XX:+UseG1GC", "-XX:MaxGCPauseMillis=40"),
    "pretouch": ("-Xms3072M", "-Xmx3072M", "-XX:+UseG1GC", "-XX:+AlwaysPreTouch"),
    "generational": ("-Xms512M", "-Xmx3072M", "-XX:+UseZGC", "-XX:+ZGenerational"),
    "gen-warm": ("-Xms1536M", "-Xmx3072M", "-XX:+UseZGC", "-XX:+ZGenerational"),
    "gen-fixed": ("-Xms3072M", "-Xmx3072M", "-XX:+UseZGC", "-XX:+ZGenerational"),
    "gen-pretouch": ("-Xms3072M", "-Xmx3072M", "-XX:+UseZGC", "-XX:+ZGenerational", "-XX:+AlwaysPreTouch"),
    "zgc": ("-Xms3072M", "-Xmx3072M", "-XX:+UseZGC"),
}


def ensure_owner():
    """Refuse to talk to another instance sharing these local ports."""
    if running():
        directory = subprocess.check_output(
            [*TMUX, "display-message", "-p", "-t", "lab", "#{pane_current_path}"],
            text=True, timeout=3).strip()
        if not directory or Path(directory).resolve(strict=True) != ROOT:
            raise RuntimeError("专用服在其他目录运行，请先用启动时的 MCFX_PREVIEW 设置查询或停止")


def fresh_world(source, scene=None):
    """Copy the stage once without exposing installed packs to the preview JVM."""
    if ROOT == HOME_LAB or running() or ROOT.is_symlink():
        raise RuntimeError("需要已停机的独立预览目录")
    world = HOME_LAB / "world"
    if not (world/"level.dat").is_file() or world.is_symlink():
        raise RuntimeError("尚无可复制的本机实验场地")
    if (ROOT/"world").exists() or (ROOT/"world").is_symlink():
        raise RuntimeError("已有预览场地，请直接启动，不覆盖现有存档")
    info = pack_info(source, scene)
    if any(f.is_symlink() for f in world.rglob("*")):
        raise ValueError("场地含符号链接，拒绝复制")
    with tempfile.TemporaryDirectory(dir=ROOT) as td:
        copy = Path(td)/"world"
        shutil.copytree(world, copy, ignore=shutil.ignore_patterns("datapacks", "session.lock"))
        (copy/"datapacks").mkdir()
        pack = copy/"datapacks/mcfx.zip"
        shutil.copyfile(source, pack)
        if pack_info(pack, scene) != info:
            raise ValueError("预览包在复制期间发生变化")
        copy.rename(ROOT/"world")
    if (HOME_LAB/"lighting").is_file():
        (ROOT/"lighting").write_text((HOME_LAB/"lighting").read_text())
    (ROOT/"selection.json").write_text(json.dumps(info))
    return info


def start(*, jvm=None):
    if jvm is not None and jvm not in JVM_PRESETS:
        raise ValueError("未知实验服内存配置")
    if running():
        if jvm is not None:
            raise RuntimeError("已启动的实验服不能热切换 JVM 参数，请先正常停服")
        return
    profile = versions.profile(VERSION)
    jar = TOOLS / ".research" / profile["server_jar"]
    if hashlib.sha1(jar.read_bytes()).hexdigest() != profile["server_url"].split("/")[-2]:
        raise ValueError("官方服务端 SHA-1 不匹配")
    if VERSION != "1.21.8":
        raise ValueError("当前调试服和控制包仅支持 1.21.8")
    if not PACK.exists():
        if ROOT == PREVIEW:
            raise RuntimeError("尚未建立预览场地，请先在 MCFX_PREVIEW=1 下 start 作品.zip --fresh")
        seed = DIST / f"ring-{VERSION}.zip"
        pack_info(seed)
        PACK.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(seed, PACK)
    shutil.copytree(CONTROLS, PACK.parent / "mcfx_lab", dirs_exist_ok=True)
    secret = ROOT / "secret"
    if not secret.exists():
        secret.write_text(secrets.token_hex(24))
    settings = {"biome": "minecraft:plains", "layers": [
        {"block": "minecraft:bedrock", "height": 1}, {"block": "minecraft:dirt", "height": 2},
        {"block": "minecraft:grass_block", "height": 1}]}
    props = {"server-ip": "127.0.0.1", "server-port": ADDRESS.split(":")[1], "online-mode": "false",
             "enforce-secure-profile": "false", "enable-rcon": "true", "rcon.port": RCON[1],
             "rcon.password": secret.read_text(), "broadcast-rcon-to-ops": "false",
             "max-players": 6, "gamemode": "spectator", "difficulty": "peaceful",
             "view-distance": 7, "simulation-distance": 5, "level-type": "minecraft:flat",
             "generator-settings": json.dumps(settings, separators=(",", ":")), "level-seed": 1,
             "generate-structures": "false", "motd": "MoteScore Particle Lab " + VERSION,
             "pause-when-empty-seconds": 0, "spawn-protection": 0}
    (ROOT / "server.properties").write_text("".join(f"{k}={v}\n" for k,v in props.items()))
    (ROOT / "eula.txt").write_text("eula=true\n")
    LOG.write_bytes(b"")
    args = ["java", *JVM_PRESETS[jvm or "default"], "-jar", str(jar), "--nogui"]
    if os.getenv("MCFX_TIMING") == "1":
        args[1:1] = clocktrace.jvm_options(ROOT, jar)
    subprocess.run([*TMUX, "new-session", "-d", "-s", "lab", "-c", str(ROOT),
                    "exec " + shlex.join(args) + " >console.log 2>&1"], check=True)
    wait_log(0, rb"Done \(")
    for _ in range(60):
        try:
            command("list")
            break
        except OSError:
            time.sleep(.2)
    check_enabled()
    # The immutable copy was installed before the server process existed.
    # Its first control refresh can reuse the files if they still match.
    if ROOT != HOME_LAB:
        receipt = control_witness()
        if receipt:
            (ROOT/"loaded-controls.json").write_text(json.dumps(receipt))
    for cmd in ("gamerule doDaylightCycle false", "gamerule doWeatherCycle false",
                "gamerule doMobSpawning false", "gamerule sendCommandFeedback false",
                "time set midnight" if stage(None) == "night" else "time set noon",
                "weather clear", "forceload add 0 0",
                "setworldspawn 0 -54 10 180", "gamerule spawnRadius 0"):
        command(cmd)
    clear()


def check_enabled():
    # A slow reload can leave one incomplete reply. Repeat the read only,
    # never repeat a spawn, measurement or file replacement on a timer.
    for delay in (0, 0.5, 1.0, 2.0):
        if delay:
            time.sleep(delay)
        packs = command("datapack list enabled")
        if all(k in packs for k in ("file/mcfx.zip", "file/mcfx_lab")):
            return
    raise RuntimeError("调试服缺少效果包或控制包，四次查询均未确认两个包已启用")


def clear():
    return command("kill @e[type=minecraft:marker,tag=mcfx_review]")


def reload_pack():
    offset = LOG.stat().st_size
    command("reload")
    wait_log(offset, rb"Loaded [0-9]+ advancements")
    check_enabled()


def control_witness():
    """Identify the current dedicated JVM and every installed control file."""
    try:
        pid = subprocess.check_output([*TMUX, "display-message", "-p", "-t", "lab", "#{pane_pid}"],
                                      text=True, timeout=3).strip()
        if not pid.isdigit():
            return None
        proc = Path("/proc") / pid
        cmd = (proc / "cmdline").read_bytes().decode().split("\0")
        if ((proc / "cwd").resolve(strict=True) != ROOT or "-jar" not in cmd
                or "--nogui" not in cmd or (proc/"comm").read_text().strip() != "java"):
            return None
        # A restart, even after a reboot or PID reuse, invalidates the witness.
        start = (proc / "stat").read_text().rsplit(")", 1)[1].split()[19]
        boot = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
        target = PACK.parent / "mcfx_lab"
        files = {}
        for p in target.rglob("*"):
            if p.is_symlink():
                return None
            if p.is_file():
                rel = p.relative_to(target).as_posix()
                data = p.read_bytes()
                if (CONTROLS / rel).read_bytes() != data:
                    return None
                files[rel] = [hashlib.sha256(data).hexdigest(), p.stat().st_ctime_ns]
        if set(files) != {p.relative_to(CONTROLS).as_posix() for p in CONTROLS.rglob("*") if p.is_file()}:
            return None
        return dict(pid=pid, boot=boot, start=start, files=files) if files else None
    except (OSError, subprocess.SubprocessError, UnicodeError, IndexError):
        return None


def refresh_controls(*, force=False):
    """A failed or uncertain load never qualifies for reuse."""
    stamp = ROOT / "loaded-controls.json"
    if not force and stamp.is_file():
        try:
            saved = json.loads(stamp.read_bytes())
            if saved and saved == control_witness():
                return False
        except (OSError, ValueError):
            pass
    stamp.unlink(missing_ok=True)
    shutil.copytree(CONTROLS, PACK.parent / "mcfx_lab", dirs_exist_ok=True)
    before = control_witness()
    reload_pack()
    if before and before == control_witness():
        stamp.write_text(json.dumps(before))
    return True


def deploy(path, scene=None, *, force=False, receipt=None):
    staged = ROOT / "candidate.zip"
    shutil.copyfile(path, staged)
    info = pack_info(staged, scene)
    changed = not PACK.exists() or PACK.read_bytes() != staged.read_bytes()
    was_running = running() if receipt is not None else None
    start()

    def finish(reload_started=None):
        if receipt is not None:
            complete = time.monotonic_ns()
            receipt.update(startedServer=not was_running, sha256=info["sha256"],
                           changed=changed, force=force, reloaded=reload_started is not None,
                           readyNs=complete, reloadStartNs=reload_started,
                           reloadMs=round((complete-reload_started)/1e6, 3) if reload_started else None)
        return info

    if not changed:
        if not force:
            check_enabled()
            return finish()
        clear()
        begin = time.monotonic_ns()
        reload_pack()
        return finish(begin)
    clear()
    backup = ROOT / "previous.zip"
    shutil.copyfile(PACK, backup)
    staged.replace(PACK)
    begin = time.monotonic_ns()
    try:
        reload_pack()
    except Exception:
        backup.replace(PACK)
        reload_pack()
        raise
    return finish(begin)


def compile_scene(project, scene, out):
    args = [sys.executable, str(TOOLS / "mc.py"), "engine", "publish", "--project",
            str(project.resolve()), "--scene", scene, "--out", str(out)]
    report = json.loads(subprocess.check_output(args))
    if not report.get("checked") or Path(report["output"]) != out:
        raise RuntimeError("MCFX 未确认发布结果")


def publish(project, scene):
    with tempfile.TemporaryDirectory(dir=ROOT) as work:
        out = Path(work) / "review.zip"
        compile_scene(project, scene, out)
        return deploy(out, scene)


def stage(lighting):
    # A dark, open-air backdrop keeps skylight on dust without night vision.
    # Change only our lab's grass surface and empty air, never another save.
    if lighting:
        command("time set " + ("midnight" if lighting == "night" else "noon"))
        studio = lighting == "studio"
        floor = "black_concrete replace grass_block" if studio else "grass_block replace black_concrete"
        wall = "black_concrete replace air" if studio else "air replace black_concrete"
        for area, spec in [("-48 -61 -32 48 -61 40", floor),
                           ("-48 -60 -32 48 8 -32", wall),
                           ("32 -60 -31 32 8 40", wall),
                           ("-32 -60 -31 -32 8 40", wall),
                           ("-31 -60 40 31 8 40", wall)]:
            result = command(f"fill {area} {spec}")
            if "filled" not in result.lower() and "No blocks" not in result:
                raise RuntimeError(result)
        (ROOT / "lighting").write_text(lighting)
    return (ROOT / "lighting").read_text() if (ROOT / "lighting").exists() else "day"


def position(view, aim):
    x, y, z = VIEWS[view]
    yaw = -90 if x < 0 else 180
    pitch = math.degrees(math.atan2(y + 1.62 - (-57 + aim), math.hypot(x, z)))
    line = f"tp {PLAYER} {x:.1f} {y:.1f} {z:.1f} {yaw} {pitch:.3f}"
    command(f"gamemode spectator {PLAYER}")
    reply = command(line)
    if "Teleported" not in reply:
        raise RuntimeError(reply)
    return x,y,z


def select(info):
    # The control pack receives only validated resource and scoreboard names.
    values = json.dumps({"fn": info["function"], "score": info["score"]})
    command("data modify storage mcfx_lab:state active set value " + values)
    if info["function"] not in command("data get storage mcfx_lab:state active.fn"):
        raise RuntimeError("播放入口设置失败")
    (ROOT / "selection.json").write_text(json.dumps(info))


def current(scene=None):
    selection = ROOT / "selection.json"
    if not scene and selection.exists():
        last = json.loads(selection.read_text())
        if last["sha256"] == hashlib.sha256(PACK.read_bytes()).hexdigest():
            scene = last["id"]
    return pack_info(PACK, scene)


def play(info):
    result = command("function mcfx_lab:play with storage mcfx_lab:state active")
    match = re.search(r"returned ([1-9]\d*)", result)
    if not match:
        raise RuntimeError("播放失败 " + result)
    if info["loop"] and "mcfx_review" not in command("tag @e[type=minecraft:marker,tag=mcfx_review,limit=1] list"):
        raise RuntimeError("未发现循环实例 " + result)
    return result
