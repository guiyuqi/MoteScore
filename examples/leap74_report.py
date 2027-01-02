"""Freeze the 0.74 sampling forecasts and rebuild the study from Observer receipts.

Use --prepare PATH_TO_MCFX once, then run with no options after the captures
and their follow-ups. A rebuild reads only the local archives and two films.
"""
import argparse
from collections import Counter
from typing import NamedTuple
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile

from choreo_report import (DIST, LEAP, ROOT, VIEWS, contact_samples, corpus, pack_path,
                           pen_camera, scheduled_particles)
from edge73_report import check_receipts, gallery_sha256, manifest
from leap_pixels import FISH, SHOTS, TAILS, WINDOWS, measure
from swift72_report import digest, playback, read, source, summarize, write
from temporal_pixels import HEIGHT, WIDTH, rgb

HOME = DIST/"studies/leap74"
NAMES = tuple(key for _, ids in LEAP[:3] for key in ids)
LENGTH = dict(leap=320, practice=240, rush=300, echo=300, reprise=300)
ART_SHOTS = dict(
    leap=[1, 10, 25, 42, 55, 70, 83, 92, 101, 108, 114, 124, 136, 148,
          156, 164, 169, 178, 188, 198, 205, 214, 226, 236, 249, 269, 292],
    practice=[1, 8, 21, 32, 45, 54, 64, 77, 87, 91, 94, 95, 96, 97,
              98, 99, 100, 102, 105, 112, 119, 124, 138, 151, 168, 189, 217])
# A fixed budget and the previous releases' live particle limits. The two
# jumps and practice sketches need not spend every point in the allowance.
CAPS = dict(yue74=(51, 11109, 488), yi74=(15, 2025, 114),
            **{key: (12, 948, 54) for key in ("line74", "dash74", "share74")},
            **{key: (42, 4546, 248) for key in FISH})
LEDGER = "docs/playback-0740.json"


class Series(NamedTuple):
    groups: list
    fish: tuple
    caps: dict
    key: str
    version: str
    ledger: str
    windows: tuple = tuple(WINDOWS)

    @property
    def shots(self):
        from leap_pixels import SLOW
        return sorted([1, *SLOW, *(t for lo, hi in self.windows for t in range(lo, hi+1))])

    def length(self, group):
        return LENGTH[group]

    def captures(self, group):
        return ART_SHOTS.get(group, self.shots)

    def cadence_layers(self, document):
        return {e["id"]: e["cadence"] for e in document["emitters"] if "cadence" in e}

    def live_evidence(self, folder, report):
        return {}

    @property
    def names(self):
        return tuple(name for _, ids in self.groups[:3] for name in ids)


LEAP_SERIES = Series(LEAP, FISH, CAPS, "leap74", "0.74.0", LEDGER)


