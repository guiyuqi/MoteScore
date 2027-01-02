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
MIB = 1024**2
MIN_MIB = 512
WARN_MIB = 2048
PRIVATE = "motescore-targets"
OWNER = ".mcfx-build-cache"
STAMP = b"MoteScore Cargo targets v1\n"
PROTECTED = {"project.json", "pack.mcmeta", ".git", "level.dat", "mcfx-manifest.json", "profile.zip", OWNER}


def _safe(path):
    if path.resolve() != path or path.is_symlink() or getattr(path, "is_junction", lambda: False)():
        raise ValueError(f"缓存路径不能是链接 {path}")


def target_root(default):
    """Only the two Cargo targets move. Never treat a caller's directory as disposable."""
    _safe(default)
    parent = os.environ.get("MCFX_BUILD_CACHE")
    if not parent:
        return default
    parent = Path(parent)
    if not parent.is_absolute() or ".." in parent.parts:
        raise ValueError("MCFX_BUILD_CACHE 需要绝对路径")
    directory = parent / PRIVATE
    if any(directory.is_relative_to(default / name.split("/")[0]) for name in PROFILES):
        raise ValueError("新缓存不能位于旧 Cargo 目标目录内部")
    _safe(parent)
    _safe(directory)
    if directory.exists():
        owner = directory / OWNER
        _safe(owner)
        if (directory.is_mount() or not owner.is_file() or owner.stat().st_size != len(STAMP)
                or owner.read_bytes() != STAMP):
            raise ValueError(f"构建缓存归属不明，请保留原目录并更换 MCFX_BUILD_CACHE {directory}")
    return directory


def budget_mib():
    text = os.environ.get("MCFX_CACHE_BUDGET_MIB", "2048")
    if not text.isascii() or not text.isdigit() or len(text) > 9:
        raise ValueError("MCFX_CACHE_BUDGET_MIB 需要非负整数 MiB")
    return int(text)


def _volumes(folder, cache):
    """Measure the host separately, even when the Linux filesystem is virtual."""
    paths = [Path(folder)]
    if os.environ.get("WSL_DISTRO_NAME"):
        host = Path("/mnt/c")
        if host.is_mount():
            paths.append(host)
        else:
            print("未挂载 /mnt/c，无法确认 Windows C 盘可用空间。")
    if cache is not None:
        paths.append(target_root(cache))
    for path in dict.fromkeys(paths):
        probe = path
        while not probe.exists() and probe != probe.parent:
            probe = probe.parent
        yield path, shutil.disk_usage(probe).free // MIB


def check_space(folder, minimum_mib, *, cache=None):
    for path, free in _volumes(folder, cache):
        if free < minimum_mib:
            raise OSError(f"{path} 可用 {free} MiB，构建预计需要至少 {minimum_mib} MiB。"
                          "可用 mc.py engine cache status 和 archives status 检查占用")
        if free < WARN_MIB:
            print(f"低磁盘空间　{path} 可用 {free} MiB。可用 mc.py engine cache status 检查。")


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


@contextmanager
def building(root):
    check_space(root, MIN_MIB, cache=root)
    root.mkdir(exist_ok=True)
    # Observer always uses the original lock, even if Rust writes to another disk.
    with ExitStack() as locks:
        locks.enter_context(_lock(root / "mcfx-build.lock", False))
        directory = target_root(root)
        if directory != root:
            if not directory.exists():
                directory.mkdir(parents=True)
                with (directory / OWNER).open("xb") as owner:
                    owner.write(STAMP)
            locks.enter_context(_lock(directory / "mcfx-build.lock", False))
        yield


def _size(path, seen):
    if path.name in PROTECTED or path.name.endswith(".mcfx.json"):
        raise ValueError(f"缓存内出现工程或采集文件 {path}")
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
            if part != root and part.is_mount():
                raise ValueError(f"缓存包含挂载点 {part}")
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


def _oldest_profiles(plan, budget):
    """Keep each Cargo profile intact. Never delete just part of a dependency tree."""
    remaining, selected = sum(plan.values()), {}
    profiles = {p.parent for p in plan}
    def recency(directory):
        return max(p.stat().st_mtime_ns for p in plan if p.parent == directory), directory
    for profile in sorted(profiles, key=recency):
        if remaining < budget:
            break
        for p, n in plan.items():
            if p.parent == profile:
                selected[p] = n
                remaining -= n
    return selected


def manage(root, action="status", threshold=0):
    if action not in ("status", "clean", "trim"):
        raise ValueError("用法 mc.py engine cache [status|trim|clean]")
    default = root
    root = target_root(default)
    if action == "status":
        print(f"构建缓存　{root}　回收阈值 {budget_mib()} MiB")
        for path, free in _volumes(default, default):
            alert = "　空间不足" if free < MIN_MIB else "　空间偏低" if free < WARN_MIB else ""
            print(f"{path} 可用 {free} MiB{alert}")
    if not root.exists():
        print("尚未产生开发缓存")
        return 0
    with ExitStack() as locks:
        if action != "status":
            for directory in dict.fromkeys([default, root]):
                if directory.exists():
                    locks.enter_context(_lock(directory / "mcfx-build.lock", True))
            for name in PROFILES:
                directory = root / name
                _safe(directory)
                if directory.exists():
                    # Cargo versions use either one profile lock or separate
                    # artifact/build locks. Do not create obsolete lock files.
                    for filename in (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"):
                        marker = directory / filename
                        _safe(marker)
                        if marker.exists():
                            locks.enter_context(_lock(marker, True))
        plan = inventory(root)
        if action == "trim":
            plan = _oldest_profiles(plan, budget_mib()*MIB)
            if not plan:
                return 0
        size = sum(plan.values())
        if size < threshold:
            return 0
        for name in PROFILES:
            amount = sum(n for p,n in plan.items() if p.parent == root / name)
            print(f"{name:47} {amount/2**20:8.1f} MiB")
        if action != "status":
            for path in plan:
                _safe(path)
                if path.is_dir():
                    shutil.rmtree(path)
                else:
                    path.unlink()
        label = "可回收" if action == "status" else "已清理"
        print(f"{label}开发缓存约 {size/2**20:.1f} MiB。保留可执行文件、下载缓存、发行包与实机记录。")
        return size


def after_success(root, release=False):
    if os.environ.get("MCFX_KEEP_CACHE") == "1":
        return
    try:
        manage(root, "clean" if release else "trim")
    except (OSError, ValueError) as exc:
        print(f"构建已完成。缓存正在使用或校验未通过，跳过自动清理。{exc}")
