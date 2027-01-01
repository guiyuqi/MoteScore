"""Replay real lifetime samples and event-relative visual evidence. Never open a lab here."""
import argparse
from collections import Counter, defaultdict
import gzip
import hashlib
import json
from pathlib import Path
from statistics import median
import sys
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "observer-adapter")]
try:
    import anomaly
    import observer_event
    import observer_layers
    from observer_grade import helpers
    from observer_receipts import CAMERAS, VIEWS, check, digest, read
    import server_probe
finally:
    del sys.path[:2]

HOME = ROOT / "dist/studies/risk861"
LEDGER = ROOT / "docs/grading-0861.json"
BASE = "04fe86512b160bbadf09dd96fea70949401a1c488f4a76a20c2f7bb4eb0a5f29"
CANDIDATE = "a77c2e18b38c42d9bc601d23631cf7cf051b0c239fb5ea204d2885ef1bae260d"
WORKS = {"bell86": ("leap", "A"), "shw86_a": ("rush", "A"),
         "shw86_b": ("rush", "B"), "shw86_c": ("rush", "C")}
SHOTS = [89, 90, 92, 95, 99, 102, 105, 108, 112, 116, 120, 130, 134, 135, 150, 165, 171, 186, 203, 228]
PHASES = ("起势", "爆发", "展开", "驻留", "消散")


def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def encode(data):
    return (json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
                       allow_nan=False) + "\n").encode("utf8")


def clock(folder):
    """Server and client processes have unrelated clocks, also across lab restarts."""
    root = folder / "server-clock"
    checks = {}
    for line in (root / "SHA256SUMS").read_text().splitlines():
        checksum, name = line.split("  ")
        check(name == Path(name).name and name not in checks and not (root/name).is_symlink()
              and checksum == sha(root/name), "服务端时钟校验失败")
        checks[name] = checksum
    check(set(checks) == {f.name for f in root.iterdir()} - {"SHA256SUMS"}, "不完整的时钟清单")
    vm = read(root/"jvm.json")
    marks = defaultdict(dict)
    with (root / "mcfx-clock.tsv").open() as lines:
        check([next(lines).strip() for _ in range(3)] ==
              ["clock 2", f'proc {vm["pid"]} main1', "stages 1"], "回执与时钟进程不符")
        for line in lines:
            if "|" not in line:
                continue
            label, kind, *values = line.split()
            uid, tick = label.split("|")
            key = (int(tick), kind)
            check(key not in marks[uid], "重复的服务端记录")
            marks[uid][key] = tuple(map(int, values))
    return int(vm["pid"]), marks


def verify_ticks(raw, pid, markers):
    trace = raw["serverProbe"]
    marks = markers.pop(raw["plan"]["id"])
    origin = marks[0, "write"][0]
    check(int(trace["processId"]) == pid and trace["stageClock"] and trace["originNs"] == origin
          and not trace["dropped"] and len(marks) == 5 * len(raw["fences"]), "跨进程或不完整的时钟")
    prior = 0
    for tick, fence in enumerate(raw["fences"]):
        start, end, main = (marks[tick, k] for k in ("write", "end", "main"))
        done, success = marks[tick, "complete"]
        stages = server_probe.tick_stages(marks[tick, "stages"], end[0] - start[0], main[0])
        check(success == 1 and done >= max(prior, start[5]) and tick == fence["tick"]
              and fence["stages"] == stages and fence["main"] == server_probe.main_thread(start, end, main)
              and fence["main"]["commands"] == fence["packets"]
              and fence["completeMs"] == (done-origin)/1e6 and fence["writeMs"] == (start[5]-origin)/1e6,
              "未通过逐刻服务端时钟核对")
        prior = done


def alive(raw):
    """Each frame belongs to its recorded marker. Missing and repeated ticks are distinct evidence."""
    samples = anomaly.samples_by_tick(raw)
    peak = max(s["alive"] for s in raw["samples"])
    alerts = [dict(t=s["tick"], alive=s["alive"]) for s in raw["samples"] if s["alive"] > 54]
    return dict(peak=peak, peakTick=next(s["tick"] for s in raw["samples"] if s["alive"] == peak),
                over=alerts, t105=[s["alive"] for s in samples.get(105, ())],
                missing=[t for t in range(len(raw["fences"])) if t not in samples],
                multiple={str(t): [s["alive"] for s in rows] for t, rows in samples.items() if len(rows) > 1})


