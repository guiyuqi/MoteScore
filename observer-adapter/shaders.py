"""Optional pinned Windows shader profile. No game content is redistributed."""
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

PROFILE = "complementary"
SUFFIX = "-complementary"
FILES = {
    "ComplementaryReimagined_r5.10.1.zip": (
        "https://cdn.modrinth.com/data/HVnmMxH1/versions/fokAwHpM/ComplementaryReimagined_r5.10.1.zip",
        "0dd864b05e7682b7321111ffce667b7599bf61f8e99a53790a5fd6911cd16809e4b8f381b5d6b316e930e14eafafe1eb8b6e69a99c51459f931078edb224321e"),
    "iris-fabric-1.9.6+mc1.21.8.jar": (
        "https://cdn.modrinth.com/data/YL57xq9U/versions/Rhzf61g1/iris-fabric-1.9.6%2Bmc1.21.8.jar",
        "7bbc094462fb05b008051632e944ce274ce9ad57bdcf9dd6608ed814b76e9ce530ea0ff66593ec5955899aaa46877e25e5a67dd46c4800f29419fd8c7fb531bb"),
    "sodium-fabric-0.7.2+mc1.21.8.jar": (
        "https://cdn.modrinth.com/data/AANobbMI/versions/pJRT8Zxt/sodium-fabric-0.7.2%2Bmc1.21.8.jar",
        "bd52c2054801191f870fbca6ff3d97aca7bda7c15f0023142102b983ddd4b7454fe10f36cfbe5f7d05cd80c95b34e2a16bddf003508d0761dbb8a565c020865e"),
}


def active():
    mode = os.environ.get("MCFX_SHADER", "")
    if mode not in ("", PROFILE):
        raise ValueError("MCFX_SHADER 仅接受 complementary 或留空")
    return mode == PROFILE


def directory(script):
    # Every PID / window / GC query must use the same fixed profile.
    prefix = r"MCFX-Observer\1.21.8"
    suffix = ("-isolate" if isolated() else "") + (SUFFIX if active() else "")
    return script.replace(prefix, prefix + suffix)


def isolated():
    return os.environ.get("MCFX_ISOLATED") == "1"


def cache_dir(cache):
    # Both profiles bind the same two loopback ports. Keep distinct credentials
    # so probing an already running client cannot silently reuse the wrong one.
    base = Path(cache) / PROFILE
    if base.is_symlink():
        raise ValueError("光影缓存目录不能使用符号链接")
    return base


def prepare(cache, version):
    if version != "1.21.8":
        raise ValueError("此光影配置仅适配 1.21.8 Fabric")
    base = cache_dir(cache)
    base.mkdir(exist_ok=True, parents=True)
    files = []
    for name, (url, digest) in FILES.items():
        path = base / name
        if path.is_symlink():
            raise ValueError(f"无效的光影文件 {name}")
        if not path.exists():
            with tempfile.TemporaryDirectory(dir=base) as temp:
                dest = Path(temp) / name
                subprocess.run(["curl", "--proto", "=https", "-fsSL", "--retry", "2",
                                "--max-time", "100", "-o", str(dest), url], check=True)
                if hashlib.sha512(dest.read_bytes()).hexdigest() != digest:
                    raise ValueError(f"下载内容校验失败 {name}")
                dest.replace(path)
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"无效的光影文件 {name}")
        data = path.read_bytes()
        if hashlib.sha512(data).hexdigest() != digest:
            raise ValueError(f"光影文件校验失败 {name}")
        files.append(dict(name=name, hash=hashlib.sha256(data).hexdigest()))
    return files
