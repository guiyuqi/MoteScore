"""Record and audit component flight, three first lessons and a linked flower control."""
import argparse
from collections import Counter
from copy import deepcopy
import json
from math import isfinite
from pathlib import Path

from bell86_report import review_views
from choreo_report import DIST, FLOCK, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
from pearl84_report import BUDGET
from puff88_report import PuffSeries
from swift72_report import digest, read, source
import leap74_report as common
import snow78_report as dual

HOME = DIST / "studies/flock90"
CAPS = dict(flock90=BUDGET, solo90=(12, 2022, 114),
            **dict.fromkeys(FLOCK[1][1], (12, 948, 54)),
            **dict.fromkeys(FLOCK[2][1], BUDGET))
# Include the wing reversals, transition between formations, final tail and
# the original control's opening, detached petal and gathering beats.
TICKS = {
    "leap": [1, 9, 18, 30, 42, 54, 60, 66, 75, 90, 105, 121, 135, 147, 156, 171,
             180, 198, 213, 219, 231, 243, 258, 270, 282, 300, 312],
    "practice": [1, 6, 12, 21, 30, 36, 39, 48, 54, 66, 72, 75, 84, 93, 102, 117, 129,
                 138, 150, 162, 183, 201, 218, 231, 258, 279, 306],
    "rush": [1, 4, 12, 18, 24, 30, 36, 46, 51, 60, 66, 78, 93, 96, 105, 117, 126,
             135, 147, 150, 165, 183, 195, 207, 225, 228, 240, 249, 258, 282, 300, 312],
}
MOMENTS = {
    "leap": [18, 66, 147, 198, 231, 282],
    "practice": [21, 48, 84, 138, 201, 231],
    "rush": [1, 96, 147, 183, 228, 249],
}


def phase_summary(path):
    """Carry paired measurements from the archived study, without any new PNG copies."""
    source_review = read(path)
    if source_review["format"] != "mcfx-isolation-review-v1" or source_review["plan"]["omitted"]:
        raise ValueError("需要完整的蒲风同阶段实拍记录")
    rows = []
    for mode in ("vanilla", "shader"):
        measured = source_review["modes"][mode]
        if measured["receipt"]["frames"] != 264 or measured["receipt"]["missing"]:
            raise ValueError("定向复测缺少视角或阶段")
        for key, entry in measured["views"].items():
            before, after = entry["reference"], entry["candidate"]
            if before["samples"] != after["samples"] or after["samples"] != len(source_review["plan"]["phase"]):
                raise ValueError("局部样本没有按阶段配齐")
            rows.append(dict(mode=mode, key=key, loss=entry["loss"],
                             shift=measured["phase"][key.rsplit("/", 1)[0]]["shift"],
                             gap=[before["gapRate"], after["gapRate"]],
                             longest=[before["longestPx"], after["longestPx"]]))
    expected = {(mode, f"pf89_{letter}/{layer}/{view}") for mode in ("vanilla", "shader")
                for letter in "bc" for layer in ("stem", "mid_stem", "east_stem")
                for view in ("front", "side", "detail", "top")}
    if {(row["mode"], row["key"]) for row in rows} != expected:
        raise ValueError("蒲风对照不完整")
    return dict(sha256=digest(path), phases=source_review["plan"]["phase"], rows=rows)


def compare_regions(samples):
    """A and B are real repeat captures. The interval describes only these two draws."""
    views = ("front", "side", "detail", "top")
    ticks = MOMENTS["rush"]
    if set(samples) != set(views) or any(set(d) != set(map(str, ticks)) for d in samples.values()):
        raise ValueError("花潮局部对比度缺少定格")
    rows = []
    for view in views:
        for tick in ticks:
            sample = samples[view][str(tick)]
            # The empty studio is a control image, never a successful visual measurement.
            if tick == 1:
                if sample["pixels"]:
                    raise ValueError("花潮首帧需要空场")
                continue
            if sample["pixels"] < 32:
                raise ValueError("花潮局部对照区域不足")
            row = dict(view=view, tick=tick)
            for mode in ("vanilla", "shader"):
                a, b, c = (sample[mode][name]["contrast"] for name in FLOCK[2][1])
                if not all(isfinite(x) and x >= 0 for x in (a, b, c)):
                    raise ValueError("花潮对比度无效")
                row[mode] = "below" if c < min(a, b) else "above" if c > max(a, b) else "within"
            row["opposite"] = {row["vanilla"], row["shader"]} == {"below", "above"}
            rows.append(row)
    return rows


class FlockSeries(PuffSeries):
    moments = MOMENTS

    def live_evidence(self, folder, report):
        evidence = super().live_evidence(folder, report)
        # Give the gallery actual authored key times. The movie remains the
        # source of observed movement; no interpolated poses are "measured".
        group, = read(source("flock90"))["components"]
        if len(group["instances"]) != 2:
            raise ValueError("归雁应有一只领雁与两只随雁")
        keys = group["motion"]["keys"]
        t = [k["tick"] for k in keys]
        if not t or t != sorted(set(t)) or t[0] < 0 or t[-1] >= 320:
            raise ValueError("雁阵运动关键帧异常")
        evidence["formationKeys"] = keys
        evidence["localReviews"] = phase_summary(DIST.parent / "docs/isolation-0891.json")
        evidence["flowerContrast"] = compare_regions(evidence["waterResponse"])
        return evidence

    def length(self, group):
        return 320

    def captures(self, group):
        return TICKS[group]


