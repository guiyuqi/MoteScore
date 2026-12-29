"""Freeze the 0.73 sampling forecasts and rebuild the study from Observer receipts.

Use --prepare PATH_TO_MCFX once, then run with no options after the captures
and their follow-ups. A rebuild reads only the local archives and two films.
"""
import argparse
from collections import Counter
import gzip
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile

from choreo_report import (DIST, EDGE, ROOT, VIEWS, contact_samples, corpus, pack_path,
                           pen_camera, scheduled_particles)
from edge_pixels import FISH, SHOTS, TAILS, WINDOWS, measure
from swift72_report import digest, playback, read, source, summarize, write
from temporal_pixels import HEIGHT, WIDTH, rgb

HOME = DIST/"studies/edge73"
NAMES = tuple(key for _, ids in EDGE[:3] for key in ids)
LENGTH = dict(edge=320, practice=240, rush=300, echo=300, reprise=300)
ART_SHOTS = dict(
    edge=[1, 9, 22, 35, 48, 65, 75, 88, 97, 106, 119, 129, 139, 149, 156, 161,
          164, 169, 173, 178, 185, 191, 205, 232, 249, 273, 301],
    practice=[1, 9, 24, 35, 42, 54, 69, 75, 80, 85, 90, 94, 95, 96, 101, 110,
              121, 122, 123, 129, 143, 144, 145, 161, 189, 210, 222])
OLD = (("edge_a", "rush", "swift_c"), ("edge_b", "guard", "swift_d"))
LEDGER = "docs/playback-0730.json"


def schedules(versions):
    """Keep projected gaps separate from measured pixels in the public report."""
    if set(versions) != set(NAMES):
        raise ValueError("预测清单与试验作品不同")
    result = summarize(versions)
    for name, v in versions.items():
        data = read(source(name))
        a, b = v["before"], v["after"]
        if (data["id"] != name or data["label"] != v["title"] or digest(source(name)) != v["input"]
                or v["warning"] or a["total"] != b["total"] or b["peak"] > a["peak"]
                or b["alive"] > v["alive_limit"]):
            raise ValueError(f"{name} 工程或调度预算与本轮试验不符")
        life = v["lifetime"]
        if not (life["confidence_percent"] == 90 and 0 <= life["lower"] <= life["expected"]
                <= life["upper"] and life["reserve"] == life["upper"] - life["expected"]
                and life["expected"] == b["alive"]):
            raise ValueError(f"{name} 在场量预测区间或余量不一致")
        schedule = result[name]
        schedule.update(title=v["title"], lifetime=life, transfers={}, guarded={})
        duration = next(LENGTH[group] for group, ids in EDGE if name in ids)
        layers = {e["id"]: e["cadence"] for e in data["emitters"] if "cadence" in e}
        if len(v["layers"]) != len(layers) or set(schedule["peaks"]) != set(layers):
            raise ValueError(f"{name} 参与调度的图层不同")
        for row in v["layers"]:
            key = row["id"]
            frames = row["frames"]
            if (row["note"] or row["mode"] != layers[key]["mode"] or len(frames) != duration
                    or sum(f["after"]-f["before"] for f in frames)):
                raise ValueError(f"{name}/{key} 调度回退、时长不同或预算不守恒")
            if name in FISH and (set(layers) != set(TAILS) or not all(
                    any(lo <= t <= hi for t in row["peaks"][:3]) for lo, hi in WINDOWS)):
                raise ValueError(f"{name}/{key} 鱼尾速度峰与预选采样段不符")
            if row["mode"] != "contour":
                continue
            contour = row["contour"]
            transfers = contour["transfers"]
            donated, received = Counter(), Counter()
            for change in transfers:
                start, end, count = change["from"], change["to"], change["count"]
                if (not 0 <= start < duration or not 0 <= end < duration or start == end or count <= 0):
                    raise ValueError(f"{name}/{key} 调配参数异常")
                donated[start] += count
                received[end] += count
            if (sum(donated.values()) != row["borrowed"] or len(contour["frames"]) != duration
                    or any((f["donated"], f["received"]) != (donated[t], received[t])
                           for t, f in enumerate(contour["frames"]))):
                raise ValueError(f"{name}/{key} 双向调配账目不符")
            schedule["transfers"][key] = transfers
            schedule["guarded"][key] = contour["guarded"]
    return result


