"""Resumable profile batches. A checkpoint covers a complete independent pass."""
import hashlib
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import sys
import tempfile

from PIL import Image
import client
import lab


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


@contextmanager
def staged(path):
    """Never replace a previous backup or checkpoint with a partial write."""
    file = tempfile.NamedTemporaryFile(dir=path.parent, delete=False)
    tmp = Path(file.name)
    try:
        with file:
            yield file
            file.flush()
            os.fsync(file.fileno())
        tmp.replace(path)
        fd = os.open(path.parent, os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)
    finally:
        tmp.unlink(missing_ok=True)


def save(path, data):
    with staged(path) as stream:
        stream.write(json.dumps(data, ensure_ascii=False, indent=2).encode())


def snapshot(source, target, digest):
    """Confirm and flush the ZIP before arming the recovery marker."""
    with staged(target) as stream, source.open("rb") as old:
        shutil.copyfileobj(old, stream)
        stream.seek(0)
        if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
            raise ValueError("采集准备期间数据包发生变化，已保留旧备份")


def require_space(path, estimate=0):
    # WSL's dynamic ext4 disk and the Windows volume hosting it have
    # independent free-space counters. Never assume free guest space suffices.
    mib = 1024 * 1024
    checks = [(path, 512 * mib)]
    host = Path("/mnt/c")
    if host.is_mount():
        checks.append((host, 2 * 1024 * mib))
    for disk, reserve in checks:
        free = shutil.disk_usage(disk).free
        if free < reserve + estimate:
            raise RuntimeError(f"{disk} 可用 {free // mib} MiB，采集与安全余量预计需 "
                               f"{(reserve + estimate) // mib} MiB。腾出空间后可续测")


def local_root(path):
    base = lab.ROOT / "profiles"
    root = path.absolute()
    if (root.resolve() != root or root.parent != base or not root.is_dir()
            or not re.fullmatch(r"\d{8}-\d{6}-\d{6}", root.name)):
        raise ValueError("续测仅接受本机 Observer 输出的 profiles 批次目录")
    for file in root.rglob("*"):
        if file.is_symlink() or not (file.is_dir() or file.is_file()):
            raise ValueError("批次目录含链接或特殊文件，不能续写")
    return root


def initialize(root, plan, builds, quiet, compact=False):
    root.mkdir(parents=True)
    require_space(root, sum(p.stat().st_size for p, _ in builds))
    save(root / "plan.json", plan)
    for key, (path, info) in zip("ABC", builds):
        snapshot(path, root / (key + ".zip"), info["sha256"])
    save(root / "checkpoint.json", dict(schema=1, plan=sha(root / "plan.json"),
                                        timing=os.getenv("MCFX_TIMING") == "1",
                                        avoid_save=os.getenv("MCFX_AVOID_SAVE") == "1",
                                        quiet=quiet, compact=compact, passes={}))


def load(root):
    from sampling import schedule, duration
    state = json.loads((root / "checkpoint.json").read_bytes())
    if state["schema"] != 1 or state["plan"] != sha(root / "plan.json"):
        raise ValueError("采集计划已变化，不能沿用旧记录")
    plan = json.loads((root / "plan.json").read_bytes())
    views = plan["views"]
    if (plan["date"] != root.name or plan["version"] != client.VERSION
            or not 1 <= len(plan["packs"]) <= 3 or not views or len(set(views)) != len(views)
            or not set(views) <= lab.VIEWS.keys() or not -64 <= plan["aim"] <= 128
            or plan["lighting"] not in ("day", "studio", "night")
            or type(plan["runs"]) is not int or not 0 <= plan["runs"] <= 10):
        raise ValueError("采集计划中的版本、机位、轮数或场景无效")
    builds = []
    for key, pack in zip("ABC", plan["packs"]):
        path = root / (key + ".zip")
        info = lab.pack_info(path, pack["id"])
        info["duration"] = duration(path, info)
        if pack.get("calibrate"):
            info["calibrate"] = True
        # JSON normalizes tuples in battle metadata.
        if json.loads(json.dumps(info)) != pack:
            raise ValueError(f"{key} 与原采集数据包或版本不一致")
        builds.append((path, info))
    tail = plan["length"] - max(info["duration"] for _, info in builds)
    if schedule(plan["packs"], ",".join(map(str, plan["shots"])), tail) != (plan["length"], plan["shots"]):
        raise ValueError("采集长度或截图时刻无效")
    return state, plan, builds


def phases(plan):
    for i in range(plan["runs"] + 1):
        for key in "ABC"[:len(plan["packs"])]:
            for view in plan["views"]:
                yield f"{key}/{view}/" + (f"live-{i}" if i else "exact")


