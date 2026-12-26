"""Compare the same screen-space region in Observer side shots, without modifying any image.

Run after choreo_report.py --mirror. Only --capture needs a live Observer. A
pixel here may belong to *any* particle, including a pearl's own afterglow.
"""
import argparse
import io
import json
import math
import statistics
import tempfile
from datetime import datetime
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

from PIL import Image

from choreo_report import DIST, MIRROR, pack_path
import lab
import sampling
from stalls import trace

HOME = DIST / "studies/mirror/dragons"
# Third pearl, released at tick 131. Six decimals are the baked command precision.
CENTERS = {
    137: (3.712973, 3.730491, 1.082286),
    141: (4.010472, 3.312077, 0.162813),
    145: (3.891701, 3.045078, -0.859331),
}
CORE, RIM, THRESHOLD = 0.35, 0.8, 128
SIDE = [-14.0, -55.4, 0.0, -90.0, 0.286]


def verify_packs(plan):
    if (plan["version"] != "1.21.8" or plan["lighting"] != "studio"
            or plan["aim"] != 3.15 or plan["length"] != 300
            or not set(CENTERS).issubset(plan["shots"])
            or tuple(p["id"] for p in plan["packs"]) != MIRROR[1][1]):
        raise ValueError("需要明珠三版的原始机位和时段")
    builds = {}
    for key, info in zip("ABC", plan["packs"]):
        path = pack_path(HOME, info["id"])
        if lab.pack_info(path, info["id"])["sha256"] != info["sha256"]:
            raise ValueError("数据包与首测不符")
        with ZipFile(path) as z:
            for t, center in CENTERS.items():
                data = z.read(f"data/{info['score']}/function/frames/{t}.mcfunction")
                if " ".join(f"~{v:.6f}" for v in center).encode() not in data:
                    raise ValueError(f"{key} 第 {t} 刻光珠中心已改变")
        builds[key] = (path, info)
    return builds


def capture(builds, first):
    # Reverse the order on the second pass. Each sample is a full replay.
    for number, order in [(2, "CBA"), (3, "ABC")]:
        archive = HOME / f"side-{number}.zip"
        if archive.exists():
            continue
        plan = dict(first, date=datetime.now().isoformat(), views=["side"], runs=0,
                    shots=list(CENTERS), order=order)
        with tempfile.TemporaryDirectory(dir=lab.ROOT) as tmp:
            root = Path(tmp)
            with sampling.quiet_builds(True), sampling.session(plan, root):
                sampling.measure(plan, [builds[k] for k in order], root, keys=order)
            with ZipFile(archive, "x", ZIP_DEFLATED) as out:
                out.writestr("plan.json", json.dumps(plan))
                for key in order:
                    for file in (root / key / "side/exact").iterdir():
                        out.write(file, file.relative_to(root))


def project(center):
    x, y, z = center
    dx, dy = x - SIDE[0], y - 57.0 - SIDE[1] - 1.62
    pitch = math.radians(SIDE[-1])
    depth = dx * math.cos(pitch) - dy * math.sin(pitch)
    pixels = 360 / math.tan(math.radians(35)) / depth
    u = 640 + z * pixels
    v = 360 - (dy * math.cos(pitch) + dx * math.sin(pitch)) * pixels
    return u, v, pixels


def read_pixels(png, tick):
    u, v, pixels = project(CENTERS[tick])
    counts, hits = [0, 0], [0, 0]
    with Image.open(io.BytesIO(png)) as im:
        if im.size != (1280, 720) or im.format != "PNG" or im.mode not in ("RGB", "RGBA"):
            raise ValueError("只支持 Observer 1280×720 彩色 PNG")
        w = math.ceil(RIM * pixels) + 1
        for y in range(int(v) - w, int(v) + w + 1):
            for x in range(int(u) - w, int(u) + w + 1):
                r = math.hypot(x + 0.5 - u, y + 0.5 - v) / pixels
                if r < RIM:
                    region = int(r >= CORE)
                    counts[region] += 1
                    hits[region] += max(im.getpixel((x, y))[:3]) >= THRESHOLD
    return dict(hits=hits, area=counts, percent=[100 * n / d for n, d in zip(hits, counts)])


def audit(first):
    traces, sessions, samples = {}, set(), []
    for n, name in enumerate(["profile.zip", "side-2.zip", "side-3.zip"], 1):
        with ZipFile(HOME / name) as z:
            plan = json.loads(z.read("plan.json"))
            if n > 1 and (plan["views"] != ["side"] or plan["shots"] != list(CENTERS)
                          or plan["order"] != ("CBA" if n == 2 else "ABC") or plan["runs"]
                          or any(plan[k] != first[k] for k in ("version", "packs", "aim", "lighting", "length"))):
                raise ValueError(f"{name} 补测计划不符")
            for key in "ABC":
                root = f"{key}/side/exact/"
                camera = json.loads(z.read(root + "camera.json"))
                if any(abs(camera[k] - v) > .001 for k, v in zip(("x", "y", "z", "yaw", "pitch"), SIDE)):
                    raise ValueError(f"{name} 观测机位变化")
                raw = json.loads(z.read(root + "raw.json"))
                session = raw["plan"]["id"]
                counts = trace(raw, "exact", plan)
                if session in sessions or traces.setdefault(key, counts) != counts or raw["samples"][-1]["pending"]:
                    raise ValueError("重复样本、逐刻发射不一致或尾段残留")
                sessions.add(session)
                for t in CENTERS:
                    result = read_pixels(z.read(root + f"{t:04}.png"), t)
                    samples.append(dict(version=key, tick=t, take=n, **result))
    summary = []
    for t in CENTERS:
        for k in "ABC":
            rows = [s["percent"] for s in samples if s["tick"] == t and s["version"] == k]
            summary.append(dict(tick=t, version=k, center=list(project(CENTERS[t])[:2]),
                                median=list(map(statistics.median, zip(*rows))),
                                minimum=list(map(min, zip(*rows))), maximum=list(map(max, zip(*rows)))))
    return dict(centers={str(t): list(v) for t, v in CENTERS.items()}, fov=70,
                threshold=THRESHOLD, radii=[CORE, RIM],
                regions=["core", "rim"], samples=samples, summary=summary)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--capture", action="store_true", help="在专用实验服补录两次侧面逐刻回放")
    args = parser.parse_args()
    with ZipFile(HOME / "profile.zip") as z:
        first = json.loads(z.read("plan.json"))
    builds = verify_packs(first)
    if args.capture:
        capture(builds, first)
    report = audit(first)
    (HOME / "pixels.json").write_text(json.dumps(report, indent=2) + "\n")
    for s in report["summary"]:
        print(s["tick"], s["version"], "中心 %.2f%%　外围 %.2f%%" % tuple(s["median"]))


if __name__ == "__main__":
    main()