def screen_summary(name, row, layers, duration, series=LEAP_SERIES):
    """Count cross-layer points only once. Both ends must contain the move."""
    key, data = row["id"], row["screen"]
    frames = data["frames"]
    added, removed = Counter(), Counter()
    sent = taken = 0
    for move in data["moves"]:
        a, b, t, u, n = (move[k] for k in ("from", "to", "source", "target", "count"))
        if (a not in layers or b not in layers or key not in (a, b)
                or not 0 <= t < duration or not 0 <= u < duration or n <= 0):
            raise ValueError(f"{name}/{key} 补笔调配越界")
        if a == key:
            removed[t] += n
        if b == key:
            added[u] += n
        if a != b:
            group = layers[a]["screen"].get("group")
            if not group or group != layers[b]["screen"].get("group"):
                raise ValueError(f"{name}/{key} 存在未授权的跨组调配")
            if a == key:
                sent += n
            else:
                taken += n
    if (len(frames) != duration or (sent, taken) != (data["donated"], data["received"])
            or any((f["removed"], f["added"]) != (removed[t], added[t])
                   for t, f in enumerate(frames))):
        raise ValueError(f"{name}/{key} 补笔逐刻记录与调配不符")
    active = [f for f in frames if f["active"]]
    if not active or any(not 0 <= f[k] <= 1 for k in ("before", "after") for f in active):
        raise ValueError(f"{name}/{key} 屏幕缺口率异常")
    def mean(k):
        return round(sum(f[k] for f in active)/len(active), 6)

    details = {}
    if series.key in ("willow76", "reed77", "snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85", "bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93"):
        settings = layers[key]["screen"]
        phases = data.get("phases", [])
        balance = settings.get("balance", "off")
        covered = []
        for phase in phases:
            lo, hi = phase["start"], phase["end"]
            if (not 0 <= lo < hi <= duration or phase["policy"] not in ("hold", "motion", "detail")
                    or phase["retained"] != phase["initial"] + phase["received"] - phase["donated"]
                    or not 0 <= phase["floor"] <= 1
                    or phase["retained"] + 1e-9 < phase["floor"] * phase["initial"]
                    or not 0 <= phase["mean_after"] <= phase["mean_before"] + 1e-7
                    or phase["loss_px"] > settings.get("max_loss_px", 12) + 1e-6):
                raise ValueError(f"{name}/{key} 分段预算或轮廓保护越界")
            covered.extend(range(lo, hi))
        if covered != ([i for i, f in enumerate(frames) if f["active"]] if balance != "off" else []):
            raise ValueError(f"{name}/{key} 分段与生效刻不符")
        details = dict(balance=balance, phases=phases)
    return dict(**details, profile=layers[key]["screen"]["profile"], received=taken, donated=sent,
                before=mean("before"), after=mean("after"), frames=len(active),
                added=sum(added.values()), removed=sum(removed.values()),
                interpolated=data["interpolated"], warning=data.get("warning",""),
                at={str(t): frames[t] for t in series.captures(
                    next(g for g, ids in series.groups if name in ids))})


def schedules(versions, series=LEAP_SERIES):
    """Keep projected gaps separate from measured pixels in the public report."""
    if set(versions) != set(series.names):
        raise ValueError("预测清单与试验作品不同")
    result = summarize(versions)
    for name, v in versions.items():
        data = read(source(name))
        a, b = v["before"], v["after"]
        if (data["id"] != name or data["label"] != v["title"] or digest(source(name)) != v["input"]
                or v["warning"] or a["total"] != b["total"] or b["peak"] > a["peak"]
                or b["alive"] > v["alive_limit"]):
            raise ValueError(f"{name} 工程或调度预算与本轮试验不符")
        cap, total, live = series.caps[name]
        if (b["peak"] > cap or b["total"] > total or b["alive"] > live or
                name in series.fish and (b["peak"], b["total"]) != (cap, total)):
            raise ValueError(f"{name} 超出原版预算或鱼尾对照成本不同")
        life = v["lifetime"]
        if not (life["confidence_percent"] == 90 and 0 <= life["lower"] <= life["expected"]
                <= life["upper"] and life["reserve"] == life["upper"] - life["expected"]
                and life["expected"] == b["alive"]):
            raise ValueError(f"{name} 在场量预测区间或余量不一致")
        schedule = result[name]
        schedule.update(title=v["title"], lifetime=life, transfers={}, guarded={}, screen={})
        duration = next(series.length(group) for group, ids in series.groups if name in ids)
        layers = series.cadence_layers(data)
        if len(v["layers"]) != len(layers) or set(schedule["peaks"]) != set(layers):
            raise ValueError(f"{name} 参与调度的图层不同")
        balances = Counter()
        for row in v["layers"]:
            key = row["id"]
            frames = row["frames"]
            if (row["mode"] != layers[key]["mode"] or len(frames) != duration
                    or ("screen" in row) != ("screen" in layers[key]) or not row.get("contour")):
                raise ValueError(f"{name}/{key} 调度模式或时长不同")
            delta = sum(f["after"]-f["before"] for f in frames)
            if "screen" in row:
                stats = screen_summary(name, row, layers, duration, series)
                if stats["warning"]:
                    raise ValueError(f"{name}/{key} 补笔发生回退。{stats['warning']}")
                schedule["screen"][key] = stats
                delta -= stats["received"]-stats["donated"]
                for m in row["screen"]["moves"]:
                    if m["from"] != m["to"]:
                        pair = (m["from"], m["to"], m["source"], m["target"])
                        balances[pair] += m["count"] if key == m["from"] else -m["count"]
            if delta:
                raise ValueError(f"{name}/{key} 调配后图层总量与跨层账目不符")
            if name in series.fish and (set(layers) != set(TAILS) or not all(
                    any(lo <= t <= hi for t in row["peaks"][:3]) for lo, hi in series.windows)):
                raise ValueError(f"{name}/{key} 鱼尾速度峰与预选采样段不符")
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
        if any(balances.values()):
            raise ValueError(f"{name} 跨图层借点没有双方记录")
    return result


