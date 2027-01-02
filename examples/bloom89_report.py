"""Reproduce eight independent Observer studies with component timelines."""
import argparse
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path

from bell86_report import review_views
from choreo_report import BLOOM, DIST, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
from pearl84_report import BUDGET
from puff88_report import PuffSeries
from swift72_report import digest, read, source
import leap74_report as common
import snow78_report as dual

HOME = DIST / "studies/bloom89"
CAPS = dict(bloom89=BUDGET, bud89=(12, 2022, 114),
            **dict.fromkeys(BLOOM[1][1], (12, 948, 54)),
            **dict.fromkeys(BLOOM[2][1], BUDGET))
TICKS = {
    "leap": [1, 18, 33, 48, 60, 72, 87, 96, 111, 126, 138, 150, 165, 180, 195, 207,
             216, 228, 240, 249, 252, 255, 258, 267, 282, 300, 312],
    "practice": [1, 6, 12, 21, 30, 36, 39, 48, 54, 66, 72, 75, 84, 93, 102, 117, 129,
                 138, 150, 162, 183, 201, 218, 237, 258, 279, 306],
    "rush": [1, 9, 12, 18, 21, 24, 30, 36, 48, 51, 60, 63, 78, 93, 96, 105, 117, 126,
             135, 147, 156, 165, 177, 183, 204, 225, 252, 282, 294, 303, 312, 318],
}
# The blank first frame is a same-camera background for the thin-stem test.
MOMENTS = {
    "leap": [48, 96, 150, 195, 249, 282],
    "practice": [21, 48, 84, 138, 201, 258],
    "rush": [1, 24, 93, 135, 183, 225],
}


class BloomSeries(PuffSeries):
    moments = MOMENTS

    def length(self, group):
        return 320

    def captures(self, group):
        return TICKS[group]


SERIES = BloomSeries(BLOOM, (), CAPS, "bloom89", "0.89.0", "docs/playback-0890.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"].update(MCFX_MEMORY_GUARD="1", MCFX_PHASES="1", MCFX_ISOLATED="1",
                               MCFX_CLIENT_CLOCK="1", MCFX_CLIENT_OFFLINE="0")
    return plan


def start_offsets(old, variations):
    """Permit only the two per-instance starts to differ from the archived flower."""
    def normalized(doc):
        data = deepcopy(doc)
        del data["id"], data["label"]
        return data

    original = normalized(old)
    result = {}
    for doc, step in zip(variations, (0, 9, 12), strict=True):
        candidate = normalized(doc)
        motif, = candidate["components"]
        starts = [0]
        for instance in motif["instances"]:
            clock = instance.pop("timing", {})
            starts.append(clock.get("start", 0))
            if clock and clock != dict(start=starts[-1], to=None, phase=0, repeat=1, speed=1,
                                       hold_in=0, hold_out=0, **{"from": 0}):
                raise ValueError("蒲风只允许改变副本起演，不能改变速率或时段")
        if candidate != original or starts != [0, step, step * 2]:
            raise ValueError("蒲风起演偏移或其他原作参数改变")
        result[doc["id"]] = starts
    return result


def verify_editions(old, a, b, c):
    """Compare actual commands at each tick, retaining multiplicities."""
    if old != a:
        raise ValueError("蒲风原作与 0.88 封存包逐刻指令不一致")
    for track in (a, b, c):
        if len(track) != 320 or (max(map(len, track)), sum(map(len, track))) != BUDGET[:2]:
            raise ValueError("蒲风时长、峰值或总量改变")
    result = []
    for first, next_track in ((a, b), (a, c), (b, c)):
        changed = []
        for t, (before, after) in enumerate(zip(first, next_track, strict=True)):
            delta = Counter(before) - Counter(after)
            extra = Counter(after) - Counter(before)
            if delta or extra:
                changed.append(dict(t=t, removed=delta.total(), added=extra.total()))
        retimed = sum(len(x) != len(y) for x, y in zip(first, next_track))
        if not changed or not retimed:
            raise ValueError("两版没有可见的发射错峰")
        result.append(dict(first=changed[0]["t"], retimed=retimed, timeline=changed,
                           moved=sum(row["removed"] for row in changed)))
    return dict(zip(("ab", "ac", "bc"), result, strict=True))


def baseline(folder, group, commands):
    old_dir = folder.parent / "puff88/leap"
    old = pack_path(old_dir, "puff88")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "puff88")
    manifest(old, "puff88", digest(source("puff88")))
    if digest(old) != entry["sha256"]:
        raise ValueError("0.88 蒲风参考包发生变化")
    ids = BLOOM[2][1]
    offsets = start_offsets(read(source("puff88")), [read(source(key)) for key in ids])
    shots = [ordered(pack_path(folder / "rush", key)) for key in ids]
    comparisons = verify_editions(ordered(old), *shots)
    for item, key, rows in zip(group["ids"], ids, shots, strict=True):
        if (item["id"] != key or (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("蒲风顺序、预算或实收包序列与编译结果不符")
    return dict(id="puff88", sha256=entry["sha256"], source=digest(source("puff88")),
                costs=entry["costs"], equivalent=[ids[0]], layout=list(ids),
                starts=offsets, comparisons=comparisons, compared=BUDGET[1])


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
        if group not in dict(BLOOM) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage, BLOOM, CAPS))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
