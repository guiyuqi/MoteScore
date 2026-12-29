"""Match independent exact captures and verify the identical-command control."""
from collections import defaultdict
import hashlib
import json
import re
from zipfile import ZipFile


def capture(archive, slot, plan, pack, exact):
    camera = json.loads(archive.read(f"{slot}/exact/camera.json"))
    condition = dict(camera={k: camera[k] for k in ("dimension","x","y","z","yaw","pitch")},
                     scene={k: plan[k] for k in ("lighting", "aim", "version", "length", "deployment")},
                     client={k: exact[k] for k in ("width", "height", "vsync", "maxFps", "particles")})
    first = min(plan["shots"])
    blank = hashlib.sha256(archive.read(f"{slot}/exact/{first:04}.png")).hexdigest()
    return dict(condition=condition, first=first, blank=blank, sha=pack["sha256"],
                run=exact["plan"]["id"], duration=pack["duration"], ticks=plan["shots"], slot=slot[0])


def schedule(path, expected, packets):
    """Expand frame ranges without sorting or deduplicating particle lines."""
    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"{path.name} 与实测数据包哈希不同，需使用当时的 ZIP")
    rows = [[] for _ in packets]
    with ZipFile(path) as z:
        ns = json.loads(z.read("mcfx-manifest.json"))["namespace"]
        root = f"data/{ns}/function"
        rule = re.compile(r"matches (\d+)(?:\.\.(\d+))? run function "
                          + re.escape(ns) + r":frames/(\d+)$", re.MULTILINE)
        for start, stop, frame in rule.findall(z.read(f"{root}/tick.mcfunction").decode()):
            if not 0 <= int(start) <= int(stop or start) < len(packets):
                raise ValueError("粒子帧调度越界")
            lines = z.read(f"{root}/frames/{frame}.mcfunction").splitlines()
            for tick in range(int(start), int(stop or start) + 1):
                rows[tick].extend(line for line in lines if line.startswith(b"particle "))
    if list(map(len, rows)) != packets:
        raise ValueError(f"{path.name} 发射行与实收包数不一致")
    return rows


def segments(method):
    result = {k: sorted(set(method[k])) for k in ("slow", "fast")}
    streak = []
    for tick in result["fast"] + [None]:
        if streak and tick != streak[-1]+1:
            result[f"{streak[0]}-{streak[-1]}"] = streak
            streak = []
        streak.append(tick)
    return result


def summarize(rows, wanted):
    """Use the common tick grid for *every* view and round before pooling counts."""
    common = set(wanted)
    for view_map in rows.values():
        for by_tick in view_map.values():
            common.intersection_update(by_tick)
    if not common:
        return None
    stats = []
    for group, view_map in rows.items():
        points = [by_tick[t] for by_tick in view_map.values() for t in sorted(common)]
        total = sum(p[1] for p in points)
        misses = sum(p[0] for p in points)
        if not total:
            return None
        stats.append(dict(group=group, misses=misses, sites=total,
                          rate=misses/total, longestPx=max(p[2] for p in points)))
    rates = [s["rate"] for s in stats]
    return dict(rounds=len(stats), samples=stats, ticks=sorted(common), excluded=sorted(set(wanted)-common),
                mean=sum(s["misses"] for s in stats)/sum(s["sites"] for s in stats), min=min(rates),
                max=max(rates), spread=max(rates)-min(rates))


