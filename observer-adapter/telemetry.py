"""Offline analysis of exact particle queues and separate real-time frame pacing."""
import base64
import csv
import json
import math
from pathlib import Path
import statistics
import tempfile
import zipfile

import client
import clocktrace
import lab
from sampling import validate


def distribution(values):
    if not values or not all(math.isfinite(v) and v >= 0 for v in values):
        raise ValueError("性能样本为空或包含异常耗时")
    ordered = sorted(values)
    result = {f"p{p}": round(ordered[math.ceil(len(values)*p/100)-1], 3) for p in (50, 95, 99)}
    return dict(n=len(values), mean=round(statistics.mean(values), 3), max=round(max(values), 3), **result)


def performance(runs, duration):
    intervals = [f["intervalMs"] for run in runs for f in run["frames"] if 0 <= f["tick"] < duration]
    updates = [s["updateMs"] for run in runs for s in run["samples"] if 0 <= s["tick"] < duration]
    return dict(frameMs=distribution(intervals), particleMs=distribution(updates),
                fps=round(1000/statistics.mean(intervals), 2),
                over16=sum(d > 1000/60 for d in intervals), over33=sum(d > 1000/30 for d in intervals),
                livePeak=max(s["alive"] for r in runs for s in r["samples"]))


def exact_stats(samples, fences):
    peak = max(samples, key=lambda s: s["alive"])
    names = sorted({k for s in samples for k in s["layers"]})
    last = max((s["tick"] for s in samples if s["alive"]), default=-1)
    return dict(peak=peak["alive"], peakTick=peak["tick"],
                layers={k: max(s["layers"].get(k, 0) for s in samples) for k in names},
                evictions=sum(s["evicted"] for s in samples),
                affectedTicks=sum(bool(s["evicted"]) for s in samples),
                packets=sum(f["packets"] for f in fences), requested=sum(f["requested"] for f in fences),
                lastAlive=last, remaining=samples[-1]["alive"])


def read_run(directory, mode, length, shots, calibrate=False):
    data = json.loads((directory / "raw.json").read_text())
    expected = dict(id=data["plan"]["id"], mode=mode, length=length, shots=shots)
    if calibrate:
        expected["calibrate"] = True
        if not data.get("calibration"):
            raise ValueError("缺少首批粒子实测")
    validate(expected, data)
    return data


