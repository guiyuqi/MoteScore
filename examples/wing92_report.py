"""Audit split/rejoin choreography, archived swallow controls, live runs and paired views."""
import argparse
from copy import deepcopy
import json
from pathlib import Path

from bell86_report import review_views
from choreo_report import DIST, WING, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
from puff88_report import PuffSeries
from swallow91_report import compare_motion
from swift72_report import digest, read, source
import leap74_report as common
import snow78_report as dual

HOME = DIST / "studies/wing92"
LEDGER = DIST.parent / "docs/framing-0911.json"
BUDGET = (32, 8624, 488)
CAPS = dict(wing92=(45, 9138, 488), split92=(12, 2016, 114),
            **dict.fromkeys(WING[1][1], (12, 948, 54)),
            **dict.fromkeys(WING[2][1], BUDGET))
TICKS = {
    "leap": [1, 12, 24, 30, 48, 49, 60, 61, 66, 67, 72, 73, 87, 90, 105, 111, 113, 120,
             132, 144, 153, 162, 171, 191, 192, 216, 249],
    "practice": [1, 6, 12, 24, 36, 42, 48, 60, 72, 84, 90, 96, 108, 117, 120, 126,
                 127, 132, 144, 156, 168, 174, 180, 192, 204, 216, 228],
    "rush": [1, 24, 33, 41, 52, 66, 90, 100, 101, 105, 117, 120, 123, 135, 153, 154,
             168, 171, 174, 180, 186, 192, 195, 198, 210, 222, 223, 231, 246, 252, 270, 282],
}
MOMENTS = {
    "leap": [1, 60, 90, 120, 153, 249],
    "practice": [1, 48, 90, 120, 174, 228],
    "rush": [1, 90, 120, 171, 195, 252],
}
RATING = {"vanilla": [1, 90, 120, 171, 192, 195, 222, 231, 252], "shader": MOMENTS["rush"]}

# Reserve a separate sample for the preflight camera alarms, without folding
# extra vanilla poses into the paired cross-renderer control set.
TARGETS = {"side": [33, 41, 52, 100, 101], "top": [123], "front": [198], "detail": [198]}


def measure_pair(folder, group, tracks):
    import framing911 as frame
    wanted = sorted(set(RATING["vanilla"]).union(*TARGETS.values()))
    result = frame.multi(folder, group, tracks, dict(RATING, vanilla=wanted), targets=TARGETS)
    result.update(minecraft="1.21.8", component="swift",
                  sourceSha256={key: digest(source(key)) for key in WING[2][1]})
    for key in ("rows", "targeted"):
        result["regressions" if key == "rows" else "targetedRegressions"] = frame.regressions(
            result[key], "sy92_a")
    return result


def compare_sources(old, variants):
    """Only the formation and encounter channels may differ from the original."""
    def norm(doc):
        value = deepcopy(doc)
        del value["id"], value["label"]
        return value

    def channels(doc):
        group, = doc["components"]
        return {k:group.pop(k) for k in ("formation", "encounter") if k in group}

    a, b, c = map(norm, variants)
    if a != norm(old):
        raise ValueError("双燕原作需与 0.91 真源一致")
    original = channels(a)
    settings = []
    for candidate in (b, c):
        edit = channels(candidate)
        if candidate != a or not edit.get("formation", {}).get("clips") or edit == original:
            raise ValueError("只允许修改双燕的队形与交会，保留原作及粒子预算")
        settings.append(edit["formation"]["clips"])
    return settings


def verify_editions(old, a, b, c):
    counts = list(map(len, old))
    if len(counts) != 320 or (max(counts), sum(counts)) != BUDGET[:2] or old != a:
        raise ValueError("双燕原作与 0.91 逐刻指令不符")
    if any(list(map(len, track)) != counts for track in (b, c)):
        raise ValueError("双燕三版须逐刻保留粒子数")
    return dict(ab=compare_motion(a, b), ac=compare_motion(a, c), bc=compare_motion(b, c))


def baseline(folder, group, commands):
    old_dir = folder.parent / "swallow91/leap"
    old = pack_path(old_dir, "swal91")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "swal91")
    manifest(old, "swal91", digest(source("swal91")))
    if digest(old) != entry["sha256"] or digest(old) != read(LEDGER)["swallowPack"]:
        raise ValueError("对照原作需使用 0.91 的实拍包")
    ids = WING[2][1]
    settings = compare_sources(read(source("swal91")), [read(source(key)) for key in ids])
    tracks = [ordered(pack_path(folder / "rush", key)) for key in ids]
    changes = verify_editions(ordered(old), *tracks)
    for item, key, rows in zip(group["ids"], ids, tracks, strict=True):
        if (item["id"] != key or (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows]+[0]*80 != item["packets"]):
            raise ValueError("双燕三版预算或逐刻收包数不符")
    return dict(id="swal91", sha256=entry["sha256"], source=digest(source("swal91")),
                costs=entry["costs"], settings=settings, equivalent=list(ids[:1]), compared=BUDGET[1], changes=changes)


class WingSeries(PuffSeries):
    moments = MOMENTS

    def live_evidence(self, folder, report):
        import framing911 as frame
        evidence = super().live_evidence(folder, report)
        component, = read(source("wing92"))["components"]
        clips = component["formation"]["clips"]
        tracks = {k:ordered(pack_path(folder/"rush", k)) for k in WING[2][1]}
        result = measure_pair(folder, report["groups"][2], tracks)
        prior = read(LEDGER)
        if prior["previousSha256"] != digest(frame.PREVIOUS) or prior["swallow"]["method"] != result["method"]:
            raise ValueError("校准条件变化，需重新建立基线")
        reference = {(r["view"],r["tick"]):r["windows"] for r in prior["swallow"]["rows"]}
        for row in result["rows"]:
            if row["id"] != "sy92_a":
                continue
            match = reference.get((row["view"],row["tick"]))
            if match and any((a["area"], a["shared"]) != (match[k]["area"], match[k]["shared"])
                             for k,a in row["windows"].items()):
                raise ValueError("双燕对照版的投影与校准记录不一致")
        evidence.update(formationClips=clips, framing=result, calibration=dict(
            sha256=digest(LEDGER), trailAlerts=prior["trailAlerts"],
            closeups={k:min(s["pixels"] for s in r.values()) for k,r in prior["lowerEdge"].items()}))
        return evidence

    def length(self, group):
        return 320

    def captures(self, group):
        return TICKS[group]


SERIES = WingSeries(WING, (), CAPS, "wing92", "0.92.0", "docs/playback-0920.json")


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
        if group not in dict(WING) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage, WING, CAPS))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
