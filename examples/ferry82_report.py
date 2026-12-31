"""Follow firefly light on mixed particle layers; verify the original lantern command by command."""
from collections import Counter
import argparse
from pathlib import Path
import json
from zipfile import ZipFile

from choreo_report import DIST, FERRY, VIEWS, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
import leap74_report as common
from swift72_report import digest, read, source
import snow78_report as dual
from autumn80_report import ColorSeries, compare_color

HOME = DIST / "studies/ferry82"
BUDGET = (45, 9138, 488)
CAPS = dict(ferry82=BUDGET, mote82=(12, 2022, 114),
            **dict.fromkeys(FERRY[1][1], (12, 948, 54)),
            **dict.fromkeys(FERRY[2][1], BUDGET))
TICKS = {
    "leap": [1, 14, 26, 38, 43, 52, 57, 65, 73, 78, 88, 95, 108, 118, 126, 134,
             142, 156, 165, 180, 186, 195, 207, 237, 243, 265, 292],
    "practice": [1, 8, 21, 32, 39, 52, 64, 78, 87, 91, 92, 93, 94, 95, 96, 97,
                 100, 102, 105, 112, 119, 124, 135, 151, 156, 195, 217],
    "rush": [1, 17, 32, 45, 57, 79, 85, 95, 105, 117, 119, 120, 124, 131, 134,
             138, 141, 142, 151, 154, 163, 164, 167, 173, 176, 181, 186, 195, 204, 220, 232, 257],
}
MOMENTS = {"leap": [57, 95, 126, 165, 207, 237],
           "practice": [39, 78, 102, 135, 156, 195],
           "rush": [57, 95, 134, 167, 195, 232]}


class FerrySeries(ColorSeries):
    moments = MOMENTS

    def captures(self, group):
        return TICKS[group]

    def live_evidence(self, folder, report):
        evidence = super().live_evidence(folder, report)
        evidence["branchColors"] = common_branch(folder, report["groups"][2])
        return evidence


def focus_pixel(region):
    """Choose an actual jointly edited pixel in the densest 32 × 32 cell."""
    from temporal_pixels import HEIGHT, WIDTH
    if len(region) < 32:
        return None
    y, x = divmod(region, WIDTH)
    top = Counter(zip(x // 32, y // 32)).most_common(1)[0][0]
    local = region[(x // 32 == top[0]) & (y // 32 == top[1])]
    fy, fx = divmod(int(local[len(local)//2]), WIDTH)
    return [(fx + 0.5)/WIDTH, (fy + 0.5)/HEIGHT]


def common_branch(folder, group):
    """Measure only positions recoloured by BOTH B and C relative to A.

    An unchanged, bright neighbour must not overwhelm the branch reading.
    Use one support for all six images, including dark pixels in that support.
    """
    from autumn80_grade import masks, screen_sample
    keys = FERRY[2][1]
    if group["name"] != "rush" or [i["id"] for i in group["ids"]] != list(keys):
        raise ValueError("比较画面与枫灯三版顺序不符")
    root = folder / "rush"
    a, b, c = [ordered(pack_path(root, key)) for key in keys]
    for rows in (b, c):
        compare_color(a, rows)
    common = [[z if x != y else x for x, y, z in zip(*triple, strict=True)]
              for triple in zip(a, b, c, strict=True)]
    with ZipFile(root / "profile.zip") as archive:
        cameras = {v: json.loads(archive.read(f"A/{v}/exact/camera.json")) for v in VIEWS}
    support = masks(a, common, cameras, MOMENTS["rush"])
    samples = {v: {} for v in VIEWS}
    for (view, tick), region in support.items():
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


SERIES = FerrySeries(FERRY, (), CAPS, "ferry82", "0.82.0", "docs/playback-0820.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"]["MCFX_PHASES"] = "1"
    return plan


def baseline(folder, lantern, commands):
    old_dir = folder.parent / "lamp81/leap"
    old = pack_path(old_dir, "lamp81")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "lamp81")
    manifest(old, "lamp81", digest(source("lamp81")))
    ids = FERRY[2][1]
    a, b, c = [ordered(pack_path(folder / "rush", name)) for name in ids]
    if (digest(old) != entry["sha256"] or ordered(old) != a or
            scheduled_particles(old_dir, dict(id="lamp81", packets=lantern["ids"][0]["packets"])) != commands[ids[0]]):
        raise ValueError("枫灯 A 未完整复现封存的 0.81 原作")
    broad = compare_color(a, b)
    local = compare_color(a, c)
    if not broad["recolored"] or not local["recolored"] or b == c:
        raise ValueError("三种光色对照缺少有效差异")
    for item, rows in zip(lantern["ids"], (a, b, c), strict=True):
        if ((item["peak_sites"], item["particle_commands"]) != BUDGET[:2] or
                [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("枫灯三版预算或逐刻实收与编译结果不一致")
    return dict(id="lamp81", sha256=entry["sha256"], source=digest(source("lamp81")),
                costs=entry["costs"], equivalent=[ids[0]], layout=list(ids), broad=broad, **local)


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
