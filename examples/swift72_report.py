"""Rebuild the offline 0.72 study and its separate, two-pass contour comparison.

Run --prepare PATH_TO_MCFX before capture to bind the schedule and speed windows.
Subsequent rebuilds use only local files, including all nine exposures of the fish.
"""
import argparse
from collections import Counter
import csv
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED

from choreo_report import (ROOT, DIST, SWIFT, CONTOUR, VIEWS, contact_samples, corpus, emission_track,
                           pack_path, pen_camera, scheduled_particles, timing_report)
from swift_pixels import FISH, TAILS, WINDOWS, SHOTS, measure
import swift_guard

HOME = DIST/"studies"/"swift72"
NAMES = tuple(key for _, ids in SWIFT[:3] for key in ids)
LENGTH = dict(swift=320, practice=240, rush=300, echo=300, reprise=300, guard=300, reverse=300)


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False)+"\n", encoding="utf-8")


def source(name):
    return ROOT/f"examples/{name}.mcfx.json"


def prepare(tool):
    HOME.mkdir(parents=True, exist_ok=True)
    versions = {}
    for name in NAMES:
        path = source(name)
        data = read(path)
        record = dict(input=digest(path), title=data["label"])
        if name != "swift_a":
            analysis = json.loads(subprocess.check_output([str(tool.resolve()), "cadence", str(path)]))
            a, b = analysis["before"], analysis["after"]
            if (analysis["warning"] or a["total"] != b["total"] or b["peak"] > a["peak"]
                    or b["alive"] > analysis["alive_limit"] or any(s["note"] for s in analysis["layers"])):
                raise ValueError(f"{name} 本次调度发生回退或超出预算")
            record.update(analysis)
        versions[name] = record
    versions["swift_a"].update(before=versions["swift_c"]["before"], after=versions["swift_c"]["before"],
                               alive_limit=versions["swift_c"]["alive_limit"], layers=[], warning="")
    for name in ("swift_b", "swift_c"):
        rows = versions[name]["layers"]
        if {row["id"] for row in rows} != set(TAILS):
            raise ValueError("鱼尾以外存在调度")
        for row in rows:
            if not all(any(lo <= p <= hi for p in row["peaks"][:3]) for lo, hi in WINDOWS):
                raise ValueError(f'{row["id"]} 的速度峰与连续采样时段不符')
    # Compressed canonical JSON is also a portable input for offline auditing.
    data = gzip.compress(json.dumps(versions, ensure_ascii=False, sort_keys=True,
                                   separators=(",", ":"), allow_nan=False).encode(), mtime=0)
    path = HOME/"schedules.json.gz"
    if path.exists() and json.loads(gzip.decompress(path.read_bytes())) != versions:
        raise ValueError("原有节奏预测与新输入不同，请为新试验另建目录")
    if not path.exists():
        path.write_bytes(data)
    for name, item in versions.items():
        print(name, item["after"], [r["peaks"][:3] for r in item["layers"]])


def audit_sources(folder, versions):
    old = read(source("rush_c"))
    for name, record in versions.items():
        path = source(name)
        if record["input"] != digest(path):
            raise ValueError(f"{name} 已更改，不能复用原排程预测")
        if name in FISH:
            data = read(path)
            data.update(id=old["id"], label=old["label"])
            for layer in data["emitters"]:
                opt = layer.pop("cadence", None)
                if opt and (layer["id"] not in TAILS or name == "swift_a" or
                            opt != dict(mode="uniform" if name=="swift_b" else "smart", start=133,
                                        end=259, sensitivity=.34, window=32, contour=.38)):
                    raise ValueError("点睛对照的调度参数不符")
            if data != old:
                raise ValueError(f"{name} 与点睛动态书写智能版的非调度参数不同")
    # Compare the actual compiled frame functions with the captured 0.71 edition.
    # Use the raw first-pass plan as the independent digest for the old pack.
    base = folder.parent/"cloud71"/"rush"
    baseline = read(base/"plan.json")
    reference, = [r for r in baseline["packs"] if r["id"] == "rush_c"]
    previous, current = pack_path(base,"rush_c"), pack_path(folder/"rush","swift_a")
    if digest(previous) != reference["sha256"]:
        raise ValueError("0.71 快速摆尾原包发生变化")
    with ZipFile(previous) as a, ZipFile(current) as b:
        def bodies(archive):
            # A distinct effect ID also namespaces its private frame counter.
            return {p.split("/frames/",1)[1]: archive.read(p).replace(
                        b"scoreboard players add @s fxrush_c.frames 1\n",
                        b"scoreboard players add @s fxswift_a.frames 1\n")
                    for p in archive.namelist()
                    if "/frames/" in p and p.endswith(".mcfunction")}
        frames = bodies(a)
        if not frames or frames != bodies(b):
            raise ValueError("点睛原排程与 0.71 的发射函数不一致")
    return dict(id="rush_c", sha256=digest(previous), source=digest(source("rush_c")),
                frames=len(frames), shots=baseline["shots"], costs=reference["costs"])


