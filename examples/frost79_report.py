"""Verify the locked appearance study against the archived 0.78 export."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
from zipfile import ZipFile

from choreo_report import DIST, FROST, pack_path, scheduled_particles
import dispatch_table
from edge73_report import manifest
import leap74_report as common
from swift72_report import digest, read, source
import snow78_report as dual

HOME = DIST / "studies/frost79"
BUDGET = (45, 9138, 488)
CAPS = dict(frost79=BUDGET, petal79=(12, 2022, 114),
            **dict.fromkeys(FROST[1][1], (12, 948, 54)),
            **dict.fromkeys(FROST[2][1], BUDGET))
TICKS = {
    "leap": [1, 12, 22, 34, 48, 59, 68, 78, 94, 104, 117, 123, 132, 142, 152, 159,
             164, 171, 181, 186, 194, 200, 211, 226, 243, 265, 292],
    "practice": [1, 8, 21, 32, 45, 52, 64, 77, 87, 91, 92, 93, 94, 95, 96, 97,
                 100, 102, 105, 112, 119, 124, 138, 151, 168, 189, 217],
    "rush": [1, 17, 32, 37, 38, 39, 63, 79, 94, 105, 117, 124, 131, 132, 133, 134,
             135, 141, 142, 143, 151, 154, 163, 164, 165, 176, 177, 178, 179, 210, 236, 257],
}
MOMENTS = {"leap": [48, 78, 123, 164, 181, 211],
           "practice": [45, 77, 102, 124, 151, 217],
           "rush": [38, 79, 132, 142, 164, 210]}


def delivery_context(raw, tick):
    """Bracket a live fence. Session.Sample.tick is the latest received fence."""
    fences, samples = raw["fences"], raw["samples"]
    if any(f["tick"] != i for i, f in enumerate(fences)):
        raise ValueError("告警取证的服务端刻不连续")
    # Real-time clients may update before the first fence (-1), repeat a
    # fence during a stall, or receive several between particle updates.
    keys = [s["tick"] for s in samples]
    if any(type(k) is not int or not -1 <= k < len(fences) for k in keys) or keys != sorted(keys):
        raise ValueError("告警取证的客户端采样倒序或越界")
    if not isinstance(tick, int) or not 0 <= tick < len(fences):
        return dict(phase="未定位")
    active = [i for i, f in enumerate(fences) if f["packets"]]
    previous = max((k for k in keys if k < tick), default=None)
    after = next((k for k in keys if k >= tick), None)
    if after is None or (previous is None and tick != 0):
        return dict(phase="缺少前后采样")
    before = [s for s in samples if s["tick"] == previous]
    current = [s for s in samples if s["tick"] == after]
    visible = any(s["alive"] or s["pending"] for s in before + current)
    if not active:
        phase = "在场或排队" if visible else "无发射"
    elif tick < active[0] and not visible:
        phase = "首发前"
    elif tick > active[-1]:
        phase = "余辉或排队" if visible else ("消散后" if after == tick else "尾段邻刻为空")
    else:
        phase = "发射期"
    return dict(phase=phase, first=active[0] if active else None, last=active[-1] if active else None,
                previous_tick=previous, sample_tick=after, samples=len(current),
                previous_alive=max((s["alive"] for s in before), default=None),
                alive=max(s["alive"] for s in current), pending=max(s["pending"] for s in current),
                packets=fences[tick]["packets"])


class FrostSeries(dual.WindSeries):
    def captures(self, group):
        return TICKS[group]

    def live_evidence(self, folder, report):
        """Keep budget overruns even in follow-ups without time warnings."""
        items = {(group["name"], item["id"]): (chr(65+i), item)
                 for group in report["groups"] for i, item in enumerate(group["ids"])}
        peaks = []
        for row in report["runs"]:
            group, key, view = row["group"], row["id"], row["view"]
            letter, item = items[group, key]
            path = f"{letter}/{view}/live-{row['trial']}/raw.json"
            with ZipFile(folder/group/(row["series"]+".zip")) as z:
                payload = z.read(path)
            raw = json.loads(payload)
            if (raw["plan"]["mode"] != "live" or raw.get("error") or
                    raw["deployment"]["sourceSha256"] != item["sha"] or
                    [f["packets"] for f in raw["fences"]] != item["packets"] or
                    not raw["samples"]):
                raise ValueError(f"{key} {path} 观测与实测包不符")
            peak = max(s["alive"] for s in raw["samples"])
            if row["series"] == "profile" and item["views"][view]["live-1"] != peak:
                raise ValueError(f"{key} {view} 与首测峰值不符")
            peaks.append(dict(id=key, series=row["series"], view=view, trial=row["trial"],
                              peak=peak, limit=self.caps[key][2], raw=sha256(payload).hexdigest()))
        return dict(alertContext=self.alert_context(folder), livePeaks=peaks)

    def alert_context(self, folder):
        result = []
        for w in read(folder/"incidents.json")["windows"]:
            with ZipFile(folder/w["group"]/(w["test"] + ".zip")) as archive:
                payload = archive.read(w["path"])
            if sha256(payload).hexdigest() != w["raw"]:
                raise ValueError("告警窗口与原始实时记录不一致")
            raw = json.loads(payload)
            for event in w["events"]:
                result.append(dict(group=w["group"], series=w["test"], id=w["id"], view=w["view"],
                                   trial=w["trial"], kind=event["kind"], t=event["tick"], raw=w["raw"],
                                   **delivery_context(raw, event["tick"])))
        return result


SERIES = FrostSeries(FROST, (), CAPS, "frost79", "0.79.0", "docs/playback-0790.json")


def profile_plan(renderer):
    return dual.profile_plan(renderer, SERIES, MOMENTS)


def ordered(path):
    with ZipFile(path) as pack:
        ns = json.loads(pack.read("mcfx-manifest.json"))["namespace"]
        return dispatch_table.schedule(pack, ns, 320)


def compare_layout(original, changed):
    """Compare every serialized request in order. Exempt only the dust scale."""
    if len(original) != len(changed):
        raise ValueError("时间轴长度不同")
    size = re.compile(rb",scale:([0-9.]+)\} ")
    delta = dict(unpaired=0, compared=0, different=0, resized=0, first=None)
    for tick, (left, right) in enumerate(zip(original, changed, strict=True)):
        mismatch = len(left) != len(right)
        delta["unpaired"] += abs(len(left) - len(right))
        for a, b in zip(left, right):
            ma, mb = size.search(a), size.search(b)
            if not ma or not mb:
                raise ValueError("缺少原版彩尘尺寸")
            delta["compared"] += 1
            delta["resized"] += ma[1] != mb[1]
            if size.sub(b"} ", a) != size.sub(b"} ", b):
                delta["different"] += 1
                mismatch = True
        if mismatch and delta["first"] is None:
            delta["first"] = tick
    return delta


def baseline(folder, reeds, commands):
    old_dir = folder.parent / "snow78/leap"
    old = pack_path(old_dir, "snow78")
    entry, = (p for p in read(old_dir / "plan.json")["packs"] if p["id"] == "snow78")
    manifest(old, "snow78", digest(source("snow78")))
    ids = FROST[2][1]
    a, b, c = [ordered(pack_path(folder / "rush", name)) for name in ids]
    if (digest(old) != entry["sha256"] or ordered(old) != a or
            scheduled_particles(old_dir, dict(id="snow78", packets=reeds["ids"][0]["packets"])) != commands[ids[0]]):
        raise ValueError("芦雪 A 未完整复现封存的 0.78 原作")
    free, locked = compare_layout(a, b), compare_layout(a, c)
    if (not locked["resized"] or locked["first"] is not None or locked["compared"] != BUDGET[1]
            or free["first"] is None or not free["resized"]):
        raise ValueError("芦雪 B、C 的重采和锁点对照不成立")
    for item, rows in zip(reeds["ids"], (a, b, c), strict=True):
        if ((item["peak_sites"], item["particle_commands"]) != BUDGET[:2] or
                [len(row) for row in rows] + [0] * 80 != item["packets"]):
            raise ValueError("芦雪三版预算或逐刻实收与编译结果不一致")
    def sites(rows):
        return Counter(tuple(line.split()[2:5]) for line in rows)

    timeline = []
    for x, y, z in zip(a, b, c, strict=True):
        # Unlike slot-by-slot diagnosis, a multiset of coordinates distinguishes
        # one inserted point from a shift in every later point's ordinal.
        common = sum((sites(x) & sites(y)).values())
        timeline.append(dict(total=len(x), retained=common, inserted=len(y)-common,
                             resized=sum(p != q for p, q in zip(x, z, strict=True))))
    return dict(id="snow78", sha256=entry["sha256"], source=digest(source("snow78")),
                costs=entry["costs"], equivalent=[ids[0]], layout=[ids[0], ids[2]],
                free=free, locked=locked, timeline=timeline)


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
