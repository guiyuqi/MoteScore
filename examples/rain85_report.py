"""Freeze the listening-rain exposures and verify the three linked 跳珠 edits."""
import argparse
import json
from pathlib import Path

import leap74_report as common
import snow78_report as dual
from choreo_report import DIST, RAIN, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
from pearl84_report import BUDGET, MOMENTS as PREVIOUS_MOMENTS, TICKS as PREVIOUS_SHOTS, PearlSeries, water_delta
from swift72_report import digest, read, source

HOME = DIST / "studies/rain85"
CAPS = dict(rain85=BUDGET, drop85=(12, 2022, 114),
            **dict.fromkeys(RAIN[1][1], (12, 948, 54)),
            **dict.fromkeys(RAIN[2][1], BUDGET))
# Hold the original 跳珠 shots. In the new work, retain all three first emissions
# at t, t+1 and t+2 and the deliberately staggered onsets in 错落有致.
TICKS = {
    "leap": [1, 26, 48, 60, 72, 90, 111, 120, 123, 124, 125, 132, 150, 171,
             180, 183, 184, 185, 192, 204, 222, 225, 226, 227, 234, 243, 303],
    "practice": [1, 8, 32, 60, 78, 84, 90, 93, 105, 117, 129, 135, 137, 138,
                 141, 143, 144, 153, 165, 171, 174, 180, 182, 186, 204, 216, 228],
    "rush": PREVIOUS_SHOTS["rush"],
}
MOMENTS = {**PREVIOUS_MOMENTS, "practice": [90, 135, 138, 144, 171, 186]}


class RainSeries(PearlSeries):
    moments = MOMENTS

    def captures(self, group):
        return TICKS[group]


SERIES = RainSeries(RAIN, (), CAPS, "rain85", "0.85.0", "docs/playback-0850.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"]["MCFX_PHASES"] = "1"
    return plan


def verify_editions(old, independent, linked, edited):
    """An unchanged aggregate count cannot prove preservation of the original motion."""
    if old != independent or linked != old:
        raise ValueError("原作和合轨版必须逐刻复现 0.84 版跳珠，含发射顺序")
    _, timeline = water_delta(old, edited)
    if not all((max(map(len, shots)), sum(map(len, shots))) == BUDGET[:2] for shots in (old, edited)):
        raise ValueError("跳珠三版需要相同的逐刻峰值和总发射量")
    if any(row["total"] != row["candidate"] for row in timeline):
        raise ValueError("余韵版每刻的发射量都应与原稿一致")
    # This edit adjusts size and tint only. A swapped command can evade a
    # multiset comparison, even though it changes the random lifetime order.
    changed = sum(x != y for a, b in zip(old, edited, strict=True)
                  for x, y in zip(a, b, strict=True))
    if changed != sum(r["added"] for r in timeline) or not 0 < changed <= 1230:
        raise ValueError("余韵版没有变化，或超过两个响应层的发射总量")
    return timeline


def baseline(folder, group, commands):
    old_dir = folder.parent / "pearl84/leap"
    old = pack_path(old_dir, "pearl84")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "pearl84")
    manifest(old, "pearl84", digest(source("pearl84")))
    if digest(old) != entry["sha256"]:
        raise ValueError("0.84 跳珠参考包发生变化")
    ids = RAIN[2][1]
    shots = [ordered(pack_path(folder / "rush", key)) for key in ids]
    timeline = verify_editions(ordered(old), *shots)
    for item, rows in zip(group["ids"], shots, strict=True):
        if ((item["peak_sites"], item["particle_commands"]) != BUDGET[:2] or
                [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("跳珠三版预算或逐刻实收与编译结果不一致")
    if commands[ids[0]] != commands[ids[1]]:
        raise ValueError("跳珠合轨版发射命令不匹配")
    return dict(id="pearl84", sha256=entry["sha256"], source=digest(source("pearl84")),
                costs=entry["costs"], equivalent=list(ids[:2]), layout=list(ids),
                first=next(t for t, r in enumerate(timeline) if r["changed"]),
                changed=sum(r["added"] for r in timeline), compared=BUDGET[1], timeline=timeline)


def check_restart(folder):
    """The interrupted quiet group has no usable receipt. Only its replay can count."""
    clock = folder / "server-clock"
    note = read(clock / "interruption.json")
    processes = [read(sub / "jvm.json")["pid"] for sub in (clock, clock / "resume")]
    if (note["sessionPids"] != processes or len(set(processes)) != 2
            or note["exitCode"] != 130 or note["resumeExitCode"] != 0
            or not note["restoredBoth"] or not note["restart"]):
        raise ValueError("暂停与恢复记录不符")
    for base, field in ((clock, "originalClockSha256"), (clock / "resume", "resumedClockSha256")):
        if digest(base / "mcfx-clock.tsv") != note[field]:
            raise ValueError("两批次的服务端时钟与暂停记录不符")
    receipts = read(clock / "runs.json")
    split = {pid: [] for pid in processes}
    for row in receipts["records"].values():
        split[row["pid"]].append(row)
    first, replay = (split[pid] for pid in processes)
    if (len(first) != note["verifiedBefore"] or len(replay) != note["verifiedAfter"]
            or len(receipts["unpaired"]) != note["excluded"]
            or any(r["mode"] != "live" or r["ticks"] != 400 or r["packets"] != BUDGET[1]
                   for r in replay)):
        raise ValueError("跨进程复查轮数或逐轮预算有误")
    expected = {f"rain85/rush/quiet.zip/{slot}/side/live-{trial}/raw.json"
                for trial in (1, 2) for slot in "ABC"}
    if len(replay) != 6 or {row["label"] for row in replay} != expected:
        raise ValueError("新进程仅应补齐三版侧视的六轮实时复查")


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
        check_restart(HOME)
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
