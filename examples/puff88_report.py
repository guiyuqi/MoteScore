"""Check three dandelions, the linked hall comparison, and their Observer receipts."""
import argparse
from collections import Counter
import json
from pathlib import Path
import leap74_report as common
import snow78_report as dual
from hall87_report import BellSeries, review_views
from choreo_report import DIST, PUFF, pack_path, scheduled_particles
from frost79_report import ordered
from edge73_report import manifest
from pearl84_report import BUDGET
from swift72_report import digest, read, source

HOME = DIST / "studies/puff88"
CAPS = dict(puff88=BUDGET, tuft88=(12, 2022, 114),
            **dict.fromkeys(PUFF[1][1], (12, 948, 54)),
            **dict.fromkeys(PUFF[2][1], BUDGET))
# Pair key poses with the starts and ends of the three wind envelopes.
# Preserve both the original strike and the new strike in the comparison.
TICKS = {
    "leap": [1, 26, 48, 60, 72, 90, 93, 96, 110, 117, 126, 135, 140, 150,
             156, 170, 183, 192, 204, 222, 225, 231, 252, 266, 282, 296, 303],
    "practice": [1, 8, 32, 53, 60, 78, 84, 90, 93, 95, 105, 117, 122, 129,
                 135, 138, 144, 153, 156, 165, 171, 174, 180, 186, 204, 216, 228],
    "rush": [1, 22, 48, 60, 72, 90, 111, 120, 123, 124, 125, 132, 138, 150, 171, 180,
             183, 184, 185, 192, 204, 222, 225, 226, 227, 231, 232, 233, 234, 240, 261, 303],
}
MOMENTS = {
    "leap": [93, 135, 183, 225, 252, 282],
    "practice": [60, 95, 122, 135, 144, 186],
    "rush": [123, 183, 192, 225, 231, 234],
}


class PuffSeries(BellSeries):
    moments = MOMENTS

    def cadence_layers(self, document):
        """Check generated copies against the source cadence, including explicit overrides."""
        layers = super().cadence_layers(document)
        for component in document.get("components", []):
            for instance in component.get("instances", []):
                if not instance.get("enabled", True) or instance.get("adopt") is not None:
                    continue
                for source_id in component["layers"]:
                    if source_id in layers:
                        layers.setdefault(f'{instance["id"]}_{source_id}', layers[source_id])
        return layers

    def captures(self, group):
        return TICKS[group]


SERIES = PuffSeries(PUFF, (), CAPS, "puff88", "0.88.0", "docs/playback-0880.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"].update(MCFX_MEMORY_GUARD="1", MCFX_PHASES="1", MCFX_ISOLATED="1", MCFX_CLIENT_CLOCK="1",
                               MCFX_CLIENT_OFFLINE="0")
    return plan


def verify_editions(old, a, b, c):
    """A is the archived original. B may reorder particles. C moves the eastern bell."""
    if old != a:
        raise ValueError("风过长廊原作与 0.87 存档的逐刻指令不一致")
    if any(len(track) != 320 or (max(map(len, track)), sum(map(len, track))) != BUDGET[:2]
           for track in (a, b, c)):
        raise ValueError("长廊三版时长、峰值或总量不符")
    timeline = []
    for first, linked, moved in zip(a, b, c, strict=True):
        u, v = Counter(first), Counter(moved)
        if Counter(linked) != u:
            raise ValueError("同源版须逐刻复现原作，包含位置、颜色、粒径和重复次数")
        removed, added = (u - v).total(), (v - u).total()
        timeline.append(dict(total=len(first), candidate=len(moved), removed=removed, added=added,
                             changed=max(removed, added)))
    # Moving the component affects its standing shape before any bell rings.
    # The last ripple also runs six ticks later, preserving totals over the full work.
    if not any(r["changed"] for r in timeline[:123]):
        raise ValueError("逐风版缺少起风前的东铃位移")
    if not any(r["total"] != r["candidate"] for r in timeline[225:]):
        raise ValueError("逐风版未在东铃触壁时重排发射时刻")
    return timeline


def wind_contacts(linked, moved):
    """Only the adopted eastern instance moves. Check the three arrival times from the wind."""
    from copy import deepcopy
    def content(work):
        return {k: v for k, v in work.items() if k not in ("id", "label")}
    ref = deepcopy(content(linked))
    component, = ref["components"]
    east, = (x for x in component["instances"] if x["id"] == "east")
    if (east.get("offset", [0, 0, 0]) != [0, 0, 0] or east.get("adopt") != "east"
            or east.get("delay", 0) != 0):
        raise ValueError("同源东铃须保留原来的挂点和时间")
    east["offset"] = [0.36, 0, 0]
    if ref != content(moved):
        raise ValueError("逐风版只能向东移动东铃 0.36 格")
    wind, = (m for m in linked["modulators"] if m["id"] == "wind")
    first = [next(r["at"] for r in linked["responses"] if r["id"] == key + "_pulse")
             for key in ("west", "middle", "east")]
    if first != [123, 183, 225] or wind["direction"] != [1, 0, 0] or wind["speed"] != 0.06:
        raise ValueError("同源版的三铃触壁时刻与风速不符")
    shift = round(east["offset"][0] / wind["speed"])
    return dict(linked=first, moved=[*first[:2], first[2]+shift], shift=shift)


def baseline(folder, group, commands):
    old_dir = folder.parent / "hall87/leap"
    old = pack_path(old_dir, "hall87")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "hall87")
    manifest(old, "hall87", digest(source("hall87")))
    if digest(old) != entry["sha256"]:
        raise ValueError("0.87 风过长廊参考包发生变化")
    ids = PUFF[2][1]
    shots = [ordered(pack_path(folder / "rush", key)) for key in ids]
    timeline = verify_editions(ordered(old), *shots)
    contacts = wind_contacts(*(read(source(key)) for key in ids[1:]))
    for item, key, rows in zip(group["ids"], ids, shots, strict=True):
        if (item["id"] != key or (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("长廊三版顺序、预算或逐刻实收与编译结果不一致")
    return dict(id="hall87", sha256=entry["sha256"], source=digest(source("hall87")),
                costs=entry["costs"], contacts=contacts, equivalent=list(ids[:2]), layout=list(ids),
                first=next(t for t, r in enumerate(timeline) if r["changed"]),
                changed=sum(r["added"] for r in timeline), compared=BUDGET[1], timeline=timeline,
                removed=sum(r["removed"] for r in timeline),
                retimed=sum(r["total"] != r["candidate"] for r in timeline))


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
        if group not in dict(PUFF) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage, PUFF, CAPS))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
