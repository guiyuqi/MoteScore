"""Score the 0.74 captures against unchanged, predeclared material curves.

A frame is keyed by (take, work, camera, tick), even after reshuffling the
works. The optional gallery overlays contain measured breaks in each take,
never the compiler's prediction. They are not part of the source PNGs.
"""
import json

import numpy as np

from edge_pixels import FAST, INTERVALS, ROUNDS, SHOTS, SLOW, TAILS, VIEWS, WINDOWS, interval_stats
from swift_pixels import aggregation, exposures
from temporal_pixels import ALIGNMENT_LIMIT, DISC, load_centers, method

FISH = ("fish_a", "fish_b", "fish_c")


def capture():
    previous, overlay = {}, {k: {} for k in VIEWS}

    def observe(row, lines, tree):
        view, tick = row["view"], row["tick"]
        row["arcs"] = {}
        anchors = overlay[view].setdefault(tick, {})
        for name, line in zip(TAILS, lines, strict=True):
            key = row["group"], row["id"], view, name
            stats, previous[key] = interval_stats(line, tree, tick, previous.get(key))
            streak = previous[key][2]
            # Half-open runs use indices into the exact 256-point line. A
            # clipped probe is never painted as a measured break.
            ends = np.flatnonzero(np.diff(np.r_[False, streak > 0, False]))
            stats["breaks"] = ends.reshape(-1, 2).tolist()
            if name not in anchors:
                anchors[name] = np.round(line, 2).tolist()
            row["arcs"][name] = stats
    return observe, overlay


def summarize(rows, ticks, fish=FISH):
    allowed = set(ticks)
    totals = aggregation(rows, allowed, fish)
    span = {}
    for t in sorted(allowed):
        span[t] = span.get(t-1, 0)+1
    for name, item in totals.items():
        selected = [r for r in rows if r["id"] == name and r["tick"] in allowed]

        def gap(row):
            return row["counts"]["tailMissing"]/row["counts"]["tailSites"]

        worst = max(selected, key=gap)
        arcs = [s for r in selected for s in r["arcs"].values()]
        adjacent = [s for r in selected if r["tick"]-1 in allowed for s in r["arcs"].values()]
        pairs = sum(s["pairs"] for s in adjacent)
        repeated = sum(s["repeated"] for s in adjacent)
        item.update(worstGap=round(gap(worst), 6),
                    worst={k: worst[k] for k in ("tick", "view", "group")},
                    longestPx=max(a["longestPx"] for a in arcs),
                    longestArc=max(a["longestArc"] for a in arcs),
                    maxRun=max(min(span[r["tick"]], a["maxRun"])
                               for r in selected for a in r["arcs"].values()),
                    pairs=pairs, repeated=repeated,
                    repeatRate=round(repeated/pairs, 6) if pairs else None)
    return totals


def attention(rows, tick=250, fish=FISH):
    """Preselected 0.73 blind spot. Include all three trials, even if all fail."""
    near = [r for r in rows if r["view"] == "detail" and r["tick"] == tick]
    if sorted((r["group"], r["id"]) for r in near) != sorted((g, k) for g in ROUNDS for k in fish):
        raise ValueError(f"近景第 {tick} 刻需要三次独立轮换、每轮三件作品")
    return {name: dict(gap=data["tailGap"], longestPx=data["longestPx"],
                       takes={r["group"]: round(r["counts"]["tailMissing"]/r["counts"]["tailSites"], 6)
                              for r in near if r["id"] == name})
            for name, data in summarize(near, [tick], fish).items()}


def measure(home, groups, cameras, commands, fish=FISH, windows=WINDOWS):
    fast = [t for lo, hi in windows for t in range(lo, hi+1)]
    shots = sorted([1, *fast, *SLOW])
    if len(fast) != 25 or len(set(shots)) != 32:
        raise ValueError("快速窗口应包含 25 个独立刻，不能与慢刻或空场重叠")
    if (tuple(g.get("name") for g in groups) != ("leap", "practice", *ROUNDS)
            or set(cameras) != set(VIEWS)):
        raise ValueError("需要两组作品、三轮鱼尾和四个相同机位")
    runs = groups[2:]
    for i, (tag, group) in enumerate(zip(ROUNDS, runs, strict=True)):
        if tuple(item["id"] for item in group["ids"]) != fish[i:]+fish[:i]:
            raise ValueError(f"{tag} 未按三版轮换次序采集")
        if group["shots"] != shots:
            raise ValueError(f"{tag} 需要第 1 刻空场、25 个快刻和 6 个慢刻")
    raw = load_centers(home)
    observe, overlay = capture()
    records, blanks, errors, _ = exposures(
        home, runs, cameras, commands, json.loads(raw)["dian_c"], shots, ROUNDS, fish,
        on_tail=observe)
    info = method(blanks, raw)
    info.update(blank=dict(tick=1, sha256=blanks), aperturePixels=DISC,
                fast=fast, slow=SLOW, maxError=ALIGNMENT_LIMIT, intervals=INTERVALS,
                primary="三轮换序、四个机位。快段和六个固定慢刻分别按去重后的尾线投影点数汇总。",
                secondary="近景第 250 刻单独比较三轮。相邻波动只统计同一窗口中前后两刻的缺口率绝对差。",
                continuity="两根尾线各有 255 个区间。逐段检查投影中点的最近前景。breaks 记录缺失区间的起止编号，"
                           "不包括终点。longestPx 取最长连续断线的像素长度。maxRun 跟踪同一区间连续缺失的刻数。"
                           "repeatRate 是相邻两刻均缺失的区间数除以两刻均可见的区间数。跳刻和裁切会中断计数。")
    def aggregate(rows, ticks):
        return summarize(rows, ticks, fish)

    panels = {}
    for label, field, keys, ticks in (("view", "view", VIEWS, fast),
                                      ("slowView", "view", VIEWS, SLOW),
                                      ("group", "group", ROUNDS, fast),
                                      ("slowGroup", "group", ROUNDS, SLOW)):
        panels[label] = {k: aggregate([r for r in records if r[field] == k], ticks) for k in keys}
    panels["window"] = {f"{lo}–{hi}": aggregate(records, range(lo, hi+1)) for lo, hi in windows}
    panels["tick"] = {t: aggregate(records, [t]) for t in shots[1:]}
    return dict(method=info, calibration=errors, fast=aggregate(records, fast),
                slow=aggregate(records, SLOW), panels=panels, frames=records,
                overlay=overlay, near250=attention(records, 250, fish))