def run(z, prefix, sha256, counts, seen, timing=None):
    data = z.read(prefix + "/raw.json")
    raw = json.loads(data)
    mode = "exact" if prefix.endswith("/exact") else "live"
    uid = raw["plan"]["id"]
    check(uid not in seen and raw["plan"]["mode"] == mode and raw["deployment"]["sourceSha256"] == sha256
          and raw["plan"]["length"] == len(counts) and [s["packets"] for s in raw["fences"]] == counts
          and not any(s["evicted"] for s in raw["samples"]), "回执重复、投递不符或粒子驱逐")
    seen.add(uid)
    if timing:
        verify_ticks(raw, *timing)
        check(raw["memoryGuard"]["paused"] is False, "压力保护未通过")
    record = dict(run=uid, raw=digest(data), sample=prefix, pack=sha256, **alive(raw))
    if mode == "live":
        proof = anomaly.analyze(raw)
        spans = [(b["elapsedMs"] - a["elapsedMs"]) for a, b in zip(raw["fences"], raw["fences"][1:])]
        record.update(clock=proof.get("clientClock"), frames=proof["frames"],
                      frameMs=max(f["intervalMs"] for f in raw["frames"]), receiveMs=round(max(spans), 6),
                      warnings=[{k: alert.get(k) for k in ("t", "kind", "ms", "tags", "direct", "serverGcMs",
                                 "clientGcMs", "previous", "following")} for alert in proof["incidents"]])
        if timing:
            check(record["clock"] and record["clock"]["logRead"] and
                  record["clock"]["counterSamples"] == len(counts), "独立客户端时钟或 GC 采样缺失")
    return record


def summary(records):
    values = [r["peak"] for r in records]
    return dict(runs=len(records), min=min(values), max=max(values), median=median(values),
                over=sum(bool(r["over"]) for r in records), missing105=sum(not r["t105"] for r in records),
                clocks=sum(bool(r["clock"] and r["clock"]["logRead"]) for r in records),
                warnings=sum(len(r["warnings"]) for r in records), frameMs=max(r["frameMs"] for r in records),
                receiveMs=max(r["receiveMs"] for r in records))


def receipt(folder, seen, counts, images, dest, pair=False):
    timing = clock(folder)
    tags = {"A": BASE, "B": CANDIDATE, "C": BASE} if pair else {"A": BASE}
    runs = 1 if pair else 8
    exact, live, records = [], [], {}
    with ZipFile(folder / "profile.zip") as z:
        plan = json.loads(z.read("plan.json"))
        check(plan == read(folder/"plan.json") and plan["memoryGuard"] == plan["clientClock"] == 1
              and [row["sha256"] for row in plan["packs"]] == list(tags.values()) and plan["shots"] == SHOTS
              and plan["lighting"] == "studio" and plan["aim"] == 3.15 and plan["views"] == ["detail"]
              and plan["length"] == 320 and plan["runs"] == runs, "定向复测条件变化")
        for slot, checksum in tags.items():
            for mode in ["exact"] + [f"live-{i+1}" for i in range(runs)]:
                prefix = f"{slot}/detail/{mode}"
                item = run(z, prefix, checksum, counts, seen, timing)
                records[prefix] = item["raw"]
                (exact if mode == "exact" else live).append(item)
            if pair:
                for tick in SHOTS:
                    name = f"{slot}-{tick}.png"
                    data = z.read(f"{slot}/detail/exact/{tick:04}.png")
                    images[name] = digest(data)
                    if dest:
                        (dest / name).write_bytes(data)
    extras = {}
    if pair:
        for key, (group, _) in WORKS.items():
            path = folder / key / "profile.zip"
            pack = folder.parent / (key + "-1.21.8.zip")
            with ZipFile(path) as z, ZipFile(pack) as bundle:
                meta = json.loads(bundle.read("mcfx-manifest.json"))
                schedule = helpers()[1].schedule(bundle, meta["namespace"], 320)
                raw = run(z, "A/detail/exact", sha(pack), list(map(len, schedule))+[0]*80, seen, timing)
                extras[key] = dict(sha256=sha(path), receipt=raw)
    check(not timing[1], "存在未归属的服务端时钟")
    root = folder / "server-clock"
    if not pair:
        partial = read(root / "stage-1-checkpoint.json")
        check(set(partial["passes"]) == {f"A/detail/{m}" for m in ("exact", "live-1", "live-2")}
              and all(records[k] == v["files"]["raw.json"] for k, v in partial["passes"].items()),
              "续测覆盖已完成的原始记录")
    guard = read(root / "guard.json")
    restoration = read(root / "restoration.json")
    check(restoration["clientClosed"] and restoration["primaryUnchanged"] and not restoration["before"]
          and not restoration["after"], "未完成实验室还原")
    return dict(raw=sha(folder / "profile.zip"), ledger=sha(root / "SHA256SUMS"), exact=exact, live=live, extras=extras,
                summary=summary(live), guard=dict(checks=len(guard), waits=sum(r["paused"] for r in guard),
                minAvailableMiB=min(r["availableMiB"] for r in guard), minCommitMiB=min(r["commitFreeMiB"] for r in guard)))

