"""Plan and audit paired, event-local Observer retests without starting a lab."""
import argparse
from collections import Counter, defaultdict
from hashlib import file_digest
from math import isfinite
from pathlib import Path
import json
import struct
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
try:
    from observer_receipts import CAMERAS, VIEWS, check, digest, read
finally:
    sys.path.pop(0)

HISTORY = ROOT / "docs/playback-0870.json"
HISTORY_SHA = "28f2f40ca668eee5226a9382a9521fd2d4b9a86e282330e1b43724fcae505eba"
LEDGER = ROOT / "docs/grading-0871.json"
HOME = ROOT / "dist/studies/fidelity871"
SOURCE, CONTROL, CANDIDATE = "chm87_a", "chm87_b", "chm87_c"
MODES = {"vanilla": "vanilla", "shader": "complementary"}
ORDER = [SOURCE, CANDIDATE, SOURCE]
MIN_PIXELS = 32
LIMIT = 488
METRICS = ("contrast", "density")


def sha(path):
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def encode(data):
    return (json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
                       allow_nan=False) + "\n").encode("utf8")


def finite(x):
    return type(x) in (float, int) and isfinite(x)


def audit_windows(screens, source, candidate):
    """Opposition means a sign change, independent of the size or reliability of the change."""
    check(source and candidate and source != candidate and screens, "缺少不同版本的局部留档")
    rows = []
    for view, windows in screens.items():
        check(view in VIEWS and windows, "留档机位无效")
        for key, window in sorted(windows.items(), key=lambda p: int(p[0])):
            tick, pixels = int(key), window["pixels"]
            check(str(tick) == str(key) and tick >= 0 and type(pixels) is int and pixels >= 0,
                  "时刻或像素数量无效")
            row = dict(view=view, tick=tick, pixels=pixels)
            for mode in MODES:
                values = window.get(mode, {})
                a, b = (values.get(k, {}).get("contrast") for k in (source, candidate))
                row[mode] = round(b-a, 8) if pixels >= MIN_PIXELS and finite(a) and finite(b) else None
            x, y = row["vanilla"], row["shader"]
            row["status"] = ("insufficient" if None in (x, y) else "opposed" if x*y < 0
                             else "aligned" if x*y > 0 else "flat")
            rows.append(row)
    counts = Counter(row["status"] for row in rows)
    return dict(measured=len(rows)-counts["insufficient"], opposed=counts["opposed"],
                insufficient=counts["insufficient"], rows=rows)


def plan_retest(audit, source, candidate, duration, last_change, max_shots=32):
    """Prioritise repeats, then neighbouring exposures and controls. List all omissions."""
    check(type(duration) is int and type(last_change) is int and 0 <= last_change < duration
          and type(max_shots) is int and max_shots > 0 and source and candidate and source != candidate,
          "拍摄时长、末次变化、版本或时刻容量无效")
    needs = defaultdict(list)
    rows = audit["rows"]
    views = [v for v in VIEWS if any(r["view"] == v for r in rows)]
    check(views and all(r["view"] in views and type(r["tick"]) is int and 0 <= r["tick"] < duration
                        for r in rows), "复测窗口无效")
    # Each Observer job takes the same tick list on all lenses and renderers.
    for r in rows:
        t, status = r["tick"], r["status"]
        if status == "opposed":
            needs[t].append((0, "opposed"))
        elif status == "insufficient":
            needs[t].append((1, "insufficient"))
            needs[t+3].append((2, "support"))
        else:
            needs[t].append((3, "control"))
        needs[t+1].append((2 if status in ("opposed", "insufficient") else 4, "next"))
    conflicts = [r["tick"] for r in rows if r["status"] == "opposed"]
    if conflicts:
        needs[max(conflicts)+9].append((4, "settle"))
    needs[last_change+1].append((4, "tail"))
    priority, omitted = [], []
    for tick in sorted(needs, key=lambda t: (min(needs[t]), t)):
        entry = dict(tick=tick, reasons=sorted({k for _, k in needs[tick]}))
        if tick >= duration or len(priority) == max_shots:
            omitted.append(dict(entry, cause="duration" if tick >= duration else "budget"))
        else:
            priority.append(entry)
    shots = sorted(r["tick"] for r in priority)
    return dict(shots=shots, views=views, order=[source, candidate, source], priority=priority,
                omitted=omitted, images=len(shots)*len(views)*len(MODES)*3)


