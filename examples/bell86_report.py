"""Verify the wind bell and measure the motion- and order-driven rain arrangements."""
import argparse
from collections import Counter
import json
from pathlib import Path
from zipfile import ZipFile

import leap74_report as common
import snow78_report as dual
from choreo_report import DIST, BELL, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
from autumn80_report import ColorSeries
from pearl84_report import BUDGET, sample_regions, water_delta
from swift72_report import digest, read, source

HOME = DIST / "studies/bell86"
CAPS = dict(bell86=BUDGET, tone86=(12, 2022, 114),
            **dict.fromkeys(BELL[1][1], (12, 948, 54)),
            **dict.fromkeys(BELL[2][1], BUDGET))
# Capture all three strikes, their individual layer onsets, and the
# staggered echo of each. Use the same six cuts for both renderers.
TICKS = {
    "leap": [1, 26, 48, 60, 72, 90, 111, 120, 123, 124, 125, 132, 150, 171,
             180, 183, 184, 185, 192, 204, 222, 225, 226, 227, 234, 243, 303],
    "practice": [1, 8, 32, 60, 78, 84, 90, 93, 105, 117, 129, 135, 137, 138,
                 141, 143, 144, 153, 165, 171, 174, 180, 182, 186, 204, 216, 228],
    "rush": [1, 26, 48, 60, 72, 90, 111, 120, 123, 124, 125, 132, 138, 150, 171, 180,
             183, 184, 185, 192, 198, 204, 222, 225, 226, 227, 234, 240, 243, 261, 303, 309],
}
MOMENTS = {
    "leap": [72, 123, 132, 183, 225, 243],
    "practice": [90, 135, 138, 144, 171, 186],
    "rush": [123, 132, 183, 192, 225, 234],
}


def water_regions(folder, group, groups=BELL, moments=MOMENTS["rush"]):
    keys = groups[2][1]
    if group["name"] != "rush" or [item["id"] for item in group["ids"]] != list(keys):
        raise ValueError("对照三版顺序有误")
    tracks = [ordered(pack_path(folder / "rush", key)) for key in keys]
    # Both variants change pixels. Retain multiplicities and subtract only
    # the material still shared across all three versions at this tick.
    fixed = [list((Counter(a) & Counter(b) & Counter(c)).elements())
             for a, b, c in zip(*tracks, strict=True)]
    return sample_regions(folder, group, keys, moments, fixed, tracks)


def attach_counter_evidence(folder, proof, peaks, groups=BELL):
    """Keep real per-tick counters on resumed trials without inferring any GC pauses."""
    from hashlib import sha256
    by_raw = {p["raw"]: p for p in peaks}
    for run in proof["runs"]:
        if "clientClock" in run:
            continue
        p = by_raw[run["raw"]]
        if p["series"] not in ("recheck", "quiet"):
            raise ValueError("主测缺少客户端时钟记录")
        group, slot = next((name, "ABC"[ids.index(p["id"])]) for name, ids in groups if p["id"] in ids)
        with ZipFile(folder / group / (p["series"] + ".zip")) as z:
            raw = z.read(f"{slot}/{p['view']}/live-{p['trial']}/raw.json")
        if sha256(raw).hexdigest() != run["raw"]:
            raise ValueError("复测客户端计数器与实时回执不符")
        data = json.loads(raw)
        fs = data["fences"]
        host = data["diagnostics"]["host"]
        if (not host or len(fs) != run["ticks"] or
                any(f.get(k, -1) < 0 for f in fs for k in ("gcMs", "gcCount"))):
            raise ValueError("复测缺少逐刻回收计数或宿主心跳")
        run["counterEvidence"] = dict(counterSamples=len(fs), hostIntervals=len(host))


def clock_coverage(proof):
    """Report coverage independently from the number of pauses detected."""
    clocks = [r.get("clientClock", r.get("counterEvidence", {})) for r in proof["runs"]]
    events = [e for r in proof["runs"] for e in r["incidents"]]
    for e in events:
        aligned = e.get("clockCoverage")
        if aligned is None:
            if e.get("clientGcMs") is not None or e.get("hostGapMs") is not None:
                raise ValueError("缺少时间对齐证据，不能使用客户端 GC 或宿主心跳数据")
            continue
        if (any(e[k] != aligned[k] for k in ("clientGcMs", "hostGapMs"))
                or (e["clientGcMs"] == 0 and
                    (aligned["bracketGcCount"], aligned["bracketGcMs"]) != (0, 0))
                or (e["hostGapMs"] is not None and aligned["hostIntervals"] < 1)):
            raise ValueError("客户端 GC 或宿主心跳的覆盖证据不匹配")
    return dict(runs=len(clocks), gcLogs=sum(bool(c.get("logRead")) for c in clocks),
                pulses=sum(c.get("hostIntervals", 0) for c in clocks),
                counterSamples=sum(c.get("counterSamples", 0) for c in clocks),
                windows=len(events),
                measuredGc=sum(e.get("clientGcMs") is not None for e in events),
                measuredHost=sum(e.get("hostGapMs") is not None for e in events))


def budget_reviews(peaks, groups=BELL):
    """Like timing alerts, a single overrun requires the same-camera controls, twice."""
    played = {(p["series"], p["id"], p["view"], p["trial"]) for p in peaks}
    for p in peaks:
        phase = {"profile": "recheck", "recheck": "quiet"}.get(p["series"])
        if phase is None or p["peak"] <= p["limit"]:
            continue
        keys, = (ids for _, ids in groups if p["id"] in ids)
        if not all((phase, key, p["view"], trial) in played for key in keys for trial in (1, 2)):
            raise ValueError(f"{p['id']} 的 {p['view']} 在场超限，缺少同机位 {phase} 两轮复测")


