"""Event-relative and timeline comparisons, thin-stroke coverage and protected repair."""
import argparse
from collections import Counter, defaultdict
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

import numpy as np
from scipy.spatial import cKDTree

ROOT = Path(__file__).resolve().parents[1]
_previous = sys.path[:]
try:
    sys.path[:0] = [str(ROOT), str(ROOT / "examples")]
    from fidelity871 import CAMERAS, VIEWS, MODES, check, read, digest, encode, sha, dual_row
    from autumn80_grade import screen_sample
    from autumn80_tones import pixels, POINTS, PROBE
    from observer_grade import raw_check
    from risk861 import verify_ticks
    from edge73_report import manifest
    from frost79_report import ordered
    from choreo_report import pack_path
    from temporal_pixels import WIDTH, HEIGHT, RADIUS, CONTRAST, project, rgb
finally:
    sys.path[:] = _previous

HOME = ROOT / "dist/studies/puff88"
HISTORY = ROOT / "docs/playback-0880.json"
HISTORY_SHA = "ae2c9b723763cf75bcd382e4a27953cb64dda295a3437da061d50685d015dca0"
LEDGER = ROOT / "docs/grading-0881.json"
ORDER = ("hl88_a", "hl88_b", "hl88_c")
CAMS = {v:dict(zip(("x", "y", "z", "yaw", "pitch"), c, strict=True))
        for v, c in zip(VIEWS, CAMERAS, strict=True)}
PUFF = "puff88"
STEADY = (93, 135, 183, 225)
FADE = (252, 282)


def plan_retest(first, second, offsets=(0, 3, 9), *, order=ORDER, duration=320, cap=32):
    """Both members of every pair must exist. No substitution of neighbouring times."""
    check(len(order) == len(set(order)) == 3 and all(isinstance(k, str) and k for k in order),
          "需要原作、逐刻等价对照与候选三个作品")
    check(offsets and len(set(offsets)) == len(offsets) and type(duration) is int and
          all(type(t) is int for t in (first, second, *offsets)) and type(cap) is int and 1 <= cap <= 32,
          "时间与阶段需要唯一的整数刻")
    check(1 < first < duration and 1 < second < duration, "事件需在第 1 刻空场之后")
    shots, skipped, phases = {1}, [], []
    for step in offsets:
        a, b = first+step, second+step
        row = dict(offset=step, reference=a, candidate=b)
        if min(a, b) < 2 or max(a, b) >= duration:
            skipped.append(dict(row, reason="duration"))
        elif len(shots | {a, b}) > cap:
            skipped.append(dict(row, reason="cap"))
        else:
            shots.update((a, b))
            phases.append(row)
    clocks = sorted({r["candidate"] for r in phases} | ({first} if first in shots else set()))
    return dict(order=list(order), views=list(VIEWS), ticks=sorted(shots), phase=phases,
                clock=[dict(reference=t, candidate=t) for t in clocks], omitted=skipped,
                images=len(shots)*len(order)*len(VIEWS)*len(MODES))


def summarize(rows):
    missing = sum(r["confidence"] == "missing" for r in rows)
    return dict(windows=len(rows), measured=len(rows)-missing,
                opposed=sum(bool(r["conflicts"]) for r in rows),
                limited=sum(r["confidence"] == "limited" for r in rows), missing=missing,
                loss=sum(r["confidence"] != "missing" and any(r[m]["status"] in ("loss", "mixed") for m in MODES) for r in rows))


def paired_rows(plan, samples, support):
    """Samples use physical slots A (original), B (equivalent repeat), C (proposal).
    dual_row expects reference / proposal / repeat. Keep the archive in physical order.
    """
    result = {}
    for kind in ("clock", "phase"):
        rows = []
        for view in plan["views"]:
            for window in plan[kind]:
                t, u = window["reference"], window["candidate"]
                values = {m:dict(A=samples.get((m, view, "A", t)), B=samples.get((m, view, "C", u)),
                                 C=samples.get((m, view, "B", t))) for m in MODES}
                row = dual_row(view, u, support[view], values)
                del row["samples"]
                rows.append(dict(row, **window))
        result[kind] = rows
    return result