def prepare(tool, folder=HOME):
    versions = {}
    for name in NAMES:
        path = source(name)
        checksum = digest(path)
        cadence, life = (json.loads(subprocess.check_output([str(tool.resolve()), cmd, str(path)]))
                         for cmd in ("cadence", "lifetime"))
        versions[name] = dict(cadence, input=checksum, title=read(path)["label"], lifetime=life)
    schedules(versions)
    folder.mkdir(parents=True, exist_ok=True)
    path = folder/"schedules.json.gz"
    if path.exists():
        if json.loads(gzip.decompress(path.read_bytes())) != versions:
            raise ValueError("原有采样预测与新输入不同，请为新试验另建目录")
    else:
        raw = json.dumps(versions, ensure_ascii=False, sort_keys=True,
                         separators=(",", ":"), allow_nan=False).encode()
        with path.open("xb") as stream:
            stream.write(gzip.compress(raw, mtime=0))
    print(path, digest(path))


def manifest(pack, key, checksum):
    with ZipFile(pack) as archive:
        meta = json.loads(archive.read("mcfx-manifest.json"))
    if (meta["id"], meta["minecraft_version"], meta["input_sha256"]) != (key, "1.21.8", checksum):
        raise ValueError(f"{key} 数据包与原工程不符")


def old_inputs(folder):
    for new, tag, old in OLD:
        base = folder.parent/"swift72"/tag
        project = source(old) if old == "swift_c" else base/"swift_d.mcfx.json"
        yield new, base, old, project, pack_path(base, old)


def baseline(folder, fish, commands):
    """The two controls must reproduce the old packages, tick for tick."""
    result = {}
    for new, base, old, project, pack in old_inputs(folder):
        plan = read(base/"plan.json")
        original, = (p for p in plan["packs"] if p["id"] == old)
        item, = (p for p in fish["ids"] if p["id"] == new)
        previous = read(project)
        current = read(source(new))
        manifest(pack, old, digest(project))
        if (dict(previous, id=new, label=current["label"]) != current or digest(pack) != original["sha256"]
                or scheduled_particles(base, dict(id=old, packets=item["packets"])) != commands[new]):
            raise ValueError(f"{new} 与 0.72 {old} 的源文件或逐刻指令不同")
        result[new] = dict(id=old, source=digest(project), sha256=original["sha256"],
                           costs=original["costs"], shots=plan["shots"])
    for new in FISH[1:]:
        expected = read(source("edge_a"))
        current = read(source(new))
        for layer in expected["emitters"]:
            if layer["id"] in TAILS:
                layer["cadence"].update(dict(minimum=4) if new == "edge_b" else dict(mode="contour"))
        if dict(expected, id=new, label=current["label"]) != current:
            raise ValueError(f"{new} 改动了两根尾线调度以外的参数")
    return result


