"""Re-measure archived 0.90 views and attribute projected overlap to goose pairs.

The projection is a diagnostic mask; bright pixels inside the mask do not prove
occlusion, motion history length or actual 3-D contact. No image is rewritten.
"""
import argparse
from io import BytesIO
from itertools import combinations
from pathlib import Path

import numpy as np

import phase881 as p
import flock90_report as old
from bell86_report import water_regions
from swift72_report import write
from temporal_pixels import FOV

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "docs/occlusion-0901.json"
PREVIOUS = ROOT / "docs/playback-0900.json"
HISTORY = "e4547723ca420c074d555c0afe9d1c014a7024a66d6931de1b5e1de6c8e49c2d"
MEMBERS = ("leader", "west", "east")
RADIUS = 6
WINDOWS = (3, 12)
METHOD = dict(radiusPx=RADIUS, rgbThreshold=p.CONTRAST, windows=list(WINDOWS),
              size=[p.WIDTH, p.HEIGHT], fov=FOV, cameras=p.CAMS, origin=[0,-57,0],
              backgroundTick=1, eyeHeight=1.62)


def check_layers(lines, descriptors=None):
    """Use the sealed source's emission order only for these three-part geese.

    The animation repeats a left wing and neck, a right wing and tail, then
    just the bill. Verify each member boundary against its unchanging tint.
    """
    p.check(len(lines) == 320, "雁群时长错误")
    parts = []
    for t, commands in enumerate(lines):
        row = {key: [] for key in MEMBERS}
        # The third point of each wing, neck and tail vary in colour. The first
        # shoulder sample and bill have constant and distinctive tints.
        j = 0
        for delay, key, shoulder, bill in (
            (0, "leader", b"1,0.94,0.76", b"1,0.46,0.075"),
            (3, "west", b"0.82,0.8836,0.76", b"0.82,0.4324,0.075"),
            (6, "east", b"1,0.8366,0.5548", b"1,0.4094,0.05475")):
            u = t - delay
            if not 3 <= u <= 298:
                continue
            if u % 3 == 2:
                names = ["bill"]
            else:
                names = (["port", "starboard"][u % 3],) * (11 if u < 297 else 0)
                names += (["neck", "tail"][u % 3],) * 4
            if u < 297:
                tint = bill if u % 3 == 2 else shoulder
                p.check(j < len(commands) and commands[j].startswith(
                    b"particle minecraft:dust{color:[" + tint + b"],scale:"), f"第 {t} 刻成员顺序或颜色不符")
            for name in names:
                p.check(j < len(commands), f"第 {t} 刻缺少 {key} 的 {name}")
                xyz = commands[j].split()[2:5]
                p.check(len(xyz)==3 and all(k.startswith(b"~") for k in xyz), "需要相对位置")
                coord = tuple(float(k[1:] or 0) for k in xyz)
                if descriptors is not None:
                    item = descriptors[t]["points"][j]
                    label = name if key == "leader" else f"{key}_{name}"
                    p.check(item["layer"] == label and np.allclose(
                        coord, item["position"], atol=5.1e-7, rtol=0), f"第 {t} 刻来源不符")
                row[key].append(coord)
                j += 1
        p.check(j == len(commands), f"第 {t} 刻有未归属发射点")
        parts.append(row)
    return parts


def footprint(points, camera):
    """Six-pixel centre support, clipped without wrapping around the screen."""
    p.check(len(points), "缺少成员发射参考")
    centers = np.rint(p.project(points, camera)).astype(np.int32)
    offsets = np.arange(-RADIUS, RADIUS + 1)
    i, j = np.meshgrid(offsets, offsets)
    inside = i*i + j*j <= RADIUS*RADIUS
    x, y = centers.T
    x, y = x[:, None] + i[inside], y[:, None] + j[inside]
    ok = (x >= 0) & (x < p.WIDTH) & (y >= 0) & (y < p.HEIGHT)
    ids = np.unique((y*p.WIDTH+x)[ok])
    p.check(len(ids) and np.all(ok.any(axis=1)), "轮廓超出机位，不能当作无遮挡")
    return ids


