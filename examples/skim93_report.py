"""Audit moving contact events, their in-game readback and side-view trail corrections."""
import argparse
from collections import Counter
from copy import deepcopy
from pathlib import Path
from zipfile import ZipFile
import json
import subprocess

from bell86_report import review_views
from choreo_report import DIST, SKIM, pack_path, scheduled_particles
from edge73_report import manifest
from frost79_report import ordered
from puff88_report import PuffSeries
from swallow91_report import compare_motion
from swift72_report import digest, read, source, write
import leap74_report as common
import snow78_report as dual

HOME = DIST / "studies/skim93"
LEDGER = DIST.parent / "docs/trails-0921.json"
BUDGET = (45, 9138, 488)
CAPS = dict(skim93=BUDGET, touch93=(12, 2016, 114),
            **dict.fromkeys(SKIM[1][1], (12, 948, 54)),
            **dict.fromkeys(SKIM[2][1], BUDGET))
TICKS = {
    "leap": [1, 57, 60, 61, 63, 66, 72, 87, 90, 91, 93, 96, 102, 117, 120, 121,
             123, 126, 132, 150, 151, 153, 162, 180, 181, 183, 192],
    "practice": [1, 60, 72, 84, 90, 96, 99, 102, 104, 105, 106, 108, 111, 114, 117,
                 120, 123, 126, 129, 132, 138, 144, 153, 171, 192, 216, 228],
    "rush": [1, 57, 60, 66, 67, 72, 73, 75, 84, 87, 90, 92, 96, 100, 105,
             111, 112, 113, 115, 119, 120, 122, 132, 153, 166, 171, 191, 192, 195, 197, 198, 204],
}
MOMENTS = {
    "leap": [1, 72, 93, 102, 132, 162],
    "practice": [1, 90, 108, 114, 120, 132],
    "rush": [1, 66, 87, 113, 122, 204],
}
TRAIL = ("sy92_b", "sy921")


def compare_sources(old, variants):
    """A is the original. B adds nudges. C retains those and adds wake rules."""
    def normalized(doc):
        value = deepcopy(doc)
        del value["id"], value["label"]
        return value

    a, b, c = map(normalized, variants)
    if a != normalized(old):
        raise ValueError("燕阵 A 需与 0.92 真源一致")
    group, = c["components"]
    wakes = group.pop("wakes", None)
    if c != b or not wakes:
        raise ValueError("掠波只能在错影上增加事件")
    group, = b["components"]
    nudges = group.pop("nudges", None)
    if b != a or not nudges:
        raise ValueError("错影只能改动原作的局部偏移")
    return dict(nudges=nudges, wakes=wakes)


def event_indices(events, commands):
    result = [set() for _ in range(320)]
    seen = set()
    for entry in events["frames"]:
        t, indices = entry["tick"], entry["indices"]
        if t in seen or not 0 <= t < len(commands) or len(set(indices)) != len(indices):
            raise ValueError("事件替换清单包含重复点或越界时刻")
        if (len(indices)*3 > len(commands[t]) or
                any(type(i) is not int or not 0 <= i < len(commands[t]) for i in indices)):
            raise ValueError(f"第 {t} 刻的响应点超出发射范围或预算")
        seen.add(t)
        result[t] = set(indices)
    emitted = sum(map(len, result))
    if not (emitted == events["emitted"] <= events["requested"]
            and emitted == sum(hit["points"] for hit in events["hits"])):
        raise ValueError("事件触发点数与实际编排不符")
    return result


def changes(left, right, *, responses=None):
    movement, rewrite = [], []
    for tick,(a,b) in enumerate(zip(left,right,strict=True)):
        delta = set()
        u,v = Counter(),Counter()
        for i,(x,y) in enumerate(zip(a,b,strict=True)):
            if x != y:
                delta.add(i)
            x,y = x.split(),y.split()
            if (len(x)<10 or len(y)<10 or x[0] != b"particle" or x[:1]!=y[:1]
                    or not all(p[1].startswith(b"minecraft:dust{") for p in (x,y))
                    or not all(c.startswith(b"~") for c in x[2:5]+y[2:5]) or x[5:]!=y[5:]):
                raise ValueError(f"第 {tick} 刻粒子种类或发送参数变化")
            u[tuple(x[2:5])] += 1
            v[tuple(y[2:5])] += 1
        if responses is not None and delta != responses[tick]:
            raise ValueError(f"第 {tick} 刻的事件索引与实际改写点不符")
        movement.append((u-v).total())
        rewrite.append(len(delta))
    if not any(rewrite):
        raise ValueError("候选没有实际变化")
    return dict(changed=sum(n>0 for n in movement), moved=sum(movement), timeline=movement,
                rewritten=sum(rewrite), edits=rewrite)


def verify_editions(old, a, b, c, report):
    counts = list(map(len, old))
    if len(old) != 320 or (max(counts),sum(counts)) != BUDGET[:2] or old != a:
        raise ValueError("燕阵原作与 0.92 逐刻指令不符")
    if any(list(map(len, track)) != counts for track in (b,c)):
        raise ValueError("燕阵三版须逐刻保留粒子数")
    return dict(ab=compare_motion(a,b), ac=changes(a,c),
                bc=changes(b,c,responses=event_indices(report,c)))