def compare_aba(pixels, samples):
    """Use the full repeat span plus one quantisation step as a conservative decision band."""
    if pixels < MIN_PIXELS or not all(samples.get(k) for k in "ABC"):
        return dict(status="insufficient", reason="support" if pixels < MIN_PIXELS else "receipt")
    result = {}
    for metric in METRICS:
        vals = [samples[k].get(metric) for k in "ABC"]
        if not all(finite(v) and 0 <= v and (metric != "density" or v <= 1) for v in vals):
            return dict(status="insufficient", reason=metric)
        a, b, c = vals
        delta = round(b-(a+c)/2, 9)
        band = round(abs(a-c) + (1/pixels if metric == "density" else 1e-8), 9)
        result[metric] = dict(delta=delta, band=band, direction=1 if delta > band else -1 if delta < -band else 0)
    directions = {r["direction"] for r in result.values()}
    status = ("mixed" if {-1, 1} <= directions else "loss" if -1 in directions
              else "gain" if 1 in directions else "uncertain")
    return dict(status=status, **result)


def dual_row(view, tick, pixels, samples):
    pair = {mode:compare_aba(pixels, samples.get(mode, {})) for mode in MODES}
    complete = all(r["status"] != "insufficient" for r in pair.values())
    conflicts = [k for k in METRICS if complete and
                 pair["vanilla"][k]["direction"] * pair["shader"][k]["direction"] < 0]
    # Confidence is local repeat evidence only, never a statistical confidence interval.
    confidence = ("missing" if not complete else "outside" if all(
        r[k]["direction"] for r in pair.values() for k in METRICS) else "limited")
    return dict(view=view, tick=tick, pixels=pixels, samples=samples, confidence=confidence,
                conflicts=conflicts, **pair)


def evaluate_dual(rows, lifetime, omitted=()):
    """A preference orders the review queue. No preference suppresses a safety or coverage issue."""
    check(len({(r["view"], r["tick"]) for r in rows}) == len(rows), "同一窗口出现多份决策")
    common = []
    if not rows or any(r["confidence"] == "missing" for r in rows):
        common.append("missing")
    if omitted:
        common.append("incomplete_plan")
    if lifetime.get("overruns") or lifetime["peak"] > lifetime["limit"]:
        common.append("lifetime")
    if not lifetime.get("historicalLive"):
        common.append("no_live_baseline")
    if lifetime.get("alerts"):
        common.append("playback")
    policies = {}
    for prefer in ("vanilla", "balanced", "shader"):
        primary = set(MODES) if prefer == "balanced" else {prefer}
        queue = []
        blockers = list(common)
        for row in rows:
            losses = [mode for mode in MODES if row[mode]["status"] in {"loss", "mixed"}]
            issues = (["missing"] if row["confidence"] == "missing" else
                      (["opposed"] if row["conflicts"] else []) + losses)
            if not issues:
                continue
            severity = ("opposed" if row["conflicts"] else "loss" if losses else "missing")
            if severity not in blockers:
                blockers.append(severity)
            priority = 0 if primary.intersection(losses) else 1 if not losses else 2
            queue.append(dict(view=row["view"], tick=row["tick"], issues=issues, priority=priority))
        queue.sort(key=lambda r: (r["priority"], r["tick"], VIEWS.index(r["view"])))
        policies[prefer] = dict(status="blocked" if blockers else "review", attention=len(queue),
                                primary=sum(r["priority"] == 0 for r in queue), queue=queue, blockers=blockers)
    return policies


def history():
    check(sha(HISTORY) == HISTORY_SHA, "0.87 历史回执发生变化，请单独建档")
    old = read(HISTORY)
    timeline = old["baseline"]["timeline"]
    last = max(k for k, row in enumerate(timeline) if row["changed"])
    audit = audit_windows(old["waterResponse"], SOURCE, CANDIDATE)
    plan = plan_retest(audit, SOURCE, CANDIDATE, len(timeline), last)
    check(old["version"] == "0.87.0" and old["minecraft"] == "1.21.8" and plan["views"] == list(VIEWS)
          and (audit["measured"], audit["opposed"], audit["insufficient"]) == (20, 5, 4),
          "原始 0.87 对照不完整")
    return old, audit, plan