def prepare(tool, folder=HOME, series=LEAP_SERIES):
    versions = {}
    for name in series.names:
        path = source(name)
        checksum = digest(path)
        cadence, life = (json.loads(subprocess.check_output([str(tool.resolve()), cmd, str(path)]))
                         for cmd in ("cadence", "lifetime"))
        versions[name] = dict(cadence, input=checksum, title=read(path)["label"], lifetime=life)
    schedules(versions, series)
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


def old_input(folder):
    base = folder.parent/"edge73/rush"
    return base, source("edge_c"), pack_path(base, "edge_c")


def baseline(folder, fish, commands):
    """Bind the reference to the first exposure of 0.73, not a rebuild."""
    base, project, pack = old_input(folder)
    previous = read(project)
    plan = read(base/"plan.json")
    original, = (p for p in plan["packs"] if p["id"] == "edge_c")
    item, = (p for p in fish["ids"] if p["id"] == FISH[0])
    manifest(pack, "edge_c", digest(project))
    if (digest(pack) != original["sha256"] or plan["shots"] != SHOTS
            or scheduled_particles(base, dict(id="edge_c", packets=item["packets"])) != commands[FISH[0]]):
        raise ValueError("甲版逐刻发射与 0.73 衡锋原包不同")
    settings = (None, dict(profile="screen", spacing_px=11),
                dict(profile="repair", group="fish", lend=0.1))
    for name, opt in zip(FISH, settings, strict=True):
        current = read(source(name))
        for layer in current["emitters"]:
            if layer["id"] in TAILS and layer["cadence"].pop("screen", None) != opt:
                raise ValueError(f"{name} 鱼尾屏幕配置不同")
        if dict(previous, id=name, label=current["label"]) != current:
            raise ValueError(f"{name} 改动了两根尾线调度以外的参数")
    return {FISH[0]: dict(id="edge_c", source=digest(project), sha256=original["sha256"],
                          costs=original["costs"], shots=plan["shots"])}


def load_group(folder, name, ids, forecasts, cameras, commands, series=LEAP_SERIES, *, frames=None):
    directory = folder/name
    path = directory/"profile.zip"
    shots = series.captures(name)
    check_receipts(directory, ids, shots)
    frame_dir = name if name in ("echo", "reprise") else "frames"
    group = corpus(name, ids, path, home=folder, titles={key: forecasts[key]["title"] for key in ids},
                   duration=series.length(name), tail=80, shot_count=len(shots), frame_dir=frame_dir, frames=frames)
    group.update(name=name, folder=frame_dir)
    contact_samples(path, group, timeline=True, probe=series.key, shot_count=len(shots))
    with ZipFile(path) as captured:
        for slot, item in zip("ABC", group["ids"]):
            key = item["id"]
            for view in VIEWS:
                for phase in ("exact", "live-1"):
                    prefix = f"{slot}/{view}/{phase}"
                    camera = json.loads(captured.read(f"{prefix}/camera.json"))
                    pen_camera(camera, cameras.setdefault(view, camera), f"{name}/{prefix}")
                # The contour measurement decodes all fish frames later.
                if name in ART_SHOTS or series.key in ("reed77", "snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85", "bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93"):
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
        raise ValueError("短片机位、帧数或逐刻发射序列与主作品实测不符")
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


def films(folder, hero, camera, series=LEAP_SERIES):
    result, seen = {}, set()
    for mode, path in (("vanilla", folder/f"{series.key}.mp4"), ("shader", folder/f"shader/{series.key}-shader.mp4")):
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


def compact_runs(runs, series=LEAP_SERIES):
    # Check each affected view in context. Each recheck plays *all* the
    # group's packs twice. It must never replace one of the first exposures.
    for group, ids in series.groups:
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