def measure(masks, visible):
    """How often does a visible pixel have several possible contributing members?"""
    union, n = np.unique(np.concatenate(list(masks.values())), return_counts=True)
    shared = union[n > 1]
    def lit(ids):
        return int(visible[ids].sum())
    total = lit(union)
    p.check(total > 0, "未观察到轮廓，不能按零重叠计分")
    pairs = {}
    for a, b in combinations(masks, 2):
        ids = np.intersect1d(masks[a], masks[b], assume_unique=True)
        pairs[a + "/" + b] = [len(ids), lit(ids)]
    return dict(area=len(union), shared=len(shared), projected=round(len(shared)/len(union), 6),
                visible=total, ambiguous=lit(shared), ratio=round(lit(shared)/total, 6),
                unique={k:lit(np.setdiff1d(v, shared, assume_unique=True)) for k,v in masks.items()},
                pairs=pairs)


def lit_pixels(image, blank):
    def rgb(data):
        with p.rgb(BytesIO(data)) as f:
            return np.asarray(f, dtype=np.int16).reshape(-1, 3)
    return np.max(np.abs(rgb(image) - rgb(blank)), axis=1) > p.CONTRAST


def probe(parts, camera, tick, image, blank):
    visible = lit_pixels(image, blank)
    result = {}
    for window in WINDOWS:
        p.check(window <= tick + 1 <= len(parts), "轮廓采样窗口越界")
        masks = {k: footprint([pt for row in parts[tick+1-window:tick+1] for pt in row[k]],
                              camera) for k in MEMBERS}
        result[str(window)] = measure(masks, visible)
    return result


def nearest_border(parts, camera):
    """Full-animation clearance of emitted centres, independent of photographed ticks."""
    points = [(i, k, coord) for i, row in enumerate(parts) for k in MEMBERS for coord in row[k]]
    x, y = p.project([v[2] for v in points], camera).T
    distances = np.stack((x, p.WIDTH-x, y, p.HEIGHT-y))
    edge, i = np.unravel_index(distances.argmin(), distances.shape)
    t, member, _ = points[i]
    return dict(edge=("left", "right", "top", "bottom")[edge], tick=t, member=member,
                distance=round(float(distances[edge, i]), 2))


