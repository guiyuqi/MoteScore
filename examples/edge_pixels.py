"""Recompute 0.73 tail coverage from Observer captures, in their acquisition order.

The primary counts retain 0.72's deduplicated pixel sampling. Continuity is
a separate endpoint on ordered, paired centreline intervals. It must never
depend on an order assigned by np.unique or a nearest point on the other tail.
"""
import json

import numpy as np

from swift_pixels import FAST, ROUNDS, TAILS, WINDOWS, aggregation, exposures
from temporal_pixels import ALIGNMENT_LIMIT, DISC, HEIGHT, RADIUS, WIDTH, load_centers, method

FISH = ("edge_a", "edge_b", "edge_c")
SLOW = [139, 165, 173, 191, 233, 245]
SHOTS = sorted([1, *FAST, *SLOW])
VIEWS = ("front", "side", "detail", "top")
INTERVALS = 255  # 256 ordered, matched material positions in cloud71.centerlines


def interval_stats(line, tree, tick, previous=None):
    """Track equal material indices even through a change of projected length."""
    if line.shape != (INTERVALS+1, 2) or not np.isfinite(line).all():
        raise ValueError("上下尾线各需 256 个可配对的投影点")
    probes = np.rint((line[1:]+line[:-1])*0.5).astype(int)
    valid = ((probes >= RADIUS) & (probes < [WIDTH-RADIUS, HEIGHT-RADIUS])).all(axis=1)
    missing = valid & (tree.query(probes)[0] > RADIUS)
    # Padded runs ensure that a break ending at the last point is included.
    bounds = np.flatnonzero(np.diff(np.r_[False, missing, False]))
    starts, ends = bounds[::2], bounds[1::2]
    lengths = np.r_[0., np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    px = lengths[ends]-lengths[starts]
    largest = int(np.argmax(ends-starts)) if len(starts) else None
    first, last = (int(starts[largest]), int(ends[largest])) if largest is not None else (0, 0)
    pairs = repeated = 0
    streak = missing.astype(int)
    if previous is not None and previous[0]+1 == tick:
        _, visible, run = previous
        pairs = int((valid & visible).sum())
        repeated = int((missing & (run > 0)).sum())
        streak += run*missing
    result = dict(sites=int(valid.sum()), missing=int(missing.sum()),
                  longestPx=round(float(px.max(initial=0)), 4),
                  longestArc=round((last-first)/INTERVALS, 6), arcRange=[first, last],
                  maxRun=int(streak.max()), pairs=pairs, repeated=repeated)
    return result, (tick, valid, streak)


def _capture():
    previous = {}

    def observe(row, lines, tree):
        row["arcs"] = {}
        for name, line in zip(TAILS, lines, strict=True):
            key = row["group"], row["id"], row["view"], name
            row["arcs"][name], previous[key] = interval_stats(
                line, tree, row["tick"], previous.get(key))
    return observe


def _summarize(rows, ticks):
    allowed = set(ticks)
    totals = aggregation(rows, allowed, FISH)
    # A short selection can start halfway through a longer recorded streak.
    # The last observed run is valid only inside the selected consecutive ticks.
    span = {}
    for tick in sorted(allowed):
        span[tick] = span.get(tick-1, 0) + 1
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


def measure(home, groups, cameras, commands):
    """Read the three fish groups after the two art/lesson groups."""
    if (tuple(g.get("name") for g in groups) != ("edge", "practice", *ROUNDS)
            or set(cameras) != set(VIEWS)):
        raise ValueError("0.73 需要两组作品、三轮鱼尾和四个相同机位")
    runs = groups[2:]
    for i, (tag, group) in enumerate(zip(ROUNDS, runs, strict=True)):
        if tuple(item["id"] for item in group["ids"]) != FISH[i:]+FISH[:i]:
            raise ValueError(f"{tag} 未按三版轮换次序采集")
        if group["shots"] != SHOTS:
            raise ValueError(f"{tag} 需要第 1 刻空场、25 个快刻和 6 个慢刻")
    raw = load_centers(home)
    geometry = json.loads(raw)["dian_c"]
    records, blanks, errors, overlays = exposures(
        home, runs, cameras, commands, geometry, SHOTS, ROUNDS, FISH, on_tail=_capture())
    info = method(blanks, raw)
    info.update(blank=dict(tick=1, sha256=blanks), aperturePixels=DISC,
                fast=FAST, slow=SLOW, maxError=ALIGNMENT_LIMIT, intervals=INTERVALS,
                primary="三轮换序、四个机位。快段和六个固定慢刻分别按去重后的尾线像素数汇总。慢刻沿用上一版的抽样位置，不代表本版的全部出借刻。",
                secondary="worstGap 为单帧尾线缺口最高值。variation 仅统计相邻游戏刻之间缺口比例的绝对变化。",
                continuity="上下尾线分别按共享中心线相邻点构成 255 个区间，检查投影中点的最近前景。"
                           "longestPx 是连续缺失区间的最长投影长度，longestArc 是最长连续区间数除以 255，"
                           "arcRange 左闭右开。maxRun 跟踪同一区间连续缺失的刻数。"
                           "repeatRate 是相邻两刻均缺失的区间数除以两刻均可见的配对区间数，跳刻和裁切均切断连续性。")
    panels = {}
    for label, field, keys, ticks in (("view", "view", VIEWS, FAST),
                                      ("slowView", "view", VIEWS, SLOW),
                                      ("group", "group", ROUNDS, FAST),
                                      ("slowGroup", "group", ROUNDS, SLOW)):
        panels[label] = {k: _summarize([r for r in records if r[field] == k], ticks) for k in keys}
    panels["window"] = {f"{lo}–{hi}": _summarize(records, range(lo, hi+1)) for lo, hi in WINDOWS}
    panels["tick"] = {t: _summarize(records, [t]) for t in SHOTS[1:]}
    return dict(method=info, calibration=errors, fast=_summarize(records, FAST),
                slow=_summarize(records, SLOW), panels=panels, frames=records, overlay=overlays)
