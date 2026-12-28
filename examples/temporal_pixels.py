"""Measure captured 0.71 PNGs against projections of the shared stroke centre lines.

Requires Pillow, NumPy and SciPy. No game, desktop renderer or image rewriting.
Reference curves come from independent dense sampling, shared across variants.
Two-tick emission envelopes are used only for camera checks and auxiliary marks.
"""
import gzip
import hashlib
import math
from collections import Counter
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops
from scipy.spatial import cKDTree

# The final orchid stroke finishes at 200. Its earliest leaf starts fading at
# 256. The fish turns after the last stroke has finished at 129.
ORCHID = (200, 212, 225, 241, 255)
RUSH = (132, 143, 152, 161, 171, 178, 189, 200, 215, 227, 243, 258, 273)
WIDTH, HEIGHT = 1280, 720
FOV = 77
CONTRAST = 32
ALIGNMENT_LIMIT = 2
RADIUS, OUTSIDE = 6, 16
DENSE = 0.40


def load_centers(folder):
    """Use the recorded geometry, falling back to the identical compressed copy."""
    archive = Path(__file__).with_name("cloud71.centerlines.json.gz")
    source = folder/"centerlines.json"
    raw = source.read_bytes() if source.exists() else gzip.decompress(archive.read_bytes())
    if source.exists() and archive.exists() and raw != gzip.decompress(archive.read_bytes()):
        raise ValueError("中心线与归档版本不一致")
    return raw


def method(blanks, raw):
    return dict(blank=dict(id="dian_c", tick=1, sha256=blanks), rgbThreshold=CONTRAST,
                verticalFov=FOV, origin=[0, -57, 0], eyeHeight=1.62, window=2,
                centerlinesSha256=hashlib.sha256(raw).hexdigest(), radiusPx=RADIUS, outsidePx=OUTSIDE, denseFraction=DENSE,
                geometry="同刻笔触中心线投影后按像素采样并去重，三版共用。点睛眼、鳍最近两刻的发射点只用于排除线外误判。",
                measure="圆内无变化像素记缺口，圆内变化像素比例达到阈值记高密。"
                        "远离取样线的变化像素计入线外。汇总先合并计数再相除。",
                limits="同机位相对同一笔触的近似，遮挡、笔宽、随机寿命和散射都会影响结果。"
                       "线外像素可能来自运动余辉或新增笔迹，无法据此辨认重影颗数。")


def rgb(path):
    with Image.open(path) as image:
        if image.format != "PNG" or image.size != (WIDTH, HEIGHT) or image.mode not in ("RGB", "RGBA"):
            raise ValueError(f"需要 1280 × 720 的彩色 Observer 原图 {path}")
        return image.convert("RGB")


def blank_frames(gallery, item):
    if item["id"] != "dian_c" or any(item["packets"][:2]):
        raise ValueError("点睛第 1 刻前已有发射，不可作为同机位空场")
    frames, hashes = {}, {}
    for view, data in item["views"].items():
        if any(data["alive"][:2]):
            raise ValueError(f"点睛 {view} 第 1 刻非空场")
        path = gallery/"frames"/item["id"]/view/"0001.png"
        frames[view] = rgb(path)
        hashes[view] = hashlib.sha256(path.read_bytes()).hexdigest()
    return frames, hashes


def foreground(frame, blank):
    r, g, b = ImageChops.difference(frame, blank).split()
    mask = ImageChops.lighter(r, ImageChops.lighter(g, b))
    y, x = np.nonzero(np.asarray(mask) > CONTRAST)
    return np.column_stack((x, y))


def project(points, camera, fov=FOV):
    """Observer camera looks down +Z at yaw 0. Pixel centres are zero-based."""
    yaw, pitch = map(math.radians, (camera["yaw"], camera["pitch"]))
    dx, dy, dz = (np.asarray(points) - [camera["x"], camera["y"]+1.62+57, camera["z"]]).T
    lateral = -dx * math.cos(yaw) - dz * math.sin(yaw)
    forward = -dx * math.sin(yaw) + dz * math.cos(yaw)
    depth = forward * math.cos(pitch) - dy * math.sin(pitch)
    if np.any(depth <= 0):
        raise ValueError("发射原点在机位后方，无法建立屏幕基准")
    scale = HEIGHT / (2 * math.tan(math.radians(fov/2)) * depth)
    u = WIDTH / 2 - .5 + lateral * scale
    v = HEIGHT / 2 - .5 - (dy * math.cos(pitch) + forward * math.sin(pitch)) * scale
    return np.column_stack((u, v))


