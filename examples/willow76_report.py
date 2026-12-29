"""Reproduce Willow's two films, segment measurements and all playback alerts."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
from zipfile import ZipFile

from choreo_report import DIST, WILLOW, pack_path, scheduled_particles
from edge73_report import manifest
import leap74_report as common
from leap_pixels import SHOTS as KITE_SHOTS, SLOW, TAILS, attention, summarize
from swift72_report import digest, read, source, write
import incidents
import pulse

HOME = DIST/"studies/willow76"
FINS = WILLOW[2][1]
CAPS = dict(willow=(45, 9138, 488), twig76=(12, 2022, 114),
            **{name: (12, 948, 54) for name in WILLOW[1][1]},
            **{name: (42, 4546, 248) for name in FINS})
WINDOWS = ((154, 159), (182, 187), (246, 258))
SERIES = common.Series(WILLOW, FINS, CAPS, "willow76", "0.76.0", "docs/playback-0760.json", WINDOWS)
SHOTS = SERIES.shots
FAST = [t for lo, hi in WINDOWS for t in range(lo, hi+1)]


def baseline(folder, fish, commands):
    """Require the previous release's sealed packet schedule and unchanged art."""
    base = folder.parent/"kite75/rush"
    pack = pack_path(base, "fin_c")
    project = source("fin_c")
    previous = read(project)
    plan = read(base/"plan.json")
    original, = (p for p in plan["packs"] if p["id"] == "fin_c")
    item, = (p for p in fish["ids"] if p["id"] == FINS[0])
    manifest(pack, "fin_c", digest(project))
    if (digest(pack) != original["sha256"] or plan["shots"] != KITE_SHOTS or
            scheduled_particles(base, dict(id="fin_c", packets=item["packets"])) != commands[FINS[0]]):
        raise ValueError("甲版应逐刻复现 0.75 守形")
    for name, balance in zip(FINS, (None, "even", "joint"), strict=True):
        current = read(source(name))
        for layer in current["emitters"]:
            if layer["id"] in TAILS and layer["cadence"]["screen"].pop("balance", None) != balance:
                raise ValueError(f"{name} 需要预设的分段策略")
        if dict(previous, id=name, label=current["label"]) != current:
            raise ValueError(f"{name} 改动了尾线调度以外的参数")
    return {FINS[0]: dict(id="fin_c", source=digest(project), sha256=original["sha256"],
                          costs=original["costs"], shots=plan["shots"])}


def checkpoints(pixels):
    """Keep local failures independent of the four-camera weighted average."""
    frames = pixels["frames"]
    pixels["near258"] = attention(frames, 258, FINS)
    if pixels["method"]["fast"] != FAST or pixels["method"]["slow"] != SLOW:
        raise ValueError("快慢窗口发生变化")
    rows = [r for r in frames if r["view"] == "detail" and r["tick"] in FAST]
    expected = Counter((name, g, t) for name in FINS for g, _ in WILLOW[2:] for t in FAST)
    if Counter((r["id"], r["group"], r["tick"]) for r in rows) != expected:
        raise ValueError("近景快段缺少轮次或有重复样本")
    for name in FINS:
        detail = [r for r in rows if r["id"] == name]
        stats = pixels["fast"][name]
        stats["vanished"] = sum(r["arcs"]["tail_high"]["missing"] == 255 for r in detail)
        stats["critical"] = {str(t): max(r["arcs"]["tail_high"]["longestPx"]
                                         for r in detail if r["tick"] == t) for t in (250, 258)}
    # The old frame set omitted 246–249. Do not compare two different grids.
    common_ticks = sorted(set(FAST).intersection(KITE_SHOTS))
    pixels["sameGrid"] = dict(ticks=common_ticks, versions=summarize(frames, common_ticks, FINS))
    for label, ticks in (("onset", range(246, 250)), ("late", range(250, 259))):
        pixels[label] = dict(ticks=list(ticks), versions=summarize(frames, ticks, FINS))


def enrich(folder, gallery):
    study = pulse.study(folder, gallery)
    gallery["pulse"] = {k: study[k] for k in ("counts", "windows", "baseline", "excluded", "control")}
    if not study["baseline"]:
        raise ValueError("所有机位都缺少可配对的独立重复测量")
    print("同命令前缀", study["control"]["prefixTicks"], "刻", study["control"]["prefixCommands"], "条")
    print("告警与重叠时窗", study["counts"])


def incident_windows(folder=HOME, groups=WILLOW):
    """Keep raw evidence around every incident, including non-reproducing ones."""
    result = []
    runs = read(folder/"gaps.json")["runs"]
    for row in runs:
        expected = Counter(("receive", x["tick"]) for x in row["stalls"])
        expected.update(("frame", x["tick"]) for x in row["clientFrames"]["incidents"])
        if not expected:
            continue
        group, stage, key = row["group"], row["test"], row["id"]
        if stage not in {"profile", "recheck", "quiet", "client"} or row["view"] not in common.VIEWS:
            raise ValueError("未知的实机轮次")
        slot = "ABC"[dict(groups)[group].index(key)]
        path = f"{slot}/{row['view']}/live-{row['trial']}/raw.json"
        with ZipFile(folder/group/(stage+".zip")) as capture:
            raw = capture.read(path)
        window = incidents.extract(json.loads(raw), "live")
        if not window or Counter((x["kind"], x["tick"]) for x in window["events"]) != expected:
            raise ValueError(f"异常窗口与播放记录不一致 {group}/{stage}/{path}")
        result.append(dict(group=group, test=stage, id=key, view=row["view"], trial=row["trial"],
                           raw=sha256(raw).hexdigest(), path=path, **window))
    write(folder/"incidents.json", dict(schema=1, liveRuns=len(runs), windows=result))


def save_pulse(folder=HOME):
    """The gallery is deterministic before sealing. Enrich its sidecar after sealing."""
    result = pulse.study(folder)
    inline = read(folder/"gallery/report.json")["pulse"]
    if any(result[key] != inline[key] for key in ("control", "counts", "baseline", "excluded")):
        raise ValueError("播放诊断与画廊数据不一致，请先完整复算")
    pulse.write_json(result, folder/"pulse.json")


def entries(folder=HOME):
    yield from common.entries(folder, SERIES)


def archive_text(path):
    return common.archive_text(path, SERIES)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--prepare", type=Path, metavar="MCFX", help="冻结八个作品的调度与寿命预测")
    group.add_argument("--page", action="store_true", help="用已核验的 report.json 更新离线页面")
    group.add_argument("--ledger", action="store_true", help="校验实测与时钟封存并登记版本告警")
    group.add_argument("--archive", action="store_true", help="复算并打包原始实测与分析脚本")
    args = parser.parse_args()
    if args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    elif args.ledger:
        save_pulse()
        common.ledger(HOME, SERIES)
    else:
        common.report(HOME, SERIES, baseline, checkpoints, enrich)
        incident_windows()
        save_pulse()
        if args.archive:
            common.archive(HOME, SERIES)


if __name__ == "__main__":
    main()