def baseline(folder, group, commands):
    old_dir = folder.parent/"wing92/leap"
    old = pack_path(old_dir, "wing92")
    entry, = (p for p in read(old_dir/"plan.json")["packs"] if p["id"] == "wing92")
    manifest(old, "wing92", digest(source("wing92")))
    if digest(old) != entry["sha256"]:
        raise ValueError("对照原作需使用 0.92 的实拍包")
    ids = SKIM[2][1]
    settings = compare_sources(read(source("wing92")), [read(source(key)) for key in ids])
    tracks = [ordered(pack_path(folder/"rush",key)) for key in ids]
    delta = verify_editions(ordered(old), *tracks, read(folder/"events.json")[ids[2]])
    for item,key,rows in zip(group["ids"], ids, tracks, strict=True):
        if (item["id"] != key or (item["peak_sites"],item["particle_commands"]) != BUDGET[:2]
                or [len(row) for row in rows]+[0]*80 != item["packets"]):
            raise ValueError("燕阵三版预算或逐刻收包数不符")
    return dict(id="wing92", sha256=entry["sha256"], source=digest(source("wing92")),
                costs=entry["costs"], settings=settings, equivalent=list(ids[:1]),
                compared=BUDGET[1], changes=delta)


def motion_events(tool, key):
    path = source(key)
    component, = read(path)["components"]
    result = json.loads(subprocess.check_output([str(tool.resolve()), "wake", str(path), component["id"]]))
    return dict(result, sourceSha256=digest(path), component=component["id"])


def prepare(tool, folder=HOME):
    events = {k:motion_events(tool,k) for k in SERIES.names}
    common.prepare(tool, folder, SERIES)
    target = folder/"events.json"
    if target.exists() and read(target) != events:
        raise ValueError("事件与已封存的预测不一致")
    if not target.exists():
        write(target, events)


def validate_events(events, tracks):
    if set(events) != set(tracks):
        raise ValueError("事件记录缺少作品")
    for key, data in events.items():
        group, = read(source(key))["components"]
        if (data["sourceSha256"] != digest(source(key)) or data["component"] != group["id"]
                or bool(data["emitted"]) != bool(group.get("wakes"))):
            raise ValueError(f"{key} 工程与事件记录不一致")
        rules = {w["id"] for w in group.get("wakes",[])}
        shots = next(TICKS[name] for name, ids in SKIM if key in ids)
        if ({h["rule"] for h in data["hits"]} != rules
                or any(h["points"] <= 0 or h["tick"] not in shots
                       or not 0 <= h["tick"] <= h["start"] <= h["end"] < 320 for h in data["hits"])):
            raise ValueError(f"{key} 缺少响应、原版触发定格或事件时刻越界")
    return {k:event_indices(data,tracks[k]) for k,data in events.items()}


def response_pixels(folder, events, tracks):
    """Same masks and same-view blank references. C measures B inside exactly C's support."""
    import phase881 as p
    import occlusion901 as masks
    import numpy as np
    targets = validate_events(events, tracks)
    rows = []
    def centres(cmds):
        return [tuple(float(c[1:] or 0) for c in cmd.split()[2:5]) for cmd in cmds]
    def image(mode,key,view,tick):
        bucket = "frames" if mode == "vanilla" else "shaded"
        return (folder/"gallery"/bucket/key/view/f"{tick:04}.png").read_bytes()
    windows = (3,12)
    for group, ids in SKIM:
        for key in ids:
            if not events[key]["emitted"]:
                continue
            selected = targets[key]
            for mode, shots in (("vanilla",TICKS[group]), ("shader",MOMENTS[group])):
                for view, camera in p.CAMS.items():
                    blank = image(mode,key,view,1)
                    for t in shots:
                        if not any(selected[max(0,t-11):t+1]):
                            continue
                        frame = image(mode,key,view,t)
                        visible = masks.lit_pixels(frame,blank)
                        control = None
                        if key=="yz93_c":
                            control = masks.lit_pixels(image(mode,"yz93_b",view,t),image(mode,"yz93_b",view,1))
                        result = {}
                        for w in windows:
                            body, wake = [], []
                            for i in range(max(0,t+1-w), t+1):
                                for n, command in enumerate(tracks[key][i]):
                                    (wake if n in selected[i] else body).append(command)
                            if not wake:
                                continue
                            points = masks.footprint(centres(wake),camera)
                            body_ids = masks.footprint(centres(body),camera)
                            free = np.setdiff1d(points,body_ids,assume_unique=True)
                            value = dict(emissions=len(wake),area=len(points),visible=int(visible[points].sum()),
                                         isolated=int(visible[free].sum()),freeArea=len(free))
                            if control is not None:
                                value.update(before=int(control[points].sum()),beforeIsolated=int(control[free].sum()))
                            result[str(w)] = value
                        rows.append(dict(id=key,mode=mode,view=view,tick=t,windows=result,
                                         image=p.digest(frame),blank=p.digest(blank)))
    return dict(method=dict(windows=list(windows),radius=masks.RADIUS,contrast=p.CONTRAST,
                            backgroundTick=1,control="yz93_b"),rows=rows)


