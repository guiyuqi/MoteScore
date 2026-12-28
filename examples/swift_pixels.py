"""Compare three rotations of the same fast turn using the actual Observer PNGs.

No local rendering or replacement of individual exposures. The previous study's
four isolated ticks are a second endpoint, never pooled into the primary windows.
"""
from collections import Counter
from hashlib import sha256
import json

import numpy as np
from scipy.spatial import cKDTree

from temporal_pixels import (ALIGNMENT_LIMIT, FOV, HEIGHT, WIDTH, RADIUS, DISC,
                             counts, curves, emissions, foreground, load_centers,
                             method, project, rates, rgb, samples)

WINDOWS = [(154, 161), (182, 189), (250, 258)]
FAST = [t for lo, hi in WINDOWS for t in range(lo, hi+1)]
LEGACY = [161, 189, 258, 273]
SHOTS = [1, *FAST, 273]
FISH = ("swift_a", "swift_b", "swift_c")
ROUNDS = ("rush", "echo", "reprise")
TAILS = ("tail_high", "tail_low")


def coverage_roughness(previous, current):
    # Adjacent frames only. Compare the fraction of covered sites rather
    # than scene brightness, which also changes as the moving fish turns.
    if not previous or previous[0]+1 != current[0]:
        return dict(changes=0, changeSum=0)
    return dict(changes=1, changeSum=round(abs(current[1]-previous[1]), 8))


def summary(rows):
    # Pool counts, never average percentages of differently sized silhouettes.
    n = Counter()
    for row in rows:
        n.update(row)
    if not n["samples"] or not n["tailSites"]:
        raise ValueError("本组没有可见的轮廓")
    return dict(**n, **rates(n),
                tailGap=round(n["tailMissing"]/n["tailSites"], 6),
                tailDistance=round(n["tailDistanceSum"]/n["tailSites"], 4),
                variation=round(n["changeSum"]/n["changes"], 6) if n["changes"] else None)


def aggregation(records, ticks, names=FISH):
    # Selecting an isolated tick or the four sparse controls must not
    # silently include changes measured against omitted ticks.
    allowed = set(ticks)
    def selected(row):
        values = row["counts"]
        if row["tick"]-1 not in allowed:
            return dict(values, changes=0, changeSum=0)
        return values
    return {name: summary(selected(row) for row in records
                          if row["id"] == name and row["tick"] in allowed) for name in names}