def emissions(rows):
    """Group the original, verified vanilla commands by tick. No inferred particle lifetimes."""
    positions, accents = {}, {}
    for (t, command), copies in rows.items():
        fields = command.split()
        if fields[5:] != b"0 0 0 0 1 normal".split() or not all(x.startswith(b"~") for x in fields[2:5]):
            raise ValueError("轮廓基准需要静止的单颗粒子和相对坐标")
        xyz = tuple(float(x[1:] or b"0") for x in fields[2:5])
        positions.setdefault(t, []).extend([xyz]*copies)
        # The two exact colours belong to the protected eyes and the separate
        # skeleton layer of dian_c. They are not part of a brush centreline.
        if b"color:[1,0.072,0.037]" in command or b"color:[0.82,0.92,1]" in command:
            accents.setdefault(t, []).append(xyz)
    return positions, accents


def movement(positions, ticks):
    """Symmetric nearest-neighbour travel in world units per tick, not tracking identities."""
    result = {}
    for t in ticks:
        last = max(k for k in positions if k <= t)
        prev = max(k for k in positions if k < last)
        a, b = positions[prev], positions[last]
        d = np.concatenate([cKDTree(a).query(b)[0], cKDTree(b).query(a)[0]])/(last-prev)
        result[t] = dict(start=prev, end=last, mean=round(float(np.mean(d)), 6),
                         p90=round(float(np.percentile(d, 90)), 6))
    return result


def curves(geometry, tick):
    layers = geometry[str(tick)]
    values = {layer["id"]: np.asarray(layer["points"], dtype=float) for layer in layers}
    if len(values) != len(layers) or not values or any(
            p.ndim != 2 or p.shape[1] != 3 or len(p) < 2 or not np.isfinite(p).all()
            for p in values.values()):
        raise ValueError(f"第 {tick} 刻中心线缺失或损坏")
    return values


def velocity(geometry, tick):
    now, before = curves(geometry, tick), curves(geometry, tick-2)
    if now.keys() != before.keys() or any(now[k].shape != before[k].shape for k in now):
        raise ValueError(f"第 {tick} 刻无法配对同弧长中心线")
    motion = np.concatenate([np.linalg.norm(now[k]-before[k], axis=1) for k in now]) / 2
    return round(float(np.percentile(motion, 90)), 6)


def samples(paths):
    """Interpolate each dense line separately. Never bridge crossings or separate strokes."""
    segments = list(paths)
    for path in paths:
        length = np.linalg.norm(np.diff(path, axis=0), axis=1)
        for i in np.flatnonzero(length > 1):
            segments.append(np.linspace(path[i], path[i+1], math.ceil(length[i])+1))
    points = np.unique(np.rint(np.concatenate(segments)).astype(int), axis=0)
    # Discard centres with clipped search discs. Keep the unclipped reference
    # when computing the distance from foreground pixels to the graph.
    inside = ((points >= RADIUS) & (points < [WIDTH-RADIUS, HEIGHT-RADIUS])).all(axis=1)
    return points, points[inside]


def rates(count):
    def fraction(key, base):
        return round(count[key]/count[base], 6) if count[base] else None
    return dict(gap=fraction("misses", "samples"), dense=fraction("crowded", "samples"),
                outside=fraction("distant", "pixels"))


DISC = sum(x*x+y*y <= RADIUS**2 for x in range(-RADIUS, RADIUS+1) for y in range(-RADIUS, RADIUS+1))


def counts(pixels, graph, sites):
    hits = cKDTree(pixels).query_ball_point(sites, RADIUS, return_length=True)
    distance, _ = cKDTree(graph).query(pixels)
    return dict(samples=len(sites), misses=int((hits == 0).sum()),
                crowded=int((hits >= DISC*DENSE).sum()), pixels=len(pixels),
                distant=int((distance > OUTSIDE).sum()))


