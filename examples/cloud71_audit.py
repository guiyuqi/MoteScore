"""Read-only audit of the four fastest Cloud 0.71 fish captures.

Run python3 -B examples/cloud71_audit.py [--study DIR] [--json].
Uses only the stored Observer ZIP, original packs, geometry and reports.
All percentages pool raw counts. Deltas compare C against A in percentage points.
"""
import argparse
from collections import Counter
import hashlib
import io
import json
import os
from pathlib import Path
import re
import sys
from zipfile import ZipFile

if __name__ == "__main__":
    sys.dont_write_bytecode = True

import numpy as np
from PIL import Image
from scipy.spatial import cKDTree

import temporal_pixels as tp

DEFAULT = Path(__file__).resolve().parents[1]/"dist/studies/cloud71"
IDS = ("dian_c", "rush_b", "rush_c")
COUNTS = ("samples", "misses", "crowded", "pixels", "distant")
ANGLES = (76, 77, 78)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def commands(root, pack, length):
    """Expand actual frame calls in order, including unoccupied ticks."""
    name = pack["id"]
    filename = name+"-1.21.8.zip"
    path = root/"rush/legacy"/filename
    if not path.exists():
        path = root.parents[1]/filename
    require(hashlib.sha256(path.read_bytes()).hexdigest() == pack["sha256"], f"{name} 与实拍包不同")
    frames = [[] for _ in range(length)]
    with ZipFile(path) as z:
        ns = json.loads(z.read("mcfx-manifest.json"))["namespace"]
        prefix = f"data/{ns}/function"
        schedule = z.read(prefix+"/tick.mcfunction").decode()
        rule = re.compile(r"matches (\d+)(?:\.\.(\d+))? run function " + re.escape(ns)
                          + r":frames/(\d+)$", re.MULTILINE)
        for start, end, key in rule.findall(schedule):
            body = z.read(f"{prefix}/frames/{key}.mcfunction").splitlines()
            for t in range(int(start), int(end or start)+1):
                frames[t].extend(c for c in body if c.startswith(b"particle "))
    require(sum(map(len, frames)) == pack["costs"]["particle_commands"], f"{name} 逐刻指令不全")
    return frames


def pooled(frames, ticks):
    """Use separate denominators for curve coverage and off-curve pixels."""
    result = {}
    for name in IDS:
        n = {k: sum(frames[t][name][k] for t in ticks) for k in COUNTS}
        result[name] = dict(**n, gap=100*n["misses"]/n["samples"], outside=100*n["distant"]/n["pixels"])
    result["delta"] = {k: result[IDS[2]][k]-result[IDS[0]][k] for k in ("gap", "outside", "misses")}
    return result


def png(raw):
    with Image.open(io.BytesIO(raw)) as im:
        require(im.size == (1280, 720) and im.format == "PNG", "Observer 尺寸或格式不符")
        return np.asarray(im.convert("RGB"), dtype=np.int16)


def analyze_view(z, view, camera, report, geometry, ticks, frames, accents):
    baseline = report["blank"]
    empty = z.read(f"A/{view}/exact/0001.png")
    require(hashlib.sha256(empty).hexdigest() == baseline["sha256"][view], "空场摘要不符")
    blank = png(empty)
    measured = report["rush"]["views"][view]
    values = {angle: {} for angle in ANGLES}
    tail = {}
    captures = {}
    for slot, name in zip("ABC", IDS, strict=True):
        prefix = f"{slot}/{view}/exact/"
        actual = json.loads(z.read(prefix+"camera.json"))
        require(all(actual[k] == v for k, v in camera.items()), f"{prefix} 机位变化")
        raw = json.loads(z.read(prefix+"raw.json"))
        require([m["packets"] for m in raw["fences"]] == list(map(len, frames[name])), f"{prefix} 收包不符")
        if slot == "A":
            require(not any(s["alive"] or s["pending"] for s in raw["samples"][:2]), "空场已有粒子")
        for t in ticks:
            diff = np.abs(png(z.read(prefix+f"{t:04}.png"))-blank)
            captures[t, name] = np.argwhere(np.any(diff > 32, axis=2))[:, ::-1]

    for t in ticks:
        extra = accents.get(t-1, []) + accents.get(t, [])
        for angle in ANGLES:
            paths = [tp.project(line, camera, angle) for line in tp.curves(geometry, t).values()]
            graph, sites = tp.samples(paths)
            require(len(graph) == len(sites), f"{view}/{t}/{angle}° 中心线有裁边")
            graph = np.concatenate([graph, tp.project(extra, camera, angle)])
            row = values[angle][t] = {}
            for name in IDS:
                counts = tp.counts(captures[t, name], graph, sites)
                row[name] = counts
                if angle == 77:
                    saved = measured["frames"][str(t)][name]
                    require(all(counts[k] == saved[k] for k in COUNTS), f"{name}/{view}/{t} 实拍与报告不符")
        # Keep the PNG fixed. On skipped emission ticks, quantify the effect
        # of comparing it with the latest emitted pose instead of the live pose.
        if not frames[IDS[0]][t]:
            previous = max(k for k in range(t) if frames[IDS[0]][k])
            tail[t] = {}
            for pose in (previous, t):
                points = tp.curves(geometry, pose)["tail_high"]
                _, sites = tp.samples([tp.project(points, camera)])
                tail[t][pose] = {n: round(100*float(np.mean(cKDTree(captures[t, n]).query(sites)[0] > 6)), 4)
                                 for n in IDS}

    totals = {angle: pooled(values[angle], ticks) for angle in ANGLES}
    for name in IDS:
        require(all(totals[77][name][k] == measured["fastTotals"][name][k] for k in COUNTS),
                f"{name}/{view} 快速四刻汇总不符")
    return dict(byFov=totals, byTick={t: pooled(values[77], [t]) for t in ticks},
                without={t: pooled(values[77], [k for k in ticks if k != t]) for t in ticks},
                upperTailGapByPose=tail)