def bell_masks(tracks, first, second):
    """Find the eastern contact rings in compiled near-field commands, before reading any pixels."""
    a, b, c = tracks
    check(all(Counter(x) == Counter(y) for x, y in zip(a, b, strict=True)),
          "A、B 不是逐刻等价的参考样本")

    def wave(lines):
        groups = defaultdict(list)
        for line in lines:
            fields = line.split()
            xyz = [float(x[1:] or b"0") for x in fields[2:5]]
            if xyz[0] > 2.45:
                groups[fields[1]].append(xyz)
        candidates = [(k, np.array(points)) for k, points in groups.items() if len(points) == 14]
        check(len(candidates) == 1, "东铃声纹组缺失或有歧义")
        return candidates[0]

    points = [[], []]
    for stage in range(0, 10, 3):
        left, source = wave(a[first+stage])
        right, target = wave(c[second+stage])
        check(left == right and np.allclose(target-source, [.36, 0, 0], rtol=0, atol=2e-6),
              "两版声纹在相同事件阶段未对齐")
        points[0].extend(source)
        points[1].extend(target)

    regions, metadata = {}, {}
    for view, camera in CAMS.items():
        original, moved = (project(p, camera) for p in points)
        # Round one rigid screen translation. Include both footprints, then move the
        # same set of offsets to each centre, including the side-view perspective error.
        shift = np.rint(np.mean(moved-original, axis=0)).astype(int)
        y, x = pixels(np.vstack([original, moved-shift]))
        dx, dy = shift
        keep = ((x+dx >= PROBE) & (x+dx < WIDTH-PROBE) & (y+dy >= PROBE) & (y+dy < HEIGHT-PROBE))
        idx = y[keep]*WIDTH+x[keep]
        regions[view] = dict(A=idx, B=idx, C=idx+dy*WIDTH+dx)
        metadata[view] = dict(pixels=len(idx), shift=shift.tolist(),
                              mask=digest(idx.astype("<i8").tobytes()),
                              residualPx=round(float(np.linalg.norm(moved-original-shift, axis=1).max()), 4))
    return regions, metadata


def centerline(settings):
    """Reconstruct the open stroke's 32-subdivision Hermite path independently of its sparse dots."""
    p = np.asarray(settings["points"], dtype=float)
    smooth = settings.get("smooth", .72)
    check(p.ndim == 2 and p.shape[1] == 3 and 2 <= len(p) <= 4096 and np.isfinite(p).all()
          and 0 <= smooth <= 1 and not settings.get("closed"), "需要有效的开放笔触")
    pts = [p[0]]
    for i, (a, b) in enumerate(zip(p, p[1:])):
        length = np.linalg.norm(b-a)
        if length <= 1e-10:
            continue

        def tangent(d):
            n = np.linalg.norm(d)
            return length*d/n if n > 1e-10 else np.zeros(3)

        h = tangent(b-p[max(0, i-1)])
        k = tangent(p[min(len(p)-1, i+2)]-a)
        u = np.arange(1, 33)[:, None]/32
        curve = a+(b-a)*u*u*(3-2*u) + (h*(1-u)-k*u)*u*(1-u)
        pts.extend((a+(b-a)*u)*(1-smooth)+curve*smooth)
    arcs = np.r_[0., np.cumsum(np.linalg.norm(np.diff(pts, axis=0), axis=1))]
    check(arcs[-1] > 0, "笔触总长为零")
    return np.array([np.interp(np.linspace(0, arcs[-1], 256), arcs, coord)
                     for coord in np.asarray(pts).T]).T


def stems(doc):
    component, = (c for c in doc["components"] if "stem" in c["layers"])
    layer, = (e for e in doc["emitters"] if e["id"] == "stem")
    check(not layer.get("transform") and layer["source"]["kind"] == "ink_stroke"
          and not any(b["layer"] == "stem" for m in doc["modulators"] for b in m["bindings"]),
          "弓茎测量需要静态参考线")
    line = centerline(layer["source"]["settings"])
    result = dict(stem=line)
    for copy in component["instances"]:
        if not copy.get("enabled", True):
            continue
        angle = np.radians(copy.get("yaw", 0))
        c, s = np.cos(angle), np.sin(angle)
        pivot = np.asarray(copy.get("pivot", component["pivot"]))
        result[copy["id"]+"_stem"] = ((line-pivot)*copy.get("scale", 1)
                                     @ [[c, 0, -s], [0, 1, 0], [s, 0, c]]
                                     + pivot+copy.get("offset", [0, 0, 0]))
    return result