def page(folder, series=LEAP_SERIES):
    template = Path(__file__).with_name(f"{series.key}_gallery.html").read_text(encoding="utf-8")
    if template.count("__LEAP_REPORT__") != 1:
        raise ValueError("画廊模板需要唯一的数据占位符")
    data = json.dumps(read(folder/"gallery/report.json"), ensure_ascii=False,
                      separators=(",", ":"), allow_nan=False)
    if series.key == "ferry82" and not (folder/"gallery/grade/index.html").is_file():
        template = template.replace('<a data-idx="04" href="grade/index.html">MCP 复测 ↗</a>', "")
    html = template.replace("__LEAP_REPORT__", data.replace("<", "\\u003c"))
    (folder/"gallery/index.html").write_text(html, encoding="utf-8")


def report(folder=HOME, series=LEAP_SERIES, baseline_fn=baseline, extra=None, enrich=None):
    forecasts = schedules(json.loads(gzip.decompress((folder/"schedules.json.gz").read_bytes())), series)
    cameras, commands = {}, {}
    groups = [load_group(folder, name, ids, forecasts, cameras, commands, series) for name, ids in series.groups]
    reference = baseline_fn(folder, groups[2], commands)
    movies = films(folder, groups[0]["ids"][0], cameras["detail"], series)
    clock = playback(folder, groups)
    runs = compact_runs(clock["runs"], series)
    pixels = measure(folder, groups, cameras, commands, series.fish, series.windows)
    if extra is not None:
        extra(pixels)
    write(folder/"art.json", groups[:3])
    write(folder/"repeats.json", groups[3:])
    data = dict(groups=groups, schedules=forecasts, pixels=pixels, runs=runs,
                blocked=clock["blocked"], repeated=clock["repeated"], films=movies,
                baseline=reference, schedulesSha256=digest(folder/"schedules.json.gz"))
    if enrich is not None:
        enrich(folder, data)
    write(folder/"gallery/report.json", data)
    page(folder, series)
    for key in series.fish:
        fast, slow = pixels["fast"][key], pixels["slow"][key]
        print(key, "快段缺口", fast["tailGap"], "相邻波动", fast["variation"],
              "连续缺失", fast["repeatRate"], "慢刻缺口", slow["tailGap"])
    print("第 250 刻近景", pixels["near250"])
    print(len(runs), "轮实时", sum(len(r["stalls"]) for r in runs), "次收包停顿",
          sum(len(r["longFrames"]) for r in runs), "个长帧")
    print("重复告警", clock["repeated"])