def build(root, *, compact=False):
    plan = json.loads((root / "plan.json").read_text())
    if (plan["version"] != client.VERSION or not set(plan["views"]) <= lab.VIEWS.keys()
            or not 1 <= len(plan["packs"]) <= 3 or not all(type(t) is int for t in plan["shots"])):
        raise ValueError("批次版本、机位、场景或截图 Tick 异常")
    length, shots = plan["length"], plan["shots"]
    duration = max(p["duration"] for p in plan["packs"])
    rows, charts, warnings = [], [], []
    files = [root / name for name in ("plan.json", "summary.json")]
    settings = None
    for view in plan["views"]:
        for key, pack in zip("ABC", plan["packs"]):
            dest = root / key / view
            exact = read_run(dest / "exact", "exact", length, shots, pack.get("calibrate", False))
            live = [read_run(dest / f"live-{i+1}", "live", length, []) for i in range(plan["runs"])]
            files.extend(dest / name for name in ("ticks.csv", "frames.csv"))
            for phase in ["exact", *(f"live-{i+1}" for i in range(plan["runs"]))]:
                files.extend(dest / phase / name for name in ("raw.json", "camera.json"))
            samples, fences = exact["samples"], exact["fences"]
            stats = exact_stats(samples, fences)
            for data in [exact, *live]:
                config = {k: data[k] for k in ("width","height","maxFps","particles","vsync")}
                settings = settings or config
                if settings != config:
                    raise ValueError("客户端分辨率或画质不同，无法进行对照")
                if [f["packets"] for f in data["fences"]] != [f["packets"] for f in fences]:
                    warnings.append(f"{view} {key} 不同轮次的逐 Tick 粒子包数量有差异")
            if stats["remaining"]:
                warnings.append(f"{view} {key} 末尾仍有 {stats['remaining']} 个存活粒子")
            if not stats["peak"]:
                warnings.append(f"{view} {key} 全程无存活粒子，请检查距离或画质")
            summary = dict(view=view, key=key, id=pack["id"], exact=stats)
            if "battle" in exact:
                for trial, record in enumerate([exact, *live]):
                    battle = record["battle"]
                    if battle.get("areas") and not battle.get("consistent"):
                        warnings.append(f"{view} {key} 第 {trial} 次区域比对有差异，缺 {battle['missing']}，多 {battle['extra']}，截断 {battle['ztrim']}")
                summary["battle"] = exact["battle"]
                summary["battleLive"] = [r["battle"] for r in live]
                if any({k: v for k, v in d.items() if k != "mspt"} !=
                       {k: v for k, v in exact["battle"].items() if k != "mspt"}
                       for d in summary["battleLive"]):
                    warnings.append(f"{view} {key} 实时与精确模式的战斗调度计数不同")
            if live:
                summary.update(perf=performance(live, duration), rounds=[performance([r], duration) for r in live])
                clocks = [clocktrace.replay(record,pack["duration"]) for record in live]
                summary["clocks"] = [c for c in clocks if c]
                for n,c in enumerate(summary["clocks"],1):
                    frames = c["clientFrames"]
                    if frames and frames["over"][0]:
                        warnings.append(f"{view} {pack['id']} 第 {n} 轮客户端 {frames['over'][0]} 帧超过 50 ms，最长 {frames['worst']} ms")
                    if c["stalls"]:
                        warnings.append(f"{view} {pack['id']} 第 {n} 轮有 {len(c['stalls'])} 次刻标记间隔超过 100 ms")
            rows.append(summary)
            chart = dict(samples=samples, packets=[f["packets"] for f in fences], images={})
            for t in shots:
                path = dest / "exact" / f"{t:04}.png"
                files.append(path)
                if not compact:
                    chart["images"][t] = base64.b64encode(path.read_bytes()).decode()
            charts.append(chart)
            with (dest / "ticks.csv").open("w", newline="") as stream:
                writer = csv.writer(stream)
                writer.writerow(["tick","packets","requested","alive","evicted","pending",*stats["layers"]])
                for s,f in zip(samples,fences):
                    writer.writerow([s["tick"],f["packets"],f["requested"],s["alive"],s["evicted"],s["pending"],
                                     *(s["layers"].get(k, 0) for k in stats["layers"])])
            with (dest / "frames.csv").open("w", newline="") as stream:
                writer = csv.writer(stream)
                writer.writerow(["run","latest_server_tick","frame_interval_ms"])
                for i,r in enumerate(live):
                    writer.writerows((i+1, f["tick"], f["intervalMs"]) for f in r["frames"])
    result = dict(plan=plan, settings=settings, rows=rows, warnings=list(dict.fromkeys(warnings)))
    (root / "summary.json").write_text(json.dumps(result, indent=2, ensure_ascii=False))
    template = Path(__file__).with_name("telemetry.html").read_text()

    def page():
        payload = json.dumps(dict(**result, charts=charts), ensure_ascii=False,
                             separators=(",", ":")).replace("<", "\\u003c")
        return template.replace("/*DATA*/", payload)

    # The standalone preview travels by itself. Inside profile.zip the same
    # PNGs already have dedicated entries, so use relative URLs after extraction.
    if not compact:
        (root / "index.html").write_text(page())
    for chart in charts:
        chart.pop("images")
    archive_page = page()
    if compact:
        (root / "index.html").write_text(archive_page)
    with tempfile.TemporaryDirectory(dir=root) as temp:
        staged = Path(temp) / "profile.zip"
        with zipfile.ZipFile(staged, "w", zipfile.ZIP_DEFLATED) as z:
            z.writestr("index.html", archive_page)
            for file in files:
                if not file.resolve().is_relative_to(root):
                    raise ValueError("采样文件位于批次目录外")
                z.write(file, file.relative_to(root))
        staged.replace(root / "profile.zip")
    return {"report":str(root / "index.html"), "summary":str(root / "summary.json"),
            "archive":str(root / "profile.zip"), "warnings":result["warnings"]}
