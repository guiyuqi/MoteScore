"""Retire only versioned Studio installers in this tool's own dist directory."""
from pathlib import Path
import re
from zipfile import BadZipFile, ZipFile

STUDIO = re.compile(r"MCFX-Studio-(\d+)\.(\d+)\.(\d+)-windows-x64\.zip")
CONTENTS = {"mcfx.exe", "mcfx-studio.exe", "START-HERE.md"}


def packages(dist: Path):
    if dist.resolve() != dist or dist.is_symlink():
        raise ValueError("发行目录必须是本地实际路径")
    for path in dist.glob("MCFX-Studio-*.zip"):
        match = STUDIO.fullmatch(path.name)
        if not match or path.is_symlink() or not path.is_file():
            continue
        try:
            with ZipFile(path) as z:
                if not CONTENTS.issubset(z.namelist()):
                    continue
        except BadZipFile:
            continue
        yield tuple(map(int, match.groups())), path


def retire(dist: Path, current: Path | None = None, *, clean=False):
    """Retain newest valid version. A manual rebuild of an older version never
    retires a newer one. Explicit cleanup can pass the expected current path."""
    found = sorted(packages(dist))
    if not found:
        return 0
    latest, newest = found[-1]
    if current is not None and newest != current:
        return 0
    # The builder tests every member before installing current atomically.
    # A manual cleanup may instead see an interrupted or damaged copy. An
    # intact ZIP directory alone does not mean the programs can be extracted.
    if clean and current is None and found[0][0] < latest:
        with ZipFile(newest) as archive:
            damaged = archive.testzip()
            if damaged is not None:
                raise ValueError(f"{newest.name} 的 {damaged} 校验失败，已保留旧安装包")
    # Compare numeric versions, never filesystem modification times.
    total = 0
    for version, path in found:
        if version >= latest:
            continue
        size = path.stat().st_size
        if clean:
            path.unlink()
        total += size
    print(f"保留 {newest.name}，{'已清理' if clean else '可清理'}旧版 Studio 发行包 {total/2**30:.2f} GiB")
    return total