def inspect(root, plan, name, timing):
    from telemetry import read_run
    folder = root / name
    key, view, phase = name.split("/")
    pack = plan["packs"]["ABC".index(key)]
    shots = plan["shots"] if phase == "exact" else []
    raw = read_run(folder, "exact" if shots else "live", plan["length"], shots,
                   bool(shots and pack.get("calibrate")))
    if plan.get("delivery") and phase != "exact":
        from transport_report import delivery
        receipt = delivery(raw["fences"])
        if (not receipt or receipt["missingTicks"] or receipt["serverMs"] is None
                or receipt["clientMs"] is None or receipt != raw.get("delivery")):
            raise ValueError("投递测量没有逐刻完整覆盖")
    if timing and any(f.get("queueMs", -1) < 0 or "serverMs" not in f for f in raw["fences"]):
        raise ValueError("双端计时不完整")
    camera = json.loads((folder / "camera.json").read_bytes())
    if (camera["name"] != client.PLAYER or camera["dimension"] != "minecraft:overworld" or
            any(abs(camera[k] - target) > .1 for k, target in zip("xyz", lab.VIEWS[view]))):
        raise ValueError("采样机位不符")
    files = ["raw.json", "camera.json"]
    for tick in shots:
        filename = f"{tick:04}.png"
        with Image.open(folder / filename) as image:
            if image.format != "PNG" or image.size != (raw["width"], raw["height"]):
                raise ValueError("截图尺寸或格式与实测不符")
            image.verify()
        files.append(filename)
    return dict(files={n: sha(folder / n) for n in files},
                settings={k: raw[k] for k in ("width", "height", "maxFps", "particles", "vsync")})


class Progress:
    def __init__(self, root, state, plan):
        self.root, self.state, self.plan = root, state, plan
        self.done = set()
        self.todo = set(phases(plan))
        for name in self.todo & state["passes"].keys():
            try:
                evidence = inspect(root, plan, name, state["timing"])
                if evidence != state["passes"][name] or evidence["settings"] != state["settings"]:
                    raise ValueError("采集文件摘要不符")
            except (OSError, SyntaxError, KeyError, TypeError, ValueError) as exc:
                print(f"需完整重拍 {name} · {exc}", file=sys.stderr, flush=True)
            else:
                self.done.add(name)
        self.todo -= self.done
        self.reused = len(self.done)

    def summary(self):
        return dict(directory=str(self.root), verified=len(self.done), reused=self.reused,
                    pending=sorted(self.todo), needsRollback=(self.root / "active.json").exists())

    def reserve(self):
        shots = len(self.plan["shots"])
        count = sum(n.endswith("exact") for n in self.todo)
        # Allow 1 MiB per new capture, plus the HTML and ZIP copies. Recheck
        # before every launch and size the final report from the actual files.
        images = sum(f.stat().st_size for f in self.root.glob("[ABC]/*/exact/*.png"))
        require_space(self.root, 3 * (images + count * shots * 2**20) + len(self.todo) * 2**21)

    def prepare(self, folder):
        self.reserve()
        if folder.exists():
            saved = self.root / "interrupted" / secrets.token_hex(8) / folder.relative_to(self.root)
            saved.parent.mkdir(parents=True)
            folder.rename(saved)
            print(f"保留不完整记录 {saved}", file=sys.stderr, flush=True)

    def complete(self, folder):
        name = folder.relative_to(self.root).as_posix()
        evidence = inspect(self.root, self.plan, name, self.state["timing"])
        if evidence["settings"] != self.state.setdefault("settings", evidence["settings"]):
            raise ValueError("分辨率或画质与原批次不同，请恢复设置后再续测")
        self.state["passes"][name] = evidence
        save(self.root / "checkpoint.json", self.state)
        self.done.add(name)
        self.todo.remove(name)


def restore(root, plan):
    """A hard shutdown can bypass session's finally. Never replace an unrelated deployment."""
    marker = root / "active.json"
    if not marker.exists():
        return
    entry = json.loads(marker.read_bytes())
    original = root / "original.zip"
    before = lab.pack_info(original, entry["id"])
    if before["sha256"] != entry["sha256"] or entry["lighting"] not in ("studio", "day", "night"):
        raise ValueError("原始部署备份已改变")
    known = {before["sha256"], *(p["sha256"] for p in plan["packs"])}
    if plan.get("deployment") == "resident":
        from residency import digest
        candidate = digest([(root/(k+".zip"), info) for k, info in zip("ABC", plan["packs"])])
        if candidate != plan.get("residentSha256"):
            raise ValueError("常驻包快照与部署计划不一致，拒绝覆盖")
        known.add(candidate)
    if sha(lab.PACK) not in known:
        raise ValueError("实验服已切换到其他数据包，拒绝覆盖")
    lab.start()
    from sampling import request
    try:
        request("abort", {})
    except RuntimeError:
        if client.PLAYER in lab.command("list"):
            raise
    lab.command("scoreboard players set #record mcfx_lab 0")
    lab.command("scoreboard players set #busy mcfx_lab 0")
    lab.clear()
    lab.select(lab.deploy(original, before["id"]))
    lab.stage(entry["lighting"])
    marker.unlink()