def load_group(folder, name, ids, versions, cameras, commands, staging=None):
    path = folder/name/"profile.zip"
    count = len(swift_guard.SHOTS) if name in swift_guard.ROUNDS else 27
    directory = name if name in ("echo","reprise", *swift_guard.ROUNDS) else "frames"
    group = corpus(name, ids, path, home=folder,
                   titles={key: versions[key]["title"] for key in ids},
                   duration=LENGTH[name], tail=80, shot_count=count,
                   frame_dir=directory if staging is None else staging/"gallery"/directory)
    group["name"] = name
    group["folder"] = directory
    contact_samples(path, group, timeline=True, probe="swift72", shot_count=count)
    with ZipFile(path) as captured:
        plan = json.loads(captured.read("plan.json"))
        if plan != read(folder/name/"plan.json") or plan["aim"] != 3.15 or plan["lighting"] != "studio":
            raise ValueError(f"{name} 场地参数有变化")
        for slot, item in zip("ABC",group["ids"]):
            key = item["id"]
            for view in VIEWS:
                for mode in ("exact","live-1"):
                    camera = json.loads(captured.read(f"{slot}/{view}/{mode}/camera.json"))
                    pen_camera(camera, cameras.setdefault(view,camera), f"{name}/{slot}/{view}/{mode}")
            pack = pack_path(folder/name, key)
            with ZipFile(pack) as archive:
                manifest = json.loads(archive.read("mcfx-manifest.json"))
            actual = versions[key]["after"]
            if (manifest["id"] != key or manifest["input_sha256"] != versions[key]["input"] or
                    max(item["packets"]) != item["peak_sites"] or item["peak_sites"] != actual["peak"] or
                    sum(item["packets"]) != item["particle_commands"] or item["particle_commands"] != actual["total"]):
                raise ValueError(f"{name}/{key} 发射预测、实收或工程摘要不一致")
            item["bytes"] = pack.stat().st_size
            rows = scheduled_particles(folder/name, item)
            if commands.setdefault(key, rows) != rows:
                raise ValueError(f"{name}/{key} 轮换改变了发射指令")
    return group


def recheck(archive):
    with ZipFile(archive) as z, ZipFile(archive.with_name("profile.zip")) as first:
        a, b = (json.loads(f.read("plan.json")) for f in (z, first))
        if (not a["views"] or len(set(a["views"])) != len(a["views"])
                or not set(a["views"]) <= set(b["views"]) or a != dict(b,views=a["views"],runs=2)):
            raise ValueError(f"{archive} 复测设置不同")
        for view in a["views"]:
            for key in "ABC"[:len(a["packs"])]:
                prefix = f"{key}/{view}/exact"
                if z.read(prefix+"/raw.json") != first.read(prefix+"/raw.json"):
                    raise ValueError("复测的基准不能替换")
                trace = emission_track(first,prefix)
                for n in (1,2):
                    live = f"{key}/{view}/live-{n}"
                    pen_camera(json.loads(z.read(live+"/camera.json")),
                               json.loads(first.read(prefix+"/camera.json")), live)
                    if emission_track(z,live,probe="swift72") != trace:
                        raise ValueError(f"{archive}/{live} 复测逐刻请求不同")