def check_receipts(directory, ids, shots, *, exact_only=False):
    """Bind every original file to the last verified profile checkpoint."""
    checkpoint = read(directory/"checkpoint.json")
    status = read(directory/"verified.json")
    runs = {f"{k}/{v}/{phase}" for k in "ABC"[:len(ids)]
            for v in VIEWS for phase in (("exact",) if exact_only else ("exact", "live-1"))}
    if (status["pending"] or status["needsRollback"] or status["verified"] != len(runs)
            or set(checkpoint["passes"]) != runs
            or not all(checkpoint[k] for k in ("timing", "avoid_save", "quiet", "compact"))
            or checkpoint["settings"] != dict(width=WIDTH, height=HEIGHT, maxFps=120,
                                              particles="ALL", vsync=False)):
        raise ValueError(f"{directory.name} 未完成或采集设置发生变化")
    with ZipFile(directory/"profile.zip") as z:
        plan = z.read("plan.json")
        if (sha256(plan).hexdigest() != checkpoint["plan"] or plan != (directory/"plan.json").read_bytes()
                or json.loads(plan)["shots"] != shots or len(z.namelist()) != len(set(z.namelist()))):
            raise ValueError(f"{directory.name} 采集计划、截帧或归档不符")
        for prefix, evidence in checkpoint["passes"].items():
            expected = {"camera.json", "raw.json"}
            if prefix.endswith("/exact"):
                expected.update(f"{t:04}.png" for t in shots)
            if set(evidence["files"]) != expected:
                raise ValueError(f"{directory.name}/{prefix} 采集文件列表不符")
            for file, checksum in evidence["files"].items():
                if sha256(z.read(f"{prefix}/{file}")).hexdigest() != checksum:
                    raise ValueError(f"{directory.name}/{prefix}/{file} 与采集收据不符")


def load_group(folder, name, ids, forecasts, cameras, commands):
    directory = folder/name
    path = directory/"profile.zip"
    shots = ART_SHOTS.get(name, SHOTS)
    check_receipts(directory, ids, shots)
    frame_dir = name if name in ("echo", "reprise") else "frames"
    group = corpus(name, ids, path, home=folder, titles={key: forecasts[key]["title"] for key in ids},
                   duration=LENGTH[name], tail=80, shot_count=len(shots), frame_dir=frame_dir)
    group.update(name=name, folder=frame_dir)
    contact_samples(path, group, timeline=True, probe="edge73", shot_count=len(shots))
    with ZipFile(path) as captured:
        for slot, item in zip("ABC", group["ids"]):
            key = item["id"]
            for view in VIEWS:
                for phase in ("exact", "live-1"):
                    prefix = f"{slot}/{view}/{phase}"
                    camera = json.loads(captured.read(f"{prefix}/camera.json"))
                    pen_camera(camera, cameras.setdefault(view, camera), f"{name}/{prefix}")
                # The contour measurement decodes all fish frames later.
                if name in ART_SHOTS:
                    for tick in shots:
                        rgb(folder/"gallery"/frame_dir/key/view/f"{tick:04}.png").close()
            pack = pack_path(directory, key)
            manifest(pack, key, forecasts[key]["input"])
            actual = forecasts[key]["after"]
            if (item["particle_commands"], item["peak_sites"]) != (actual["total"], actual["peak"]):
                raise ValueError(f"{name}/{key} 实收命令量、峰值与预测不同")
            item["bytes"] = pack.stat().st_size
            rows = scheduled_particles(directory, item)
            if commands.setdefault(key, rows) != rows:
                raise ValueError(f"{name}/{key} 轮换改变了逐刻发射指令")
    return group


def check_film(meta, hero, camera, seen):
    """Ten independently recorded, ordered passes must share the exact group trace."""
    ticks = [[n, n] for n in hero["packets"][:320]]
    if (meta["sha256"] != hero["sha"] or meta["ticks"] != ticks or len(ticks) != 320
            or meta["fps"] != 20 or meta["view"] != "detail" or meta["aim"] != 3.15
            or len(meta["passes"]) != 10):
        raise ValueError("短片机位、帧数或逐刻发射序列与回锋实测不符")
    trace = sha256(json.dumps(ticks).encode()).hexdigest()
    for i, segment in enumerate(meta["passes"]):
        plan, deployment = segment["plan"], segment["deployment"]
        pen_camera(segment["camera"], camera, f"短片第 {i+1} 段")
        if (not plan["id"] or plan["id"] in seen or plan["mode"] != "exact"
                or plan["length"] != 320 or plan["shots"] != list(range(i*32, i*32+32))
                or segment["markers"] != 320 or segment["traceSha256"] != trace
                or deployment["id"] != hero["id"] or deployment["policy"] != "auto"
                or deployment["sha256"] != hero["sha"] or deployment["sourceSha256"] != hero["sha"]
                or not all(segment[k] > 0 for k in ("maxTickMs", "maxCpuMs", "maxParticleMs"))):
            raise ValueError(f"短片第 {i+1} 段重复、缺帧或与部署指纹不符")
        seen.add(plan["id"])
    return trace