def camera(z, prefix, view):
    cam = json.loads(z.read(prefix + "/camera.json"))
    check(tuple(cam[k] for k in ("x", "y", "z", "yaw", "pitch")) == CAMERAS[VIEWS.index(view)]
          and cam["gamemode"] == "SPECTATOR", "机位与历史采样不同")
    return cam


def variant(folder):
    """Identify the changed grains from deployed bytes, with no approximation of the command order."""
    import re
    paths = [folder / name for name in ("share86-1.21.8.zip", "variant/share86-1.21.8.zip")]
    check(list(map(sha, paths)) == [BASE, CANDIDATE], "原稿或 0.96 候选包改变")
    grade, dispatch = helpers()
    tracks = []
    for path in paths:
        with ZipFile(path) as z:
            tracks.append(dispatch.schedule(z, "fxshare86", 240))
    left, right = tracks
    counts = list(map(len, left))
    check(counts == list(map(len, right)) and sum(counts) == 948 and max(counts) == 12, "发射计划变化")
    other, changed = Counter(), Counter()
    for t, (row, second) in enumerate(zip(left, right, strict=True)):
        for a, b in zip(row, second, strict=True):
            if a == b:
                other[t, a] += 1
            else:
                check(re.sub(rb"scale:[.0-9]+", b"", a) == re.sub(rb"scale:[.0-9]+", b"", b),
                      "候选包修改了粒径以外的参数")
                changed[t, a] += 1
    check(changed and all(90 <= t < 135 for t, _ in changed), "候选包没有局限于第一次触发")
    masks = tuple(grade.emissions(s)[0] for s in (other, changed))
    return counts + [0]*80, masks, changed.total()


def grade_pair(folder, clocks):
    rows = []
    win = dict(event="foam", key="k90", occurrence=1, target="spray", contact=90, start=min(clocks[1]))
    with ZipFile(folder / "pair/profile.zip") as z:
        cam = camera(z, "A/detail/exact", "detail")
        check(all(camera(z, slot+"/detail/exact", "detail") == cam for slot in "BC"), "对照相机漂移")
        for tick in SHOTS:
            if tick >= max(clocks[1]) + helpers()[0].MEMORY:
                continue  # Outside the temporal support of the only changed event.
            pics = [observer_layers.rgb(z.read(f"{s}/detail/exact/{tick:04}.png")) for s in "ABC"]
            rows.append(observer_layers.measure([win]*2, [clocks]*2, cam, "detail", tick-90, pics))
    return dict(rows=rows, summary=observer_layers.summary(rows))


