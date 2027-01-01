"""Audit manually placed ripples against repeated contacts and speed-driven animation."""
from collections import Counter
import argparse
import json
from pathlib import Path
from zipfile import ZipFile

from choreo_report import DIST, PEARL, VIEWS, pack_path, scheduled_particles
from edge73_report import manifest
from ferry82_report import focus_pixel
from frost79_report import ordered
import leap74_report as common
from swift72_report import digest, read, source
import snow78_report as dual
from autumn80_report import ColorSeries
from visibility831 import regions, partition

HOME = DIST / "studies/pearl84"
BUDGET = (45, 9138, 488)
CAPS = dict(pearl84=BUDGET, skip84=(12, 2022, 114),
            **dict.fromkeys(PEARL[1][1], (12, 948, 54)),
            **dict.fromkeys(PEARL[2][1], BUDGET))
TICKS = {
    "leap": [1, 14, 26, 38, 42, 51, 60, 72, 81, 93, 108, 117, 123, 126, 132, 150, 177, 183, 186, 192, 201, 213, 225, 228, 243, 267, 292],
    "practice": [1, 8, 21, 32, 39, 48, 60, 69, 78, 84, 90, 93, 105, 117, 129, 135, 138, 144, 153, 165, 171, 174, 180, 186, 204, 216, 228],
    "rush": [1, 14, 26, 38, 52, 60, 72, 81, 93, 105, 117, 120, 123, 126, 132, 141, 150, 165, 177, 180, 183, 186, 192, 201, 213, 219, 225, 228, 234, 243, 267, 309],
}
MOMENTS = {
    "leap": [72, 123, 150, 183, 225, 243],
    "practice": [60, 90, 105, 135, 171, 186],
    "rush": [72, 123, 150, 183, 225, 243],
}


class PearlSeries(ColorSeries):
    moments = MOMENTS

    def captures(self, group):
        return TICKS[group]

    def live_evidence(self, folder, report):
        evidence = super().live_evidence(folder, report)
        evidence["waterResponse"] = water_regions(folder, report["groups"][2], self.groups[2][1], self.moments["rush"])
        evidence["baseline"] = report["baseline"]
        return evidence


def water_delta(left, right):
    """Count scalar and spatiotemporal differences without treating reordering as edits."""
    fixed, timeline = [], []
    for tick, (a, b) in enumerate(zip(left, right, strict=True)):
        u, v = Counter(a), Counter(b)
        common = u & v
        fixed.append(list(common.elements()))
        removed, added = (u-common).total(), (v-common).total()
        if (removed or added) and tick < 123:
            raise ValueError("第一处触水前不能出现实例变化")
        timeline.append(dict(total=len(a), candidate=len(b), removed=removed, added=added,
                             changed=max(removed, added)))
    return fixed, timeline


def check_manual(manual, linked):
    if [Counter(x) for x in manual] != [Counter(y) for y in linked]:
        raise ValueError("连点未复现手排的逐刻发射位置、颜色和粒径")


def water_regions(folder, group, keys=PEARL[2][1], moments=MOMENTS["rush"]):
    """Hold one event mask across all three versions, independent of particle birth jitter."""
    if group["name"] != "rush" or [i["id"] for i in group["ids"]] != list(keys):
        raise ValueError("三版触水对照顺序不符")
    root = folder / "rush"
    a, b, c = [ordered(pack_path(root, key)) for key in keys]
    check_manual(a, b)
    fixed, _ = water_delta(a, c)
    return sample_regions(folder, group, keys, moments, fixed, [a, c])


def sample_regions(folder, group, keys, moments, fixed, tracks):
    """One support per exposure. Never tune the mask for one camera rendering."""
    from autumn80_grade import screen_sample
    root = folder / group["name"]
    layers, _ = partition(fixed, tracks)
    with ZipFile(root / "profile.zip") as archive:
        cameras = {v: json.loads(archive.read(f"A/{v}/exact/camera.json")) for v in VIEWS}
    samples = {v: {} for v in VIEWS}
    for (view, tick), region in regions(layers, cameras, moments).items():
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


SERIES = PearlSeries(PEARL, (), CAPS, "pearl84", "0.84.0", "docs/playback-0840.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"]["MCFX_PHASES"] = "1"
    return plan


def baseline(folder, group, commands):
    """0.83 is the budget reference. The new manual and linked editions share three contacts."""
    old_dir = folder.parent / "skiff83/leap"
    old = pack_path(old_dir, "skiff83")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "skiff83")
    manifest(old, "skiff83", digest(source("skiff83")))
    if digest(old) != entry["sha256"]:
        raise ValueError("0.83 蜓戏参考包发生变化")
    original = ordered(old)
    if (max(map(len, original)), sum(map(len, original))) != BUDGET[:2]:
        raise ValueError("旧版峰值或总量不符")
    ids = PEARL[2][1]
    a, b, c = [ordered(pack_path(folder / "rush", name)) for name in ids]
    check_manual(a, b)
    if commands[ids[0]] != commands[ids[1]]:
        raise ValueError("手排与连点的逐刻发射不同")
    for item, rows in zip(group["ids"], (a, b, c), strict=True):
        if ((item["peak_sites"], item["particle_commands"]) != BUDGET[:2] or
                [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("蜓戏三版预算或逐刻实收与编译结果不一致")
    _, timeline = water_delta(a, c)
    removed = sum(r["removed"] for r in timeline)
    added = sum(r["added"] for r in timeline)
    if removed != added or not added:
        raise ValueError("没有出现等预算的水纹变化")
    return dict(id="skiff83", sha256=entry["sha256"], source=digest(source("skiff83")),
                costs=entry["costs"], equivalent=list(ids[:2]), layout=list(ids),
                first=next(t for t, r in enumerate(timeline) if r["changed"]), changed=added,
                compared=BUDGET[1], timeline=timeline)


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