def films(folder, hero, camera):
    result, seen = {}, set()
    for mode, path in (("vanilla", folder/"edge73.mp4"), ("shader", folder/"shader/edge73-shader.mp4")):
        meta = read(path.with_name("film.json"))
        trace = check_film(meta, hero, camera, seen)
        if digest(path) != meta["mp4Sha256"]:
            raise ValueError(f"{path.name} 与收据摘要不符")
        streams = json.loads(subprocess.check_output([
            "ffprobe", "-v", "error", "-threads", "1", "-count_frames", "-of", "json",
            "-show_entries", "stream=codec_name,width,height,avg_frame_rate,nb_read_frames",
            str(path)]))["streams"]
        if streams != [dict(codec_name="h264", width=WIDTH, height=HEIGHT,
                            avg_frame_rate="20/1", nb_read_frames="320")]:
            raise ValueError(f"{path.name} 需要 1280 × 720、20 fps、320 帧的无声 H.264 短片")
        result[mode] = dict(file=path.name, frames=len(meta["ticks"]), traceSha256=trace,
                            **{k: meta[k] for k in ("mp4Sha256", "sha256", "view", "aim", "fps")})
        destination = folder/"gallery"/path.name
        if not destination.is_file() or digest(destination) != meta["mp4Sha256"]:
            shutil.copyfile(path, destination)
    if result["vanilla"]["mp4Sha256"] == result["shader"]["mp4Sha256"]:
        raise ValueError("两种光照版本的短片重复")
    return result


def compact_runs(runs):
    # Check each affected view in context. Each recheck plays *all* the
    # group's packs twice. It must never replace one of the first exposures.
    for group, ids in EDGE:
        for stage, repeat in (("profile", "recheck"), ("recheck", "quiet")):
            flagged = {r["view"] for r in runs if r["group"] == group and r["test"] == stage
                       and (r["stalls"] or (r["clientFrames"]["over"][0] if stage == "profile"
                                            else r["maxFrame"] > 50))}
            checked = {(r["view"], r["id"], r["trial"]) for r in runs
                       if r["group"] == group and r["test"] == repeat}
            if not {(v, key, n) for v in flagged for key in ids for n in (1, 2)} <= checked:
                raise ValueError(f"{group} 的告警机位缺少 {repeat} 两轮复测")
    return [dict(group=r["group"], series=r["test"], id=r["id"], view=r["view"],
                 trial=r["trial"], packets=r["packets"], gap=r["longest"]["elapsedMs"],
                 frame=r["maxFrame"], tick=r["maxTickMs"],
                 stalls=[dict(t=s["tick"], stage=s["stage"]) for s in r["stalls"]],
                 longFrames=[dict(t=s["tick"], stage=s["stage"], ms=s["ms"])
                             for s in r["clientFrames"]["incidents"]])
            for r in runs]


def page(folder):
    template = Path(__file__).with_name("edge73_gallery.html").read_text(encoding="utf-8")
    if template.count("__EDGE_REPORT__") != 1:
        raise ValueError("画廊模板需要唯一的数据占位符")
    data = json.dumps(read(folder/"gallery/report.json"), ensure_ascii=False,
                      separators=(",", ":"), allow_nan=False)
    html = template.replace("__EDGE_REPORT__", data.replace("<", "\\u003c"))
    (folder/"gallery/index.html").write_text(html, encoding="utf-8")


