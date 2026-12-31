"""Inspect linked flight and water response against the original firefly recording."""
from collections import Counter
import argparse
import json
import math
from pathlib import Path
from zipfile import ZipFile

from choreo_report import DIST, SKIFF, VIEWS, pack_path, scheduled_particles
from edge73_report import manifest
from ferry82_report import focus_pixel
from frost79_report import ordered
import leap74_report as common
from swift72_report import digest, read, source
import snow78_report as dual
from autumn80_report import ColorSeries

HOME = DIST / "studies/skiff83"
BUDGET = (45, 9138, 488)
CAPS = dict(skiff83=BUDGET, dip83=(12, 2022, 114),
            **dict.fromkeys(SKIFF[1][1], (12, 948, 54)),
            **dict.fromkeys(SKIFF[2][1], BUDGET))
TICKS = {
    "leap": [1, 14, 26, 38, 42, 51, 60, 72, 81, 93, 108, 126, 135, 147, 162, 171,
             180, 183, 186, 195, 207, 213, 222, 234, 249, 267, 292],
    "practice": [1, 8, 21, 32, 39, 48, 60, 69, 78, 87, 93, 105, 117, 126, 135, 147,
                 156, 165, 168, 171, 174, 177, 183, 198, 204, 216, 228],
    "rush": [1, 14, 26, 38, 52, 57, 73, 88, 95, 108, 118, 126, 142, 156, 161, 162,
             165, 174, 186, 195, 201, 204, 207, 210, 213, 219, 225, 237, 243, 265, 292, 309],
}
MOMENTS = {"leap": [60, 93, 135, 183, 213, 249],
           "practice": [60, 93, 117, 171, 204, 228],
           "rush": [57, 95, 126, 165, 207, 237]}


class SkiffSeries(ColorSeries):
    moments = MOMENTS

    def captures(self, group):
        return TICKS[group]

    def live_evidence(self, folder, report):
        evidence = super().live_evidence(folder, report)
        evidence["waterResponse"] = water_regions(folder, report["groups"][2])
        evidence["baseline"] = report["baseline"]
        return evidence


def water_delta(original, linked):
    """Pair identical requests first. Coordinate and RGB counts are separate multiset differences."""
    if len(original) != len(linked):
        raise ValueError("两版时长不一致")
    before, after, timeline = [], [], []
    for tick, (left, right) in enumerate(zip(original, linked, strict=True)):
        if len(left) != len(right):
            raise ValueError(f"第 {tick} 刻发射量发生变化")
        a, c = Counter(left), Counter(right)
        common_requests = list((a & c).elements())
        x, y = list((a - c).elements()), list((c - a).elements())
        before.append(common_requests + x)
        after.append(common_requests + y)
        changed = len(x)
        moved = recolored = 0
        shift = 0.
        if changed:
            if tick not in range(162, 310, 3) or changed > 14:
                raise ValueError(f"第 {tick} 刻改动超出水面发射窗口或点数")
            def parse(lines):
                coords, rgb, sizes = [], [], []
                for cmd in lines:
                    fields = cmd.split()
                    if (len(fields) != 11 or fields[0] != b"particle"
                            or not fields[1].startswith(b"minecraft:dust{color:[")
                            or fields[5:] != b"0 0 0 0 1 normal".split()
                            or not all(p.startswith(b"~") for p in fields[2:5])):
                        raise ValueError("水面分析只接受原版静止单颗彩尘")
                    coords.append(tuple(float(p[1:] or 0) for p in fields[2:5]))
                    color, size = fields[1].split(b",scale:")
                    rgb.append(color)
                    sizes.append(size)
                center = [math.fsum(axis)/len(lines) for axis in zip(*coords)]
                return Counter(coords), Counter(rgb), Counter(sizes), center
            p, u, sizes, center = parse(x)
            q, v, other, new_center = parse(y)
            if sizes != other:
                raise ValueError(f"第 {tick} 刻颗粒尺寸发生变化")
            moved = (p - q).total()
            recolored = (u - v).total()
            shift = round(math.dist(center, new_center), 6)
        timeline.append(dict(total=len(left), changed=changed, moved=moved, recolored=recolored, shift=shift))
    return before, after, timeline


def water_regions(folder, group):
    """Use the union of the two water footprints, excluding every unchanged neighbour."""
    import numpy as np
    from autumn80_grade import masks, screen_sample

    keys = SKIFF[2][1]
    if group["name"] != "rush" or [i["id"] for i in group["ids"]] != list(keys):
        raise ValueError("渡萤三版顺序不符")
    root = folder / "rush"
    old, same, linked = [ordered(pack_path(root, key)) for key in keys]
    if old != same:
        raise ValueError("同轨版未逐条保留原始画面")
    a, c, _ = water_delta(old, linked)
    with ZipFile(root / "profile.zip") as archive:
        cameras = {v: json.loads(archive.read(f"A/{v}/exact/camera.json")) for v in VIEWS}
    source_mask = masks(a, c, cameras, MOMENTS["rush"])
    result_mask = masks(c, a, cameras, MOMENTS["rush"])
    samples = {v: {} for v in VIEWS}
    for (view, tick), original in source_mask.items():
        region = np.union1d(original, result_mask[view, tick])
        item = samples[view][str(tick)] = dict(pixels=len(region))
        if len(region) < 32:
            continue
        item["focus"] = focus_pixel(region)
        for mode, name in (("vanilla", group["folder"]), ("shader", "shaded")):
            values = item[mode] = {}
            for key in keys:
                path = folder / "gallery" / name / key / view / f"{tick:04}.png"
                values[key] = screen_sample(path.read_bytes(), region)
    return samples


SERIES = SkiffSeries(SKIFF, (), CAPS, "skiff83", "0.83.0", "docs/playback-0830.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"]["MCFX_PHASES"] = "1"
    return plan


def baseline(folder, group, commands):
    old_dir = folder.parent / "ferry82/leap"
    old = pack_path(old_dir, "ferry82")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "ferry82")
    manifest(old, "ferry82", digest(source("ferry82")))
    ids = SKIFF[2][1]
    a, b, c = [ordered(pack_path(folder / "rush", name)) for name in ids]
    if (digest(old) != entry["sha256"] or ordered(old) != a or a != b or
            scheduled_particles(old_dir, dict(id="ferry82", packets=group["ids"][0]["packets"]))
            != commands[ids[0]] or commands[ids[1]] != commands[ids[0]]):
        raise ValueError("渡萤原作与同轨版未逐条复现封存的 0.82 原片")
    for item, rows in zip(group["ids"], (a, b, c), strict=True):
        if ((item["peak_sites"], item["particle_commands"]) != BUDGET[:2] or
                [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("渡萤三版预算或逐刻实收与编译结果不一致")
    _, _, timeline = water_delta(a, c)
    totals = {field:sum(r[field] for r in timeline) for field in ("changed", "moved", "recolored")}
    if not totals["moved"]:
        raise ValueError("随波版缺少运动响应")
    return dict(id="ferry82", sha256=entry["sha256"], source=digest(source("ferry82")),
                costs=entry["costs"], equivalent=list(ids[:2]), layout=list(ids),
                first=next(t for t, r in enumerate(timeline) if r["changed"]),
                compared=BUDGET[1], timeline=timeline, **totals)


def report(folder=HOME):
    dual.report(folder, SERIES, baseline, MOMENTS)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--plan", choices=("vanilla", "complementary"))
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--ledger", action="store_true")
    mode.add_argument("--page", action="store_true")
    args = parser.parse_args()
    if args.plan:
        print(json.dumps(profile_plan(args.plan), ensure_ascii=False, indent=2))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
