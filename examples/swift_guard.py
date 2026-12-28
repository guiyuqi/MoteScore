"""Secondary four-site test for 0.72. It never replaces a primary exposure.

The protocol is fixed before the two follow-ups. Compare original, smart,
and the same smart plan with minimum=4. All variants share the time windows.
"""
import gzip
import json
from hashlib import sha256
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

from choreo_report import CONTOUR, ROOT, VIEWS, pack_path
from swift_pixels import FAST, TAILS, aggregation, exposures, load_centers

DONORS = (139,165,173,191,233,245)
SHOTS = sorted((1, *FAST, *DONORS))
NAMES = CONTOUR[0][1]
ROUNDS = tuple(g for g, _ in CONTOUR)
NAME = "swift_d"
TITLE = "点睛 · 四点保底"


def source():
    base = json.loads((ROOT/"examples/swift_c.mcfx.json").read_bytes())
    base.update(id=NAME, label=TITLE)
    for e in base["emitters"]:
        if e["id"] in TAILS:
            e["cadence"]["minimum"] = 4
    return (json.dumps(base, sort_keys=True, ensure_ascii=False, indent=2)+"\n").encode()


def freeze(path, content):
    if path.exists():
        if path.read_bytes() != content:
            raise ValueError(f"{path} 补测输入已改变，请另建研究目录")
    else:
        path.write_bytes(content)


def prepare(home, tool):
    """Build the controlled derivative with the same verified compiler."""
    base = home/ROUNDS[0]
    base.mkdir(exist_ok=True, parents=True)
    src = base/f"{NAME}.mcfx.json"
    freeze(src, source())
    report = json.loads(subprocess.check_output([tool, "cadence", src]))
    report.update(title=TITLE, input=sha256(src.read_bytes()).hexdigest())
    raw = json.dumps(report, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()
    freeze(base/"guard.json.gz", gzip.compress(raw, mtime=0))
    with TemporaryDirectory(dir=base) as tmp:
        pack = Path(tmp)/NAME
        args = [tool, "build", src, "--namespace", "fx"+NAME, "--out", pack]
        subprocess.run(args, check=True, stdout=subprocess.DEVNULL)
        subprocess.run([*args, "--check"], check=True, stdout=subprocess.DEVNULL)
        path = pack.with_suffix(".zip")
        with ZipFile(path, "w") as z:
            for file in sorted(pack.rglob("*")):
                if file.is_file():
                    info = ZipInfo(file.relative_to(pack).as_posix())
                    info.create_system = 3
                    z.writestr(info, file.read_bytes(), compress_type=ZIP_DEFLATED)
        for tag in ROUNDS:
            directory = home/tag/"legacy"
            directory.mkdir(exist_ok=True, parents=True)
            freeze(directory/f"{NAME}-1.21.8.zip", path.read_bytes())
    predicted = json.loads(gzip.decompress((home/"schedules.json.gz").read_bytes()))
    read(home, predicted)
    print(TITLE, report["after"], "采样", ",".join(map(str, SHOTS)))


def read(home, versions):
    # Verify the actual source and all six selected donor instants, including
    # the following rest, independently of how either group looks on screen.
    base = home/ROUNDS[0]
    actual = (base/f"{NAME}.mcfx.json").read_bytes()
    extra = json.loads(gzip.decompress((base/"guard.json.gz").read_bytes()))
    if actual != source() or extra["input"] != sha256(actual).hexdigest() or extra["title"] != TITLE:
        raise ValueError("补测只允许改两根尾线的每批下限及作品名称与 ID")
    reference = versions["swift_c"]
    if (extra["warning"] or extra["before"] != reference["before"] or
            extra["alive_limit"] != reference["alive_limit"] or extra["after"]["alive"] > extra["alive_limit"] or
            {row["id"] for row in extra["layers"]} != set(TAILS) or
            any(extra["after"][k] != reference["after"][k] for k in ("peak", "total"))):
        raise ValueError("四点保底改变了基准或发射预算")
    for version, expected in [(reference,5), (extra,4)]:
        for layer in version["layers"]:
            f = layer["frames"]
            if any((f[t]["before"],f[t]["after"],f[t+1]["after"]) != (5,expected,0) for t in DONORS):
                raise ValueError("出借时刻必须在上下尾线均从五点改为四点")
            if any(sum(r["after"]-r["before"] for r in f[t:min(259,t+32)]) for t in range(133,259,32)):
                raise ValueError("补测不能跨窗口借点")
    if len({pack_path(home/g, NAME).read_bytes() for g in ROUNDS}) != 1:
        raise ValueError("补测两轮包不同")
    return extra


def measure(home, groups, cameras, commands, extra, schedule, stage):
    geometry = json.loads(load_centers(home))["dian_c"]
    rows, blanks, errors, _ = exposures(stage, groups, cameras, commands, geometry, SHOTS, ROUNDS, NAMES)
    def counts(data):
        return dict(fast=aggregation(data,FAST,NAMES), donors=aggregation(data,DONORS,NAMES))
    return dict(names=NAMES, rounds=ROUNDS, shots=SHOTS, donorTicks=DONORS,
                blank=blanks, calibration=errors, frames=rows, schedule=schedule,
                source=extra["input"], pack=sha256(pack_path(home/ROUNDS[0], NAME).read_bytes()).hexdigest(),
                totals=counts(rows),
                view={v:counts([r for r in rows if r["view"]==v]) for v in VIEWS},
                group={g:counts([r for r in rows if r["group"]==g]) for g in ROUNDS})