def phase_ticks(ticks):
    check(len(ticks) > 0, "没有实际发射的事件不能判为成功")
    first, last = min(ticks), max(ticks)
    span = last - first
    return (first, first + span//5, first + span//2, first + 4*span//5, last+1)


def region(clock, cam, tick, image):
    import numpy as np
    spec = observer_layers.projection(clock, cam, tick, tick)
    valid = np.setdiff1d(spec["cloud"], spec["other"], assume_unique=True)
    visible, contrast = observer_layers.signal([image], valid, None)[0]
    cover = observer_layers.coverage(spec["centers"], valid, visible)
    flags = []
    if len(valid) < observer_layers.MIN_PIXELS:
        flags.append("sparse")
    if (spec["overlap"] or 0) >= observer_layers.OVERLAP_WARN:
        flags.append("occluded")
    if not cover["tested"] or cover["tested"] < observer_layers.COVERAGE_MIN * cover["probes"]:
        flags.append("contour")
    return dict(pixels=len(valid), visible=int(visible.sum()), overlap=spec["overlap"],
                density=round(float(visible.mean()), 8) if len(valid) else None,
                contrast=round(float(contrast.mean()), 8) if len(valid) else None,
                mask=digest(valid.astype("<i8").tobytes()), flags=flags, **cover)


def stages(name, plans, folder):
    """One five-phase grid per actual layer occurrence, including peer event occlusion."""
    packed = folder / (name + "-1.21.8.zip")
    instances, probes = [], []
    for key, plan in sorted(plans.items()):
        observer_event.verify(plan)
        check(plan["id"] == name and plan["compiler"] == "0.86.0" and plan["input_sha256"][0] == plan["input_sha256"][1]
              and plan["target_ordinals"][0] == plan["target_ordinals"][1], "事件归属或输入变动")
        _, positions = observer_event.inputs([packed, packed], plan)
        for window, clock in zip(plan["windows"][0], positions[0], strict=True):
            check(window["event"] == key, "计划与目标事件不符")
            ticks = phase_ticks(clock[1])
            instances.append(dict(event=key, key=window["key"], target=window["target"],
                                  contact=window["contact"], ticks=ticks))
            probes.append(clock)
    check(len(instances) == 9, "三层、三次事件数据不全")
    return instances, probes, plan["packets"][0] + [0]*80


def prior(home):
    """Only measure the requested exact tick. The nearest still cannot replace an absent shot."""
    historical = home.parent / "bell86"
    path = home / "events.json.gz"
    check(sha(path) == "0f2da323e4f9852f170af30e68be9986a7595973d90e93b959f9969224a99be2",
          "冻结的 0.86 事件计划改变")
    plans = json.loads(gzip.decompress(path.read_bytes()))
    proof = {}
    for name, (group, slot) in WORKS.items():
        instances, probes, counts = stages(name, plans[name], home)
        data = proof[name] = dict(events=instances, modes={})
        expected = sha(home / (name + "-1.21.8.zip"))
        detail_shots = set()
        for mode in ("vanilla", "shader", "retest"):
            root = historical / ("shader" if mode == "shader" else "") / group
            if mode == "retest":
                root = home / "pair" / name
            exposure = data["modes"][mode] = {}
            with ZipFile(root / "profile.zip") as z:
                for view in (("detail",) if mode == "retest" else VIEWS):
                    prefix = f"{'A' if mode == 'retest' else slot}/{view}/exact"
                    cam = camera(z, prefix, view)
                    raw = json.loads(z.read(prefix + "/raw.json"))
                    check(raw["deployment"]["sourceSha256"] == expected and raw["plan"]["mode"] == "exact"
                          and [f["packets"] for f in raw["fences"]] == counts, "历史包或实收序列不同")
                    shots = set(raw["plan"]["shots"])
                    if mode == "vanilla" and view == "detail":
                        detail_shots = shots
                    if mode == "retest":
                        missing_ticks = {t for row in instances for t in row["ticks"]} - detail_shots
                        check(shots == missing_ticks, "近景复拍应只包含五阶段的缺失时刻")
                    matches = defaultdict(list)
                    missing = [0] * 5
                    measured = [0] * 5
                    uncertain = [0] * 5
                    for i, row in enumerate(instances):
                        for j, tick in enumerate(row["ticks"]):
                            if tick not in shots:
                                missing[j] += 1
                            else:
                                matches[tick, i].append(j)
                    detail, images = [], {}
                    for tick in sorted({t for t, _ in matches}):
                        png = z.read(f"{prefix}/{tick:04}.png")
                        images[str(tick)] = digest(png)
                        image = observer_layers.rgb(png)
                        for (t, i), labels in matches.items():
                            if t == tick:
                                result = region(probes[i], cam, t, image)
                                bins = uncertain if result["flags"] else measured
                                for j in labels:
                                    bins[j] += 1
                                detail.append(dict(event=i, tick=t, phases=labels, **result))
                    exposure[view] = dict(measured=measured, uncertain=uncertain, missing=missing,
                                          run=raw["plan"]["id"], images=images, detail=detail)
    totals = {}
    for mode in ("vanilla", "shader", "retest"):
        rows = [v for work in proof.values() for v in work["modes"][mode].values()]
        totals[mode] = {key: [sum(r[key][i] for r in rows) for i in range(5)]
                        for key in ("measured", "uncertain", "missing")}
    complete = {}
    for key in ("measured", "uncertain"):
        complete[key] = [sum(w["modes"][mode]["detail"][key][i]
                              for w in proof.values() for mode in ("vanilla", "retest")) for i in range(5)]
    check(all(a+b == 36 for a, b in zip(complete["measured"], complete["uncertain"])), "近景仍缺五阶段")
    totals["completeDetail"] = dict(complete, missing=[0]*5)
    return dict(phases=PHASES, plans=sha(path), totals=totals, works=proof)

def analyze(folder=HOME, dest=None):
    seen, images = set(), {}
    counts, clocks, changed = variant(folder)
    history = folder.parent / "bell86" / "practice"
    runs = []
    for batch, trials in (("profile", 1), ("recheck", 2)):
        with ZipFile(history / (batch + ".zip")) as z:
            for i in range(1, trials+1):
                row = run(z, f"C/detail/live-{i}", BASE, counts, seen)
                runs.append(dict(batch=batch, **row))
    report = dict(format="mcfx-lifetime-risk-v1", version="0.86.1", minecraft="1.21.8", limit=54,
                  base=BASE, variant=CANDIDATE, changed=changed, shots=SHOTS, images=images,
                  historical=dict(live=runs, summary=summary(runs)))
    report["replay"] = receipt(folder, seen, counts, images, dest)
    report["pair"] = receipt(folder/"pair", seen, counts, images, dest, pair=True)
    report["pair"]["interruption"] = read(folder/"pair/server-clock/interruption.json")
    report["visual"] = grade_pair(folder, clocks)
    report["events"] = prior(folder)
    return report


def page_bytes(report):
    template = Path(__file__).with_suffix(".html").read_text(encoding="utf8")
    return template.replace("__RISK861__", encode(report).decode().replace("</", "<\\/")).encode("utf8")


def validate_gallery(folder: Path, ledger: dict):
    check(folder.is_dir() and not folder.is_symlink(), "缺少视觉保真画廊")
    check(ledger["format"] == "mcfx-lifetime-risk-v1" and ledger["base"] == BASE
          and ledger["variant"] == CANDIDATE and ledger["shots"] == SHOTS
          and len(ledger["replay"]["live"]) == 8 and len(ledger["pair"]["live"]) == 3
          and set(ledger["events"]["works"]) == set(WORKS), "复测组数或数据包不符")
    expected = {f"{tag}-{t}.png" for tag in "ABC" for t in SHOTS}
    check(set(ledger["images"]) == expected and {p.name for p in folder.iterdir()} ==
          expected | {"index.html", "report.json"}, "复测画廊文件集变化")
    for name, value in ledger["images"].items():
        path = folder / name
        check(path.is_file() and not path.is_symlink() and sha(path) == value, f"定格图校验失败 {name}")
    for name, data in (("index.html", page_bytes(ledger)), ("report.json", encode(ledger))):
        path = folder / name
        check(path.is_file() and not path.is_symlink() and path.read_bytes() == data, "离线报告与台账不符")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    dest = HOME / "gallery"
    if args.publish:
        from tempfile import TemporaryDirectory
        with TemporaryDirectory(dir=HOME) as temp:
            stage = Path(temp)
            report = analyze(HOME, stage)
            (stage / "index.html").write_bytes(page_bytes(report))
            (stage / "report.json").write_bytes(encode(report))
            validate_gallery(stage, report)
            if dest.exists():
                validate_gallery(dest, report)
            else:
                stage.replace(dest)
            if LEDGER.exists():
                check(LEDGER.read_bytes() == encode(report), "台账已存在，不覆盖其他版本")
            else:
                LEDGER.write_bytes(encode(report))
    else:
        report = analyze()
        check(LEDGER.read_bytes() == encode(report), "历史采样或复测台账变化")
    validate_gallery(dest, report)
    print("实测复算完成", report["replay"]["summary"], report["pair"]["summary"])
    print("五阶段近景", report["events"]["totals"]["completeDetail"])


if __name__ == "__main__":
    main()