def overrun_details(folder, peaks, groups=BELL):
    """Preserve the first actual peak and every over-budget tick for each affected replay."""
    from hashlib import sha256
    result = []
    for p in peaks:
        if p["peak"] <= p["limit"]:
            continue
        group, slot = next((name, "ABC"[ids.index(p["id"])]) for name, ids in groups if p["id"] in ids)
        with ZipFile(folder / group / (p["series"]+".zip")) as z:
            raw = z.read(f"{slot}/{p['view']}/live-{p['trial']}/raw.json")
        samples = json.loads(raw)["samples"]
        if sha256(raw).hexdigest() != p["raw"] or max(x["alive"] for x in samples) != p["peak"]:
            raise ValueError("在场超限与首份实时回执不符")
        tick = next(x["tick"] for x in samples if x["alive"] == p["peak"])
        crossed = sorted({x["tick"] for x in samples if x["alive"] > p["limit"]})
        result.append(dict(**p, group=group, t=tick, ticks=crossed))
    return result


def review_views(root, stage, groups=BELL, caps=CAPS):
    """Derive the camera set from live receipts, even when only particle density crossed its limit."""
    ids = dict(groups)[root.name]
    if stage == "recheck":
        views = {row["view"] for row in read(root / "summary.json")["rows"]
                 if any(r["stalls"] or r["clientFrames"]["over"][0] for r in row["clocks"])}
        path, trials = root / "profile.zip", 1
    elif stage == "quiet":
        views = {r["view"] for r in read(root / "recheck/diagnosis.json")
                 if r["stalls"] or r["clientFrames"]["over"][0]}
        path, trials = root / "recheck.zip", 2
    else:
        raise ValueError("未知复测阶段")
    with ZipFile(path) as z:
        plan = json.loads(z.read("plan.json"))
        if tuple(p["id"] for p in plan["packs"]) != ids or plan["runs"] != trials:
            raise ValueError("复测目标与存档不符")
        for slot, key in zip("ABC", ids):
            for view in plan["views"]:
                for n in range(1, trials + 1):
                    raw = json.loads(z.read(f"{slot}/{view}/live-{n}/raw.json"))
                    if max(s["alive"] for s in raw["samples"]) > caps[key][2]:
                        views.add(view)
    return sorted(views)


class BellSeries(ColorSeries):
    moments = MOMENTS

    def captures(self, group):
        return TICKS[group]

    def live_evidence(self, folder, report):
        evidence = super().live_evidence(folder, report)
        budget_reviews(evidence["livePeaks"], self.groups)
        evidence["overruns"] = overrun_details(folder, evidence["livePeaks"], self.groups)
        attach_counter_evidence(folder, evidence["anomaly"], evidence["livePeaks"], self.groups)
        evidence["clientCoverage"] = clock_coverage(evidence["anomaly"])
        evidence["waterResponse"] = water_regions(folder, report["groups"][2], self.groups, self.moments["rush"])
        evidence["baseline"] = report["baseline"]
        return evidence


SERIES = BellSeries(BELL, (), CAPS, "bell86", "0.86.0", "docs/playback-0860.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"].update(MCFX_PHASES="1", MCFX_ISOLATED="1", MCFX_CLIENT_CLOCK="1")
    return plan


def verify_editions(old, original, motion, tempo):
    """Validate A exactly, B as appearance edits, C as a retiming of B."""
    if old != original:
        raise ValueError("听雨原作与 0.85 存档的发射顺序不符")
    if any(len(track) != 320 or (max(map(len, track)), sum(map(len, track))) != BUDGET[:2]
           for track in (old, motion, tempo)):
        raise ValueError("听雨三版时长、峰值或总量不符")
    _, b = water_delta(old, motion)
    _, c = water_delta(old, tempo)
    _, retimed = water_delta(motion, tempo)
    if any(r["total"] != r["candidate"] for r in b):
        raise ValueError("应势版每刻的发射量都应与原稿一致")
    changed = sum(x != y for first, second in zip(old, motion, strict=True)
                  for x, y in zip(first, second, strict=True))
    if changed != sum(r["added"] for r in b) or not 0 < changed <= 1230:
        raise ValueError("应势版无变化、改变了发射顺序或超出三个响应层预算")
    if not 0 < sum(r["added"] for r in c) <= 1230:
        raise ValueError("缓急版相对原作的变化不在响应层预算内")
    if (not 0 < sum(r["added"] for r in retimed) <= 105
            or not any(r["total"] != r["candidate"] for r in retimed)):
        raise ValueError("与应势版相比，缓急版应仅重排两次碎珠与一次映光的时刻")
    for row, before, delta in zip(c, b, retimed, strict=True):
        row.update(motion=before, tempo=delta)
    return c


def baseline(folder, group, commands):
    old_dir = folder.parent / "rain85/leap"
    old = pack_path(old_dir, "rain85")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "rain85")
    manifest(old, "rain85", digest(source("rain85")))
    if digest(old) != entry["sha256"]:
        raise ValueError("0.85 听雨参考包发生变化")
    ids = BELL[2][1]
    shots = [ordered(pack_path(folder / "rush", key)) for key in ids]
    timeline = verify_editions(ordered(old), *shots)
    for item, key, rows in zip(group["ids"], ids, shots, strict=True):
        if (item["id"] != key or (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("听雨三版顺序、预算或逐刻实收与编译结果不一致")
    return dict(id="rain85", sha256=entry["sha256"], source=digest(source("rain85")),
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
        if group not in dict(BELL) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
