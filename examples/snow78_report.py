"""Rebuild the shared motion study from unmodified 1.21.8 Observer receipts."""
import argparse
import gzip
import json
from pathlib import Path

from choreo_report import DIST, SNOW, pack_path, scheduled_particles
from edge73_report import gallery_sha256, manifest
import leap74_report as common
from swift72_report import digest, playback, read, source, write
from snow78_render import MOMENTS, compare
from willow76_report import incident_windows

HOME = DIST / "studies/snow78"
BUDGET = (45, 9138, 488)
CAPS = dict(snow78=BUDGET, ear78=(12, 2022, 114),
            **{name: (12, 948, 54) for name in SNOW[1][1]},
            **{name: BUDGET for name in SNOW[2][1]})
TICKS = {
    "leap": [1, 12, 22, 34, 49, 59, 66, 79, 81, 96, 108, 124, 131, 132, 133, 134, 135,
             142, 154, 164, 169, 180, 199, 215, 234, 250, 292],
    "practice": [1, 8, 21, 32, 45, 54, 64, 77, 87, 91, 92, 93, 94, 95, 96, 97,
                 100, 102, 105, 112, 119, 124, 138, 151, 168, 189, 217],
    "rush": [1, 17, 32, 46, 63, 77, 88, 94, 105, 117, 124, 132, 134, 135, 136, 140,
             141, 142, 143, 146, 151, 154, 163, 164, 165, 176, 177, 178, 179, 210, 236, 257],
}


class WindSeries(common.Series):
    def length(self, group):
        return 240 if group == "practice" else 320

    def captures(self, group):
        return TICKS[group]


SERIES = WindSeries(SNOW, (), CAPS, "snow78", "0.78.0", "docs/playback-0780.json")


def profile_plan(renderer, series=SERIES, moments=MOMENTS):
    """Print reusable profile arguments without touching a server, game or capture."""
    shaded = renderer == "complementary"
    if not shaded and renderer != "vanilla":
        raise ValueError("未知渲染器")
    jobs = []
    for name, ids in series.groups:
        packs = [f"dist/{key}-1.21.8.zip" for key in ids]
        args = [packs[0], packs[-1]]
        if len(packs) == 3:
            args += ["--middle", packs[1]]
        ticks = moments[name] if shaded else series.captures(name)
        args += ["--views", "front,side,detail,top", "--deployment", "auto",
                 "--lighting", "studio", "--aim", "3.15", "--ticks", ",".join(map(str, ticks)),
                 "--tail", "80", "--runs", "0" if shaded else "1",
                 "--compact", "--timing", "--quiet-builds", "--avoid-save"]
        jobs.append(dict(group=name, ids=ids, images=len(ids)*len(ticks)*4,
                         argv=["python3", "-B", "../mc.py", "server", "lab", "profile", *args]))
    return dict(renderer=renderer, environment=dict(
        MCFX_PREVIEW="1", MCFX_TIMING="1", MCFX_MEMORY="1", MCFX_ISOLATED="1",
        MCFX_SHADER="complementary" if shaded else ""), jobs=jobs)

def baseline(folder, bamboo, commands):
    """A and B must reproduce the archived Wind Bamboo pack, down to each particle command."""
    original = folder.parent / "reed77/leap"
    old = pack_path(original, "reed77")
    entry, = (p for p in read(original/"plan.json")["packs"] if p["id"] == "reed77")
    manifest(old, "reed77", digest(source("reed77")))
    a, b, c = bamboo["ids"]
    if (digest(old) != entry["sha256"] or scheduled_particles(
            original, dict(id="reed77", packets=a["packets"])) != commands["zhu78_a"]):
        raise ValueError("风竹 A 与原始 0.77 数据包不一致")
    if commands["zhu78_a"] != commands["zhu78_b"]:
        raise ValueError("风竹 B 提取共享动作后改变了原作的发射命令")
    if commands["zhu78_a"] == commands["zhu78_c"]:
        raise ValueError("风竹 C 没有产生空间风场差异")
    for item in (a, b, c):
        if (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]:
            raise ValueError("风竹三版超出约定预算")
    return dict(id="reed77", sha256=entry["sha256"], source=digest(source("reed77")),
                costs=entry["costs"], equivalent=["zhu78_a","zhu78_b"], uniformTicks=a["packets"] == b["packets"] == c["packets"])


def report(folder=HOME, series=SERIES, reference_fn=None, moments=MOMENTS):
    forecasts = common.schedules(json.loads(gzip.decompress((folder/"schedules.json.gz").read_bytes())), series)
    for key, forecast in forecasts.items():
        cap, total, limit = series.caps[key]
        if (forecast["after"]["peak"], forecast["after"]["total"], forecast["limit"]) != (cap,total,limit):
            raise ValueError(f"{key} 工程预算发生变化")
    cameras, commands, frames = {}, {}, {}
    groups = [common.load_group(folder, name, ids, forecasts, cameras, commands, series, frames=frames)
              for name, ids in series.groups]
    reference = (reference_fn or baseline)(folder, groups[2], commands)
    movies = common.films(folder, groups[0]["ids"][0], cameras["detail"], series)
    if movies["vanilla"]["traceSha256"] != movies["shader"]["traceSha256"]:
        raise ValueError("光影与原版发包轨迹不同")
    clock = playback(folder, groups)
    runs = common.compact_runs(clock["runs"], series)
    write(folder/"art.json", groups)
    write(folder/"repeats.json", [])
    incident_windows(folder, series.groups)
    data = dict(groups=groups, schedules=forecasts, runs=runs, blocked=clock["blocked"],
                repeated=clock["repeated"], films=movies, baseline=reference,
                shaderStills=compare(folder, groups, cameras, moments),
                schedulesSha256=digest(folder/"schedules.json.gz"))
    data.update(series.live_evidence(folder, data))
    write(folder/"gallery/report.json", data)
    common.page(folder, series)
    print("定格摘要", gallery_sha256(folder/"gallery", groups, data["shaderStills"]))
    print(len(runs), "轮实时", sum(len(r["stalls"]) for r in runs), "次收包停顿",
          sum(len(r["longFrames"]) for r in runs), "个长帧")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--plan", choices=("vanilla", "complementary"), help="只读输出三组采集参数，不启动游戏")
    mode.add_argument("--prepare", type=Path, help="冻结编译器调度和寿命预测")
    mode.add_argument("--ledger", action="store_true", help="时钟封存后复核与登记")
    mode.add_argument("--page", action="store_true", help="仅重绘离线页")
    args = parser.parse_args()
    if args.plan:
        print(json.dumps(profile_plan(args.plan), ensure_ascii=False, indent=2))
    elif args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
