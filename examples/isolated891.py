"""Cross-check one member and camera at a time, on the work and member clocks."""
import argparse
from collections import defaultdict
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

_previous = sys.path[:]
try:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import phase881 as p
    import stems89 as stems
finally:
    sys.path[:] = _previous

HOME = p.ROOT / "dist/studies/flock90"
LEDGER = p.ROOT / "docs/isolation-0891.json"
PRIOR = "c99412338ae075219a915d34367e556e55a686e72e8a1501e9606527a3535a1e"
ANCHORS = (93, 135, 183, 222)
METRICS = ("gapRate", "longestPx")


def phase_plan(starts, anchors=ANCHORS, clock=p.STEADY, duration=320, cap=32):
    """Include every member of each requested phase, or omit that whole phase."""
    p.check(type(cap) is int and 1 <= cap <= 32 and type(duration) is int and duration > 2,
            "定格上限或时长无效")
    p.check(starts and anchors and all(row and len(row) == len(next(iter(starts.values())))
                                      for row in starts.values()), "成员对应表不完整")
    lags = {0}
    for row in starts.values():
        p.check(all(type(n) is int and n >= 0 for n in row), "成员偏移量无效")
        lags.update(row)
    p.check(all(type(t) is int and t > 1 for t in (*anchors, *clock))
            and len(set(anchors)) == len(anchors), "阶段时刻无效")
    ticks = {1, *clock}
    p.check(len(ticks) <= cap and max(ticks) < duration, "固定对照超出拍摄窗口")
    accepted, omitted = [], []
    for t in anchors:
        group = {t + lag for lag in lags}
        reason = "duration" if max(group) >= duration else "capacity" if len(group | ticks) > cap else ""
        if reason:
            omitted.append(dict(tick=t, reason=reason))
        else:
            accepted.append(t)
            ticks.update(group)
    return dict(start=starts, clock=list(clock), phase=accepted, omitted=omitted, ticks=sorted(ticks),
                images=len(ticks)*len(starts)*len(p.MODES)*len(p.VIEWS))


def preflight():
    p.check(p.sha(stems.LEDGER) == PRIOR, "历史结果已变化，请保留原始台账")
    previous = p.read(stems.LEDGER)
    p.check(previous["intervals"] == 255 and previous["radius"] == p.RADIUS
            and previous["threshold"] == p.CONTRAST, "采样尺度发生变化")
    plan = phase_plan(previous["offsets"])
    p.check(not plan["omitted"] and plan["images"] == 528, "未覆盖全部要求的阶段")
    return previous, plan


def check_clock(folder):
    root = folder / "phase891/server-clock"
    names = set()
    for line in (root/"SHA256SUMS").read_text().splitlines():
        digest, name = line.split("  ")
        path = root/name
        p.check(name not in names and path.resolve().is_relative_to(root.resolve()) and not path.is_symlink()
                and p.sha(path) == digest, "分段时钟封存不符")
        names.add(name)
    p.check(names == {f.relative_to(root).as_posix() for f in root.rglob("*") if f.is_file()} - {"SHA256SUMS"},
            "分段时钟清单不完整")
    log = p.read(root/"runs.json")
    pid = int(p.read(root/"jvm.json")["pid"])
    marks = defaultdict(dict)
    with (root/"mcfx-clock.tsv").open() as stream:
        p.check([next(stream).strip() for _ in range(3)] == ["clock 2", f"proc {pid} main1", "stages 1"],
                "服务端时钟格式不符")
        for line in stream:
            if "|" in line:
                label, stage, *values = line.split()
                uid, t = label.split("|")
                key = (int(t), stage)
                p.check(key not in marks[uid], "重复的服务端分段标记")
                marks[uid][key] = tuple(map(int, values))
    p.check(not log["unpaired"] and len(marks) == 24 and set(marks) == set(log["records"]),
            "实拍与服务端记录未逐轮配对")
    return (pid, marks, log["records"]), dict(sha256=p.sha(root/"SHA256SUMS"),
            ticks=9600, packets=219312, monitor=p.read(root/"monitor.json"))


def delta(a, b):
    return {k: round(b[k] - a[k], 6) for k in METRICS}


def views(frames, starts, phase):
    """Always use each layer's own clock. Never pool observations before the veto."""
    reference = stems.ORDER[0]
    rows = {}
    for key in stems.ORDER[1:]:
        for layer, lag in zip(stems.LAYERS, starts[key], strict=True):
            for view in p.VIEWS:
                def read(take, shift):
                    samples = [dict(tick=t+shift, **frames[take,layer,view,t+shift]) for t in phase]
                    p.check(all(row["sites"] == 255 for row in samples), "缺少完整可见的笔触")
                    return p.stem_summary(samples)
                a, b = read(reference, 0), read(key, lag)
                change = delta(a, b)
                rows[f"{key}/{layer}/{view}"] = dict(reference=a, candidate=b, delta=change,
                        loss=[k for k in METRICS if change[k] > 0])
    return rows