def save_diagnosis(folder, rows, combined):
    """Keep the rotated exposure in both formats, even for identical trial numbers."""
    path = folder/"diagnosis.csv"
    with path.open(encoding="utf-8-sig", newline="") as stream:
        header, *data = csv.reader(stream)
    for r, line in zip(rows, data, strict=True):
        if line[:5] != [str(r[key]) for key in ("test", "id", "view", "trial", "packets")]:
            raise ValueError(f"{path} 与原始轮次不匹配")
    header = ["采集组", *header, "客户端长帧数", "长帧刻与阶段", "数据包 SHA-256"]
    if not combined:
        combined.append(header)
    elif combined[0] != header:
        raise ValueError(f"{path} 复测与首测的指标列不同")
    table = []
    for r, line in zip(rows, data):
        frames = r["clientFrames"]["incidents"]
        info = " / ".join(f'{f["tick"]} {f["stage"]} {f["ms"]} ms' for f in frames)
        table.append([r["group"], *line, len(frames), info, r["deployment"]["sourceSha256"]])
    combined.extend(table)
    with path.open("w", encoding="utf-8-sig", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(header)
        writer.writerows(table)
    write(folder/"diagnosis.json", rows)


def playback(folder, groups):
    names = [g["name"] for g in groups]
    timing_report.report(folder, [folder/name/"profile.zip" for name in names])
    rows = read(folder/"diagnosis.json")
    # Duplicate IDs and trial numbers are intentional. Never join exposures on
    # ID alone. The archive order is checked even when the captured IDs recur.
    expected = [(g["name"],item,view) for g in groups for item in g["ids"] for view in VIEWS]
    for (tag,item,view),r in zip(expected, rows, strict=True):
        if (r["id"], r["view"], r["trial"], r["deployment"]["sourceSha256"]) != (item["id"],view,1,item["sha"]):
            raise ValueError(f"{tag}/{view} 实时轮次与逐刻基准错配")
        r["group"] = tag
        item["views"][view].update(gap=r["longest"]["elapsedMs"],stalls=len(r["stalls"]),
                                   server=r["maxTickMs"],frame=r["maxFrame"],low=r["clientFrames"]["low"])
    combined = []
    save_diagnosis(folder, rows, combined)
    for name in names:
        for stage in ("recheck","quiet","client"):
            archive = folder/name/(stage+".zip")
            if archive.exists():
                recheck(archive)
                dest = folder/name/stage
                timing_report.report(dest,[archive])
                extra = read(dest/"diagnosis.json")
                for r in extra:
                    r["group"] = name
                save_diagnosis(dest, extra, combined)
                rows.extend(extra)
    if len({tuple(line[:5]) for line in combined[1:]}) != len(rows):
        raise ValueError("实时记录的组、阶段、作品、机位与试次重复")
    with (folder/"playback.csv").open("w", encoding="utf-8-sig", newline="") as stream:
        csv.writer(stream).writerows(combined)
    if any(r["serverProbe"]["dropped"] for r in rows):
        raise ValueError("主线程计时记录有丢弃")
    issues = Counter((r["id"],phase) for r in rows for phase in {s["phase"] for s in r["stalls"]})
    repeated = [dict(id=name,phase=phase,runs=n) for (name,phase),n in sorted(issues.items()) if n>=2]
    data = dict(blocked=bool(repeated), repeated=repeated, runs=rows)
    write(folder/"gaps.json", data)
    return data


def film(folder, primary):
    meta = read(folder/"film.json")
    hero = primary["ids"][0]
    path = folder/"swift72.mp4"
    dest = folder/"gallery"/path.name
    if path.is_file():
        if digest(path) != meta["mp4Sha256"]:
            raise ValueError("短片与分段实录摘要不符")
        path.replace(dest)
    if (digest(dest) != meta["mp4Sha256"] or meta["sha256"] != hero["sha"] or
            meta["fps"]!=20 or len(meta["passes"])!=10 or meta["view"]!="detail"
            or meta["ticks"] != [[n,n] for n in hero["packets"][:320]]):
        raise ValueError("短片有缺帧，或录制序列与燕回不一致")
    return meta


def summarize(versions):
    return {name: dict(input=v["input"], before=v["before"], after=v["after"], limit=v["alive_limit"],
                       peaks={r["id"]:r["peaks"] for r in v["layers"]},
                       filled=sum(r["empty_before"]-r["empty_after"] for r in v["layers"]),
                       borrowed=sum(r["borrowed"] for r in v["layers"]))
            for name,v in versions.items()}


def page(folder, groups, result, ledger):
    template = Path(__file__).with_name("swift72_gallery.html").read_text(encoding="utf-8")
    if template.count("/*STUDY*/{}") != 1:
        raise ValueError("画廊模板缺少试验数据")
    runs = []
    for r in ledger["runs"]:
        runs.append(dict(group=r["group"], series=r["test"], id=r["id"], view=r["view"],
                         trial=r["trial"], packets=r["packets"], gap=r["longest"]["elapsedMs"],
                         frame=r["maxFrame"], tick=r["maxTickMs"],
                         stalls=[dict(t=s["tick"], stage=s["stage"]) for s in r["stalls"]],
                         longFrames=[dict(t=s["tick"], stage=s["stage"], ms=s["ms"])
                                     for s in r["clientFrames"]["incidents"]]))
    embedded = dict(groups=groups, study=result, runs=runs, blocked=ledger["blocked"])
    data = json.dumps(embedded, ensure_ascii=False, separators=(",",":"), allow_nan=False)
    html = template.replace("/*STUDY*/{}",data.replace("<","\\u003c"))
    (folder/"gallery/index.html").write_text(html, encoding="utf-8")


def contour_review(folder, versions, cameras, commands):
    extra = swift_guard.read(folder, versions)
    more = {**versions, swift_guard.NAME: extra}
    fourth = summarize({swift_guard.NAME:extra})[swift_guard.NAME]
    # Keep one preselected donor and the highest speed peak in the portable
    # gallery. Recompute from all the original frames, never from this subset.
    with TemporaryDirectory(dir=folder) as tmp:
        stage = Path(tmp).resolve()
        groups = [load_group(folder,n,ids,more,cameras,commands,stage) for n,ids in CONTOUR]
        study = swift_guard.measure(folder, groups, cameras, commands, extra, fourth, stage)
        for name, ids in CONTOUR:
            for key in ids:
                for view in VIEWS:
                    rel = Path("gallery")/name/key/view
                    (folder/rel).mkdir(parents=True, exist_ok=True)
                    for t in (swift_guard.DONORS[0], fourth["peaks"]["tail_high"][0]):
                        p = rel/f"{t:04d}.png"
                        shutil.copyfile(stage/p, folder/p)
    return groups, study


def report(folder=HOME):
    versions = json.loads(gzip.decompress((folder/"schedules.json.gz").read_bytes()))
    if set(versions) != set(NAMES):
        raise ValueError("预测清单与试验作品不同")
    baseline = audit_sources(folder, versions)
    groups, cameras, commands = [], {}, {}
    for name, ids in SWIFT:
        groups.append(load_group(folder,name,ids,versions,cameras,commands))
    # A changed scoreboard name must not move an emission to a different tick.
    prev = folder.parent/"cloud71"/"rush"
    old = scheduled_particles(prev,dict(id="rush_c", packets=groups[2]["ids"][0]["packets"]))
    if old != commands["swift_a"]:
        raise ValueError("原版鱼与旧发行包逐刻粒子命令不同")
    film(folder, groups[0])
    secondary, guard = [], None
    if any((folder/n/"profile.zip").is_file() for n in swift_guard.ROUNDS):
        secondary, guard = contour_review(folder, versions, cameras, commands)
    ledger = playback(folder,groups+secondary)
    write(folder/"art.json",groups[:3])
    write(folder/"repeats.json",groups[3:])
    schedules = summarize(versions)
    pixels = measure(folder,groups[2:],cameras,commands,schedules["swift_c"]["peaks"])
    result = dict(baseline=baseline,schedules=schedules,pixels=pixels,
                  schedulesSha256=digest(folder/"schedules.json.gz"))
    if guard:
        result["guard"] = guard
        write(folder/"contour.json",secondary)
        for group, scores in result["guard"]["totals"].items():
            print(group, {k:v["tailGap"] for k,v in scores.items()})
    write(folder/"cadence.json",result)
    page(folder,groups,result,ledger)
    for key in FISH:
        f = pixels["fast"][key]
        print(key, "尾线缺口", f["tailGap"], "相邻波动", f["variation"], "全鱼缺口", f["gap"],
              "线外", f["outside"], "旧四刻", pixels["legacy"][key]["gap"])
    print(len(ledger["runs"]), "轮实时", sum(len(r["stalls"]) for r in ledger["runs"]), "次收包停顿",
          sum(len(r["clientFrames"]["incidents"]) for r in ledger["runs"]), "个长帧")
    print("重复告警",ledger["repeated"])


def entries(folder=HOME):
    """Preserve the two relative module roots for a standalone, offline reimport."""
    root = "particle-engine/"
    study = root+"dist/studies/swift72/"
    for path in sorted(folder.rglob("*")):
        rel = path.relative_to(folder)
        if not path.is_file() or ("legacy" in rel.parts and path.name!="swift_d-1.21.8.zip"):
            continue
        if (path.suffix in (".json",".csv",".zip",".gz",".log",".tsv",".md",".html",".mp4",".png")
                or path.name == "SHA256SUMS"):
            yield study+rel.as_posix(), path
    for name in NAMES:
        yield root+"examples/"+source(name).name, source(name)
        group = next(g for g, ids in SWIFT if name in ids)
        pack = pack_path(folder/group, name)
        yield root+"dist/"+pack.name, pack
    old = folder.parent/"cloud71"/"rush"
    base = root+"dist/studies/cloud71/rush/"
    pack = pack_path(old, "rush_c")
    yield base+"plan.json", old/"plan.json"
    yield base+"legacy/"+pack.name, pack
    yield root+"examples/rush_c.mcfx.json", source("rush_c")
    for key in ("observer_accord.py","docs/CADENCE.md","docs/CADENCE-ENGINE.md","docs/images/swift72.png",
                "examples/SWIFT72.md","schema/effect-v1.schema.json","tests/cadence72.rs","tests/art72.rs",
                "examples/swift72_report.py","examples/swift_pixels.py","examples/swift_guard.py","examples/swift72_gallery.html",
                "examples/choreo_report.py","examples/rig_report.py",
                "examples/cloud71.centerlines.json.gz","examples/temporal_pixels.py"):
        yield root+key, ROOT/key
    ledger = "docs/playback-0720.json"
    if (ROOT/ledger).is_file():
        yield root+ledger, ROOT/ledger
    # Keep the Python dependencies, without local client, server or lab state.
    for key in ("lib/paths.py", "lib/versions.py", "data/versions.json"):
        yield key, ROOT.parent/key
    for module in ("batch","checkpoint","client","clocktrace","frames","lab","report","residency",
                   "review","safepoint","sampling","server_probe","stalls","telemetry","timing_report"):
        key = f"servers/observer/{module}.py"
        yield key, ROOT.parent/key


def archive_text(path):
    """The previous study's interactive tutorial is not part of this archive."""
    text = path.read_text(encoding="utf-8")
    text = re.sub(r"\[([^\]]+)\]\(TEMPORAL\.md\)", r"\1（见 0.71 版使用说明）", text)
    if not (ROOT/"docs/playback-0720.json").is_file():
        text = text.replace("](playback-0720.json)", "](../dist/studies/swift72/gaps.json)")
        text = text.replace("](../docs/playback-0720.json)", "](../dist/studies/swift72/gaps.json)")
    return text


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--prepare",type=Path, metavar="MCFX",help="在实测前冻结本版预测")
    p.add_argument("--prepare-guard",type=Path, metavar="MCFX",help="冻结四点保底专项对照和补测用包")
    p.add_argument("--archive",action="store_true",help="另存完整研究档案")
    args = p.parse_args()
    if args.prepare:
        prepare(args.prepare)
        return
    if args.prepare_guard:
        swift_guard.prepare(HOME, args.prepare_guard.resolve())
        return
    report()
    if args.archive:
        import tempfile
        path = DIST/"observer-swift72.zip"
        with tempfile.TemporaryDirectory(dir=DIST) as tmp:
            new = Path(tmp)/path.name
            with ZipFile(new,"w",ZIP_DEFLATED,compresslevel=3) as z:
                for key,src in entries():
                    if src.suffix == ".md" and src.name != "README.md":
                        z.writestr(key, archive_text(src))
                    else:
                        z.write(src,key)
            with ZipFile(new) as z:
                if z.testzip() or len(z.namelist())!=len(set(z.namelist())):
                    raise ValueError("归档校验失败")
            new.replace(path)
        print(path)


if __name__ == "__main__":
    main()
