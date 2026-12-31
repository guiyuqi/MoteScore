"""Rebuild the event-relative, four-camera A/B/A study from Observer archives."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from zipfile import ZipFile

import numpy as np

import inspect811 as atlas
from autumn80_grade import screen_sample, summarize
from autumn80_tones import MEMORY, pixels
from edge73_report import manifest
from frost79_report import ordered
from observer_grade import CAMERAS, VIEWS, raw_check
from observer_receipts import check
from swift72_report import digest, read, source
from temporal_pixels import WIDTH, emissions, project

HOME = atlas.BASE / "dist/studies/visibility831"
LEDGER = atlas.BASE / "docs/grading-0831.json"
STAGES = (-6, 0, 3, 9, 18, 30)


def requests(track):
    return Counter((t, c) for t, row in enumerate(track) for c in row)


def partition(background, tracks):
    """Retain multiplicities. A shot may have shifted, changed scale or changed position."""
    fixed = requests(background)
    target = Counter()
    counts = []
    for rows in tracks:
        commands = requests(rows)
        check(fixed <= commands, "对照组修改了触水响应以外的内容")
        event = commands - fixed
        counts.append(event.total())
        target |= event
    check(target, "未检测到事件粒子")
    return tuple(emissions(points)[0] for points in (fixed, target)), counts


def regions(layers, cameras, shots, contact=None):
    """One immutable union for both renderers. Remove nearby non-event particles."""
    fixed, water = layers

    def nearby(source, tick, camera):
        points = [p for k in range(tick - MEMORY + 1, tick + 1) for p in source.get(k, ())]
        y, x = pixels(project(points, camera) if points else [])
        return y * WIDTH + x

    def area(camera, tick):
        # Before contact there is no event to project. Use the future impact
        # footprint for this diagnostic control and exclude it from ranking.
        key = max(tick, contact) if contact is not None else tick
        return np.setdiff1d(nearby(water, key, camera), nearby(fixed, tick, camera), assume_unique=True)

    return {(v, t): area(cam, t) for v, cam in cameras.items() for t in shots}


def background(track, targets):
    fixed = []
    for lines, changed in zip(track, targets, strict=True):
        check(len(set(changed)) == len(changed)
              and all(type(i) is int and 0 <= i < len(lines) for i in changed),
              "响应点下标重复或越界")
        fixed.append([line for i, line in enumerate(lines) if i not in changed])
    return fixed


def preflight(root):
    query = read(root / "event-plan.json")
    t = query["contact"]
    check(query["source"] == "fly83_c" and t == 207 and query["ticks"] == [t + k for k in STAGES],
          "触发点或拍摄阶段有变化")
    visual = query["details"]
    check(visual["windows"] == dict(contact=t, event="splash", occurrence=1, offsets=list(STAGES),
          omitted=[], start=t, target="water", ticks=query["ticks"]) and query["event"] == "splash",
          "触水复测事件或目标层有变化")
    proposal, = (r for r in visual["candidates"] if r["name"] == visual["chosen"])
    check(proposal["name"] == "spread" and proposal["eligible"] and not proposal["blocked"]
          and proposal["budget"]["upper"] <= 488, "候选不可用或超出在场预算")
    paths = [root / f"{k}.zip" for k in "AB"]
    manifest(paths[0], "fly83_c", digest(source("fly83_c")))
    manifest(paths[1], "fly83_c", digest(root / "candidate.mcfx.json"))
    rows = [ordered(p) for p in paths]
    counts = [[len(row) for row in track] for track in rows]
    check(max(counts[0]) == 45 and sum(counts[0]) == 9138 and max(counts[1]) <= 45
          and sum(counts[1]) <= 9138 and rows[0] != rows[1], "候选为空或超出原版预算")
    # Disabling one layer also reallocates temporal samples on the drawing.
    # Use that export only for the total. The event ordinals in the sealed
    # plan identify the true unmodified background in each delivered pack.
    off = ordered(root / "waterless.zip")
    common, compare = [background(track, targets) for track, targets in
                       zip(rows, query["target_ordinals"], strict=True)]
    check(common == compare and all(Counter(lines) == Counter(a) & Counter(b)
          for lines, a, b in zip(common, *rows, strict=True)), "触水以外的发射内容或顺序有变化")
    check(sum(map(len, off)) == sum(map(len, common)) == 8648,
          "两版共同背景与去除响应后的总量不符")
    expected = [14 if k in range(t, 310, 3) else 0 for k in range(320)]
    for track in rows:
        check([len(r)-len(c) for r, c in zip(track, common, strict=True)] == expected,
              "局部改动离开触水发射窗口")
    layers, event_counts = partition(common, rows)
    check(event_counts[0] == 490 and 0 < event_counts[1] <= 490 and min(layers[1]) == t,
          "触水发射统计不一致")
    return query, [digest(p) for p in paths], counts, layers, event_counts


def evaluate(rows):
    """Report losses beyond the original repeat envelope, separately per lens."""
    usable = [r for r in rows if r["offset"] >= 0 and r["pixels"] >= 32]
    drops = []
    for r in usable:
        for metric in ("contrast", "density"):
            a, b, c = (r[k][metric] for k in "ABC")
            delta, spread = b - (a+c)/2, abs(a-c)
            if delta < -spread:
                drops.append(dict(view=r["view"], tick=r["tick"], metric=metric,
                                  loss=round(-delta-spread, 9)))
    def stats(group):
        return summarize(group) if group else None
    by_view = {v:stats([r for r in usable if r["view"] == v]) for v in VIEWS}
    return dict(frames=rows, summary=stats(usable), by_view=by_view, drops=drops,
                unmeasured=sum(r["pixels"] < 32 and r["offset"] >= 0 for r in rows),
                control=sum(r["offset"] < 0 for r in rows))


def analyze(root=HOME, dest=None):
    query, packs, counts, layers, event_counts = preflight(root)
    contact, shots = query["contact"], query["ticks"]
    record = dict(format="mcfx-event-visibility-v1", id=query["source"], event=query["event"],
                  contact=contact, shots=shots, views=list(VIEWS), packs=packs, water=event_counts,
                  selected=query["details"]["chosen"], windows=query["details"]["windows"],
                  predictions=[{k:row[k] for k in ("name", "eligible", "score", "worst", "budget", "blocked")}
                               for row in query["details"]["candidates"]],
                  plan=digest(root / "event-plan.json"), waterless=digest(root / "waterless.zip"),
                  original=digest(source(query["source"])), candidate=digest(root / "candidate.mcfx.json"),
                  packets=[sum(x) for x in counts], peak=[max(x) for x in counts], recommended=None)
    panels, seen = {}, set()
    if dest:
        dest.mkdir(exist_ok=True, parents=True)
    support = None
    for mode, renderer in atlas.MODES:
        frames = []
        path = root / mode / "profile.zip"
        with ZipFile(path) as z:
            check(len(set(z.namelist())) == len(z.namelist()), "同名图片或收据")
            plan = json.loads(z.read("plan.json"))
            check(plan["lighting"] == "studio" and plan["deployment"] == "reload" and plan["aim"] == 3.15
                  and plan["version"] == "1.21.8" and plan["length"] == 400 and plan["runs"] == 0
                  and plan["views"] == list(VIEWS) and plan["shots"] == shots
                  and plan.get("renderer", "vanilla") == renderer
                  and [p["sha256"] for p in plan["packs"]] == [*packs, packs[0]], "实测条件不同")
            cams = {v:json.loads(z.read(f"A/{v}/exact/camera.json")) for v in VIEWS}
            for (v, cam), xyz in zip(cams.items(), CAMERAS, strict=True):
                check(tuple(cam[k] for k in ("x", "y", "z", "yaw", "pitch")) == xyz
                      and cam["dimension"] == "minecraft:overworld" and cam["gamemode"] == "SPECTATOR",
                      f"{v} 相机漂移")
            areas = regions(layers, cams, shots, contact)
            if support is None:
                support = areas
            check(all(np.array_equal(area, support[k]) for k, area in areas.items()), "两端统计区域不同")
            for view in VIEWS:
                for slot, index in zip("ABC", (0, 1, 0)):
                    label = f"{slot}/{view}/exact"
                    check(json.loads(z.read(f"{label}/camera.json")) == cams[view], "同机位参数变化")
                    raw = json.loads(z.read(f"{label}/raw.json"))
                    raw_check(raw, dict(sha256=packs[index]),
                              dict(ticks=shots, packets=counts[index], duration=320, tail=80))
                    uid = raw["plan"]["id"]
                    check(uid and uid not in seen and not raw["serverProbe"]["dropped"]
                          and max(s["alive"] for s in raw["samples"]) <= 488, "复用收据、时钟丢失或超预算")
                    seen.add(uid)
                for tick in shots:
                    name = f"{mode}-{view}-{tick}"
                    region = areas[view, tick]
                    frame = dict(view=view, tick=tick, offset=tick-contact, pixels=len(region),
                                 mask=sha256(region.astype("<i8").tobytes()).hexdigest())
                    pics = []
                    for slot in "ABC":
                        pic = z.read(f"{slot}/{view}/exact/{tick:04}.png")
                        frame[slot] = screen_sample(pic, region)
                        frame[slot+"Sha"] = sha256(pic).hexdigest()
                        pics.append(pic)
                        if dest:
                            (dest / f"{name}-{slot}.png").write_bytes(pic)
                    if dest:
                        panels[name] = atlas.tile_map(region, pics)
                    frames.append(frame)
        record[mode] = dict(profile=digest(path), packs=[*packs, packs[0]], **evaluate(frames))
    check(len(seen) == 24, "拍摄轮数缺失")
    record["stop"] = ("renderer_regression" if any(record[m]["drops"] for m, _ in atlas.MODES)
                      else "no_support" if any(record[m]["unmeasured"] for m, _ in atlas.MODES)
                      else "manual_review")
    return record, panels


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--publish", action="store_true")
    mode.add_argument("--preflight", action="store_true")
    args = parser.parse_args()
    if args.preflight:
        print(preflight(HOME)[-1], "event emissions verified")
    else:
        gallery = HOME / "gallery" if args.publish else None
        payload, tiles = analyze(dest=gallery)
        if gallery and not LEDGER.exists():
            with LEDGER.open("x", encoding="utf-8") as f:
                json.dump(payload, f, ensure_ascii=False, indent=2, allow_nan=False)
                f.write("\n")
        atlas.check(read(LEDGER) == payload, "实拍结果与存档不符")
        if gallery:
            atlas.publish(payload, tiles, gallery, "渡萤 · 随波　触水复测", "visibility831.html")
        print(payload["stop"])
        for key, _ in atlas.MODES:
            print(key, payload[key]["summary"], len(payload[key]["drops"]), "local regressions")