def ledger(folder, series=LEAP_SERIES):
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
    total = sum(len(ids)*len(VIEWS) for _, ids in series.groups)
    report = read(folder/"gallery/report.json")
    if (len(primary) != total or primary != read(folder/"diagnosis.json")
            or compact_runs(runs, series) != report["runs"] or report["groups"] !=
            read(folder/"art.json")+read(folder/"repeats.json")
            or report["schedulesSha256"] != digest(folder/"schedules.json.gz")):
        raise ValueError("首轮、复测或图集与实时记录不一致")
    records = read(clock/"runs.json")
    exact = Counter((r["deployment"]["sourceSha256"], r["packets"], r["ticks"])
                    for r in records["records"].values() if r["mode"] == "exact")
    live = Counter((r["deployment"]["sourceSha256"], r["packets"], r["ticks"])
                   for r in records["records"].values() if r["mode"] == "live")

    def expected(rows):
        return Counter((r["deployment"]["sourceSha256"], r["packets"], series.length(r["group"])+80)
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
    if series.key in ("kite75", "willow76", "reed77", "snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85", "bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93"):
        sums["incidents.json"] = digest(folder/"incidents.json")
    if series.key == "skim93":
        sums.update(series.supplement(folder, records["records"]))
    if series.key == "willow76":
        sums["pulse.json"] = digest(folder/"pulse.json")
    count = sum(r["packets"] for r in runs) + sum(r["packets"] for r in primary)
    data = dict(version=series.version, minecraft="1.21.8",
                liveTicksPerRun=({g:series.length(g)+80 for g,_ in series.groups} if series.key in ("reed77", "snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85", "bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93")
                                 else {g:n+80 for g,n in LENGTH.items()}), exactRuns=total,
                liveRuns=len(runs), totalPacketsIncludingExact=count, sourceSha256=sums,
                gallerySha256=gallery_sha256(folder/"gallery", report["groups"],
                                             report["shaderStills"] if series.key in ("snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85", "bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93") else None),
                runs=rows, excludedAttempts=records["unpaired"])
    if series.key in ("snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85", "bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93"):
        if "host.json" not in sealed:
            raise ValueError("缺少隔离环境采样")
        stages = read(clock/"host.json")
        expected_stages = {"beforeShader", "beforeStills", "beforeVanilla", "beforeLive", "closed"}
        if ({r["stage"] for r in stages} != expected_stages
                or stages != sorted(stages, key=lambda r: r["epochMs"])
                or any((min(r["availableMiB"], r["guestAvailableMiB"]) < 3072)
                       != ("可用内存较低" in r["warnings"]) for r in stages)):
            raise ValueError("环境采样缺少阶段、时序错误或资源预警与读数不符")
        data["sourceSha256"]["server-clock/host.json"] = digest(clock/"host.json")
        data["environmentSamples"] = stages
        if series.key in ("bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93") and "resources.json" in sealed:
            checks = read(clock/"resources.json")
            if (not checks or checks != sorted(checks, key=lambda x: x["epochMs"])
                    or any((r["availableMiB"] < 3072) != ("可用内存较低" in r["warnings"])
                           or not stages[0]["epochMs"] <= r["epochMs"] <= stages[-1]["epochMs"]
                           for r in checks)):
                raise ValueError("定格期间的宿主内存复查记录不完整")
            data["sourceSha256"]["server-clock/resources.json"] = digest(clock/"resources.json")
            data["resourceSamples"] = checks
        stills = report["shaderStills"]
        shaded = {k: v for k,v in records["records"].items() if v["mode"] == "shader"}
        packets = 0
        for group in report["groups"]:
            shots = stills["shots"][group["name"]]
            if len(set(shots)) != 6 or not set(shots) <= set(group["shots"]):
                raise ValueError("光影定格没有匹配的原版画面")
            for item in group["ids"]:
                for view in VIEWS:
                    row = stills["samples"][item["id"]][view]
                    record = shaded.pop(row["run"],None)
                    if (not record or record["rawSha256"] != row["rawSha256"]
                            or record["deployment"]["sourceSha256"] != item["sha"]
                            or record["ticks"] != len(item["packets"]) or record["packets"] != sum(item["packets"])):
                        raise ValueError("光影定格时钟与数据包或原始收据不一致")
                    packets += record["packets"]
        if shaded or stills["exactRuns"] != total or stills["images"] != total * 6:
            raise ValueError("光影定格组未完整封存")
        data.update(shaderExactRuns=total, shaderPackets=packets, shaderImages=stills["images"],
                    shaderGallerySha256=stills["sha256"], allPacketsExcludingFilms=count+packets)
    for key, value in series.live_evidence(folder, report).items():
        if value != report.get(key):
            raise ValueError("画廊中的告警时刻或在场峰值与实时粒子记录不符")
        data[key] = value
    interruption = folder/"server-clock/interruption.json"
    if series.key in ("willow76", "rain85", "bell86", "hall87", "puff88", "bloom89", "flock90", "swallow91", "wing92", "skim93") and interruption.is_file():
        data["interruption"] = read(interruption)
        data["sourceSha256"]["server-clock/interruption.json"] = digest(interruption)
    write(ROOT/series.ledger, data)
    print(ROOT/series.ledger, count, "包", len(rows), "轮实时")


def entries(folder=HOME, series=LEAP_SERIES):
    """Reproduce the two import roots without bundling the game or shader files."""
    root = "particle-engine/"
    study = root+f"dist/studies/{series.key}/"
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
    for key in series.names:
        group = next(g for g, ids in series.groups if key in ids)
        pack = pack_path(folder/group, key)
        yield root+"examples/"+source(key).name, source(key)
        yield root+"dist/"+pack.name, pack
    if series.key == "willow76":
        base = folder.parent/"kite75/rush"
        project, pack = source("fin_c"), pack_path(base, "fin_c")
    elif series.key == "kite75":
        base = folder.parent/"leap74/rush"
        project, pack = source("fish_c"), pack_path(base, "fish_c")
    else:
        base, project, pack = old_input(folder)
    target = root+f"dist/studies/{base.parent.name}/rush/"
    yield target+"legacy/"+pack.name, pack
    yield target+"plan.json", base/"plan.json"
    yield root+"examples/"+project.name, project
    if series.key == "willow76":
        for module in ("incidents.py", "pulse.py", "pulse_baseline.py", "pulse.html", "test_pulse.py"):
            yield "servers/observer/"+module, ROOT.parent/"servers/observer"/module
        for key in ("examples/willow76_report.py", "examples/willow76_gallery.html",
                    "tests/test_willow76.py", "tests/art76.rs", "docs/playback-0751.json",
                    "docs/playback-0750.json", "docs/playback-0740.json"):
            yield root+key, ROOT/key
        for key in ("tests/screen76.rs", "examples/WILLOW76.md", "docs/SEGMENTS.md", "docs/images/willow76.png"):
            if (ROOT/key).is_file():
                yield root+key, ROOT/key
    if series.key == "kite75":
        yield "servers/observer/incidents.py", ROOT.parent/"servers/observer/incidents.py"
        for key in ("examples/kite75_report.py", "examples/KITE75.md", "examples/kite75_gallery.html",
                    "tests/art75.rs", "tests/screen75.rs", "tests/test_kite75.py", "docs/playback-0740.json",
                    "docs/CONTINUITY.md", "docs/images/kite75.png"):
            yield root+key, ROOT/key
    for key in ("observer_accord.py", "examples/edge_pixels.py", "examples/edge73_report.py",
                "schema/effect-v1.schema.json", "tests/art74.rs",
                "tests/test_leap_pixels.py", "examples/leap74_report.py", "examples/leap_pixels.py",
                "examples/leap74_gallery.html", "examples/swift72_report.py", "examples/swift_pixels.py",
                "examples/swift_guard.py", "examples/choreo_report.py", "examples/rig_report.py",
                "examples/cloud71.centerlines.json.gz", "examples/temporal_pixels.py"):
        yield root+key, ROOT/key
    if series.key == "leap74":
        yield root+"examples/LEAP74.md", ROOT/"examples/LEAP74.md"
    for key in (series.ledger, "docs/SCREEN.md", "docs/SCREEN-ENGINE.md", "docs/images/leap74.png", "tests/screen74.rs"):
        if (ROOT/key).is_file():
            yield root+key, ROOT/key
    for key in ("lib/paths.py", "lib/versions.py", "data/versions.json"):
        yield key, ROOT.parent/key
    for module in ("batch", "checkpoint", "client", "clocktrace", "frames", "lab", "report",
                   "residency", "review", "safepoint", "sampling", "server_probe", "shaders",
                   "stalls", "telemetry", "timing_report"):
        key = f"servers/observer/{module}.py"
        yield key, ROOT.parent/key


def archive_text(path, series=LEAP_SERIES):
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".md":
        # This archive can be reopened independently of the Studio manual.
        # Preserve cross-links between included chapters. Non-bundled manual
        # references remain readable as plain text.
        manuals = {"SCREEN.md", "SCREEN-ENGINE.md", "LEAP74.md"}
        if series.key == "kite75":
            manuals = {"KITE75.md", "CONTINUITY.md", "SCREEN.md", "SCREEN-ENGINE.md"}
        if series.key == "willow76":
            manuals = {"WILLOW76.md", "SEGMENTS.md", "SCREEN.md", "SCREEN-ENGINE.md"}
        def chapter(m):
            return m[0] if Path(m[2]).name in manuals else m[1]

        text = re.sub(r"\[([^\]]+)\]\(((?:\.\./(?:docs|examples)/)?[A-Z0-9-]+\.md)(?:#[^)]*)?\)", chapter, text)
    if not (ROOT/series.ledger).is_file():
        for parent in ("", "../docs/"):
            text = text.replace(f"]({parent}{Path(series.ledger).name})",
                                f"](../dist/studies/{series.key}/gaps.json)")
    return text


def archive(folder=HOME, series=LEAP_SERIES):
    target = DIST/f"observer-{series.key}.zip"
    with TemporaryDirectory(dir=DIST) as tmp:
        path = Path(tmp)/target.name
        with ZipFile(path, "w", ZIP_DEFLATED, compresslevel=3) as z:
            for name, src in entries(folder, series):
                if src.suffix == ".md":
                    z.writestr(name, archive_text(src, series))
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