def gaps(line, visible, radius=RADIUS):
    """Count arc intervals and locate the *pixel*-longest break, including either endpoint."""
    check(line.shape == (256, 2) and np.isfinite(line).all(), "中心线需含 256 个有限点")
    probe = np.rint((line[:-1]+line[1:])/2)
    margin = PROBE+radius
    valid = ((probe >= margin) & (probe < [WIDTH-margin, HEIGHT-margin])).all(axis=1)
    absent = valid & (visible.query(probe)[0] > radius)
    bounds = np.flatnonzero(np.diff(np.r_[False, absent, False]))
    starts, ends = bounds[::2], bounds[1::2]
    prefix = np.r_[0., np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    widths = prefix[ends]-prefix[starts]
    i = int(np.argmax(widths)) if len(widths) else None
    return dict(sites=int(valid.sum()), missing=int(absent.sum()),
                longestPx=round(float(widths[i]), 4) if i is not None else 0.,
                arc=[int(starts[i]), int(ends[i])] if i is not None else None)


def thin_frame(pic, lines, blank=None):
    """Compare to the matching empty frame, or to the local 8-neighbour median."""
    frame = np.asarray(rgb(BytesIO(pic)))
    probes = np.vstack([(line[:-1]+line[1:])/2 for line in lines.values()])
    y, x = pixels(probes)
    bg = (np.median([frame[y+v, x+u] for u, v in POINTS], axis=0) if blank is None
          else blank[y, x].astype(np.int16))
    lit = np.max(np.abs(frame[y, x]-bg), axis=1) > CONTRAST
    tree = cKDTree(np.column_stack([x[lit], y[lit]]))
    return {key:gaps(line, tree) for key, line in lines.items()}


def stem_summary(rows):
    total = sum(r["sites"] for r in rows)
    missing = sum(r["missing"] for r in rows)
    worst = max(rows, key=lambda r:r["longestPx"], default=None)
    return dict(samples=len(rows), sites=total, missing=missing,
                gapRate=round(missing/total, 6) if total else None,
                longestPx=worst["longestPx"] if worst else None, worst=worst)


def preflight():
    check(sha(HISTORY) == HISTORY_SHA, "旧实测台账有变化，请单独建档")
    old = read(HISTORY)
    first = old["baseline"]["contacts"]["linked"][-1]
    second = old["baseline"]["contacts"]["moved"][-1]
    check((first, second) == (225, 231), "长廊触点与留档不符")
    return old, plan_retest(first, second)


def load_sources(folder, old):
    art = folder / "art.json"
    check(sha(art) == old["sourceSha256"]["art.json"], "0.88 原始包清单不符")
    originals = {i["id"]:i["sha"] for g in read(art) for i in g["ids"]}
    hashes, tracks = {}, {}
    for key in (*ORDER, PUFF):
        pack = pack_path(folder / ("leap" if key == PUFF else "rush"), key)
        source = ROOT / f"examples/{key}.mcfx.json"
        manifest(pack, key, sha(source))
        tracks[key] = ordered(pack)
        hashes[key] = dict(source=sha(source), pack=sha(pack))
        check(hashes[key]["pack"] == originals[key] and len(tracks[key]) == 320
              and (max(map(len, tracks[key])), sum(map(len, tracks[key]))) == (45, 9138),
              "原始数据包校验和、时长或成本不符")
    return hashes, tracks


def check_clock(folder):
    """The interrupted client never emitted a single credited frame. Check both process clocks."""
    root = folder / "phase881/server-clock"
    hashes = {}
    for line in (root / "SHA256SUMS").read_text().splitlines():
        checksum, name = line.split("  ")
        path = root/name
        check(name not in hashes and path.resolve().is_relative_to(root.resolve()) and not path.is_symlink()
              and sha(path) == checksum, "服务端分段时钟校验失败")
        hashes[name] = checksum
    check(set(hashes) == {f.relative_to(root).as_posix() for f in root.rglob("*") if f.is_file()}-{"SHA256SUMS"},
          "服务端分段时钟清单不完整")
    records = read(root/"runs.json")
    interruption = read(root/"interruption.json")
    check(not records["unpaired"] and len(records["records"]) == 24 and
          interruption["vanillaCompleted"] == 0 and interruption["vanillaResumed"] == 12
          and interruption["shaderCompleted"] == 12 and interruption["before"] != interruption["after"],
          "中断的采集不得拼进本次复测")
    clocks = {}
    for mode, kind in (("vanilla","after"), ("shader","before")):
        path = root if mode == "vanilla" else root/"first"
        pid = int(read(path/"jvm.json")["pid"])
        check(pid == int(interruption[kind]), "服务端进程切换记录不匹配")
        marks = defaultdict(dict)
        with (path/"mcfx-clock.tsv").open() as f:
            check([next(f).strip() for _ in range(3)] ==
                  ["clock 2", f"proc {pid} main1", "stages 1"], "分段时钟头不符")
            for row in f:
                if "|" not in row:
                    continue
                label, stage, *values = row.split()
                uid, tick = label.split("|")
                key = (int(tick), stage)
                check(key not in marks[uid], "重复的服务端分段标记")
                marks[uid][key] = tuple(map(int,values))
        clocks[mode] = (pid, marks, records["records"])
    return clocks, dict(sha256=sha(root/"SHA256SUMS"), ticks=9600, packets=219312,
                        monitor=read(root/"monitor.json"), interruption=interruption,
                        shaderWarnings=(root/"shader-warnings.log").read_text().splitlines())


def capture(archive, mode, keys, hashes, tracks, ticks, seen, consume, *, clock=None, blank=False, views=VIEWS):
    """Read verified exact frames in memory. Never expand or duplicate profile archives."""
    peaks, photos = [], []
    with ZipFile(archive) as z:
        check(len(z.namelist()) == len(set(z.namelist())), "同名回执")
        plan = json.loads(z.read("plan.json"))
        shots = plan["shots"]
        check(plan["version"] == "1.21.8" and plan["lighting"] == "studio" and plan["aim"] == 3.15
              and plan["deployment"] == "auto" and plan["length"] == 400 and plan["views"] == list(views)
              and plan.get("renderer", "vanilla") == MODES[mode] and shots == sorted(set(shots))
              and (clock is None or (shots == list(ticks) and plan["runs"] == 0))
              and [p["id"] for p in plan["packs"]] == list(keys), "拍摄清单与指定环境或机位不符")
        state = None
        if blank or clock is not None:
            state = read(archive.parent / "checkpoint.json")
            seal = read(archive.parent / "verified.json")
            planned = len(keys)*len(views)*(plan["runs"]+1)
            check(plan == read(archive.parent / "plan.json")
                  and state["plan"] == sha(archive.parent / "plan.json")
                  and len(state["passes"]) == seal["verified"] == planned
                  and state["timing"] and state["avoid_save"] and not seal["pending"]
                  and not seal["needsRollback"] and not seal["labBusy"],
                  "实拍清单、采集断点与封存状态不符")

        def load(folder, name):
            data = z.read(folder+"/"+name)
            if state is not None:
                check(digest(data) == state["passes"][folder]["files"][name],
                      f"{folder}/{name} 与采集摘要不符")
            return data

        for i, key in enumerate(keys):
            if key not in hashes:
                continue
            slot = "ABC"[i]
            check(plan["packs"][i]["sha256"] == hashes[key]["pack"], "实拍数据包与原稿不同")
            for view in views:
                folder = f"{slot}/{view}/exact"
                camera = json.loads(load(folder, "camera.json"))
                check(all(camera[k] == v for k, v in CAMS[view].items())
                      and camera["dimension"] == "minecraft:overworld" and camera["gamemode"] == "SPECTATOR",
                      "定格机位变化")
                body = load(folder, "raw.json")
                raw = json.loads(body)
                raw_check(raw, plan["packs"][i], dict(ticks=shots, duration=320, tail=80,
                                                     packets=list(map(len, tracks[key]))))
                if blank:
                    check(1 in ticks and 1 in shots and not any(tracks[key][:2])
                          and all(not r["alive"] and not r["pending"] for r in raw["samples"][:2]),
                          "第 1 刻不是同机位空场")
                uid = raw["plan"]["id"]
                check(uid and uid not in seen and raw["deployment"]["id"] == key and not raw["serverProbe"]["dropped"],
                      "回执复用、作品错误或探针丢样")
                if clock is not None:
                    pid, marks, records = clock
                    row = records.pop(uid)
                    check(row["rawSha256"] == digest(body) and row["mode"] == mode
                          and row["packets"] == 9138 and row["ticks"] == 400 and int(row["pid"]) == pid
                          and not raw["memoryGuard"]["paused"], "分段采集记录有误")
                    verify_ticks(raw, pid, marks)
                seen.add(uid)
                peaks.append(max(r["alive"] for r in raw["samples"]))
                for tick in sorted(set(ticks).intersection(shots)):
                    pic = load(folder, f"{tick:04}.png")
                    check(pic[:8] == b"\x89PNG\r\n\x1a\n", "实拍图格式错误")
                    photos.append(digest(pic))
                    consume(mode, view, slot, tick, pic)
    return dict(sha256=sha(archive), frames=len(photos), imageDigest=digest(encode(photos)),
                runs=len(peaks), peak=max(peaks), missing=sorted(set(ticks)-set(shots)))


def analyze(folder=HOME, retest=None):
    old, plan = preflight()
    hashes, tracks = load_sources(folder, old)
    masks, support = bell_masks([tracks[k] for k in ORDER], 225, 231)
    stem_lines = stems(read(ROOT / "examples/puff88.mcfx.json"))
    lines = {v:{k:project(p, CAMS[v]) for k, p in stem_lines.items()} for v in VIEWS}
    reports, seen, contours, samples = {}, set(), [], {}

    def event(mode, view, slot, tick, pic):
        if tick > 1:
            samples[mode, view, slot, tick] = screen_sample(pic, masks[view][slot])

    def stroke(mode, view, slot, tick, pic):
        for key, evidence in thin_frame(pic, lines[view]).items():
            contours.append(dict(mode=mode, view=view, layer=key, tick=tick, **evidence))

    for mode in MODES:
        path = folder / ("shader" if mode == "shader" else "")
        reports[mode] = dict(
            hall=capture(path / "rush/profile.zip", mode, ORDER, hashes, tracks, plan["ticks"], seen, event),
            puff=capture(path / "leap/profile.zip", mode, (PUFF, "tuft88"), hashes, tracks,
                         STEADY+FADE, seen, stroke))
    check(len(contours) == len(MODES)*len(VIEWS)*len(STEADY+FADE)*len(stem_lines), "花茎矩阵不完整")
    size = {v:r["pixels"] for v, r in support.items()}
    historic = paired_rows(plan, samples, size)
    ledger = None
    if retest is not None:
        clocks, ledger = check_clock(retest)
        samples.clear()  # never fill holes in the old batch with frames from another run
        for mode in MODES:
            reports[mode]["targeted"] = capture(retest / mode / "phase881/profile.zip", mode, ORDER,
                                                hashes, tracks, plan["ticks"], seen, event, clock=clocks[mode])
        check(all(not markers and not records for _,markers,records in clocks.values()), "有未匹配的回执或时钟")
        current = paired_rows(plan, samples, size)
    else:
        current = historic

    def stem_totals(phase):
        return {mode:stem_summary([r for r in contours if r["mode"] == mode and r["tick"] in phase])
                for mode in MODES}

    live = [r for r in old["livePeaks"] if r["id"] == PUFF]
    check(len(live) == 4 and all(r["limit"] == 488 for r in live), "缺少原版实时寿命记录")
    lifetime = dict(limit=488, actual=max([r["peak"] for r in live]+[r["puff"]["peak"] for r in reports.values()]))
    return dict(format="mcfx-phase-v1", version="0.88.1", minecraft="1.21.8", historySha256=HISTORY_SHA,
                inputs=hashes, retest=plan, targeted=retest is not None, receipts=reports, support=support, serverClock=ledger,
                history={k:summarize(v) for k,v in historic.items()}, rows=current,
                summary=dict(clock=summarize(current["clock"]), phase=summarize(current["phase"]),
                             stems=stem_totals(STEADY), fade=stem_totals(FADE)),
                contours=contours, lifetime=lifetime)


def hotspots(rows, ticks=STEADY):
    """Vote on corresponding material arcs, not on camera coordinates or intentional fade-outs."""
    evidence = []
    for row in rows:
        if row["tick"] not in ticks or not row["arc"] or row["sites"] != 255:
            continue
        a, b = row["arc"]
        check(0 <= a < b <= 255 and row["mode"] in MODES and row["view"] in VIEWS
              and 0 < row["longestPx"] < 1e5, "缺口证据有误")
        evidence.append(row)
    ranking = []
    for i in range(1, 255):
        hits = [r for r in evidence if r["arc"][0] <= i < r["arc"][1]]
        if len({r["mode"] for r in hits}) < 2 or len({r["view"] for r in hits}) < 2:
            continue
        score = sum(r["longestPx"]*(1-abs(2*i-a-b)/(b-a)) for r in hits for a,b in [r["arc"]])
        ranking.append(dict(arc=round(i/255, 6), score=round(score, 4), count=len(hits),
                            views=sorted({r["view"] for r in hits}), ticks=sorted({r["tick"] for r in hits})))
    ranking.sort(key=lambda row:-row["score"])
    peaks = []
    for p in ranking:
        if all(abs(p["arc"]-h["arc"]) > .12 for h in peaks):
            peaks.append(p)
        if len(peaks) == 2:
            break
    return peaks


def choices(settings, peaks):
    lock = settings.get("protect", [])
    count = min(64, settings["count"]-settings.get("write", {}).get("tip", 0)-2)
    patches = []
    for offset in (0, -4, 4, -8, 8):
        locations = [round(peak["arc"]+offset/255, 6) for peak in peaks]
        for subset in ([[v] for v in locations]+[locations]):
            protect = sorted(set(lock+subset))
            if (len(lock) < len(protect) <= count and protect not in patches
                    and all(0 < v < 1 for v in subset)):
                patches.append(protect)
    # Neighbouring single locks are cheaper than a second pin when the shared
    # source reacts differently to a projected placement. Deterministically
    # try the two shoulders and centre of the main gap, within 32 variants.
    if peaks:
        for offset in (-9,-7,-6,-5,-3,-2,-1,1,2,3,5,6,7,9):
            value = round(peaks[0]["arc"]+offset/255, 6)
            protect = sorted(set(lock+[value]))
            if 0 < value < 1 and len(lock) < len(protect) <= count and protect not in patches:
                patches.append(protect)
    return patches[:32]


def apply_proposal(raw, proposal):
    """Modify an exact source revision in memory, never an expanded emitter."""
    check(proposal["sourceSha256"] == digest(raw) and proposal["layer"] == "stem",
          "只能在匹配的修订上预览补笔")
    doc = json.loads(raw)
    layer, = (e for e in doc["emitters"] if e["id"] == proposal["layer"])
    settings = layer["source"]["settings"]
    previous = settings.get("protect", [])
    check(layer["source"].get("kind") == "ink_stroke" and layer.get("cadence", {}).get("screen")
          and ("protect" in proposal) != ("pins" in proposal), "补笔必须指定一种作用域并启用屏幕保真")

    def validate(pins):
        check(isinstance(pins, list) and
              all(type(s) in (float, int) and 0 <= s <= 1 for s in pins) and
              set(previous) < set(pins) and pins == sorted(set(pins)) and
              len(pins) <= min(64, settings["count"]-settings.get("write", {}).get("tip", 0)-2),
              "补笔需要保留原有锁点和两端预算")
        return list(pins)

    if "pins" in proposal:
        group, = (c for c in doc["components"] if proposal["layer"] in c["layers"])
        instances = {i["id"]:i for i in group["instances"] if i.get("enabled", True)}
        check(proposal["component"] == group["id"] and isinstance(proposal["pins"], dict)
              and proposal["pins"] and set(proposal["pins"]) <= instances.keys(), "组件或目标副本不符")
        for name, pins in proposal["pins"].items():
            target = instances[name].setdefault("pins", {})
            check(proposal["layer"] not in target, "已有锁点不可覆盖")
            target[proposal["layer"]] = validate(pins)
    else:
        settings["protect"] = validate(proposal["protect"])
        layer["cadence"]["component_projection"] = True
    return doc


def trial(binary, path):
    """The engine measures all 320 ticks. A component-wide repair must survive donor checks."""
    def run(command):
        proc = subprocess.run([str(binary), command, str(path)], stdout=subprocess.PIPE,
                              check=True, timeout=120)
        return json.loads(proc.stdout)
    data = run("cadence")
    life = run("lifetime")
    check(not data["warning"] and data["alive_limit"] == 488, "节奏分析有告警或寿命预算发生变化")
    by_layer = {}
    for layer in data["layers"]:
        frames = layer["screen"]["frames"]
        active = [r for r in frames[33:250] if r["active"]]
        check(not layer["screen"]["warning"] and len(frames) == 320 and active
              and any(r["after"] < 1 for r in active),
              "缺少完整的组件投影，请使用包含 0.88.1 视觉回读修正的编译器")
        by_layer[layer["id"]] = dict(
            mean=round(sum(r["after"] for r in active)/len(active), 7),
            longestPx=round(max(r["longest_px"] for r in active), 4),
            steady=round(sum(frames[t]["after"] for t in STEADY)/len(STEADY), 7))
    check(set(by_layer) == {"stem", "mid_stem", "east_stem"}, "花茎副本数量不符")
    return dict(peak=data["after"]["peak"], total=data["after"]["total"],
                upper=life["upper"], stress=life["stress"], byLayer=by_layer,
                mean=round(sum(r["mean"] for r in by_layer.values())/len(by_layer), 7),
                longestPx=max(r["longestPx"] for r in by_layer.values()),
                steady=round(sum(r["steady"] for r in by_layer.values())/len(by_layer), 7))


def reject(before, current, lifetime):
    issues = []
    if (before["peak"], before["total"]) != (current["peak"], current["total"]):
        issues.append("budget")
    if max(lifetime["actual"], current["upper"], current["stress"]) > lifetime["limit"]:
        issues.append("lifetime")
    for metric in ("mean", "longestPx", "steady"):
        if current[metric] > before[metric]:
            issues.append(metric)
    layers = before.get("byLayer", {})
    check(set(layers) == set(current.get("byLayer", {})), "候选中的组件层发生变化")
    for layer, base in layers.items():
        for metric in ("mean", "longestPx", "steady"):
            if current["byLayer"][layer][metric] > base[metric]:
                issues.append(f"{layer}.{metric}")
    if current["mean"] == before["mean"] and current["longestPx"] == before["longestPx"]:
        issues.append("no_gain")
    return issues


def instance_hints(reference, trials, limit):
    """Matched per-layer observations from shared trials only. Joint placement needs a new bake."""
    result = {}
    for layer, baseline in reference["byLayer"].items():
        eligible = [row for row in trials if
                    (row["peak"],row["total"]) == (reference["peak"], reference["total"]) and
                    max(row["upper"], row["stress"]) <= limit and
                    all(row["byLayer"][layer][k] <= v for k,v in baseline.items()) and
                    any(row["byLayer"][layer][k] < v for k,v in baseline.items())]
        best = {metric:min(eligible,key=lambda row:row["byLayer"][layer][metric])["protect"]
                for metric in baseline} if eligible else {}
        result[layer] = dict(passing=len(eligible), best=best)
    return result


def repairs(report, binary):
    raw = (ROOT / "examples/puff88.mcfx.json").read_bytes()
    check(digest(raw) == report["inputs"][PUFF]["source"], "不能混用其他修订的采样结果")
    base = dict(sourceSha256=digest(raw), layer="stem")
    settings, = (e["source"]["settings"] for e in json.loads(raw)["emitters"] if e["id"]=="stem")
    peaks = hotspots(report["contours"])
    reference = trial(binary, ROOT / "examples/puff88.mcfx.json")
    check((reference["peak"], reference["total"]) == (45, 9138), "原始预算有变化")
    tried = []
    with TemporaryDirectory() as scratch:
        path = Path(scratch) / "puff88.mcfx.json"
        for pins in choices(settings, peaks):
            path.write_bytes(encode(apply_proposal(raw, dict(base, protect=pins))))
            current = trial(binary, path)
            tried.append(dict(protect=pins, **current, issues=reject(reference, current, report["lifetime"])))
    eligible = [r for r in tried if not r["issues"]]
    proposal = None
    if eligible:
        winner = min(eligible, key=lambda r:(r["longestPx"], r["mean"], r["steady"], len(r["protect"])))
        proposal = dict(base, protect=winner["protect"], component_projection=True,
                        views=list(VIEWS), ticks=[1,*STEADY], order=[PUFF, "proposal", PUFF])
    return dict(**base, evidence="offline_after_historical_measurement", reference=reference,
                hotspots=peaks, trials=tried, proposal=proposal,
                instanceHints=instance_hints(reference,tried,report["lifetime"]["limit"]))


def combinations(group, repair):
    """One joint draft per metric. Do not multiply per-instance search spaces."""
    choices = []
    for key in ("longestPx", "mean", "steady"):
        pins = {}
        for instance in group["instances"]:
            name = instance["id"]
            hint = repair["instanceHints"].get(name+"_"+repair["layer"], {})
            if instance.get("enabled", True) and hint.get("passing"):
                pins[name] = hint["best"][key]
        if pins and not any(c["pins"] == pins for c in choices):
            choices.append(dict(priority=key, pins=pins))
    return choices


def local_repairs(report, binary):
    repair = report["repair"]
    reference = repair["reference"]
    raw = (ROOT / "examples/puff88.mcfx.json").read_bytes()
    group, = (c for c in json.loads(raw)["components"] if repair["layer"] in c["layers"])
    base = dict(sourceSha256=repair["sourceSha256"], layer=repair["layer"], component=group["id"])
    tried = []
    with TemporaryDirectory() as scratch:
        path = Path(scratch) / "puff88.mcfx.json"
        for choice in combinations(group, repair):
            path.write_bytes(encode(apply_proposal(raw, dict(base, **choice))))
            current = trial(binary, path)
            issues = reject(reference, current, report["lifetime"])
            if reference["byLayer"][repair["layer"]] != current["byLayer"][repair["layer"]]:
                issues.append("source_changed")
            tried.append(dict(**choice, **current, issues=issues))
    eligible = [r for r in tried if not r["issues"]]
    proposal = None
    if eligible:
        winner = min(eligible, key=lambda r:(r["longestPx"], r["mean"], r["steady"]))
        proposal = dict(base, pins=winner["pins"], views=list(VIEWS),
                        ticks=[1,*STEADY], order=[PUFF, "proposal", PUFF])
    return dict(**base, evidence="offline_requires_independent_observer_retest",
                reference=reference, trials=tried, proposal=proposal)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--plan", action="store_true", help="read only the checked-in history")
    action.add_argument("--publish", action="store_true", help="write the lightweight ledger once")
    action.add_argument("--preview", action="store_true", help="apply the audited diff to stdout only")
    parser.add_argument("--mcfx", type=Path, help="re-evaluate candidate budgets with this engine")
    parser.add_argument("--targeted", type=Path, help="path to new paired Observer study")
    parser.add_argument("--local", action="store_true", help="also recompute instance-only pins or preview those pins")
    args = parser.parse_args()
    if args.local and not (args.preview or args.mcfx):
        parser.error("--local requires either --preview or --mcfx")
    if args.plan:
        print(json.dumps(preflight()[1]))
        return
    if args.preview:
        proposal = read(LEDGER).get("local" if args.local else "repair", {}).get("proposal")
        check(proposal is not None, "本次没有合格的候选")
        print(json.dumps(apply_proposal((ROOT/"examples/puff88.mcfx.json").read_bytes(), proposal),
                         ensure_ascii=False, indent=2))
        return
    report = analyze(retest=args.targeted)
    if args.mcfx:
        report["repair"] = repairs(report, args.mcfx.resolve())
        if args.local:
            report["local"] = local_repairs(report, args.mcfx.resolve())
    if args.publish:
        check(args.mcfx and args.targeted, "发布需要新双环境回执和完整候选复算")
        if not LEDGER.exists():
            with LEDGER.open("xb") as f:
                f.write(encode(report))
        elif args.local and "local" not in read(LEDGER):
            check(encode({k:v for k,v in report.items() if k != "local"}) == LEDGER.read_bytes(),
                  "原复核结果有变，不能追加局部候选")
            with TemporaryDirectory(dir=LEDGER.parent) as d:
                output = Path(d) / LEDGER.name
                output.write_bytes(encode(report))
                output.replace(LEDGER)
    if LEDGER.exists():
        expected = read(LEDGER)
        if not args.local:
            expected.pop("local", None)
        if not args.mcfx:
            del expected["repair"]
        if args.targeted or not expected["targeted"]:
            check(encode(report) == encode(expected), "0.88.1 复核结果与归档不符")
    print(json.dumps(dict(summary=report["summary"], targeted=report["targeted"],
                          proposal=report.get("repair", {}).get("proposal"),
                          local=report.get("local", {}).get("proposal")), ensure_ascii=False))


if __name__ == "__main__":
    main()