def measure(gallery, study, ticks, cameras, background, commands, geometry):
    """Keep all counts and projected positions so a viewer can inspect each segment."""
    name = study["ids"][0]["id"]
    positions, accents = emissions(commands[name])
    changed = {}
    for key, rows in commands.items():
        changed[key] = sum((commands[name]-rows).values())
        if key != name and not changed[key]:
            raise ValueError(f"{key} 与 {name} 全程发射相同，缺少时域对照")
        if name == "dian_c" and emissions(rows)[1] != accents:
            raise ValueError(f"{key} 的眼睛或鱼鳍与原版不同")
    summary = dict(baseline=name, ticks=ticks, views={}, changedCommands=changed)
    study["contours"] = {}
    if name == "dian_c":
        speeds = {t: velocity(geometry, t) for t in ticks}
        summary["speed"] = study["speed"] = speeds
        summary["fast"] = study["fast"] = sorted(ticks, key=speeds.get, reverse=True)[:4]
        summary["motion"] = {key: movement(emissions(rows)[0], ticks) for key, rows in commands.items()}
        summary["motionMethod"] = ("speed 为相同弧长点相隔 2 刻的位移除以 2 取 P90，fast 按此列出最快 4 个采样刻。"
                                   "motion 为最近两个非空发射批次的双向最近邻距离除以刻差，包含交错换点，不追踪单颗粒子。")
    for view, camera in cameras.items():
        frames = study["contours"][view] = {}
        sums = {p["id"]: Counter() for p in study["ids"]}
        fast_sums = {key: Counter() for key in sums}
        distances = {deg: [] for deg in (70, 76, FOV, 78)}
        for t in ticks:
            paths = [project(line, camera) for line in curves(geometry, t).values()]
            graph, sites = samples(paths)
            if not len(sites):
                raise ValueError(f"{view} 第 {t} 刻基准在画面外")
            origins = positions.get(t-1, []) + positions.get(t, [])
            if not origins:
                raise ValueError(f"第 {t} 刻缺少校准发射点")
            if name == "dian_c":
                extra = accents.get(t-1, []) + accents.get(t, [])
                if len(extra) < 2:
                    raise ValueError(f"第 {t} 刻缺少点睛的附加图层")
                graph = np.concatenate([graph, project(extra, camera)])
            # Only omit duplicate consecutive pixels from the visual overlay.
            outlines = []
            for path in paths:
                pixels = np.rint(path).astype(int)
                outlines.append(pixels[np.r_[True, np.any(np.diff(pixels, axis=0), axis=1)]].tolist())
            frame = frames[t] = dict(paths=outlines, measurements={})
            for i, item in enumerate(study["ids"]):
                path = gallery/"frames"/item["id"]/view/f"{t:04}.png"
                pixels = foreground(rgb(path), background[view])
                if i == 0:
                    if not len(pixels):
                        raise ValueError(f"{path} 基准画面缺少高对比像素")
                    tree = cKDTree(pixels)
                    uv = project(origins, camera)
                    visible = ((uv >= 0) & (uv < [WIDTH, HEIGHT])).all(axis=1)
                    for deg in distances:
                        errors, _ = tree.query(project(np.array(origins)[visible], camera, deg))
                        distances[deg].extend(errors.tolist())
                count = counts(pixels, graph, sites)
                if count["pixels"] != item["views"][view]["difference"][t]["pixels"]:
                    raise ValueError(f"{path} 变化像素数不符")
                sums[item["id"]].update(count)
                if t in summary.get("fast", ()):
                    fast_sums[item["id"]].update(count)
                frame["measurements"][item["id"]] = dict(**count, **rates(count))
        calibration = {}
        for degree, values in distances.items():
            if not values:
                raise ValueError(f"{view} 无可用投影样本")
            median, p90 = np.percentile(values, [50, 90])
            calibration[degree] = dict(n=len(values), medianPx=round(float(median), 3),
                                       p90Px=round(float(p90), 3))
        if calibration[FOV]["p90Px"] > ALIGNMENT_LIMIT:
            raise ValueError(f"{view} 发射原点至实拍变化像素距离 P90 超过 {ALIGNMENT_LIMIT} px，请核对投影 {calibration}")
        results = {key: dict(**n, **rates(n)) for key, n in sums.items()}
        row = summary["views"][view] = dict(calibration=calibration, totals=results,
                                            frames={t: v["measurements"] for t, v in frames.items()})
        if "fast" in summary:
            row["fastTotals"] = {key: dict(**n, **rates(n)) for key, n in fast_sums.items()}
        study["ids"][0]["views"][view]["alignment"] = calibration[FOV]
        study.setdefault("totals", {})[view] = results
        if "fastTotals" in row:
            study.setdefault("fastTotals", {})[view] = row["fastTotals"]
    return summary
