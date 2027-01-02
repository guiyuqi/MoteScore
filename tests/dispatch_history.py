"""Replay the Observer clock reader on pre-0.78.1 baked studies, without a server.

Run after rebuilding dist. Old captures, including the non-library swift_d
control, are read only. The Rust archive tests independently verify original
ZIP digests and interpret the emitted route tree and its cost.
"""
import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import build_cache
sys.path.insert(0, str(ROOT / "observer-adapter"))
from dispatch_table import calls


def signature(pack):
    doc = json.loads(pack.read("mcfx-manifest.json"))
    ns = doc["namespace"]
    prefix = f"data/{ns}/function/"
    outputs = doc["outputs"]
    if sorted(pack.namelist()) != sorted([*outputs, "mcfx-manifest.json"]):
        raise ValueError("文件清单不符")
    for path, digest in outputs.items():
        if hashlib.sha256(pack.read(path)).hexdigest() != digest:
            raise ValueError(f"文件摘要不符 {path}")
    schedule = list(calls(lambda k: pack.read(prefix + k), ns, doc["duration_ticks"]))
    fixed = {k: v for k, v in outputs.items()
             if k != prefix + "tick.mcfunction" and not k.startswith(prefix + "routes/")}
    return (doc["input_sha256"], ns, doc["duration_ticks"], fixed, schedule)


def replay(dist, exe, temp):
    studies = dist / "studies"
    versions, sources = set(), set()
    comparisons = ticks = emissions = 0
    for archive in sorted(studies.rglob("legacy/*-1.21.8.zip")):
        with ZipFile(archive) as old:
            info = json.loads(old.read("mcfx-manifest.json"))
            if info["backend"] != "baked" or "dispatch" in info["stats"]:
                continue
            current = dist / archive.name
            if archive.name == "swift_d-1.21.8.zip":
                current = temp / archive.name
                if not current.exists():
                    source = studies / "swift72/guard/swift_d.mcfx.json"
                    folder = temp / "swift_d"
                    subprocess.run([exe, "build", source, "--namespace", "fxswift_d", "--out", folder],
                                   check=True, stdout=subprocess.DEVNULL)
                    with ZipFile(current, "w") as output:
                        for path in folder.rglob("*"):
                            if path.is_file():
                                output.write(path, path.relative_to(folder).as_posix())
            with ZipFile(current) as new:
                if "dispatch" not in json.loads(new.read("mcfx-manifest.json"))["stats"]:
                    raise ValueError(f"请先用新编译器重建 {current.name}")
                before = signature(old)
                if before != signature(new):
                    raise ValueError(f"时间、相对位置、帧序列或非调度函数变化 {archive}")
            comparisons += 1
            ticks += before[2]
            emissions += len(before[-1])
            sources.add(before[0])
            versions.add(info["compiler_version"])
    if not comparisons:
        raise ValueError("缺少实测原包")
    return dict(archives=comparisons, versions=len(versions), sources=len(sources),
                ticks=ticks, emitting_ticks=emissions)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=ROOT / "dist")
    parser.add_argument("--exe", type=Path, default=build_cache.target_root(ROOT.parent/".research")/"particle-target/release/mcfx")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        print(json.dumps(replay(args.dist, args.exe, Path(tmp))))
