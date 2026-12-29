"""Rebuild the linked brush study from unmodified 1.21.8 Observer receipts."""
import argparse
import gzip
import json
from pathlib import Path

from choreo_report import DIST, REED, pack_path, scheduled_particles
from edge73_report import gallery_sha256, manifest
import leap74_report as common
from swift72_report import digest, playback, read, source, write
from willow76_report import incident_windows

HOME = DIST / "studies/reed77"
BUDGET = (45, 9138, 488)
CAPS = dict(reed77=BUDGET, sprig77=(12, 2022, 114),
            **{name: (12, 948, 54) for name in REED[1][1]},
            **{name: BUDGET for name in REED[2][1]})
TICKS = {
    "leap": [1, 12, 22, 34, 49, 58, 70, 81, 96, 104, 115, 124, 132, 143,
             148, 154, 157, 164, 173, 180, 192, 206, 222, 236, 250, 269, 292],
    "practice": common.ART_SHOTS["practice"],
    "rush": [1, 17, 32, 46, 63, 77, 88, 94, 105, 117, 124, 130, 131, 132, 133, 136,
             140, 141, 142, 143, 144, 148, 151, 152, 153, 154, 164, 178, 189, 210, 236, 257],
}


class BrushSeries(common.Series):
    def length(self, group):
        return 240 if group == "practice" else 320

    def captures(self, group):
        return TICKS[group]


SERIES = BrushSeries(REED, (), CAPS, "reed77", "0.77.0", "docs/playback-0770.json")


def baseline(folder, willow, commands):
    """A must reproduce the archived Willow pack, down to each particle command."""
    original = folder.parent / "willow76/leap"
    old = pack_path(original, "willow")
    entry, = (p for p in read(original/"plan.json")["packs"] if p["id"] == "willow")
    manifest(old, "willow", digest(source("willow")))
    a, b, c = willow["ids"]
    if (digest(old) != entry["sha256"] or scheduled_particles(
            original, dict(id="willow", packets=a["packets"])) != commands["liu77_a"]):
        raise ValueError("风柳 A 与原始 0.76 数据包不一致")
    for item in (a, b, c):
        if (item["peak_sites"], item["particle_commands"]) != BUDGET[:2]:
            raise ValueError("风柳三版超出约定预算")
    return dict(id="willow", sha256=entry["sha256"], source=digest(source("willow")),
                costs=entry["costs"], uniformTicks=a["packets"] == b["packets"] == c["packets"])


def report(folder=HOME):
    forecasts = common.schedules(json.loads(gzip.decompress((folder/"schedules.json.gz").read_bytes())), SERIES)
    for key, forecast in forecasts.items():
        cap, total, limit = CAPS[key]
        if (forecast["after"]["peak"], forecast["after"]["total"], forecast["limit"]) != (cap,total,limit):
            raise ValueError(f"{key} 工程预算发生变化")
    cameras, commands = {}, {}
    groups = [common.load_group(folder, name, ids, forecasts, cameras, commands, SERIES) for name, ids in REED]
    reference = baseline(folder, groups[2], commands)
    movies = common.films(folder, groups[0]["ids"][0], cameras["detail"], SERIES)
    if movies["vanilla"]["traceSha256"] != movies["shader"]["traceSha256"]:
        raise ValueError("光影与原版发包轨迹不同")
    clock = playback(folder, groups)
    runs = common.compact_runs(clock["runs"], SERIES)
    write(folder/"art.json", groups)
    write(folder/"repeats.json", [])
    incident_windows(folder, REED)
    data = dict(groups=groups, schedules=forecasts, runs=runs, blocked=clock["blocked"],
                repeated=clock["repeated"], films=movies, baseline=reference,
                schedulesSha256=digest(folder/"schedules.json.gz"))
    write(folder/"gallery/report.json", data)
    common.page(folder, SERIES)
    print("定格摘要", gallery_sha256(folder/"gallery", groups))
    print(len(runs), "轮实时", sum(len(r["stalls"]) for r in runs), "次收包停顿",
          sum(len(r["longFrames"]) for r in runs), "个长帧")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", type=Path, help="冻结编译器调度和寿命预测")
    mode.add_argument("--ledger", action="store_true", help="时钟封存后复核与登记")
    mode.add_argument("--page", action="store_true", help="仅重绘离线页")
    args = parser.parse_args()
    if args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