def report(folder=HOME):
    forecasts = schedules(json.loads(gzip.decompress((folder/"schedules.json.gz").read_bytes())))
    cameras, commands = {}, {}
    groups = [load_group(folder, name, ids, forecasts, cameras, commands) for name, ids in EDGE]
    reference = baseline(folder, groups[2], commands)
    movies = films(folder, groups[0]["ids"][0], cameras["detail"])
    clock = playback(folder, groups)
    runs = compact_runs(clock["runs"])
    pixels = measure(folder, groups, cameras, commands)
    write(folder/"art.json", groups[:3])
    write(folder/"repeats.json", groups[3:])
    data = dict(groups=groups, schedules=forecasts, pixels=pixels, runs=runs,
                blocked=clock["blocked"], repeated=clock["repeated"], films=movies,
                baseline=reference, schedulesSha256=digest(folder/"schedules.json.gz"))
    write(folder/"gallery/report.json", data)
    page(folder)
    for key in FISH:
        fast, slow = pixels["fast"][key], pixels["slow"][key]
        print(key, "快段缺口", fast["tailGap"], "相邻波动", fast["variation"],
              "连续缺失", fast["repeatRate"], "慢刻缺口", slow["tailGap"])
    print(len(runs), "轮实时", sum(len(r["stalls"]) for r in runs), "次收包停顿",
          sum(len(r["longFrames"]) for r in runs), "个长帧")
    print("重复告警", clock["repeated"])


def gallery_sha256(gallery, groups, shaded=None):
    """Only sign gallery files still byte-identical to the verified capture."""
    expected, shader = {}, {}
    for group in groups:
        passes = read(gallery.parent/group["name"]/"checkpoint.json")["passes"]
        if shaded is not None:
            shots = shaded["shots"][group["name"]]
            if len(set(shots)) != len(shots) or not set(shots) <= set(group["shots"]):
                raise ValueError("光影定格没有匹配的原版画面")
            extra = read(gallery.parent/"shader"/group["name"]/"checkpoint.json")["passes"]
        for slot, item in zip("ABC", group["ids"]):
            for view in VIEWS:
                source_files = passes[f"{slot}/{view}/exact"]["files"]
                for tick in group["shots"]:
                    file = f"{tick:04}.png"
                    expected[gallery/group["folder"]/item["id"]/view/file] = source_files[file]
                if shaded is not None:
                    source_files = extra[f"{slot}/{view}/exact"]["files"]
                    for tick in shots:
                        file = f"{tick:04}.png"
                        shader[gallery/"shaded"/item["id"]/view/file] = source_files[file]
    if set(gallery.rglob("*.png")) != expected.keys() | shader.keys():
        raise ValueError("画廊含未列入计划的 PNG 或缺少原始画面")

    def signed(files):
        combined = sha256()
        for path in sorted(files):
            checksum = digest(path)
            if checksum != files[path]:
                raise ValueError(f"{path} 与首采原图不同")
            combined.update(f"{path.relative_to(gallery).as_posix()}/{checksum}\n".encode("utf-8"))
        return combined.hexdigest()

    if shaded is not None and (len(shader) != shaded["images"] or signed(shader) != shaded["sha256"]):
        raise ValueError("光影定格与采集摘要不一致")
    return signed(expected)