def audit(root):
    root = Path(root).resolve()
    doc = json.loads((root/"lan70.json").read_bytes())
    report = doc["continuity"]
    raw = tp.load_centers(root)
    require(hashlib.sha256(raw).hexdigest() == report["centerlinesSha256"], "中心线摘要不符")
    geometry = json.loads(raw)["dian_c"]
    ticks = sorted(tp.RUSH, key=lambda t: tp.velocity(geometry, t), reverse=True)[:4]
    require(ticks == report["rush"]["fast"], "快速四刻与中心线速度不符")
    with ZipFile(root/"rush/profile.zip") as z:
        plan = json.loads(z.read("plan.json"))
        require(tuple(p["id"] for p in plan["packs"]) == IDS, "点睛组顺序不符")
        require(plan["views"] == ["front", "side", "detail", "top"], "点睛组机位不全")
        frames = {p["id"]: commands(root, p, plan["length"]) for p in plan["packs"]}
        a, c = frames[IDS[0]], frames[IDS[2]]
        require(all(list(map(len, a)) == list(map(len, f)) for f in frames.values()), "逐刻预算不一致")
        last = max(ticks)
        since = 1 + max(t for t in range(last+1) if a[t] != c[t])
        _, accents = tp.emissions(Counter((t, line) for t, lines in enumerate(a) for line in lines))
        views = {v: analyze_view(z, v, doc["cameras"][v], report, geometry, ticks, frames, accents)
                 for v in plan["views"]}
    return dict(fast=ticks, packets={t: [len(a[t-1]), len(a[t])] for t in ticks},
                sameCommandsAC=[since, last] if since <= last else None, views=views)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, default=Path(os.getenv("MCFX_CLOUD_STUDY", DEFAULT)))
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    result = audit(args.study)
    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False))
        return
    print("快速四刻按中心线速度排序", *result["fast"])
    print("各版前一刻与当刻的包数", result["packets"])
    print("截至末个测量刻，A 与 C 连续同序同指令的闭区间", result["sameCommandsAC"])
    print("以下比较 C 减 A，依次为缺口和线外占比差，单位为百分点。")
    for view, row in result["views"].items():
        print(view)
        for angle, metrics in row["byFov"].items():
            d = metrics["delta"]
            print(f"  {angle}°  {d['gap']:+.2f}  {d['outside']:+.2f}")
        for t, metrics in row["byTick"].items():
            d, drop = metrics["delta"], row["without"][t]["delta"]
            print(f"  第 {t} 刻  缺口点 {d['misses']:+d}  {d['gap']:+.2f}  {d['outside']:+.2f}"
                  f"  去掉此刻后  {drop['gap']:+.2f}  {drop['outside']:+.2f}")
        for t, poses in row["upperTailGapByPose"].items():
            print(f"  固定第 {t} 刻实拍，按不同姿态的上尾中心线计算缺口百分比", poses)
    print("快照包含随机寿命与旧粒子。邻近视角只改变计算投影，不能视为独立复拍。")


if __name__ == "__main__":
    main()
