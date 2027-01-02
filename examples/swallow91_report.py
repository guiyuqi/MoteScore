"""Audit pairs in flight, encounter studies and goose controls against Observer archives."""
import argparse
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path

from bell86_report import review_views
from choreo_report import DIST, SWALLOW, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
from pearl84_report import BUDGET
from puff88_report import PuffSeries
from swift72_report import digest, read, source
import leap74_report as common
import snow78_report as dual

HOME = DIST / "studies/swallow91"
LEDGER = DIST.parent / "docs/occlusion-0901.json"
CAPS = dict(swal91=(32, 8624, 488), pass91=(12, 2016, 114),
            **dict.fromkeys(SWALLOW[1][1], (12, 948, 54)),
            **dict.fromkeys(SWALLOW[2][1], BUDGET))
TICKS = {
    "leap": [1, 12, 24, 30, 42, 54, 66, 75, 90, 105, 111, 117, 120, 126, 135, 138,
             153, 171, 174, 192, 210, 222, 231, 252, 270, 282, 300],
    "practice": [1, 6, 12, 24, 36, 48, 60, 72, 84, 90, 102, 111, 115, 118, 120, 123,
                 126, 132, 138, 150, 162, 171, 183, 201, 218, 231, 258],
    "rush": [1, 18, 30, 54, 60, 66, 75, 84, 90, 94, 99, 105, 111, 118, 120, 121,
             126, 132, 135, 141, 146, 147, 153, 156, 159, 161, 171, 198, 224, 231, 282, 300],
}
MOMENTS = {
    "leap": [24, 66, 120, 174, 231, 282],
    "practice": [24, 60, 90, 111, 120, 171],
    "rush": [1, 105, 118, 135, 147, 231],
}
# Do not invent captures by interpolating either renderer.
EDGE = (153, 156, 159, 161)
RATING = {"vanilla": [1, 66, 105, 118, 121, 135, 147, 161, 231],
          "shader": MOMENTS["rush"]}


def compare_sources(old, variants):
    """Allow only correction channels on the copies, keeping the leader and artwork fixed."""
    def norm(doc):
        value = deepcopy(doc)
        del value["id"], value["label"]
        return value
    original = norm(old)
    a, b, c = map(norm, variants)
    if a != original:
        raise ValueError("归雁原作需与 0.90 真源一致")
    settings = []
    for candidate in (b,c):
        component, = candidate["components"]
        edit = component.pop("encounter", None)
        if (candidate != a or not edit or not edit["tracks"]
                or not set(edit["tracks"]) <= {"west", "east"}):
            raise ValueError("只允许修正随雁，保留原始造型、整组航线、节奏和各份外观")
        settings.append(edit["settings"])
    return settings


def compare_motion(a, b):
    """Ordered commands matter because they identify the member and body part."""
    timeline = []
    for tick, (first, second) in enumerate(zip(a, b, strict=True)):
        x, y = Counter(), Counter()
        for p, q in zip(first, second, strict=True):
            p, q = p.split(), q.split()
            if (len(p) < 10 or p[0] != b"particle" or not p[1].startswith(b"minecraft:dust{")
                    or not all(c.startswith(b"~") for c in p[2:5]+q[2:5])
                    or p[:2] != q[:2] or p[5:] != q[5:]):
                raise ValueError(f"第 {tick} 刻外观、顺序或发射参数变化")
            x[tuple(p[2:5])] += 1
            y[tuple(q[2:5])] += 1
        timeline.append((x-y).total())
    if not any(timeline):
        raise ValueError("归雁候选未改变实际发射位置")
    return dict(changed=sum(n > 0 for n in timeline), moved=sum(timeline), timeline=timeline)


def verify_editions(old, a, b, c):
    counts = list(map(len, old))
    if len(counts) != 320 or (max(counts), sum(counts)) != BUDGET[:2] or old != a:
        raise ValueError("归雁原作与 0.90 逐刻指令不符")
    if any(list(map(len, track)) != counts for track in (b, c)):
        raise ValueError("归雁三版须逐刻保留粒子数")
    return dict(ab=compare_motion(a, b), ac=compare_motion(a, c), bc=compare_motion(b, c))


