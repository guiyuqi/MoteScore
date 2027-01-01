"""Prepare a separate observer using the local HMCL installation, without account data."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import time
import uuid

TOOLS = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(TOOLS / "lib"))
import versions
import shaders

VERSION = versions.DEFAULT
CACHE = TOOLS / ".research" / f"observer-{VERSION}"
PLAYER = "MCFXObserver"
PORT = 38271
ADDRESS = "127.0.0.1:25567"
MOD = Path(__file__).with_name("mod")
JAR = MOD / "build/libs/mcfx-observer-0.3.0.jar"

def credentials():
    return shaders.cache_dir(CACHE) if shaders.active() else CACHE


def prepare_credentials():
    folder = credentials()
    folder.mkdir(parents=True, exist_ok=True, mode=0o700)
    token = folder / "mcfx-observer.token"
    config = folder / "mcinspector.json"
    if token.is_symlink() or config.is_symlink():
        raise ValueError("Observer 凭据文件不能使用符号链接")
    if not token.exists():
        token.write_text(secrets.token_hex(32))
    token.chmod(0o600)
    if not config.exists():
        config.write_text(json.dumps(dict(port=PORT, auth_token=secrets.token_hex(32),
                                          cursor_lock="never", packet_capture=False)))
    config.chmod(0o600)


def build_mod():
    env = os.environ.copy()
    env.setdefault("GRADLE_USER_HOME", str(TOOLS.parent / "pixel/.gradle-home"))
    subprocess.run(["gradle", "--offline", "--max-workers=3", "-p", str(MOD), "build"],
                   env=env, check=True, stdout=sys.stderr)
    return {"jar": str(JAR), "sha256": hashlib.sha256(JAR.read_bytes()).hexdigest()}


MODS = {
    "MC-Inspector-mc1.21.8-0.1.1.jar": (
        "https://github.com/Nano112/MC-Inspector/releases/download/v0.1.1/MC-Inspector-mc1.21.8-0.1.1.jar",
        "ad6e8bad48894e4f88d018049489be6bed021f2668d37366c5532d99552c5c01"),
    "fabric-language-kotlin-1.14.4+kotlin.2.5.0.jar": (
        "https://cdn.modrinth.com/data/Ha28R6CL/versions/5gm6MHc3/fabric-language-kotlin-1.14.4%2Bkotlin.2.5.0.jar",
        "abba59557a24f1a8d01d5d34106bea4ab3af5e20a3329ca09ec838247105eacdcadf8c6bbf8c94a7849623df6b28efab17dd6fbe3729a57c83af982db6e9aac7"),
    "fabric-api-0.136.1+1.21.8.jar": (
        "https://maven.fabricmc.net/net/fabricmc/fabric-api/fabric-api/0.136.1+1.21.8/fabric-api-0.136.1+1.21.8.jar",
        "24c2c9c7fa1f969982ddf142a5f17b356b88a5eb1cb1ece9c287a588f3451233"),
}


def prepare_mods():
    if VERSION != "1.21.8":
        raise ValueError("Observer 模组仅适用于 1.21.8")
    mods = CACHE / "mods"
    mods.mkdir(exist_ok=True, parents=True)
    entries = []
    for name, (url, digest) in MODS.items():
        path = mods / name
        if not path.exists():
            local = TOOLS.parent / "pixel/.mcserver/mods" / name
            if local.is_file():
                shutil.copyfile(local, path)
            else:
                tmp = path.with_suffix(".part")
                subprocess.run(["curl", "-fsSL", "--retry", "2", "--max-time", "120",
                                "-o", str(tmp), url], check=True)
                tmp.replace(path)
        data = path.read_bytes()
        if hashlib.new("sha512" if len(digest) == 128 else "sha256", data).hexdigest() != digest:
            raise ValueError(f"模组校验失败，拒绝启动：{path}")
        entries.append({"name": name, "hash": hashlib.sha256(data).hexdigest()})
    if not JAR.is_file():
        build_mod()
    name = "mcfx-observer.jar"
    shutil.copyfile(JAR, mods / name)
    entries.append({"name": name, "hash": hashlib.sha256(JAR.read_bytes()).hexdigest()})
    return entries


def launch(*, experiment=None):
    use_shaders = shaders.active()
    os.umask(0o077)
    root = Path(os.environ.get("MCFX_HMCL", "/mnt/c/hmcl/.minecraft"))
    instance = root / "versions" / f"{VERSION}-Fabric" / f"{VERSION}-Fabric"
    meta = json.loads(Path(str(instance)+".json").read_bytes())
    if meta["mainClass"] != "net.fabricmc.loader.impl.launch.knot.KnotClient" or not any(
            p["id"] == "game" and p["version"] == VERSION for p in meta["patches"]):
        raise ValueError("需要 HMCL 的 1.21.8 Fabric 实例")
    classpath = []
    seen = set()
    for lib in meta["libraries"]:
        if lib.get("rules") and not lib["name"].endswith(":natives-windows"):
            continue
        group, name, *tail = lib["name"].split(":")
        # HMCL lists Fabric overrides before vanilla (e.g. ASM).
        key = (group, name, *tail[1:])
        if key in seen:
            continue
        seen.add(key)
        jar = root / "libraries" / group.replace(".", "/") / name / tail[0] / ("-".join([name, *tail])+".jar")
        classpath.append(jar)
    classpath.append(Path(str(instance)+".jar"))
    for path in classpath:
        if not path.is_file() or not path.resolve().is_relative_to(root.resolve()):
            raise ValueError(f"缺少 HMCL 依赖或路径异常：{path}")
    winroot = subprocess.check_output(["wslpath", "-w", str(root)], text=True).strip()
    spec = dict(steady=os.getenv("MCFX_STEADY")=="1",version=VERSION, player=PLAYER, mods=prepare_mods(),
                uuid=str(uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{PLAYER}".encode()).digest(), version=3)),
                assets=winroot + r"\assets", index=meta["assetIndex"]["id"],
                classpath=[winroot + "\\" + str(p.relative_to(root)).replace("/", "\\") for p in classpath])
    if os.getenv("MCFX_TRANSPORT") == "1":
        spec["transport"] = True
    if shaders.isolated():
        if experiment is None:
            raise ValueError("隔离测试需要受控客户端")
        spec['isolated'] = True
        if os.getenv("MCFX_CLIENT_CLOCK") == "1":
            spec["clientClock"] = True
        if profile := os.getenv("MCFX_PACING"):
            from pacing import display
            spec["pacing"] = display(profile)
    if use_shaders:
        spec['shaders'] = shaders.prepare(CACHE, VERSION)
    if experiment is not None:
        spec["experiment"] = experiment
    CACHE.chmod(0o700)
    (CACHE / "launch.json").write_text(json.dumps(spec))
    prepare_credentials()
    (CACHE / "options.txt").write_text("""version:4440
