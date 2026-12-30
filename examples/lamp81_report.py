"""Measure the moving pools of light with the archived autumn original."""
import argparse
from pathlib import Path
import json
from zipfile import ZipFile

from choreo_report import DIST, LAMP, VIEWS, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
import leap74_report as common
from swift72_report import digest, read, source
import snow78_report as dual
from autumn80_report import ColorSeries, compare_color

HOME = DIST / "studies/lamp81"
BUDGET = (45, 9138, 488)
CAPS = dict(lamp81=BUDGET, wick81=(12, 2022, 114),
            **dict.fromkeys(LAMP[1][1], (12, 948, 54)),
            **dict.fromkeys(LAMP[2][1], BUDGET))
TICKS = {
    "leap": [1, 14, 26, 38, 43, 52, 57, 65, 73, 78, 88, 95, 108, 118, 124, 134,
             142, 156, 167, 180, 186, 195, 212, 232, 243, 265, 292],
    "practice": [1, 8, 21, 32, 38, 52, 64, 77, 87, 91, 92, 93, 94, 95, 96, 97,
                 100, 102, 105, 112, 119, 124, 136, 151, 156, 195, 217],
    "rush": [1, 17, 32, 45, 57, 79, 85, 95, 105, 117, 119, 120, 124, 131, 134,
             138, 141, 142, 151, 154, 163, 164, 167, 173, 176, 181, 186, 195, 204, 220, 232, 257],
}
MOMENTS = {"leap": [57, 95, 142, 167, 195, 232],
           "practice": [38, 77, 102, 136, 156, 195],
           "rush": [57, 95, 134, 167, 195, 232]}


class LampSeries(ColorSeries):
    moments = MOMENTS

    def captures(self, group):
        return TICKS[group]

    def live_evidence(self, folder, report):
        evidence = super().live_evidence(folder, report)
        evidence["branchColors"] = common_branch(folder, report["groups"][2])
        return evidence


def common_branch(folder, group):
    """Measure only positions recoloured by BOTH B and C relative to A.

    An unchanged, bright neighbour must not overwhelm the branch reading.
    Use one support for all six images, including dark pixels in that support.
    """
    from autumn80_grade import masks, screen_sample
    keys = LAMP[2][1]
    if group["name"] != "rush" or [i["id"] for i in group["ids"]] != list(keys):
        raise ValueError("比较画面与染秋三版顺序不符")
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
        for mode, name in (("vanilla", group["folder"]), ("shader", "shaded")):
            values = item[mode] = {}
            for key in keys:
                path = folder / "gallery" / name / key / view / f"{tick:04}.png"
                values[key] = screen_sample(path.read_bytes(), region)
    return samples


SERIES = LampSeries(LAMP, (), CAPS, "lamp81", "0.81.0", "docs/playback-0810.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"]["MCFX_PHASES"] = "1"
    return plan


def baseline(folder, autumn, commands):
    old_dir = folder.parent / "autumn80/leap"
    old = pack_path(old_dir, "maple80")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "maple80")
    manifest(old, "maple80", digest(source("maple80")))
    ids = LAMP[2][1]
    a, b, c = [ordered(pack_path(folder / "rush", name)) for name in ids]
    if (digest(old) != entry["sha256"] or ordered(old) != a or
            scheduled_particles(old_dir, dict(id="maple80", packets=autumn["ids"][0]["packets"])) != commands[ids[0]]):
        raise ValueError("染秋 A 未完整复现封存的 0.80 原作")
    historical = old_dir.parent / "grade/candidate.zip"
    receipt = read(Path(__file__).resolve().parents[1] / "docs/grading-0800.json")
    if digest(historical) != receipt["packs"][1] or ordered(historical) != b:
        raise ValueError("染秋 B 未复现 0.80 实测的整枝提亮候选")
    broad = compare_color(a, b)
    local = compare_color(a, c)
    if (broad["recolored"],broad["first"]) != (2140,75) or not local["recolored"] or b == c:
        raise ValueError("三种光色对照缺少有效差异")
    for item, rows in zip(autumn["ids"], (a, b, c), strict=True):
        if ((item["peak_sites"], item["particle_commands"]) != BUDGET[:2] or
                [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("染秋三版预算或逐刻实收与编译结果不一致")
    return dict(id="maple80", sha256=entry["sha256"], source=digest(source("maple80")),
                costs=entry["costs"], equivalent=[ids[0]], layout=list(ids), broad=broad,
                historical=receipt["packs"][1], **local)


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
