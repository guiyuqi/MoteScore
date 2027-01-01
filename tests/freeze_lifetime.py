"""Rebuild share86 and its 0.96 lookup with the same frozen compiler.

Use a new output directory. Never replace a measured pack.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from workspace import archive_pack


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build(cli, source):
    target = source.parent / "share86-1.21.8"
    subprocess.run([cli, "build", source, "--namespace", "fxshare86", "--out", target],
                   check=True, stdout=subprocess.DEVNULL)
    pack = archive_pack(target)
    with ZipFile(pack) as z:
        manifest = json.loads(z.read("mcfx-manifest.json"))
    if manifest["input_sha256"] != digest(source):
        raise ValueError("source mismatch")
    return pack


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True, exist_ok=False)
    original = out / "share86.mcfx.json"
    original.write_bytes((ROOT / "examples" / original.name).read_bytes())
    variant = out / "variant" / original.name
    variant.parent.mkdir()
    doc = json.loads(original.read_bytes())
    repeat = next(r["repeat"] for r in doc["responses"] if r["id"] == "foam")
    if "looks" in repeat:
        raise ValueError("the baseline already has local edits")
    repeat["looks"] = {"k90": {"grain": 0.96}}
    variant.write_text(json.dumps(doc, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
                       encoding="utf-8", newline="\n")
    cli = args.cli.resolve()
    a, b = build(cli, original), build(cli, variant)
    changed = []
    with ZipFile(a) as base, ZipFile(b) as proposal:
        if base.namelist() != proposal.namelist():
            raise ValueError("pack structure changed")
        for path in base.namelist():
            x, y = base.read(path), proposal.read(path)
            if x == y or path == "mcfx-manifest.json":
                continue
            if re.sub(rb"scale:[0-9.]+", b"", x) != re.sub(rb"scale:[0-9.]+", b"", y):
                raise ValueError(f"non-scale difference at {path}")
            changed.append(path)
    if not changed:
        raise ValueError("the candidate is a no-op")
    summary = {"compiler": digest(cli), "changed": changed,
               "sha256": {p.relative_to(out).as_posix(): digest(p)
                          for p in (original, variant, a, b)}}
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