onboardAccessibility:false
tutorialStep:none
pauseOnLostFocus:false
renderDistance:7
simulationDistance:5
maxFps:60
enableVsync:false
fullscreen:false
particles:0
fov:0.0
chatVisibility:2
soundCategory_master:0.0
""")
    def windows(path):
        return subprocess.check_output(["wslpath", "-w", str(path)], text=True).strip()
    # RemoteSigned treats the WSL UNC share as remote. Stage a local copy.
    source = windows(Path(__file__).resolve().with_suffix(".ps1")).replace("'", "''")
    cache = windows(CACHE).replace("'", "''")
    subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                    "$ErrorActionPreference='Stop'; "
                    "$dir=Join-Path $env:LOCALAPPDATA 'MCFX-Observer'; "
                    "New-Item -ItemType Directory -Force $dir | Out-Null; "
                    "$script=Join-Path $dir 'client.ps1'; "
                    f"Copy-Item -LiteralPath '{source}' -Destination $script; "
                    f"& $script -Source '{cache}'"], check=True, stdout=sys.stderr)


def ensure():
    try:
        inspector = Inspector()
    except (FileNotFoundError, ConnectionRefusedError):
        launch()
    except TimeoutError:
        # The port is bound while shaders compile. Do not start a second JVM.
        pass
    else:
        return wait_ready(inspector=inspector) if shaders.active() else inspector
    return wait_ready()


def wait_ready(timeout=100, *, inspector=None):
    use_shaders = shaders.active()
    end = time.monotonic() + (240 if use_shaders else timeout)
    while time.monotonic() < end:
        if inspector is None:
            time.sleep(1)
        try:
            if inspector is None:
                inspector = Inspector()
            state = inspector.state()
            if state["inWorld"] or state["screen"]:
                return inspector
        except (FileNotFoundError, ConnectionError, TimeoutError):
            pass
        except RuntimeError as exc:
            # Only initial shader compilation gets an extended render deadline.
            # Never suppress authentication, identity or VM errors.
            if not use_shaders or "render thread did not respond within" not in str(exc):
                raise
        inspector = None
    raise RuntimeError("客户端未就绪，查看 Windows 专属实例的 logs/latest.log")


def _window(restore):
    # Never target an arbitrary Minecraft process or take keyboard focus.
    script = r"""
