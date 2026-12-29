"""Reproduce the two 0.75 films, four-angle shots, and paired tail study."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from zipfile import ZipFile
from pathlib import Path
from choreo_report import DIST, KITE, ROOT, pack_path, scheduled_particles
from edge73_report import manifest
import leap74_report as common
from leap_pixels import SHOTS, TAILS, attention
from swift72_report import digest, read, source, write
import incidents

HOME = DIST/"studies/kite75"
FINS = KITE[2][1]
CAPS = dict(kite75=(51, 9138, 488), silk75=(12, 2022, 114),
            **{n: (12, 948, 54) for n in KITE[1][1]},
            **{n: (42, 4546, 248) for n in FINS})
SERIES = common.Series(KITE, FINS, CAPS, "kite75", "0.75.0", "docs/playback-0750.json")


def baseline(folder, fish, commands):
    base = folder.parent/"leap74/rush"
    pack = pack_path(base, "fish_c")
    project = source("fish_c")
    previous = read(project)
    plan = read(base/"plan.json")
    original, = (p for p in plan["packs"] if p["id"] == "fish_c")
    item, = (p for p in fish["ids"] if p["id"] == FINS[0])
    manifest(pack, "fish_c", digest(project))
    if (digest(pack) != original["sha256"] or plan["shots"] != SHOTS or
            scheduled_particles(base, dict(id="fish_c", packets=item["packets"])) != commands[FINS[0]]):
        raise ValueError("智能补笔基准必须逐刻复现原版点睛")
    for name, mode in zip(FINS, (None, "balanced", "contour"), strict=True):
        current = read(source(name))
        if mode:
            for layer in current["emitters"]:
                if layer["id"] in TAILS:
                    screen = layer["cadence"]["screen"]
                    if screen.pop("continuity") != mode or screen.pop("max_break_px", 120) != 120:
                        raise ValueError("未使用预先指定的连续性目标")
        if dict(previous, id=name, label=current["label"]) != current:
            raise ValueError(f"{name} 改动了两根尾线调度以外的参数")
    return {FINS[0]: dict(id="fish_c", source=digest(project), sha256=original["sha256"],
                          costs=original["costs"], shots=plan["shots"])}


def checkpoints(pixels):
    """Evaluate the two preregistered exposures without selecting the best take."""
    frames = pixels["frames"]
    pixels["near258"] = attention(frames, 258, FINS)
    fast = pixels["method"]["fast"]
    for name in FINS:
        rows = [r for r in frames if r["id"] == name and r["view"] == "detail" and r["tick"] in fast]
        if len(rows) != 3*len(fast):
            raise ValueError("近景快段缺少轮次")
        count = sum(row["arcs"]["tail_high"]["missing"] == 255 for row in rows)
        stats = pixels["fast"][name]
        stats["vanished"] = count
        stats["critical"] = {str(t): max(row["arcs"]["tail_high"]["longestPx"]
                                            for row in rows if row["tick"] == t) for t in (250, 258)}
        print(name, "近景上尾", stats["critical"], "整段消失", count)


def incident_windows(folder=HOME):
    """Regenerate the same numerical windows as a background Observer job."""
    result = []
    order = dict(KITE)
    runs = read(folder/"gaps.json")["runs"]
    for r in runs:
        expected = Counter(("receive", x["tick"]) for x in r["stalls"])
        expected.update(("frame", x["tick"]) for x in r["clientFrames"]["incidents"])
        if not expected:
            continue
        group, stage, key = r["group"], r["test"], r["id"]
        if stage not in {"profile", "recheck", "quiet", "client"} or r["view"] not in common.VIEWS:
            raise ValueError("未知的实机轮次")
        slot = "ABC"[order[group].index(key)]
        path = f"{slot}/{r['view']}/live-{r['trial']}/raw.json"
        with ZipFile(folder/group/(stage+".zip")) as capture:
            raw = capture.read(path)
        data = json.loads(raw)
        window = incidents.extract(data, data["plan"]["mode"])
        if not window or Counter((x["kind"], x["tick"]) for x in window["events"]) != expected:
            raise ValueError(f"异常窗口与播放记录不一致 {group}/{stage}/{path}")
        result.append(dict(group=group, test=stage, id=key, view=r["view"], trial=r["trial"],
                           raw=sha256(raw).hexdigest(), path=path, **window))
    write(folder/"incidents.json", dict(schema=1, liveRuns=len(runs), windows=result))


def entries(folder=HOME):
    yield from common.entries(folder, SERIES)


def archive_text(path):
    return common.archive_text(path, SERIES)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--prepare", type=Path)
    group.add_argument("--page", action="store_true")
    group.add_argument("--ledger", action="store_true")
    group.add_argument("--archive", action="store_true")
    args = parser.parse_args()
    if args.prepare:
        common.prepare(args.prepare, HOME, SERIES)
    elif args.page:
        common.page(HOME, SERIES)
    elif args.ledger:
        common.ledger(HOME, SERIES)
    else:
        common.report(HOME, SERIES, baseline, checkpoints)
        incident_windows()
        if args.archive:
            common.archive(HOME, SERIES)


if __name__ == "__main__":
    main()
