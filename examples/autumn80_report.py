"""Measure the shared-colour study and compare the historical Frost master."""
import argparse
from collections import Counter
from pathlib import Path
import json
import re

from choreo_report import DIST, AUTUMN, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import FrostSeries, ordered
import leap74_report as common
from swift72_report import digest, read, source
import snow78_report as dual
import autumn80_tones as tones

HOME = DIST / "studies/autumn80"
BUDGET = (45, 9138, 488)
CAPS = dict(maple80=BUDGET, red80=(12, 2022, 114),
            **dict.fromkeys(AUTUMN[1][1], (12, 948, 54)),
            **dict.fromkeys(AUTUMN[2][1], BUDGET))
TICKS = {
    "leap": [1, 14, 26, 38, 43, 52, 57, 65, 73, 78, 88, 95, 108, 118, 124, 134,
             142, 156, 167, 180, 186, 195, 212, 232, 243, 265, 292],
    "practice": [1, 8, 21, 32, 38, 52, 64, 77, 87, 91, 92, 93, 94, 95, 96, 97,
                 100, 102, 105, 112, 119, 124, 136, 151, 156, 195, 217],
    "rush": [1, 17, 32, 45, 63, 79, 85, 94, 105, 117, 119, 120, 124, 131, 134,
             138, 141, 142, 151, 154, 163, 164, 165, 173, 176, 181, 186, 196, 204, 220, 236, 257],
}
MOMENTS = {"leap": [57, 95, 134, 167, 195, 232],
           "practice": [38, 77, 102, 136, 156, 195],
           "rush": [85, 119, 138, 173, 196, 220]}


class ColorSeries(FrostSeries):
    moments = MOMENTS

    def captures(self, group):
        return TICKS[group]

    def live_evidence(self, folder, report):
        # Bind every stage attribution to the same immutable raw recording
        # used to count births. Durations are local to the server clock.
        from anomaly import report as analyze
        out = super().live_evidence(folder, report)
        paths = sorted({folder / row["group"] / (row["series"] + ".zip") for row in report["runs"]})
        proof = analyze(paths)
        short = {key for group, ids in self.groups if self.length(group) == 240 for key in ids}
        audit(proof, report["runs"], out["livePeaks"], short)
        out["anomaly"] = proof
        out["stillColor"] = tones.measure(folder, report["groups"], self.moments)
        return out


def audit(proof, runs, peaks, practices=AUTUMN[1][1]):
    """Bind clock coverage, participant, trial and evidence to each recorded run."""
    keys = ("raw", "id", "view", "trial")
    signatures = Counter(tuple(p[k] for k in keys) for p in peaks)
    group = ("series","id","view","trial")
    claimed = {tuple(p[k] for k in group): p for p in runs}
    if len(claimed) != len(runs) or len(peaks) != len(runs):
        raise ValueError("实测轮次归属不唯一")
    raw_to_run = {p["raw"]: claimed.get(tuple(p[k] for k in group)) for p in peaks}
    events = sum(len(r["stalls"]) + len(r["longFrames"]) for r in runs)
    if (proof["receipts"] != len(runs) or len(signatures) != len(runs)
            or proof["events"] != events):
        raise ValueError("分段计时与实时轮数或异常数量不符")
    for row in proof["runs"]:
        key = tuple(row[k] for k in keys)
        if key not in signatures:
            raise ValueError("分段计时与实时收据不符")
        record=raw_to_run.pop(row["raw"],None)
        if record is None or row["packets"] != record["packets"]:
            raise ValueError("分段收据归属或总包数不一致")
        expected_events=Counter((k,t["t"]) for k,entries in (
            ("receive",record["stalls"]),("frame",record["longFrames"])) for t in entries)
        seen=Counter((e["kind"],e["t"]) for e in row["incidents"])
        if expected_events != seen:
            raise ValueError("告警必须与对应轮次的种类、次数、时刻逐项吻合")
        del signatures[key]
        expected = 320 if row["id"] in practices else 400
        if row["stageTicks"] != expected or row["ticks"] != expected:
            raise ValueError("分段计时缺刻")
    if signatures or proof["stageTicks"] != sum(r["ticks"] for r in proof["runs"]):
        raise ValueError("缺少实时分段记录")


SERIES = ColorSeries(AUTUMN, (), CAPS, "autumn80", "0.80.0", "docs/playback-0800.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"]["MCFX_PHASES"] = "1"
    return plan


def compare_color(original, changed):
    """Strip just the RGB tuple. Scale, slot order and position are exact."""
    rgb = re.compile(rb"^particle minecraft:dust\{color:\[([0-9.,]+)\],scale:")
    if len(original) != len(changed):
        raise ValueError("调色前后时间轴长度不同")
    timeline = []
    for tick, (left, right) in enumerate(zip(original, changed, strict=True)):
        if len(left) != len(right):
            raise ValueError(f"第 {tick} 刻调色数量不同")
        recolored = 0
        for a, b in zip(left, right, strict=True):
            ma, mb = rgb.match(a), rgb.match(b)
            if not ma or not mb or a[ma.end():] != b[mb.end():]:
                raise ValueError(f"第 {tick} 刻调色改变了位置、尺寸或发射参数")
            recolored += ma[1] != mb[1]
        timeline.append(dict(total=len(left), recolored=recolored))
    return dict(compared=sum(row["total"] for row in timeline),
                recolored=sum(row["recolored"] for row in timeline),
                first=next((t for t, r in enumerate(timeline) if r["recolored"]), None),
                timeline=timeline)


def baseline(folder, flowers, commands):
    old_dir = folder.parent / "frost79/leap"
    old = pack_path(old_dir, "frost79")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "frost79")
    manifest(old, "frost79", digest(source("frost79")))
    ids = AUTUMN[2][1]
    a, b, c = [ordered(pack_path(folder / "rush", name)) for name in ids]
    if (digest(old) != entry["sha256"] or ordered(old) != a or
            scheduled_particles(old_dir, dict(id="frost79", packets=flowers["ids"][0]["packets"])) != commands[ids[0]]):
        raise ValueError("霜菊 A 未完整复现封存的 0.79 原作")
    if a != b or commands[ids[0]] != commands[ids[1]]:
        raise ValueError("共享外观提取改变了发射命令")
    stats = compare_color(b, c)
    if not stats["recolored"] or stats["compared"] != BUDGET[1]:
        raise ValueError("循光版未改变颜色或预算改变")
    for item, rows in zip(flowers["ids"], (a, b, c), strict=True):
        if ((item["peak_sites"], item["particle_commands"]) != BUDGET[:2] or
                [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("霜菊三版预算或逐刻实收与编译结果不一致")
    return dict(id="frost79", sha256=entry["sha256"], source=digest(source("frost79")),
                costs=entry["costs"], equivalent=list(ids[:2]), layout=list(ids), **stats)


def report(folder=HOME):
    dual.report(folder, SERIES, baseline, MOMENTS)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--plan", choices=("vanilla", "complementary"))
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--ledger", action="store_true")
    mode.add_argument("--page", action="store_true")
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