$ErrorActionPreference='Stop'
$game = Join-Path $env:LOCALAPPDATA 'MCFX-Observer\1.21.8'
$p = Get-Process -Id ([int](Get-Content "$game\observer.pid"))
if ($p.ProcessName -ne 'javaw' -or $p.MainWindowTitle -notlike 'Minecraft*1.21.8*') { throw 'Unexpected observer PID' }
$h = $p.MainWindowHandle
Add-Type -Namespace MCFX -Name Window -MemberDefinition '
    [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h,int mode);
    [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);'
"""
    if restore:
        script += """
[void][MCFX.Window]::ShowWindowAsync($h,4)
Start-Sleep -Milliseconds 300
[void][MCFX.Window]::SetWindowPos($h,[IntPtr]1,0,0,0,0,19)
"""
    else:
        script += "[void][MCFX.Window]::ShowWindowAsync($h,7)"
    subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", shaders.directory(script)], check=True)


@contextmanager
def visible_observer():
    inspector = ensure()
    minimized = not inspector.state()["window"]["mouseWidth"]
    if minimized:
        _window(True)
    try:
        for _ in range(30):
            if inspector.state()["window"]["mouseWidth"]:
                break
            time.sleep(.1)
        else:
            raise RuntimeError("无法恢复观察窗口")
        yield
    finally:
        if minimized:
            _window(False)


class Inspector:
    """MC-Inspector v0.1.1 local MCP. Only use state, join and PNG capture."""
    def __init__(self):
        import http.client
        config = json.loads((credentials() / "mcinspector.json").read_bytes())
        self.connection = http.client.HTTPConnection("127.0.0.1", PORT, timeout=2)
        self.connection.connect()
        self.connection.sock.settimeout(15)
        self.headers = {"Authorization": "Bearer " + config["auth_token"],
                        "Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        self.seq = 0
        result = self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                         "clientInfo": {"name": "mcfx-lab", "version": "1.0"}})
        self.headers["MCP-Protocol-Version"] = result["protocolVersion"]
        self.rpc("notifications/initialized", {})
        names = {t["name"] for t in self.rpc("tools/list", {})["tools"]}
        if not {"get_state", "connect_server", "screenshot"} <= names:
            raise RuntimeError("MC-Inspector 缺少工具")

    def rpc(self, method, params):
        data = {"jsonrpc": "2.0", "method": method, "params": params}
        if not method.startswith("notifications/"):
            self.seq += 1
            data["id"] = self.seq
        self.connection.request("POST", "/mcp", json.dumps(data), self.headers)
        response = self.connection.getresponse()
        body = response.read()
        if response.status in (401, 403):
            raise RuntimeError("MC-Inspector 凭据不匹配，请检查 MCFX_SHADER 并正常关闭另一套 Observer 后再启动")
        if response.status not in (200, 202):
            raise RuntimeError(f"MC-Inspector HTTP {response.status}")
        if session := response.getheader("Mcp-Session-Id"):
            self.headers["Mcp-Session-Id"] = session
        if "id" not in data:
            return
        obj = json.loads(body)
        if "error" in obj or obj.get("id") != self.seq:
            raise RuntimeError(str(obj.get("error", "MCP id mismatch")))
        return obj["result"]

    def call(self, name, **args):
        result = self.rpc("tools/call", {"name": name, "arguments": args})
        if result.get("isError"):
            raise RuntimeError(str(result["content"])[:400])
        return result["content"]

    def state(self):
        s = json.loads(self.call("get_state")[0]["text"])
        if s.get("inWorld") and (s.get("singleplayer") or (s.get("server") or {}).get("address") != ADDRESS
                                 or s["player"]["name"] != PLAYER):
            raise RuntimeError("观察者身份或服务器不匹配，拒绝操作现有世界")
        return s

    def join(self):
        fresh = not self.state()["inWorld"]
        if fresh:
            self.call("connect_server", address=ADDRESS)
        end = time.monotonic() + 60
        while time.monotonic() < end:
            s = self.state()
            if s["inWorld"] and not s.get("screen"):
                # The offline chat warning is a HUD toast, absent from screen.
                if fresh:
                    time.sleep(12)
                return s
            time.sleep(.35)
        raise RuntimeError(f"进服超时：{s.get('screen')} {s.get('screenTitle')}")

    def screenshot(self):
        import base64
        import io
        from PIL import Image
        content = self.call("screenshot", scale=1.0)
        block = next((b for b in content if b["type"] == "image" and b["mimeType"] == "image/png"), None)
        if not block:
            raise RuntimeError("MC-Inspector 没有返回游戏 PNG")
        png = base64.b64decode(block["data"], validate=True)
        with Image.open(io.BytesIO(png), formats=["PNG"]) as im:
            im.verify()
        return png


if __name__ == "__main__":
    launch()