def baseline(pixels, captures):
    method = pixels["method"]
    blank = method["blank"]
    seen, groups = set(), defaultdict(dict)
    for row in pixels["frames"]:
        group, item, view, tick = [row[k] for k in ("group", "id", "view", "tick")]
        cap = captures[group, item, view]
        if (cap["slot"] != row["slot"] or tick not in cap["ticks"] or cap["first"] != blank["tick"]
                or cap["blank"] != blank["sha256"][f"{group}/{item}/{view}"]):
            raise ValueError("画廊采样刻、机位或背景哈希不匹配")
        counts = row["counts"]
        count = counts["tailMissing"], counts["tailSites"]
        if not (0 <= count[0] <= count[1]):
            raise ValueError("尾线缺口分子分母越界")
        key = (item, group, view, tick)
        if key in seen:
            raise ValueError("重复像素样本")
        seen.add(key)
        arcs = row["arcs"]
        by_view = groups[item].setdefault(group, {})
        by_view.setdefault(view, {})[tick] = (*count, max(a["longestPx"] for a in arcs.values()))
    results, exclusions = [], []
    matched_runs = set()
    for item, rounds in groups.items():
        if len(rounds) < 2:
            exclusions.append(dict(id=item, reason="独立精确采样轮次不足"))
            continue
        views = set.intersection(*(set(v) for v in rounds.values()))
        for group, cameras in rounds.items():
            if set(cameras) != views:
                exclusions.append(dict(id=item, group=group, reason="未配对机位", views=sorted(set(cameras)-views)))
        paired = []
        for view in sorted(views):
            receipts = [captures[group, item, view] for group in rounds]
            if len({c["sha"] for c in receipts}) != 1:
                raise ValueError(f"{item} 同名包版本改变，不能混合计算 A/A")
            for cap in receipts:
                if cap["run"] in matched_runs:
                    raise ValueError("复用同一精确存档不能计作独立重复")
                matched_runs.add(cap["run"])
            if not all((c["condition"], c["blank"]) == (receipts[0]["condition"], receipts[0]["blank"])
                       for c in receipts):
                exclusions.append(dict(id=item, view=view, reason="机位、背景或播放条件变化"))
                continue
            paired.append(view)
        if not paired:
            continue
        for name in ["all", *paired]:
            use = paired if name == "all" else [name]
            subset = {group: {v: vs[v] for v in use} for group, vs in rounds.items()}
            for segment, ticks in segments(method).items():
                summary = summarize(subset, ticks)
                if summary:
                    results.append(dict(id=item, view=name, views=use, sha=receipts[0]["sha"],
                                        segment=segment, **summary))
                else:
                    exclusions.append(dict(id=item, view=name, segment=segment, reason="无共同有效像素分母"))
    return results, exclusions


def controls(folder, gallery, captures):
    """Check emitted command bytes, independent of the pixel measurement."""
    tested = {f["id"] for f in gallery["pixels"]["frames"]}
    group = next(g for g in gallery["groups"] if tested == {p["id"] for p in g["ids"]})
    ids, schedules, packs = [], [], {}
    for item in group["ids"]:
        key = item["id"]
        if not re.fullmatch("[a-z0-9_-]+", key):
            raise ValueError("非法作品名")
        filename = key + "-1.21.8.zip"
        path = folder/group["name"]/"legacy"/filename
        if not path.is_file():
            path = folder.parent.parent/filename
        ids.append(key)
        schedules.append(schedule(path, item["sha"], item["packets"]))
        packs[key] = dict(file=filename, sha256=item["sha"])
    differences = {key: [i for i, (a, b) in enumerate(zip(schedules[0], rows, strict=True)) if a != b]
                   for key, rows in zip(ids, schedules)}
    changed = sorted(set().union(*differences.values()))
    first = changed[0] if changed else len(schedules[0])
    prefix = schedules[0][:first]
    digest = hashlib.sha256()
    for i, rows in enumerate(prefix):
        digest.update(f"@{i}\n".encode())
        for row in rows:
            digest.update(row+b"\n")
    samples = {row["tick"] for row in gallery["pixels"]["frames"]}
    control = dict(reference=ids[0], packs=packs, changed=differences, firstChange=first if changed else None,
                   prefixTicks=first, prefixCommands=sum(map(len, prefix)), prefixSha256=digest.hexdigest(),
                   missedChanges=sorted(set(changed)-samples),
                   beforeChange=sorted(samples.intersection(range(first))))
    # argv only, never evaluate a string or execute a measurement during an audit.
    caps = [cap for (g, item, _), cap in captures.items() if g == group["name"] and item in tested]
    ticks = sorted(set.intersection(*(set(cap["ticks"]) for cap in caps)))
    scene = caps[0]["condition"]["scene"]
    views = [v for (g, item, v) in captures if g == group["name"] and item == ids[0]]
    options = ["--views", ",".join(views), "--ticks", ",".join(map(str, ticks)), "--aim", str(scene["aim"]),
               "--lighting", scene["lighting"], "--timing", "--quiet-builds", "--avoid-save",
               "--deployment", scene["deployment"], "--runs", "1", "--compact",
               "--tail", str(scene["length"]-max(c["duration"] for c in caps))]
    orders = []
    if len(ids) in (2, 3) and ticks:
        for offset in range(len(ids)):
            order = ids[offset:]+ids[:offset]
            files = ["dist/"+packs[i]["file"] for i in order]
            argv = ["python3", "-B", "../servers/observer/main.py", "profile", files[0], files[-1]]
            if len(ids) == 3:
                argv += ["--middle", files[1]]
            orders.append(dict(order=order, argv=argv+options))
    return control, orders