def ledger(folder):
    """Include all live trials and count each exact trace only once, excluding film passes."""
    clock = folder/"server-clock"
    sealed = set()
    for line in (clock/"SHA256SUMS").read_text().splitlines():
        checksum, name = line.split(maxsplit=1)
        file = Path(name)
        if file.is_absolute() or ".." in file.parts or checksum != digest(clock/file):
            raise ValueError(f"时钟封存文件不符 {name}")
        sealed.add(str(file))
    if (not {"runs.json", "restoration.json"} <= sealed
            or {p.relative_to(clock).as_posix() for p in clock.rglob("*") if p.is_file()}
            != sealed | {"SHA256SUMS"}):
        raise ValueError("缺少轮次或场地恢复记录")
    runs = read(folder/"gaps.json")["runs"]
    primary = [r for r in runs if r["test"] == "profile"]
    total = sum(len(ids)*len(VIEWS) for _, ids in EDGE)
    report = read(folder/"gallery/report.json")
    if (len(primary) != total or primary != read(folder/"diagnosis.json")
            or compact_runs(runs) != report["runs"] or report["groups"] !=
            read(folder/"art.json")+read(folder/"repeats.json")
            or report["schedulesSha256"] != digest(folder/"schedules.json.gz")):
        raise ValueError("首轮、复测或图集与实时记录不一致")
    records = read(clock/"runs.json")
    exact = Counter((r["deployment"]["sourceSha256"], r["packets"], r["ticks"])
                    for r in records["records"].values() if r["mode"] == "exact")
    live = Counter((r["deployment"]["sourceSha256"], r["packets"], r["ticks"])
                   for r in records["records"].values() if r["mode"] == "live")

    def expected(rows):
        return Counter((r["deployment"]["sourceSha256"], r["packets"], LENGTH[r["group"]]+80)
                       for r in rows)

    if exact != expected(primary) or live != expected(runs):
        raise ValueError("封存时钟和实测轮数、逐轮包数或时长不一致")
    films_by_id = {key: record for key, record in records["records"].items() if record["mode"] == "film"}
    for mode, directory in (("vanilla", folder), ("shader", folder/"shader")):
        meta = read(directory/"film.json")
        movie = report["films"][mode]
        if (len(meta["passes"]) != 10 or meta["mp4Sha256"] != movie["mp4Sha256"]
                or digest(folder/"gallery"/movie["file"]) != movie["mp4Sha256"]):
            raise ValueError(f"{mode} 影片与画廊不一致")
        for segment in meta["passes"]:
            record = films_by_id.pop(segment["plan"]["id"], None)
            if (not record or record["camera"] != mode or record["ticks"] != 320
                    or record["deployment"] != segment["deployment"]):
                raise ValueError(f"{mode} 分段影片与封存记录不同")
    if films_by_id:
        raise ValueError("封存记录中有未归档的正式影片")
    rows = []
    for r in runs:
        row = {k: r[k] for k in ("group", "test", "id", "view", "trial", "packets", "maxFrame", "stalls")}
        row.update(intervalMs=r["longest"]["elapsedMs"], clientIncidents=r["clientFrames"]["incidents"],
                   sha256=r["deployment"]["sourceSha256"])
        rows.append(row)
    sums = {k: digest(folder/k) for k in (
        "gaps.json", "server-clock/SHA256SUMS", "playback.csv", "gallery/report.json",
        "repeats.json", "schedules.json.gz", "diagnosis.json", "art.json", "film.json", "shader/film.json")}
    count = sum(r["packets"] for r in runs) + sum(r["packets"] for r in primary)
    data = dict(version="0.73.0", minecraft="1.21.8",
                liveTicksPerRun={g: n+80 for g, n in LENGTH.items()}, exactRuns=total,
                liveRuns=len(runs), totalPacketsIncludingExact=count, sourceSha256=sums,
                gallerySha256=gallery_sha256(folder/"gallery", report["groups"]),
                runs=rows, excludedAttempts=records["unpaired"])
    write(ROOT/LEDGER, data)
    print(ROOT/LEDGER, count, "包", len(rows), "轮实时")


