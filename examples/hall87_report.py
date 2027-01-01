"""Shared modulation, rerendered bell controls, and intact vanilla receipts."""
import argparse
import json
from pathlib import Path
import leap74_report as common
import snow78_report as dual
from bell86_report import BellSeries, MOMENTS, TICKS, review_views
from choreo_report import DIST, HALL, pack_path, scheduled_particles
from frost79_report import ordered
from edge73_report import manifest
from pearl84_report import water_delta, BUDGET
from swift72_report import digest, read, source

HOME = DIST / "studies/hall87"
CAPS = dict(hall87=BUDGET, gust87=(12, 2022, 114),
            **dict.fromkeys(HALL[1][1], (12, 948, 54)),
            **dict.fromkeys(HALL[2][1], BUDGET))
SERIES = BellSeries(HALL, (), CAPS, "hall87", "0.87.0", "docs/playback-0870.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"].update(MCFX_MEMORY_GUARD="1", MCFX_PHASES="1", MCFX_ISOLATED="1", MCFX_CLIENT_CLOCK="1",
                               MCFX_CLIENT_OFFLINE="0")
    return plan


def verify_editions(old, a, b, c):
    if old != a or len(a) != 320 or max(map(len, a)) != 45 or sum(map(len, a)) != 9138:
        raise ValueError("原作与风铃实测包不一致")
    if not list(map(len, a)) == list(map(len, b)) == list(map(len, c)):
        raise ValueError("风铃三版每刻的命令数必须相同")
    _, local = water_delta(a, b)
    _, full = water_delta(a, c)
    _, shared = water_delta(b, c)
    for delta in (local, full, shared):
        if not 0 < sum(r["added"] for r in delta) <= 1230 or any(r["changed"] for r in delta[:123]):
            raise ValueError("调制需改变响应，保持前奏与主体")
    for row, envelope, wind in zip(full, local, shared, strict=True):
        row.update(motion=envelope, tempo=wind)
    return full


def baseline(folder, group, commands):
    old_dir = folder.parent / "bell86/leap"
    old = pack_path(old_dir, "bell86")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "bell86")
    manifest(old, "bell86", digest(source("bell86")))
    if digest(old) != entry["sha256"]:
        raise ValueError("0.86 风铃参考包发生变化")
    ids = HALL[2][1]
    shots = [ordered(pack_path(folder / "rush", key)) for key in ids]
    timeline = verify_editions(ordered(old), *shots)
    for item, key, rows in zip(group["ids"], ids, shots, strict=True):
        if (item["id"] != key or (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("风铃三版顺序、预算或逐刻实收与编译结果不一致")
    return dict(id="bell86", sha256=entry["sha256"], source=digest(source("bell86")),
                costs=entry["costs"], equivalent=[ids[0]], layout=list(ids),
                first=next(t for t, r in enumerate(timeline) if r["changed"]),
                changed=sum(r["added"] for r in timeline), compared=BUDGET[1], timeline=timeline,
                motion=sum(r["motion"]["added"] for r in timeline),
                tempo=sum(r["tempo"]["added"] for r in timeline))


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
        if group not in dict(HALL) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage, HALL, CAPS))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
