"""Cache policy for MoteScore's two private Cargo targets.

Never call cargo clean on a caller-supplied path. Keep CLI/Studio binaries,
toolchains, registry, test worlds, profiles and deliverables separate.
"""
from contextlib import contextmanager, ExitStack
import os
from pathlib import Path
import shutil
import stat

SIGNATURE = b"Signature: 8a477f597d28d172789f06886806bc55"
PROFILES = ("particle-target/debug", "studio-test/debug", "particle-target/release",
            "particle-target/x86_64-pc-windows-gnu/release")
OBJECTS = ("build", "deps", ".fingerprint", "examples", "incremental")
FILES = ("libmcfx.d", "libmcfx.rlib", "mcfx.d", "mcfx-studio.d")


def _safe(path):
    if path.resolve() != path or path.is_symlink() or getattr(path, "is_junction", lambda: False)():
        raise ValueError(f"缓存路径不能是链接 {path}")


@contextmanager
def _lock(path, exclusive):
    _safe(path)
    with path.open("a+b") as fd:
        if os.name == "nt":
            import msvcrt
            fd.seek(0)
            msvcrt.locking(fd.fileno(), msvcrt.LK_NBLCK if exclusive else msvcrt.LK_NBRLCK, 1)
        else:
            import fcntl
            fcntl.flock(fd, (fcntl.LOCK_EX if exclusive else fcntl.LOCK_SH) | fcntl.LOCK_NB)
        yield


def building(root):
    _safe(root)
    root.mkdir(exist_ok=True)
    return _lock(root / "mcfx-build.lock", False)


def _size(path, seen):
    info = path.lstat()
    if stat.S_ISDIR(info.st_mode) and not path.is_mount() and not getattr(path, "is_junction", lambda: False)():
        return sum(_size(entry, seen) for entry in path.iterdir())
    if not stat.S_ISREG(info.st_mode):
        raise ValueError(f"缓存包含链接、挂载点或特殊文件 {path}")
    key = (info.st_dev, info.st_ino)
    if key in seen:
        return 0
    seen.add(key)
    return getattr(info, "st_blocks", (info.st_size + 511)//512)*512


def inventory(root):
    """Validate the entire plan before deleting the first entry."""
    _safe(root)
    # Cargo hard-links final executables into deps. Keeping an executable
    # means those blocks will still be allocated after its alias disappears.
    seen = set()
    for name in PROFILES:
        directory = root / name
        _safe(directory)
        if directory.exists():
            for p in directory.iterdir():
                if p.name not in FILES:
                    info = p.lstat()
                    if stat.S_ISREG(info.st_mode):
                        seen.add((info.st_dev, info.st_ino))
    plan = {}
    for name in PROFILES:
        profile = root / name
        for part in (profile.parent.parent, profile.parent, profile):
            _safe(part)
        if not profile.exists():
            continue
        tag = root / name.split("/")[0] / "CACHEDIR.TAG"
        _safe(tag)
        if not tag.is_file() or not tag.read_bytes().startswith(SIGNATURE):
            raise ValueError(f"缺少 Cargo 缓存签名 {tag}")
        for item in (*OBJECTS, *FILES):
            path = profile / item
            _safe(path)
            if not path.exists():
                continue
            if path.is_dir() != (item in OBJECTS):
                raise ValueError(f"意外的缓存类型 {path}")
            plan[path] = _size(path, seen)
    return plan


def manage(root, action="status", threshold=0):
    if action not in ("status", "clean"):
        raise ValueError("用法 mc.py engine cache [status|clean]")
    if not root.exists():
        print("尚未产生开发缓存")
        return 0
    _safe(root)
    with ExitStack() as locks:
        if action == "clean":
            locks.enter_context(_lock(root / "mcfx-build.lock", True))
            for name in PROFILES:
                directory = root / name
                _safe(directory)
                if directory.exists():
                    # Cargo versions use either one profile lock or separate
                    # artifact/build locks. Do not create obsolete lock files.
                    for filename in (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"):
                        marker = directory / filename
                        if marker.exists():
                            locks.enter_context(_lock(marker, True))
        plan = inventory(root)
        size = sum(plan.values())
        if size < threshold:
            return 0
        for name in PROFILES:
            amount = sum(n for p,n in plan.items() if p.parent == root / name)
            print(f"{name:47} {amount/2**20:8.1f} MiB")
        if action == "clean":
            for path in plan:
                _safe(path)
                if path.is_dir():
                    shutil.rmtree(path)
                else:
                    path.unlink()
        label = "已清理" if action=="clean" else "可回收"
        print(f"{label}开发缓存约 {size/2**20:.1f} MiB。保留可执行文件、下载缓存、发行包与实机记录。")
        return size


def after_success(root, release=False):
    if os.environ.get("MCFX_KEEP_CACHE") == "1":
        return
    try:
        manage(root, "clean", 0 if release else 2*1024**3)
    except (OSError, ValueError) as exc:
        print(f"构建已完成。缓存正在使用或校验未通过，跳过自动清理。{exc}")