def exposures(home, groups, cameras, commands, geometry, shots, rounds, names, *, on_tail=None):
    if any(group["shots"] != shots for group in groups):
        raise ValueError("快速运动窗口与约定的连续截帧不符")
    marks = {name: emissions(commands[name]) for name in names}
    # Eyes and fins are drawn outside the stroke sampler.
    accents = marks[names[0]][1]
    if any(accents != v[1] for v in marks.values()):
        raise ValueError("鱼眼或鱼鳍发生变化")
    records, blanks, errors, overlays = [], {}, {}, {}
    for view, camera in cameras.items():
        overlays[view] = {}
        reference = {}
        for t in shots[1:]:
            lines = {k: project(line, camera) for k, line in curves(geometry, t).items()}
            graph, sites = samples(list(lines.values()))
            _, tail = samples([lines[k] for k in TAILS])
            extra = accents.get(t-1, []) + accents.get(t, [])
            if not len(tail) or not len(sites) or len(extra) < 2:
                raise ValueError(f"{view} 第 {t} 刻尾线或参照点缺失")
            graph = np.concatenate([graph, project(extra, camera)])
            reference[t] = graph, sites, tail, tuple(lines[k] for k in TAILS)
            # Store the actual common centreline in screenshot pixel coordinates.
            overlays[view][t] = [np.round(lines[k][::4], 2).tolist() for k in TAILS]
        for tag, group in zip(rounds, groups, strict=True):
            frame_dir = "frames" if tag == "rush" else tag
            for slot, item in enumerate(group["ids"]):
                name = item["id"]
                prefix = home/"gallery"/frame_dir/name/view
                if any(item["packets"][:2]) or any(item["views"][view]["alive"][:2]):
                    raise ValueError(f"{prefix} 的第 1 刻并非空场")
                background = rgb(prefix/"0001.png")
                key = f"{tag}/{name}/{view}"
                blanks[key] = sha256((prefix/"0001.png").read_bytes()).hexdigest()
                prev = None
                calibration = []
                for t, (graph, sites, tail, lines) in reference.items():
                    pixels = foreground(rgb(prefix/f"{t:04}.png"), background)
                    if not len(pixels):
                        raise ValueError(f"{key} 第 {t} 刻没有变化像素")
                    tree = cKDTree(pixels)
                    origins = marks[name][0]
                    uv = project(origins.get(t-1, []) + origins.get(t, []), camera)
                    visible = uv[((uv >= 0) & (uv < [WIDTH, HEIGHT])).all(axis=1)]
                    calibration.extend(tree.query(visible)[0].tolist())
                    n = counts(pixels, graph, sites)
                    d = tree.query(tail)[0]
                    missing = int((d > RADIUS).sum())
                    sample = (t, missing/len(tail))
                    n.update(tailSites=len(tail), tailMissing=missing,
                             tailDistanceSum=round(float(d.sum()), 6),
                             **coverage_roughness(prev, sample))
                    prev = sample
                    records.append(dict(group=tag, slot="ABC"[slot], id=name, tick=t,
                                        view=view, counts=n))
                    if on_tail is not None:
                        on_tail(records[-1], lines, tree)
                if not calibration:
                    raise ValueError(f"{key} 无法校准投影")
                p90 = float(np.percentile(calibration, 90))
                if p90 > ALIGNMENT_LIMIT:
                    raise ValueError(f"{key} 两刻内发射点到实拍前景的距离 P90 为 {p90:.3f} px，超过校准限制")
                errors[key] = dict(p90=round(p90, 4), count=len(calibration))
    if len(records) != len(rounds)*len(names)*4*(len(shots)-1):
        raise ValueError("实拍帧数量与机位、轮次不符")
    return records, blanks, errors, overlays


def measure(home, groups, cameras, commands, peaks):
    raw = load_centers(home)
    geometry = json.loads(raw)["dian_c"]
    if set(peaks) != set(TAILS) or not all(any(lo <= p <= hi for p in values[:3]) for values in peaks.values()
               for lo, hi in WINDOWS):
        raise ValueError("预选连续窗口没有覆盖上下尾线各自的前三个独立速度峰")
    records, blanks, errors, overlays = exposures(
        home, groups, cameras, commands, geometry, SHOTS, ROUNDS, FISH)
    info = method(blanks, raw)
    info.update(blank=dict(tick=1, sha256=blanks), aperturePixels=DISC,
                primary="三次轮换顺序，同刻鱼尾投影以 6 px 为半径，主指标为连续窗口内尾线缺口比例，按像素数汇总。",
                secondary="variation 为相邻刻尾线缺口比例差的绝对值均值，不跨窗口。tailDistance 为尾线像素至最近前景的平均距离。全鱼另计高密、缺口及线外像素。",
                limitations="投影可能相互遮挡，前景含旧粒子，距离不等于真实物理位移。三轮可显示波动，不能代表所有客户端。",
                fast=FAST, legacy=LEGACY, peaks=peaks, maxError=ALIGNMENT_LIMIT)
    panels = {}
    for field in ("view", "group"):
        panels[field] = {key: aggregation([r for r in records if r[field] == key], FAST)
                         for key in sorted({r[field] for r in records})}
    panels["window"] = {f"{lo}–{hi}": aggregation(records, range(lo, hi+1)) for lo, hi in WINDOWS}
    panels["tick"] = {t: aggregation(records, [t]) for t in SHOTS[1:]}
    return dict(method=info, calibration=errors, fast=aggregation(records, FAST),
                legacy=aggregation(records, LEGACY), panels=panels,
                frames=records, overlay=overlays)