def entries(folder=HOME):
    """Reproduce the two import roots without bundling the game or shader files."""
    root = "particle-engine/"
    study = root+"dist/studies/edge73/"
    sealed = (folder/"server-clock/SHA256SUMS").is_file()
    for path in sorted(folder.rglob("*")):
        rel = path.relative_to(folder)
        if (not path.is_file() or "legacy" in rel.parts
                or rel.parts[0] == "server-clock" and not sealed):
            continue
        if path.is_symlink():
            raise ValueError(f"不归档外部链接 {rel}")
        if (path.suffix in (".json", ".csv", ".zip", ".gz", ".log", ".tsv", ".md", ".html", ".mp4", ".png")
                or path.name == "SHA256SUMS"):
            yield study+rel.as_posix(), path
    for key in NAMES:
        group = next(g for g, ids in EDGE if key in ids)
        pack = pack_path(folder/group, key)
        yield root+"examples/"+source(key).name, source(key)
        yield root+"dist/"+pack.name, pack
    for _, base, _, project, pack in old_inputs(folder):
        target = root+"dist/studies/swift72/"+base.name+"/"
        yield target+"legacy/"+pack.name, pack
        yield target+"plan.json", base/"plan.json"
        yield (root+"examples/" if project.parent == source("swift_c").parent else target)+project.name, project
    for key in ("observer_accord.py", "examples/yan72.mcfx.json", "docs/CONTOUR-ENGINE.md",
                "examples/EDGE73.md", "schema/effect-v1.schema.json", "tests/contour73.rs",
                "tests/test_edge_pixels.py", "examples/edge73_report.py", "examples/edge_pixels.py",
                "examples/edge73_gallery.html", "examples/swift72_report.py", "examples/swift_pixels.py",
                "examples/swift_guard.py", "examples/choreo_report.py", "examples/rig_report.py",
                "examples/cloud71.centerlines.json.gz", "examples/temporal_pixels.py"):
        yield root+key, ROOT/key
    for key in (LEDGER, "docs/CONTOUR.md", "docs/images/edge73.png", "tests/art73.rs"):
        if (ROOT/key).is_file():
            yield root+key, ROOT/key
    for key in ("lib/paths.py", "lib/versions.py", "data/versions.json"):
        yield key, ROOT.parent/key
    for module in ("batch", "checkpoint", "client", "clocktrace", "frames", "lab", "report",
                   "residency", "review", "safepoint", "sampling", "server_probe", "shaders",
                   "stalls", "telemetry", "timing_report"):
        key = f"servers/observer/{module}.py"
        yield key, ROOT.parent/key


def archive_text(path):
    text = path.read_text(encoding="utf-8").replace("[0.72 发射节奏](CADENCE-ENGINE.md)", "0.72 发射节奏")
    if not (ROOT/LEDGER).is_file():
        text = text.replace("](playback-0730.json)", "](../dist/studies/edge73/gaps.json)")
        text = text.replace("](../docs/playback-0730.json)", "](../dist/studies/edge73/gaps.json)")
    return text


def archive(folder=HOME):
    target = DIST/"observer-edge73.zip"
    with TemporaryDirectory(dir=DIST) as tmp:
        path = Path(tmp)/target.name
        with ZipFile(path, "w", ZIP_DEFLATED, compresslevel=3) as z:
            for name, src in entries(folder):
                if src.suffix == ".md":
                    z.writestr(name, archive_text(src))
                else:
                    z.write(src, name)
        with ZipFile(path) as z:
            if len(z.namelist()) != len(set(z.namelist())) or z.testzip():
                raise ValueError("归档文件重复或校验失败")
        path.replace(target)
    print(target)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group()
    options.add_argument("--prepare", type=Path, metavar="MCFX", help="冻结原工程的调度和寿命预测")
    options.add_argument("--page", action="store_true", help="仅用现有 report.json 重建离线网页")
    options.add_argument("--ledger", action="store_true", help="封存双端时钟后写入项目播放记录")
    options.add_argument("--archive", action="store_true", help="复算并打包完整实测档案")
    args = parser.parse_args()
    if args.prepare:
        prepare(args.prepare)
    elif args.page:
        page(HOME)
    elif args.ledger:
        ledger(HOME)
    else:
        report(HOME)
        if args.archive:
            archive(HOME)


if __name__ == "__main__":
    main()