SERIES = FlockSeries(FLOCK, (), CAPS, "flock90", "0.90.0", "docs/playback-0900.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"].update(MCFX_MEMORY_GUARD="1", MCFX_PHASES="1", MCFX_ISOLATED="1",
                               MCFX_CLIENT_CLOCK="1", MCFX_CLIENT_OFFLINE="0")
    return plan


def phase_profile_plan(renderer):
    """Print the 0.89.1 capture with its original pack hashes, even off the lab machine."""
    from isolated891 import preflight
    from stems89 import ORDER
    old, plan = preflight()
    recipe = profile_plan(renderer)
    job, = (j for j in recipe["jobs"] if j["group"] == "rush")
    recipe["jobs"] = [job]
    argv = job["argv"]
    for current, key in zip(job["ids"], ORDER, strict=True):
        file = f"{key}-1.21.8.zip"
        pack = DIST / "studies/bloom89/rush/legacy" / file
        if not pack.exists():
            pack = DIST / file
        if pack.exists() and digest(pack) != old["inputs"][key]["pack"]:
            raise ValueError(f"{key} 与原版实拍包不匹配")
        argv[argv.index(f"dist/{current}-1.21.8.zip")] = pack.relative_to(DIST.parent).as_posix()
    argv[argv.index("--ticks")+1] = ",".join(map(str, plan["ticks"]))
    argv[argv.index("--runs")+1] = "0"
    job.update(group="phase891", ids=ORDER, inputs=old["inputs"],
               images=len(ORDER)*len(plan["ticks"])*4)
    return recipe


def compare_sources(old, variants):
    """Permit a linked sequence, then a world-space animation. Keep artwork fixed."""
    def norm(doc):
        copy = deepcopy(doc)
        del copy["id"], copy["label"]
        return copy

    original = norm(old)
    a, b, c = map(norm, variants)
    motion = c["components"][0].pop("motion", None)
    if c != b or not motion:
        raise ValueError("迎风版只能增添空间运动")
    sequence = b["components"][0].pop("sequence", None)
    if a != original or b != a or not sequence:
        raise ValueError("联动版需要保留花潮原作和阵列成员，只增加编排规则")
    return dict(sequence=sequence, motion=motion)


def verify_editions(old, a, b, c):
    """Keep both controls identical. Test position and appearance separately for C."""
    counts = list(map(len, old))
    if (len(counts) != 320 or (max(counts), sum(counts)) != BUDGET[:2]
            or old != a or a != b):
        raise ValueError("花潮原作、联动及 0.89 实拍包须逐刻等价")
    if list(map(len, c)) != counts:
        raise ValueError("迎风版的逐刻发射量改变")
    def split_frame(commands):
        looks, points = Counter(), Counter()
        for line in commands:
            # These editions compile to dust with a compact SNBT argument.
            parts = line.split()
            if (len(parts) < 10 or parts[0] != b"particle"
                    or not parts[1].startswith(b"minecraft:dust{")
                    or not all(axis.startswith(b"~") for axis in parts[2:5])):
                raise ValueError("花潮对照需要原版彩尘和相对坐标")
            looks[tuple(parts[:2] + parts[5:])] += 1
            points[tuple(parts[2:5])] += 1
        return looks, points

    delta = []
    for tick, (before, after) in enumerate(zip(a, c, strict=True)):
        looks, points = split_frame(before)
        windy_looks, windy_points = split_frame(after)
        if looks != windy_looks:
            raise ValueError(f"迎风版在第 {tick} 刻改变了粒子外观或发射参数")
        delta.append((points - windy_points).total())
    if not any(delta):
        raise ValueError("迎风版未改变实际发射位置")
    return dict(changed=sum(n > 0 for n in delta), moved=sum(delta), timeline=delta)


def baseline(folder, group, commands):
    old_dir = folder.parent / "bloom89/leap"
    old = pack_path(old_dir, "bloom89")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "bloom89")
    manifest(old, "bloom89", digest(source("bloom89")))
    if digest(old) != entry["sha256"]:
        raise ValueError("花潮参考包与 0.89 首采记录不同")
    ids = FLOCK[2][1]
    changes = compare_sources(read(source("bloom89")), [read(source(key)) for key in ids])
    shots = [ordered(pack_path(folder / "rush", key)) for key in ids]
    delta = verify_editions(ordered(old), *shots)
    for item, key, rows in zip(group["ids"], ids, shots, strict=True):
        if (item["id"] != key or (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("花潮三版顺序、预算或逐刻收包数不符")
    return dict(id="bloom89", sha256=entry["sha256"], source=digest(source("bloom89")),
                costs=entry["costs"], equivalent=list(ids[:2]), layout=list(ids),
                compared=BUDGET[1], **changes, **delta)


def report(folder=HOME):
    dual.report(folder, SERIES, baseline, MOMENTS)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--plan", choices=("vanilla", "complementary"))
    mode.add_argument("--plan-phase", choices=("vanilla", "complementary"))
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--review", nargs=2, metavar=("GROUP", "STAGE"))
    mode.add_argument("--ledger", action="store_true")
    mode.add_argument("--page", action="store_true")
    args = parser.parse_args()
    if args.plan:
        print(json.dumps(profile_plan(args.plan), ensure_ascii=False, indent=2))
    elif args.plan_phase:
        print(json.dumps(phase_profile_plan(args.plan_phase), ensure_ascii=False, indent=2))
    elif args.review:
        group, stage = args.review
        if group not in dict(FLOCK) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage, FLOCK, CAPS))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