def preflight(folder, old):
    from choreo_report import pack_path
    from edge73_report import manifest
    from frost79_report import ordered
    from visibility831 import partition
    tracks, packs, sources = {}, {}, {}
    for key in (SOURCE, CONTROL, CANDIDATE):
        path = pack_path(folder.parent / "hall87/rush", key)
        sources[key] = sha(ROOT / "examples" / f"{key}.mcfx.json")
        manifest(path, key, sources[key])
        packs[key] = sha(path)
        check({r["sha256"] for r in old["runs"] if r["id"] == key} == {packs[key]},
              f"{key} 与 0.87 留档不一致")
        tracks[key] = ordered(path)
    counts = [r["total"] for r in old["baseline"]["timeline"]]
    check(all(list(map(len, track)) == counts for track in tracks.values()) and len(counts) == 320
          and (max(counts), sum(counts)) == (45, 9138), "逐刻预算变化")
    # Include the third historical pack when reconstructing the mask, even though
    # the new B is the edited version, and C repeats the original independently.
    fixed = [list((Counter(a) & Counter(b) & Counter(c)).elements())
             for a, b, c in zip(*tracks.values(), strict=True)]
    layers, changes = partition(fixed, tracks.values())
    check(changes == [1230]*3, "局部响应时间轴变化")
    return packs, sources, counts, layers


def evidence(mode, archive, plan, packs, counts, seen, masks, images, dest, server):
    from autumn80_grade import screen_sample
    from observer_grade import raw_check
    from risk861 import verify_ticks
    shots = plan["shots"]
    exposures, peaks = {}, []
    with ZipFile(archive) as z:
        check(len(set(z.namelist())) == len(z.namelist()), "回执重名")
        receipt = json.loads(z.read("plan.json"))
        check(receipt["version"] == "1.21.8" and receipt["lighting"] == "studio" and receipt["aim"] == 3.15
              and receipt["deployment"] == "auto" and receipt["length"] == 400 and receipt["runs"] == 0
              and receipt["views"] == list(VIEWS) and receipt["shots"] == shots
              and receipt.get("renderer", "vanilla") == MODES[mode]
              and [p["id"] for p in receipt["packs"]] == ORDER
              and [p["sha256"] for p in receipt["packs"]] == [packs[k] for k in ORDER],
              f"{mode} 采集与双环境 A/B/A 计划不符")
        for view, coords in zip(VIEWS, CAMERAS, strict=True):
            for slot, work in zip("ABC", ORDER, strict=True):
                folder = f"{slot}/{view}/exact/"
                cam = json.loads(z.read(folder+"camera.json"))
                check(tuple(cam[k] for k in ("x", "y", "z", "yaw", "pitch")) == coords
                      and cam["dimension"] == "minecraft:overworld" and cam["gamemode"] == "SPECTATOR",
                      f"{mode} {slot} {view} 机位变化")
                body = z.read(folder+"raw.json")
                raw = json.loads(body)
                raw_check(raw, dict(sha256=packs[work]), dict(ticks=shots, packets=counts, duration=320, tail=80))
                uid = raw["plan"]["id"]
                check(uid and uid not in seen and raw["deployment"]["id"] == work and not raw["serverProbe"]["dropped"],
                      "回执复用、作品错误或探针丢样")
                verify_ticks(raw, *server)
                seen.add(uid)
                peaks.append(dict(mode=mode, view=view, slot=slot, id=work, run=uid, raw=digest(body),
                                  peak=max(s["alive"] for s in raw["samples"])))
                for t in shots:
                    pic = z.read(folder + f"{t:04}.png")
                    name = f"{mode}-{view}-{t}-{slot}.png"
                    check(pic[:8] == b"\x89PNG\r\n\x1a\n" and pic[16:24] == struct.pack(">II", 1280, 720),
                          f"{name} 非 1280×720 原图")
                    images[name] = digest(pic)
                    region = masks[view, t]
                    sample = screen_sample(pic, region) if len(region) >= MIN_PIXELS else None
                    exposures.setdefault((view, t), {})[slot] = sample
                    if dest:
                        (dest/name).write_bytes(pic)
    return exposures, peaks


def lifetime_summary(old, exact):
    live = [r for r in old["livePeaks"] if r["id"] in ORDER]
    check(all(r["limit"] == LIMIT for r in live) and {(r["id"], r["view"]) for r in live}
          == {(k, v) for k in ORDER for v in VIEWS}, "历史寿命回执缺失")
    alerts = [r for r in old["runs"] if r["id"] in ORDER and (r["stalls"] or r["clientIncidents"])]
    return dict(limit=LIMIT, peak=max(r["peak"] for r in live+exact),
                overruns=sum(r["peak"] > LIMIT for r in live+exact),
                historicalLive=live, livePeak=max(r["peak"] for r in live), alerts=alerts,
                exact=exact, exactPeak={m:max(r["peak"] for r in exact if r["mode"] == m) for m in MODES},
                newLiveRuns=0)