def baseline(folder, group, commands):
    old_dir = folder.parent / "flock90/leap"
    old = pack_path(old_dir, "flock90")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "flock90")
    manifest(old, "flock90", digest(source("flock90")))
    if digest(old) != entry["sha256"] or digest(old) != read(LEDGER)["goosePack"]:
        raise ValueError("对照原作需使用 0.90 的实拍包")
    ids = SWALLOW[2][1]
    settings = compare_sources(read(source("flock90")), [read(source(key)) for key in ids])
    tracks = [ordered(pack_path(folder / "rush", key)) for key in ids]
    changes = verify_editions(ordered(old), *tracks)
    for tick in range(9, 297):
        size = 1 if tick % 3 == 2 else 15
        if any(track[tick][:size] != tracks[0][tick][:size] for track in tracks[1:]):
            raise ValueError(f"第 {tick} 刻领雁被改动")
    for item, key, rows in zip(group["ids"], ids, tracks, strict=True):
        if (item["id"] != key or (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows]+[0]*80 != item["packets"]):
            raise ValueError("归雁三版预算或逐刻收包数不符")
    return dict(id="flock90", sha256=entry["sha256"], source=digest(source("flock90")),
                costs=entry["costs"], settings=settings, equivalent=list(ids[:1]), compared=BUDGET[1], changes=changes)


class SwallowSeries(PuffSeries):
    moments = MOMENTS

    def live_evidence(self, folder, report):
        import occlusion901 as masks
        evidence = super().live_evidence(folder, report)
        component, = read(source("swal91"))["components"]
        keys = component["motion"]["keys"]
        times = [k["tick"] for k in keys]
        if not times or times != sorted(set(times)) or times[0]<0 or times[-1]>=320:
            raise ValueError("双燕的空间关键帧无效")
        tracks = {k:ordered(pack_path(folder/"rush", k)) for k in SWALLOW[2][1]}
        result = masks.multi(folder, report["groups"][2], tracks, RATING, edge_ticks=EDGE)
        prior = read(LEDGER)
        if prior["previousSha256"] != digest(masks.PREVIOUS) or prior["goose"]["method"] != result["method"]:
            raise ValueError("校准条件变化，需重新建立基线")
        reference = {(r["view"],r["tick"]):r["windows"] for r in prior["goose"]["rows"]}
        for row in result["rows"]:
            if row["id"] != "gy91_a":
                continue
            match = reference.get((row["view"],row["tick"]))
            if match and any((a["area"], a["shared"]) != (match[k]["area"], match[k]["shared"])
                             for k,a in row["windows"].items()):
                raise ValueError("归雁对照版的投影与校准记录不一致")
        evidence.update(motionKeys=keys, occlusion=result, calibration=dict(
            sha256=digest(LEDGER), flowerAlerts=prior["flowerAlerts"]))
        return evidence

    def length(self, group):
        return 320

    def captures(self, group):
        return TICKS[group]


SERIES = SwallowSeries(SWALLOW, (), CAPS, "swallow91", "0.91.0", "docs/playback-0910.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"].update(MCFX_MEMORY_GUARD="1", MCFX_PHASES="1", MCFX_ISOLATED="1",
                               MCFX_CLIENT_CLOCK="1", MCFX_CLIENT_OFFLINE="0")
    return plan


def report(folder=HOME):
    dual.report(folder, SERIES, baseline, MOMENTS)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--plan", choices=("vanilla", "complementary"))
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--review", nargs=2, metavar=("GROUP", "STAGE"))
    mode.add_argument("--ledger", action="store_true")
    mode.add_argument("--page", action="store_true")
    args = parser.parse_args()
    if args.plan:
        print(json.dumps(profile_plan(args.plan), ensure_ascii=False, indent=2))
    elif args.review:
        group, stage = args.review
        if group not in dict(SWALLOW) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage, SWALLOW, CAPS))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