def retest(folder):
    import trails921 as trail
    archive = folder/"trail"
    prior = read(LEDGER)
    if prior["previousSha256"] != digest(trail.PREVIOUS):
        raise ValueError("双燕旧片校准与原始台账不符")
    packs = {k:pack_path(archive,k) for k in TRAIL}
    if digest(packs["sy92_b"]) != prior["packs"]["sy92_b"]:
        raise ValueError("分路原稿数据包有变")
    manifest(packs["sy921"],"sy921",digest(DIST.parent/"examples/practice/sy921.mcfx.json"))
    tracks = {k:ordered(v) for k,v in packs.items()}
    movement = compare_motion(*tracks.values())
    output = trail.scan(archive,TRAIL,tracks,dict.fromkeys(("vanilla","shader"), trail.SHOTS))
    output["changes"] = movement
    return dict(sha256=digest(LEDGER),method=prior["method"],rows=prior["rows"],retest=output)


def check_supplement(folder, records):
    """The four original/corrected side-only runs are outside the eight works' totals."""
    from hashlib import sha256

    trials = {uid: item for uid,item in records.items() if item["mode"] == "trail"}
    files = ["events.json"]
    for mode,prefix in (("vanilla",""),("shader","shader/")):
        path = prefix+"trail/profile.zip"
        files.append(path)
        with ZipFile(folder/path) as archive:
            for slot,key in zip("AB",TRAIL,strict=True):
                name = f"{slot}/side/exact/raw.json"
                raw = archive.read(name)
                uid = json.loads(raw)["plan"]["id"]
                row = trials.pop(uid, None)
                if (not row or row["camera"] != mode or row["ticks"] != 400 or row["packets"] != 8624
                        or row["label"] != f"skim93/{path}/{name}" or row["rawSha256"] != sha256(raw).hexdigest()
                        or row["deployment"]["sourceSha256"] != digest(pack_path(folder/"trail",key))):
                    raise ValueError("双燕补拍与分段时钟、数据包或原始回执不符")
    if trials:
        raise ValueError("双燕补拍有未登记的轮次")
    return {name:digest(folder/name) for name in files}


class SkimSeries(PuffSeries):
    moments = MOMENTS
    supplement = staticmethod(check_supplement)

    def live_evidence(self, folder, report):
        evidence = super().live_evidence(folder,report)
        events = read(folder/"events.json")
        tracks = {k:ordered(pack_path(folder/group,k)) for group, keys in SKIM for k in keys}
        evidence.update(motionEvents=events, response=response_pixels(folder,events,tracks),
                        calibration=retest(folder))
        return evidence

    def length(self, group):
        return 320

    def captures(self, group):
        return TICKS[group]


SERIES = SkimSeries(SKIM, (), CAPS, "skim93", "0.93.0", "docs/playback-0930.json")


def profile_plan(renderer):
    plan = dual.profile_plan(renderer, SERIES, MOMENTS)
    plan["environment"].update(MCFX_MEMORY_GUARD="1", MCFX_PHASES="1", MCFX_ISOLATED="1",
                               MCFX_CLIENT_CLOCK="1", MCFX_CLIENT_OFFLINE="0")
    # Keep the side-only calibration outside the totals for the eight works.
    import trails921
    argv = plan["jobs"][0]["argv"].copy()
    argv[argv.index("profile")+1:argv.index("--views")] = [
        f"dist/studies/skim93/trail/legacy/{key}-1.21.8.zip" for key in TRAIL]
    argv[argv.index("--views")+1] = "side"
    argv[argv.index("--ticks")+1] = ",".join(map(str,trails921.SHOTS))
    argv[argv.index("--runs")+1] = "0"
    plan["supplement"] = dict(group="trail", ids=TRAIL, images=len(TRAIL)*len(trails921.SHOTS), argv=argv)
    return plan


def report(folder=HOME):
    dual.report(folder, SERIES, baseline, MOMENTS)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--plan", choices=("vanilla", "complementary"))
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--review", nargs=2, metavar=("GROUP", "STAGE"))
    mode.add_argument("--ledger", action="store_true")
    mode.add_argument("--page", action="store_true")
    args = parser.parse_args()
    if args.plan:
        print(json.dumps(profile_plan(args.plan), ensure_ascii=False, indent=2))
    elif args.review:
        group, stage = args.review
        if group not in dict(SKIM) or stage not in ("recheck", "quiet"):
            parser.error("复测需要 leap、practice、rush 之一和 recheck 或 quiet")
        print(*review_views(HOME / group, stage, SKIM, CAPS))
    elif args.prepare:
        prepare(args.prepare)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    else:
        report()