def decisions(modes):
    """A reversal or an unresolved local regression cannot support automatic adoption."""
    pending = {}
    for key in stems.ORDER[1:]:
        losses, reversals, repeats = {}, [], []
        for mode in p.MODES:
            entry = modes[mode]
            losses[mode] = {name: v["loss"] for name, v in entry["views"].items()
                            if name.startswith(key+"/") and v["loss"]}
            for layer in stems.LAYERS:
                first = entry["repeat"][key+"/"+layer]
                for metric in METRICS:
                    if first["old"][metric]*first["new"][metric] < 0:
                        repeats.append(f"{mode}/{layer}/{metric}")
        for name, row in modes["vanilla"]["views"].items():
            if not name.startswith(key+"/"):
                continue
            for metric in METRICS:
                if row["delta"][metric]*modes["shader"]["views"][name]["delta"][metric] < 0:
                    reversals.append(f"{name}/{metric}")
        pending[key] = dict(losses=losses, opposed=reversals, repeatReversals=repeats,
                            eligible=not any(losses.values()) and not reversals and not repeats)
    return pending


def analyze(folder=HOME):
    previous, plan = preflight()
    ids, tracks, starts, lines = stems.sources(folder.parent / "bloom89")
    p.check(previous["inputs"] == ids and starts == plan["start"], "复测与旧档真源、包或偏移量不符")
    clock, seal = check_clock(folder)
    seen, modes = set(), {}
    for mode in p.MODES:
        frames, bg = {}, {}

        def capture(_, view, slot, tick, pic):
            key = stems.ORDER["ABC".index(slot)]
            if tick == 1:
                bg.clear()
                bg[key,view] = np.asarray(p.rgb(BytesIO(pic)))
            else:
                for layer, sample in p.thin_frame(pic, lines[view], bg[key,view]).items():
                    frames[key,layer,view,tick] = sample

        path = folder / mode / "phase891/profile.zip"
        receipt = p.capture(path, mode, stems.ORDER, ids, tracks, plan["ticks"], seen, capture,
                            clock=clock, blank=True)
        p.check(not receipt["missing"] and receipt["runs"] == 12 and receipt["peak"] <= 488
                and receipt["frames"] == plan["images"]//2, "复测缺少画面或超出存活上限")
        baseline = previous["modes"][mode]["empty"]
        raw = stems.summarize(frames, starts, plan["ticks"])
        repeat, phase = {}, {}
        for key in stems.ORDER[1:]:
            for layer, lag in zip(stems.LAYERS, starts[key], strict=True):
                def compare(data):
                    return delta(data["instances"][stems.ORDER[0]][layer], data["instances"][key][layer])
                repeat[key+"/"+layer] = dict(old=compare(baseline), new=compare(raw))
                rows = raw["phase"].get(key+"/"+layer)
                if rows is None:
                    # Source member has no shift but still needs the exact same local anchor set.
                    p.check(lag == 0, "缺少次第成员")
                def query(take, shift):
                    return p.stem_summary([dict(tick=t+shift, view=v, **frames[take,layer,v,t+shift])
                                           for t in plan["phase"] for v in p.VIEWS])
                a, b = query(stems.ORDER[0], 0), query(key, lag)
                phase[key+"/"+layer] = dict(shift=lag, reference=a, candidate=b, delta=delta(a,b))
        modes[mode] = dict(receipt=receipt, clock=raw["clock"], instances=raw["instances"], repeat=repeat,
                           phase=phase, views=views(frames, starts, plan["phase"]))
    p.check(not clock[1] and not clock[2] and len(seen) == 24, "时钟未逐项核销")
    return dict(format="mcfx-isolation-review-v1", version="0.89.1", minecraft="1.21.8",
                previousSha256=PRIOR, plan=plan, inputs=ids, monitor=seal, modes=modes,
                decisions=decisions(modes), radius=p.RADIUS, threshold=p.CONTRAST, intervals=255)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true")
    group.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    if args.plan:
        print(json.dumps(preflight()[1]))
    else:
        report = analyze()
        if args.publish and not LEDGER.exists():
            with LEDGER.open("xb") as f:
                f.write(p.encode(report))
        if LEDGER.exists():
            p.check(LEDGER.read_bytes() == p.encode(report), "复测结果与台账不一致")
        print(json.dumps(report["decisions"]))