def summarize(rows, audit):
    by_window = {(r["view"], r["tick"]):r for r in rows}
    recheck = []
    for old in audit["rows"]:
        if old["status"] != "opposed":
            continue
        r = by_window[old["view"], old["tick"]]
        pair = [r[k].get("contrast", {}).get("direction", 0) for k in MODES]
        verdict = ("missing" if r["confidence"] == "missing" else "uncertain" if 0 in pair
                   else "aligned" if pair[0] == pair[1] else "repeated" if pair[0]*old["vanilla"] > 0
                   else "reversed")
        recheck.append(dict(view=old["view"], tick=old["tick"], status=verdict))
    return dict(measured=sum(r["confidence"] != "missing" for r in rows),
                insufficient=sum(r["confidence"] == "missing" for r in rows),
                contrastOpposed=sum("contrast" in r["conflicts"] for r in rows),
                densityOpposed=sum("density" in r["conflicts"] for r in rows),
                repeated=recheck, rows=rows)


def analyze(folder=HOME, dest=None):
    """Recompute from two complete captures. Builds and game launches are deliberately external."""
    old, audit, plan = history()
    previous = sys.path[:]
    sys.path[:0] = [str(ROOT), str(ROOT / "examples"), str(ROOT / "observer-adapter")]
    try:
        packs, sources, counts, layers = preflight(folder, old)
        from visibility831 import regions
        from ferry82_report import focus_pixel
        from risk861 import clock
        server = clock(folder)
        clocks = folder / "server-clock"
        records = read(clocks / "runs.json")["records"]
        cameras = {v:dict(zip(("x", "y", "z", "yaw", "pitch"), c, strict=True))
                   for v, c in zip(VIEWS, CAMERAS, strict=True)}
        masks = regions(layers, cameras, plan["shots"])
        for row in audit["rows"]:
            r = masks[row["view"], row["tick"]]
            original = old["waterResponse"][row["view"]][str(row["tick"])]
            check(len(r) == row["pixels"] and focus_pixel(r) == original.get("focus"),
                  "局部统计区域与历史研究不符")
        if dest:
            dest.mkdir(exist_ok=True, parents=True)
        seen, peaks, images, profiles, captures = set(), [], {}, {}, {}
        for mode in MODES:
            archive = folder / mode / "profile.zip"
            profiles[mode] = sha(archive)
            captures[mode], counters = evidence(mode, archive, plan, packs, counts, seen, masks, images, dest, server)
            peaks.extend(counters)
    finally:
        # A few legacy gallery modules prepend ROOT to sys.path when imported.
        sys.path[:] = previous
    check(len(seen) == len(VIEWS)*len(ORDER)*len(MODES) and len(images) == plan["images"], "复测不完整")
    check(not server[1] and set(records) == seen and all(
        records[p["run"]]["mode"] == p["mode"] and records[p["run"]]["rawSha256"] == p["raw"]
        for p in peaks), "服务端时钟与原始回执未完全对应")
    lifetime = lifetime_summary(old, peaks)
    rows = []
    for (view, tick), region in masks.items():
        samples = {mode:captures[mode][view, tick] for mode in MODES}
        row = dual_row(view, tick, len(region), samples)
        rows.append(dict(row, focus=focus_pixel(region), mask=digest(region.astype("<i8").tobytes())))
    return dict(format="mcfx-dual-fidelity-v1", version="0.87.1", minecraft="1.21.8",
                source=SOURCE, candidate=CANDIDATE, sourceSha256=sources[SOURCE],
                candidateSha256=sources[CANDIDATE], packs=packs, historySha256=HISTORY_SHA,
                audit=audit, plan=plan, profiles=profiles, images=images,
                serverClock=dict(sha256=sha(clocks/"SHA256SUMS"), runs=len(seen),
                                 ticks=len(seen)*400, packets=len(seen)*sum(counts),
                                 monitor=read(clocks/"monitor.json"), host=read(clocks/"host.json"),
                                 shaderWarnings=(clocks/"shader-warnings.log").read_text().splitlines()),
                offline=dict(ticks=len(counts), peak=max(counts), packets=sum(counts),
                             changed=old["baseline"]["changed"], minPixels=MIN_PIXELS),
                fitted=None, lifetime=lifetime, retest=summarize(rows, audit),
                policy=evaluate_dual(rows, lifetime, plan["omitted"]), recommended=None)


