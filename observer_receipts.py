"""Read-only, fail-closed Observer comparisons for the optional MCP bridge.

Validate A/B/C rotation, complete camera grids, compiled sources, exact captures
and independent live telemetry. Online jobs use the same 6 px and 255 interval
measurements as the archived ink studies. No project writes or lab access here.
"""
from functools import cache
from hashlib import sha256
from io import BytesIO
import json
from math import isfinite
from pathlib import Path
import sys
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parent
GROUPS = ("rush", "echo", "reprise")
VIEWS = ("front", "side", "detail", "top")
CAMERAS = ((0, -55.4, 8, -180, .501), (-14, -55.4, 0, -90, .286),
           (0, -55, 6, -180, 4.479), (0, -39, 0, -180, 90))
STUDIES = {"kite75": ("fin", "0750"), "willow76": ("liu", "0760")}
COSTS = ("particle_commands", "peak_sites", "requested_particles", "peak_requested")
MAX_GAP_MS, MAX_FRAME_MS = 100, 50


def check(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return sha256(data).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def roll(items, index):
    return items[index:] + items[:index]


def pack_meta(path, item, plan):
    raw = path.read_bytes()
    with ZipFile(BytesIO(raw)) as z:
        manifest = json.loads(z.read("mcfx-manifest.json"))
        entries = manifest["outputs"]
        check(sorted(z.namelist()) == sorted([*entries, "mcfx-manifest.json"]) and
              all(digest(z.read(k)) == v for k, v in entries.items()), "数据包内容校验失败")
    stats = manifest["stats"]
    check(manifest["input_sha256"] == item["input_sha256"] and
          manifest["id"] == plan["id"] and manifest["minecraft_version"] == "1.21.8" and
          manifest["backend"] == "baked" and manifest["compiler_version"] == plan["compiler"] and
          manifest["duration_ticks"] == plan["duration"] and manifest["loop"] is False and
          stats["deployment"] == plan["policy"], "数据包与源、编译器、时长或预算策略不匹配")
    budget = {key: stats[key] for key in COSTS}
    check(budget == item["near"], "实测构建与近景预算不符")
    item = dict(item, sha256=digest(raw), namespace=manifest["namespace"])
    if not manifest["motion"] and plan["policy"]["mode"] == "report_only":
        sys.path.insert(0, str(ROOT / "observer-adapter"))
        try:
            from pulse_baseline import schedule
            # schedule imports the matching dispatch reader lazily. A fresh
            # MCP bridge has no earlier sample imports to put it on sys.path.
            commands = schedule(path, item["sha256"], item["packets"])
        finally:
            sys.path.pop(0)
        item["commands"] = [digest(b"\n".join(rows)) for rows in commands]
    return item


def cameras(plan):
    """Never interpret a missing receipt as a request for a smaller trial."""
    views = plan.get("views", VIEWS)
    check(isinstance(views, (tuple, list)) and views and all(v in VIEWS for v in views)
          and len(set(views)) == len(views), "请选择不重复的实验室机位")
    check(plan.get("passes", 18 * len(views)) == 18 * len(views), "机位与实测轮数不匹配")
    return views


def verify_plan(plan, expected, packs):
    check(plan["version"] == "1.21.8" and plan["views"] == list(cameras(expected)) and
          plan["runs"] == 1 and plan["length"] == expected["duration"] + 80 and
          plan["shots"] == sorted([1, *expected["slow"], *expected["fast"]]) and
          plan["lighting"] == "studio" and plan["aim"] == 3.15 and
          not plan.get("renderer") and
          plan.get("deployment") == expected.get("deployment", plan.get("deployment")),
          "需要同机位、同曝光、同长度和部署方式的原版轮次")
    for row, item in zip(plan["packs"], packs, strict=True):
        ns = item["namespace"]
        check(row["id"] == item["id"] and row["sha256"] == item["sha256"] and
              row["score"] == ns and row["function"] == ns + ":spawn" and
              row["duration"] == expected["duration"] and row["loop"] is False and
              row["costs"] == {k: item["near"][k] for k in COSTS[:2]}, "轮换次序、包摘要或成本不同")


def telemetry(data, mode, plan, item):
    meta = data["plan"]
    check(data["deployment"]["sha256"] == item["sha256"] and
          (data["width"], data["height"], data["particles"]) == (1280, 720, "ALL") and
          meta["mode"] == mode and meta["length"] == plan["length"] and
          meta["shots"] == (plan["shots"] if mode == "exact" else []), "采集条件或部署与计划不符")
    rows = data["fences"]
    check([r["tick"] for r in rows] == list(range(meta["length"])), "缺失收包刻")
    if "packets" in item:
        check([r["packets"] for r in rows] == item["packets"] + [0] * 80, "逐刻实收包数与计划不符")
    costs = item["near"]
    for key, total, peak in (("packets", "particle_commands", "peak_sites"),
                             ("requested", "requested_particles", "peak_requested")):
        counts = [r[key] for r in rows]
        check(min(counts) >= 0 and max(counts) == costs[peak] and
              sum(counts) == costs[total], "实收粒子总量或峰值与预算不符")
    if mode == "exact":
        samples = data["samples"]
        check([s["tick"] for s in samples] == list(range(meta["length"])), "逐刻采样缺失或重复")
        check(not any(r["packets"] or r["requested"] for r in rows[:2]) and
              not any(s["alive"] or s["pending"] for s in samples[:2]),
              "第 1 刻非空场，不能作背景")
        return None
    intervals = [b["elapsedMs"] - a["elapsedMs"] for a, b in zip(rows, rows[1:])]
    frames = [f["intervalMs"] for f in data["frames"]]
    check(frames and all(isfinite(t) and t >= 0 for t in intervals + frames), "实时钟无效")
    stalls = [i for i, t in enumerate(intervals, 1) if t > MAX_GAP_MS]
    incidents = [f["tick"] for f in data["frames"] if f["intervalMs"] > MAX_FRAME_MS]
    return dict(max_interval_ms=round(max(intervals), 4), max_frame_ms=round(max(frames), 4),
                stalls=len(stalls), client_incidents=len(incidents), receive_ticks=stalls, frame_ticks=incidents)


@cache
def pixel_tools():
    sys.path.insert(0, str(ROOT / "examples"))
    try:
        import temporal_pixels as tp
        from edge_pixels import interval_stats
    finally:
        sys.path.pop(0)
    return tp, interval_stats


def projected(lines, camera):
    """Reject clipped or enormous projections before allocating interpolated samples."""
    import numpy as np
    tp, _ = pixel_tools()
    curves = {k: tp.project(points, camera) for k, points in lines.items()}
    for line in curves.values():
        points = np.rint(line)
        check(points.shape == (256, 2) and np.isfinite(points).all() and
              ((points >= tp.RADIUS) & (points < [tp.WIDTH-tp.RADIUS, tp.HEIGHT-tp.RADIUS])).all(),
              "笔触超出指定机位公共测量范围，请调整构图或采样时刻")
    return curves


def check_projection(lines, views=VIEWS):
    for view in views:
        pos = CAMERAS[VIEWS.index(view)]
        camera = dict(zip(("x", "y", "z", "yaw", "pitch"), pos))
        for layers in lines.values():
            projected(layers, camera)


def measure(photos, camera, lines):
    """Foreground probe on deduplicated projected pixels and per-stroke segments."""
    import numpy as np
    from scipy.spatial import cKDTree
    tp, interval_stats = pixel_tools()
    blank = tp.rgb(BytesIO(photos[1]))
    previous = {}
    for tick in sorted(photos.keys() - {1}):
        pixels = tp.foreground(tp.rgb(BytesIO(photos[tick])), blank)
        tree = cKDTree(pixels)
        curves = projected(lines[str(tick)], camera)
        _, sites = tp.samples(list(curves.values()))
        arcs = {}
        for k, line in curves.items():
            arcs[k], previous[k] = interval_stats(line, tree, tick, previous.get(k))
        yield dict(tick=tick, sites=len(sites), missing=int(np.sum(tree.query(sites)[0] > tp.RADIUS)),
                   arcs=arcs)


def capture(folder, plan, items, group, seen, precomputed):
    with ZipFile(folder / "profile.zip") as z:
        check(len(z.namelist()) == len(set(z.namelist())), "档案存在重名回执")
        data = json.loads(z.read("plan.json"))
        check(data == read(folder / "plan.json"), "采集计划与 ZIP 不符")
        verify_plan(data, plan, items)
        state = read(folder / "checkpoint.json")
        check(state["plan"] == digest((folder / "plan.json").read_bytes()) and
              len(state["passes"]) == 6 * len(cameras(plan)) and state["timing"] and state["avoid_save"], "轮次未完整验收")
        for slot, item in zip("ABC", items, strict=True):
            for view in cameras(plan):
                pos = CAMERAS[VIEWS.index(view)]
                key = dict(group=group, view=view, slot=slot, id=item["key"])
                for mode, name in (("live", "live-1"), ("exact", "exact")):
                    prefix = f"{slot}/{view}/{name}"
                    files = state["passes"][prefix]["files"]

                    def checked(filename):
                        raw = z.read(f"{prefix}/{filename}")
                        check(digest(raw) == files[filename], f"{prefix}/{filename} 与采集摘要不符")
                        return raw

                    cam = json.loads(checked("camera.json"))
                    actual = tuple(cam[k] for k in ("x", "y", "z", "yaw", "pitch"))
                    check(actual == pos and cam["dimension"] == "minecraft:overworld", "机位偏移")
                    raw = json.loads(checked("raw.json"))
                    check({k: raw[k] for k in ("width", "height", "maxFps", "particles", "vsync")}
                          == state["settings"] == plan["settings"], "机位画质与原始采集不同")
                    token = raw["plan"]["id"]
                    check(token and token not in seen, "重复使用同一轮采集")
                    seen.add(token)
                    performance = telemetry(raw, mode, data, item)
                    if performance is not None:
                        yield dict(**key, **performance)
                    else:
                        photos = {t: checked(f"{t:04}.png") for t in data["shots"]}
                        if precomputed is None:
                            for row in measure(photos, cam, plan["lines"]):
                                yield dict(**key, **row)
                        else:
                            for t in data["shots"][1:]:
                                row = precomputed[group, key["id"], view, t]
                                check(row["slot"] == slot, "像素档案机位或轮次错误")
                                counts = row["counts"]
                                yield dict(**key, tick=t, sites=counts["tailSites"],
                                           missing=counts["tailMissing"], arcs=row["arcs"])


def metrics(rows):
    gaps = sum(row["missing"] for row in rows) / sum(row["sites"] for row in rows)
    arcs = [a for row in rows for a in row["arcs"].values()]
    return dict(gap=round(gaps, 6), longest_px=max(a["longestPx"] for a in arcs),
                vanished=sum(a["missing"] == a["sites"] for a in arcs))


def summarize(rows, plan):
    """Keep the paired rotation order. Never pool unlike speeds into a winner."""
    result = {}
    for segment in ("slow", "fast", "critical"):
        samples = [r for r in rows if r["tick"] in plan[segment]]
        rounds = [metrics([r for r in samples if r["group"] == group]) for group in GROUPS]
        by_view = {view: metrics([r for r in samples if r["view"] == view]) for view in cameras(plan)}
        result[segment] = dict(**metrics(samples), rounds=rounds, by_view=by_view)
    result["checkpoints"] = {}
    for tick in plan["critical"]:
        shots = [r for r in rows if r["tick"] == tick]
        # Compare the same stroke, camera and instant. An older worse gap on
        # a different stroke must not hide a new local break.
        local = {}
        for view in cameras(plan):
            for layer in plan["emitters"]:
                arcs = [r["arcs"][layer] for r in shots if r["view"] == view]
                local[view + "." + layer] = dict(longest_px=max(a["longestPx"] for a in arcs),
                                                 vanished=sum(a["missing"] == a["sites"] for a in arcs))
        result["checkpoints"][str(tick)] = dict(**metrics(shots), contours=local)
    return result


def compare(before, after, plan, original, candidate):
    """Report all gates, including matched A/A spread, even on a failed trial."""
    blocked, improvements, delta, controls = [], [], {}, []
    cap = plan.get("max_loss_px", 12)
    first = "unknown"
    if "commands" in original and "commands" in candidate:
        pairs = zip(original["commands"], candidate["commands"], strict=True)
        first = next((t for t, (x, y) in enumerate(pairs) if x != y), None)
    for name in ("slow", "fast", "critical"):
        if first is None or (isinstance(first, int) and first > max(plan[name])):
            controls.append(name)
        a, b = before[name], after[name]
        x = delta[name] = {}
        for key, margin in (("gap", .005), ("longest_px", 12)):
            diffs = [round(y[key]-z[key], 6) for z, y in zip(a["rounds"], b["rounds"], strict=True)]
            values = [r[key] for r in a["rounds"]]
            noise = round(max(values) - min(values), 6)
            change = round(b[key] - a[key], 6)
            x[key] = dict(change=change, paired=diffs, baseline_range=noise)
            label = f"{name}.{key}"
            # Noise controls the burden of evidence for gains. A noisy baseline
            # must never make a regression easier to accept.
            if change > (cap if key == "longest_px" else margin):
                blocked.append(label)
            if (name not in controls and change < -max(noise, margin) and sum(d < 0 for d in diffs) >= 2 and
                    max(diffs) <= margin):
                improvements.append(label)
        for view in cameras(plan):
            av, bv = a["by_view"][view], b["by_view"][view]
            if (bv["vanished"] > av["vanished"] or bv["longest_px"] > av["longest_px"] + cap or
                    bv["gap"] > av["gap"] + .02):
                blocked.append(f"{name}.{view}")
    for tick, a in before["checkpoints"].items():
        b = after["checkpoints"][tick]
        for key, prior in a["contours"].items():
            now = b["contours"][key]
            if now["longest_px"] > prior["longest_px"] + cap or now["vanished"] > prior["vanished"]:
                blocked.append(f"tick.{tick}.{key}")
    if not improvements:
        blocked.append("within_repeat_noise")
    return dict(delta=delta, gains=improvements, blocked=blocked, first_change=first, control_segments=controls)


def retest_window(segments, tick):
    """Use observed neighbours only. Keep the nearest opposite-speed check separate."""
    phases = ("slow", "fast")
    ticks = set(segments["slow"] + segments["fast"])
    check(type(tick) is int and tick in ticks, "定向复测需要原记录中的有效刻")
    around = {tick}
    for direction in (-1, 1):
        for step in (1, 2):
            t = tick + direction * step
            if t not in ticks:
                break
            around.add(t)
    return dict(critical=sorted(around),
                **{phase: sorted(around.intersection(segments[phase])) or
                   [min(segments[phase], key=lambda t: (abs(t-tick), t))] for phase in phases})


def find_retests(plan, frames, variants, ids):
    """Propose disjoint windows, without counting a matched command prefix as a loss."""
    grid = {(r["view"], r["tick"], r["id"], r["group"]): r["arcs"] for r in frames}

    def sample(view, t, key, layer):
        arcs = [grid[view, t, key, group][layer] for group in GROUPS]
        return ([a["longestPx"] for a in arcs], sum(a["missing"] == a["sites"] for a in arcs),
                sum(a["missing"] for a in arcs) / (255 * len(arcs)))

    losses = []
    for view in cameras(plan):
        for t in plan["slow"] + plan["fast"]:
            for key in ids[1:]:
                first = variants[key]["first_change"]
                if first is None or (isinstance(first, int) and first > t):
                    continue
                for layer in plan["emitters"]:
                    a, av, ag = sample(view, t, ids[0], layer)
                    b, bv, bg = sample(view, t, key, layer)
                    loss = round(max(b) - max(a), 4)
                    count = sum(y > x for x, y in zip(a, b))
                    noise = round(max(a) - min(a), 4)
                    gap = round(bg - ag, 6)
                    if bv <= av and loss <= 0 and gap <= .02:
                        continue
                    risk = (bv > av, loss > plan.get("max_loss_px", 12), t in plan["critical"],
                            count >= 2 and loss > noise, loss, gap)
                    row = dict(view=view, tick=t, layer=layer, candidate=key,
                               lost_takes=bv-av, gap_change=gap, longest_change_px=loss,
                               paired_worse=count, baseline_range_px=noise,
                               paired_px=[round(y-x, 4) for x, y in zip(a, b)],
                               passes=18, **retest_window(plan, t))
                    losses.append((risk, row))
    picks = []
    for _, row in sorted(losses, key=lambda pair: pair[0], reverse=True):
        if not any(row["view"] == pick["view"] and set(row["critical"]) & set(pick["critical"])
                   for pick in picks):
            picks.append(row)
            if len(picks) == 4:
                break
    return picks


def subset_metrics(plan, items, frames):
    """Compare the same shots separately from the initial all-view ranking."""
    views, ticks = cameras(plan), set(plan["slow"] + plan["fast"])
    chosen = [r for r in frames if r["view"] in views and r["tick"] in ticks]
    return {item["key"]: summarize([r for r in chosen if r["id"] == item["key"]], plan)
            for item in items}


def study_pack(name, slot):
    key = STUDIES[name][0] + "_" + slot.lower()
    legacy = ROOT / f"dist/studies/{name}/rush/legacy/{key}-1.21.8.zip"
    return legacy if legacy.exists() else ROOT / f"dist/{key}-1.21.8.zip"


def rank(plan, items, frames, runs, extra=()):
    ids = [item["key"] for item in items]
    ticks = plan["slow"] + plan["fast"]
    expected = {(g, key, v) for g in GROUPS for key in ids for v in cameras(plan)}
    check(len(set(ids)) == 3 and len(set(ticks)) == len(ticks) and
          set(plan["critical"]) <= set(ticks) and all(plan[s] for s in ("slow", "fast", "critical")),
          "缺少版本或固定测量段")
    check(sorted((r["group"], r["id"], r["view"]) for r in runs) == sorted(expected) and
          sorted((r["group"], r["id"], r["view"], r["tick"]) for r in frames) ==
          sorted((*k, t) for k in expected for t in ticks), "回执缺失、重复或未配对")
    for row in frames:
        check(row["sites"] > 0 and 0 <= row["missing"] <= row["sites"] and
              set(row["arcs"]) == set(plan["emitters"]) and all(
                  a["sites"] == 255 and 0 <= a["missing"] <= 255 and
                  isfinite(a["longestPx"]) and a["longestPx"] >= 0 for a in row["arcs"].values()),
              "笔触被裁切或测量无效，当前机位无法完整比较")
    alerts = [r for r in [*runs, *extra] if r["stalls"] or r["client_incidents"]]
    inputs = {item["key"]: item for item in items}
    variants, eligible = {}, []
    for key in ids:
        per = [r for r in [*runs, *extra] if r["id"] == key]
        summary = summarize([r for r in frames if r["id"] == key], plan)
        summary["live"] = dict(runs=len(per), max_interval_ms=max(r["max_interval_ms"] for r in per),
                               max_frame_ms=max(r["max_frame_ms"] for r in per),
                               stalls=sum(r["stalls"] for r in per),
                               client_incidents=sum(r["client_incidents"] for r in per))
        variants[key] = summary
        if key != ids[0]:
            summary.update(compare(variants[ids[0]], summary, plan, items[0], inputs[key]))
            if alerts:
                summary["blocked"].append("playback_unstable")
            if not summary["blocked"]:
                eligible.append(key)
    winner = eligible[0] if len(eligible) == 1 else None
    if len(eligible) == 2:
        a, b = eligible
        if not compare(variants[a], variants[b], plan, inputs[a], inputs[b])["blocked"]:
            winner = b
        elif not compare(variants[b], variants[a], plan, inputs[b], inputs[a])["blocked"]:
            winner = a
        if winner is None:
            for key in eligible:
                variants[key]["blocked"].append("no_clear_leader")
    order = sorted(ids, key=lambda k: tuple(variants[k][s][m] for s, m in
                   (("critical", "vanished"), ("critical", "longest_px"), ("slow", "gap"), ("fast", "gap"))))
    limited = len(cameras(plan)) != len(VIEWS)
    if limited:
        for key in ids[1:]:
            variants[key]["blocked"].append("partial_views")
    return dict(evidence="observer_vanilla", baseline=ids[0], recommended=None if limited else winner,
                scope="local" if limited else "all_views",
                retests=find_retests(plan, frames, variants, ids),
                visual_order=order, variants=variants, alerts=alerts, max_loss_px=plan.get("max_loss_px", 12),
                inputs=[{k: v for k, v in r.items() if k not in ("commands", "packets")} for r in items],
                segments={k: plan[k] for k in ("slow", "fast", "critical")}, emitters=plan["emitters"],
                views=cameras(plan), rounds=GROUPS, frames=len(frames), live_runs=len(runs)+len(extra),
                note=("局部复测仅供诊断，不建议据此采纳整稿。" if limited else "") +
                     "按关键段消失、最长断口、慢快缺口排序。推荐还需通过分段、复测与停顿检查。"
                     "三轮极差为经验噪声范围，不能证明统计显著性。遮挡、相邻笔迹和余辉均可能影响缺口。")


def evaluate(plan, items, folders, precomputed=None, extra=(), *, reference=None):
    check(len({i["sha256"] for i in items}) == len({i["input_sha256"] for i in items}) == 3 and
          all(i["near"][k] <= items[0]["near"][k] for i in items for k in COSTS),
          "需要三份独立输入和构建，且不得增加峰值或总量")
    frames, runs, seen = [], [], set()
    initial = folders[GROUPS[0]]
    settings = read(initial / "checkpoint.json")["settings"]
    deployment = read(initial / "plan.json")["deployment"]
    check(deployment in ("auto", "reload"), "实测部署方式不受支持")
    plan = dict({"settings": settings, "deployment": deployment}, **plan)
    for i, group in enumerate(GROUPS):
        for row in capture(folders[group], plan, roll(items, i), group, seen, precomputed):
            (frames if "tick" in row else runs).append(row)
    result = rank(plan, items, frames, runs, extra)
    if reference is not None:
        # Keep the reference geometry / original per-frame measurements private to the
        # worker. Never retain a user document in a replay snapshot.
        reference.update(frames=frames, packets=[i["packets"] for i in items], policy=plan["policy"],
                         duration=plan["duration"], compiler=plan["compiler"], settings=settings,
                         deployment=deployment)
        if "lines" in plan:
            reference["lines"] = plan["lines"]
    if "retest" in plan:
        result["retest"] = dict(plan["retest"], delta={})
        for key, prior in plan["retest"]["previous"].items():
            now = result["variants"][key]
            result["retest"]["delta"][key] = {
                segment: {metric: round(now[segment][metric] - prior[segment][metric], 6)
                          for metric in ("gap", "longest_px", "vanished")}
                for segment in ("slow", "fast", "critical")}
    result["pixels"] = "ledger_bound_gallery" if precomputed is not None else "decoded_exact_png"
    if precomputed is None:
        result["runs"] = runs
    return result


def archived(name, *, reference=None):
    prefix, version = STUDIES[name]
    base = ROOT / "dist/studies" / name
    ledger = read(ROOT / f"docs/playback-{version}.json")
    report = (base / "gallery/report.json").read_bytes()
    check(digest(report) == ledger["sourceSha256"]["gallery/report.json"], "画廊与实测记录不符")
    gallery = json.loads(report)
    plan = dict(slow=[139, 165, 173, 191, 233, 245], emitters=["tail_high", "tail_low"],
                fast=([*range(154, 162), *range(182, 190), *range(250, 259)] if name == "kite75" else
                      [*range(154, 160), *range(182, 188), *range(246, 259)]),
                critical=[250, 254, 257, 258] if name == "kite75" else [246, 248, 250, 254, 257, 258],
                duration=300, compiler=ledger["version"])
    frames = gallery["pixels"]["frames"]
    table = {(r["group"], r["id"], r["view"], r["tick"]): r for r in frames}
    check(len(frames) == len(table) == 36 * (len(plan["slow"])+len(plan["fast"])), "档案画面不完整")
    items, folders, extra = [], {g: base / g for g in GROUPS}, []
    for tag in "abc":
        key = f"{prefix}_{tag}"
        path = study_pack(name, tag)
        if not items:
            with ZipFile(path) as z:
                plan["policy"] = json.loads(z.read("mcfx-manifest.json"))["stats"]["deployment"]
        exposure, = (r for r in gallery["groups"][2]["ids"] if r["id"] == key)
        item = dict(key=key, id=key, packets=exposure["packets"][:plan["duration"]], input_sha256=digest((ROOT / f"examples/{key}.mcfx.json").read_bytes()),
                    near=dict(zip(COSTS, [4546, 42, 4546, 42])))
        items.append(pack_meta(path, item, dict(plan, id=key)))
    ids = {p["key"]: p["sha256"] for p in items}
    main = []
    for row in ledger["runs"]:
        key = row["id"]
        if key not in ids:
            continue
        check(row["sha256"] == ids[key] and row["packets"] == 4546, "播放记录摘要或包数不同")
        if row["test"] == "profile":
            main.append((key, row["group"], row["view"], row["trial"]))
        else:
            extra.append(dict(id=key, group=row["group"], view=row["view"], test=row["test"],
                              trial=row["trial"], client_incidents=len(row["clientIncidents"]),
                              stalls=len(row["stalls"]), max_interval_ms=row["intervalMs"],
                              max_frame_ms=row["maxFrame"]))
    check(sorted(main) == sorted((k, g, v, 1) for k in ids for g in GROUPS for v in VIEWS),
          "播放记录主轮次不完整")
    if reference is not None:
        import gzip
        raw = gzip.decompress((ROOT / "examples/cloud71.centerlines.json.gz").read_bytes())
        check(digest(raw) == gallery["pixels"]["method"]["centerlinesSha256"], "实测参考线与归档不同")
        fish = json.loads(raw)["dian_c"]
        plan["lines"] = {str(t): {r["id"]: r["points"] for r in fish[str(t)] if r["id"] in plan["emitters"]}
                         for t in plan["slow"] + plan["fast"]}
    result = evaluate(plan, items, folders, table, extra, reference=reference)
    measured = gallery.get("pulse")
    pulse = ROOT / "dist/studies/pulse751/pulse.json"
    if name == "kite75" and pulse.is_file():
        baseline = read(ROOT / "docs/playback-0751.json")
        raw = pulse.read_bytes()
        check(digest(raw) == baseline["pulseSha256"], "重复测量档案摘要不同")
        measured = json.loads(raw)
        result["pulse_sha256"] = baseline["pulseSha256"]
    if measured is not None:
        control = measured["control"]
        for item in items:
            key = item["key"]
            expected = [t for t, (a, b) in enumerate(zip(items[0]["commands"], item["commands"], strict=True))
                        if a != b]
            check(expected == control["changed"][key], "命令逐刻差异与对照档案不符")
            for segment in ("slow", "fast"):
                sample, = (m for m in measured["baseline"]
                           if m["id"] == key and m["view"] == "all" and m["segment"] == segment)
                rounds = result["variants"][key][segment]["rounds"]
                check(sample["sha"] == item["sha256"] and sample["ticks"] == plan[segment] and
                      sample["rounds"] == len(GROUPS) and len(sample["samples"]) == len(GROUPS)
                      and all(r["group"] == g and round(r["rate"], 6) == actual["gap"] and
                              r["longestPx"] == actual["longest_px"]
                              for r, g, actual in zip(sample["samples"], GROUPS, rounds, strict=True)),
                      "重复测量的轮次、SHA 或结果与当前画廊不符")
        result["repeat_baseline_verified"] = True
    return result


if __name__ == "__main__":
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("study", choices=STUDIES)
    print(json.dumps(archived(cli.parse_args().study), ensure_ascii=False, indent=2, allow_nan=False))