def bottom_margin(image, blank):
    """Count fully clear rows under the last changed pixel, including the visible dust's extent."""
    changed = np.flatnonzero(lit_pixels(image, blank))
    p.check(changed.size, "未观察到轮廓，无法估计下边距")
    return p.HEIGHT - 1 - int(changed[-1] // p.WIDTH)


def multi(folder, group, tracks, modes, *, background=None, edge_ticks=()):
    keys = tuple(item["id"] for item in group["ids"])
    receipts, ratings, seen, lower = {}, [], set(), {}
    geo = {k: check_layers(v) for k,v in tracks.items()}
    for mode, wanted in modes.items():
        archive = folder / ("shader" if mode == "shader" else "") / group["name"]
        own = 1 in wanted
        frames = {}
        def consume(renderer, view, slot, tick, pic):
            key = keys["ABC".index(slot)]
            frames[key, view, tick] = pic
        inputs = {k: {"pack": p.sha(p.pack_path(folder / group["name"], k))} for k in tracks}
        selected = sorted(set(wanted).union(edge_ticks)) if mode == "vanilla" else wanted
        receipt = p.capture(archive/"profile.zip", mode, keys, inputs, tracks, selected, seen, consume, blank=own)
        p.check(not receipt["missing"], "未拍到需要的时刻")
        receipts[mode] = receipt
        for key in tracks:
            if mode == "vanilla" and edge_ticks:
                base = frames[key, "detail", 1]
                lower[key] = {}
                for t in edge_ticks:
                    pic = frames[key, "detail", t]
                    lower[key][str(t)] = dict(pixels=bottom_margin(pic, base),
                                              image=p.digest(pic), blank=p.digest(base))
            for view in p.VIEWS:
                for t in wanted:
                    if t == 1:
                        continue
                    blank = frames[key,view,1] if own else background[mode,view]
                    pic = frames[key,view,t]
                    results = probe(geo[key], p.CAMS[view], t, pic, blank)
                    ratings.append(dict(id=key, view=view, tick=t, mode=mode, image=p.digest(pic),
                                        blank=p.digest(blank), windows=results))
    borders = {key: {view: nearest_border(parts, camera) for view, camera in p.CAMS.items()}
               for key, parts in geo.items()}
    result = dict(method=METHOD, receipts=receipts, rows=ratings, borders=borders)
    if lower:
        result["lowerEdge"] = lower
    return result


def calibrate(folder=old.HOME, points=None):
    """Recompute the old contrast controls from the sealed images and pack tracks."""
    p.check(p.sha(PREVIOUS) == HISTORY, "原版告警台账已变更")
    prior = p.read(PREVIOUS)
    record = folder / "gallery/report.json"
    p.check(p.sha(record) == prior["sourceSha256"]["gallery/report.json"], "原版实拍报告已变更")
    leap, _, rush = p.read(record)["groups"]
    archive = folder / "rush"
    keys = old.FLOCK[2][1]
    tracks = {k:p.ordered(p.pack_path(archive,k)) for k in keys}
    pins = {k:{"pack":p.sha(p.pack_path(archive,k))} for k in keys}
    backgrounds, seen, receipts = {}, set(), {}
    def validate(mode, view, slot, tick, pic):
        k = keys["ABC".index(slot)]
        kind = "shaded" if mode == "shader" else "frames"
        path = folder / "gallery" / kind / k / view / f"{tick:04}.png"
        p.check(pic == path.read_bytes(), "花潮归档图与画廊不符")
        if tick == 1 and slot == "A":
            backgrounds[mode, view] = pic
    for mode in ("vanilla", "shader"):
        where = folder / ("shader" if mode == "shader" else "") / "rush/profile.zip"
        receipts[mode] = p.capture(where, mode, keys, pins, tracks, old.MOMENTS["rush"],
                                   seen, validate, blank=True)
        p.check(not receipts[mode]["missing"], "花潮局部对照缺帧")
    measured = water_regions(folder, rush, old.FLOCK, old.MOMENTS["rush"])
    p.check(measured == prior["waterResponse"], "花潮对比度复算与原始测量不符")
    groups = old.compare_regions(measured)
    p.check(groups == prior["flowerContrast"], "花潮告警范围改变")
    flower = []
    for row in groups:
        if not row["opposite"] and not row["vanilla"] == row["shader"] == "below":
            continue
        out = dict(row)
        for mode in ("vanilla", "shader"):
            a,b,c = [measured[row["view"]][str(row["tick"])][mode][k]["contrast"] for k in keys]
            out[mode+"Contrast"] = [a,b,c]
            out[mode+"VsLower"] = round(c / min(a,b) - 1., 6)
        flower.append(out)
    ref = p.pack_path(folder/"leap","flock90")
    track = p.ordered(ref)
    if points:
        check_layers(track, p.read(points))
    # The previous shader series had no blank goose shot. Retain the exact
    # empty exposure of the A flower on the same lens and identify it by hash.
    stages = {"vanilla":[1,66,105,121,135,147,231], "shader":[66,147,231]}
    ratings = multi(folder, leap, {"flock90":track}, stages, background=backgrounds)
    return dict(format="mcfx-occlusion-0901-v1", minecraft="1.21.8", previousSha256=HISTORY,
                goosePack=p.sha(ref), goose=ratings, flowerReceipts=receipts, flowerAlerts=flower)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--points", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = calibrate(points=args.points)
    if args.check:
        p.check(result == p.read(LEDGER), "复算记录与封存不一致")
    else:
        write(LEDGER, result)
    print("已复算旧稿", len(result["goose"]["rows"]), "份雁群测量和",
          len(result["flowerAlerts"]), "处花潮告警")
