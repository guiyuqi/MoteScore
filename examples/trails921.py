"""Attribute side-view overlap to disjoint current/trail supports on one photographed frame."""
import argparse
from pathlib import Path
import numpy as np

import framing911 as pair
import occlusion901 as masks
import phase881 as p
import wing92_report as old
from swift72_report import write

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = ROOT / "docs/playback-0920.json"
HISTORY = "72156b39b99630847174bde375f5625b19196860d31ac4809ae7ebb0402667c8"
LEDGER = ROOT / "docs/trails-0921.json"
CATEGORIES = ("bothRecent", "coolRecent", "warmRecent", "bothOlder")
METHOD = dict(pair.METHOD, windows=[3,12], view="side", categories=list(CATEGORIES),
              denominator="visible union at 12 ticks", older="12-tick support minus 3-tick support")
SHOTS = sorted(set(old.RATING["vanilla"]).union(old.TARGETS["side"]))


def partition(recent, full, visible):
    """A bright shared pixel belongs to one bin even if both recent and older centres cover it."""
    short = masks.measure(recent, visible)
    long = masks.measure(full, visible)
    cool, warm = pair.MEMBERS
    for k in pair.MEMBERS:
        p.check(np.isin(recent[k], full[k]).all(), "最近 3 刻未包含在 12 刻投影内")
    shared = np.intersect1d(full[cool], full[warm], assume_unique=True)
    lit = shared[visible[shared]]
    bins = 3 - 2*np.isin(lit, recent[cool]).astype(int) - np.isin(lit, recent[warm])
    counts = dict(zip(CATEGORIES, np.bincount(bins, minlength=4).tolist(), strict=True))
    p.check(sum(counts.values()) == long["ambiguous"] and counts["bothRecent"] == short["ambiguous"],
            "分区计数与双窗交集不符")
    return dict(visible=long["visible"], recentVisible=short["visible"], counts=counts,
                longRatio=long["ratio"], shortRatio=short["ratio"],
                shares={k:round(n/long["visible"],6) for k,n in counts.items()})


def probe(parts, tick, photo, blank):
    p.check(11 <= tick < len(parts), "侧面采样窗口越界")
    def support(w):
        return {k:masks.footprint([pt for row in parts[tick+1-w:tick+1] for pt in row[k]],
                                  p.CAMS["side"]) for k in pair.MEMBERS}
    return dict(tick=tick, image=p.digest(photo), blank=p.digest(blank),
                **partition(support(3), support(12), masks.lit_pixels(photo, blank)))


def scan(root, keys, tracks, modes, *, legacy=False):
    inputs = {k:{"pack":p.sha(p.pack_path(root,k))} for k in keys}
    layers = {k:pair.swallows(t) for k,t in tracks.items()}
    rows, receipts, seen = [], {}, set()
    for mode, ticks in modes.items():
        where = root.parent / ("shader" if mode == "shader" else "") / root.name
        frames = {}
        def consume(renderer, view, slot, tick, photo):
            if view == "side":
                frames[keys["ABC".index(slot)], tick] = photo
        views = p.VIEWS if legacy else ("side",)
        if not legacy:
            plan = p.read(where/"plan.json")
            p.check(plan["runs"] == 0 and plan["shots"] == ticks, "双燕专项计划变更")
        receipt = p.capture(where/"profile.zip", mode, keys, inputs, tracks, ticks, seen, consume,
                            blank=True, views=views)
        p.check(not receipt["missing"], "侧面定格缺失")
        receipts[mode] = receipt
        for key in keys:
            for t in ticks:
                if t != 1:
                    rows.append(dict(id=key, mode=mode, **probe(layers[key], t, frames[key,t], frames[key,1])))
    return dict(receipts=receipts, rows=rows, packs={k:info["pack"] for k,info in inputs.items()})


def calibrate(folder=old.HOME):
    p.check(p.sha(PREVIOUS)==HISTORY, "0.92 旧台账有变")
    prior = p.read(PREVIOUS)["framing"]
    originals = {(r["mode"],r["id"],r["tick"]):r for r in prior["rows"]+prior["targeted"]
                 if r["view"] == "side"}
    root = folder/"rush"
    keys = old.WING[2][1]
    tracks = {k:p.ordered(p.pack_path(root,k)) for k in keys}
    result = scan(root, keys, tracks, dict(old.RATING, vanilla=SHOTS), legacy=True)
    for mode,receipt in result["receipts"].items():
        p.check(receipt["sha256"]==prior["receipts"][mode]["sha256"], "原版定格归档与摘要不符")
    p.check(len(result["rows"])==len(originals)==54, "双燕侧面样本不足")
    for r in result["rows"]:
        sample = originals.pop((r["mode"],r["id"],r["tick"]))
        a, b = (sample["windows"][str(w)] for w in (3,12))
        p.check((r["image"],r["blank"],r["recentVisible"],r["visible"],r["longRatio"],r["shortRatio"],
                 r["counts"]["bothRecent"],sum(r["counts"].values())) ==
                (sample["image"],sample["blank"],a["visible"],b["visible"],b["ratio"],a["ratio"],
                 a["ambiguous"],b["ambiguous"]), "照片、空场、可见面积或混叠计数不符")
    return dict(format="mcfx-trails-0921-v1", minecraft="1.21.8", previousSha256=HISTORY,
                method=METHOD, **result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = calibrate()
    if args.check:
        p.check(result == p.read(LEDGER), "复算与 0.92.1 校准记录不符")
    else:
        write(LEDGER, result)
    print("已复核", len(result["rows"]), "张双燕侧面定格")
    for r in result["rows"]:
        if (r["id"],r["tick"]) in (("sy92_b",33),("sy92_c",171)):
            print(r["id"],r["mode"],r["tick"],list(r["counts"].values()),r["visible"])