def page_bytes(report):
    template = Path(__file__).with_suffix(".html").read_text(encoding="utf8")
    return template.replace("__FIDELITY871__", encode(report).decode().replace("</", "<\\/")).encode("utf8")


def validate_gallery(folder, ledger):
    check(folder.is_dir() and not folder.is_symlink(), "缺少双环境复测画廊")
    old, audit, plan = history()
    check(ledger["format"] == "mcfx-dual-fidelity-v1" and ledger["version"] == "0.87.1"
          and ledger["minecraft"] == "1.21.8" and ledger["source"] == SOURCE and ledger["candidate"] == CANDIDATE
          and ledger["sourceSha256"] == sha(ROOT/"examples"/f"{SOURCE}.mcfx.json")
          and ledger["candidateSha256"] == sha(ROOT/"examples"/f"{CANDIDATE}.mcfx.json")
          and ledger["historySha256"] == HISTORY_SHA and ledger["audit"] == audit and ledger["plan"] == plan
          and set(ledger["profiles"]) == set(MODES) and len(set(ledger["profiles"].values())) == len(MODES),
          "双环境复测来源不符")
    runs = ledger["lifetime"]["exact"]
    check([(r["mode"],r["view"],r["slot"],r["id"]) for r in runs] ==
          [(m, v, s, k) for m in MODES for v in VIEWS for s,k in zip("ABC", ORDER)]
          and len({r["run"] for r in runs}) == len(runs)
          and len({r["raw"] for r in runs}) == len(runs), "回执次序不符或编号复用")
    rows = ledger["retest"]["rows"]
    check([(r["view"], r["tick"]) for r in rows] == [(v, t) for v in VIEWS for t in plan["shots"]]
          and all(all(r[k] == val for k, val in dual_row(r["view"], r["tick"], r["pixels"], r["samples"]).items())
                  for r in rows) and ledger["retest"] == summarize(rows, audit)
          and ledger["lifetime"] == lifetime_summary(old, ledger["lifetime"]["exact"])
          and ledger["policy"] == evaluate_dual(rows, ledger["lifetime"], plan["omitted"]),
          "窗口、寿命或偏好汇总不符")
    expected = {f"{m}-{v}-{t}-{s}.png" for m in MODES for v in VIEWS for t in plan["shots"] for s in "ABC"}
    check(set(ledger["images"]) == expected and {p.name for p in folder.iterdir()} ==
          expected | {"index.html", "report.json"}, "画廊文件集变化")
    for name, value in ledger["images"].items():
        path = folder/name
        check(path.is_file() and not path.is_symlink() and sha(path) == value, f"定格图校验失败 {name}")
    for name, data in (("index.html", page_bytes(ledger)), ("report.json", encode(ledger))):
        path = folder/name
        check(path.is_file() and not path.is_symlink() and path.read_bytes() == data, "报告与台账不符")
    return True


def publish():
    dest = HOME / "gallery"
    with TemporaryDirectory(dir=HOME) as temp:
        stage = Path(temp)
        report = analyze(HOME, stage)
        payload = encode(report)
        (stage / "index.html").write_bytes(page_bytes(report))
        (stage / "report.json").write_bytes(payload)
        validate_gallery(stage, report)
        if LEDGER.exists():
            check(LEDGER.read_bytes() == payload, "已有不同版本台账，保留原档")
        if dest.exists():
            validate_gallery(dest, report)
        else:
            stage.replace(dest)
        if not LEDGER.exists():
            with LEDGER.open("xb") as output:
                output.write(payload)
        return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--plan", action="store_true", help="仅从 0.87 归档复算定向复测计划")
    mode.add_argument("--publish", action="store_true", help="校验 Observer 原档并发布离线报告")
    args = parser.parse_args()
    if args.plan:
        _, audit, plan = history()
        print(encode(dict(audit=audit, plan=plan)).decode(), end="")
        return
    report = publish() if args.publish else analyze()
    check(LEDGER.read_bytes() == encode(report), "实测回执与台账不一致")
    validate_gallery(HOME / "gallery", report)
    print("0.87.1 双环境实测", {k:v for k,v in report["retest"].items() if k != "rows"})
    print("定格峰值", report["lifetime"]["exactPeak"], "历史实时峰值", report["lifetime"]["livePeak"])


if __name__ == "__main__":
    main()
