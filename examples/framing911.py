"""Recheck swallow framing and trails on real paired captures without unpacking the archives."""
import argparse
from pathlib import Path

import numpy as np

import occlusion901 as masks
import phase881 as p
import swallow91_report as old
from edge73_report import gallery_sha256
from swift72_report import write

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "docs/framing-0911.json"
PREVIOUS = ROOT / "docs/playback-0910.json"
HISTORY = "8de652d5949e42503d1a5f82502a7259b798471e00645cb1a585af095ce2a3f1"
MEMBERS = ("swift", "wingmate")
WINDOWS = (1, 3, 12)
METHOD = dict(masks.METHOD, windows=list(WINDOWS), members=list(MEMBERS),
              margins="all changed pixels, including glow", overlap="ambiguous / visible")


def swallows(lines):
    """Only the original pair uses this exact layer order, delay, duration and tints."""
    p.check(len(lines) == 320, "双燕时长错误")
    layers = []
    for t, commands in enumerate(lines):
        row, start = {}, 0
        for key, delay, shoulder in zip(MEMBERS, (0, 3), (b"0.99,0.98,0.88", b"1,0.8036,0.4224")):
            u = t - delay
            n = (16 if u % 3 == 2 else 14) if 3 <= u <= 296 else 0
            batch = commands[start:start+n]
            p.check(len(batch) == n and (not n or batch[0].startswith(
                b"particle minecraft:dust{color:[" + shoulder + b"],scale:")), f"第 {t} 刻成员划分有误")
            row[key] = []
            for cmd in batch:
                xyz = cmd.split()[2:5]
                p.check(len(xyz) == 3 and all(k.startswith(b"~") for k in xyz), "需要相对位置")
                point = tuple(float(k[1:] or 0) for k in xyz)
                p.check(all(np.isfinite(point)), "投影位置异常")
                row[key].append(point)
            start += n
        p.check(start == len(commands), f"第 {t} 刻有未归属发射点")
        layers.append(row)
    return layers


def margins(changed):
    """Measure all four margins, including dust edges and changed pixels outside the masks."""
    y, x = np.nonzero(changed.reshape(p.HEIGHT, p.WIDTH))
    p.check(x.size, "空场不能当作留白充足")
    return dict(left=int(x.min()), top=int(y.min()), right=int(p.WIDTH-1-x.max()),
                bottom=int(p.HEIGHT-1-y.max()))


def probe(parts, camera, tick, image, blank):
    visible = masks.lit_pixels(image, blank)
    windows = {}
    for w in WINDOWS:
        p.check(w <= tick+1 <= len(parts), "采样窗口越界")
        support = {k: masks.footprint([pt for row in parts[tick+1-w:tick+1] for pt in row[k]],
                                       camera) for k in MEMBERS}
        windows[str(w)] = masks.measure(support, visible)
    return dict(windows=windows, margin=margins(visible))


def multi(folder, group, tracks, modes, background=None, *, targets=None):
    keys = tuple(item["id"] for item in group["ids"])
    parts = {key:swallows(commands) for key, commands in tracks.items()}
    inputs = {k: {"pack": p.sha(p.pack_path(folder / group["name"], k))} for k in tracks}
    receipts, rows, targeted, seen = {}, [], [], set()
    extra = set().union(*(targets or {}).values())
    for mode, wanted in modes.items():
        archive = folder / ("shader" if mode == "shader" else "") / group["name"]
        frames = {}
        def consume(renderer, view, slot, tick, pic):
            key = keys["ABC".index(slot)]
            if background is not None:
                bucket = "shaded" if renderer == "shader" else group["folder"]
                image = folder / "gallery" / bucket / key / view / f"{tick:04}.png"
                p.check(pic == image.read_bytes(), "旧稿归档与画廊不符")
            frames[key, view, tick] = pic
        own = 1 in wanted
        receipt = p.capture(archive/"profile.zip", mode, keys, inputs, tracks, wanted,
                            seen, consume, blank=own)
        p.check(not receipt["missing"], "指定的实拍时刻不完整")
        receipts[mode] = receipt
        for key, layers in parts.items():
            for view in p.VIEWS:
                blank = frames[key,view,1] if own else background[mode,view]
                for t in wanted:
                    if t != 1:
                        focus = mode == "vanilla" and t in extra
                        if focus and t not in targets.get(view, ()):
                            continue
                        pic = frames[key,view,t]
                        dest = targeted if focus else rows
                        dest.append(dict(id=key, view=view, tick=t, mode=mode, image=p.digest(pic),
                                         blank=p.digest(blank), **probe(layers, p.CAMS[view], t, pic, blank)))
    borders = {key:{view:masks.nearest_border(layers, camera) for view,camera in p.CAMS.items()}
               for key,layers in parts.items()}
    result = dict(method=METHOD, receipts=receipts, rows=rows, borders=borders)
    if targets:
        p.check(len(targeted) == len(tracks)*sum(map(len, targets.values())), "定向复测机位缺失")
        result["targeted"] = targeted
    return result


def regressions(rows, control):
    def index(row):
        return row["mode"], row["view"], row["tick"]
    def risk(row):
        return row["windows"]["12"]["ratio"]
    before = {index(r):risk(r) for r in rows if r["id"] == control}
    return [dict(id=r["id"], mode=r["mode"], view=r["view"], tick=r["tick"],
                 original=before[index(r)], measured=risk(r)) for r in rows
            if risk(r) > before[index(r)]]


def calibrate(folder=old.HOME):
    p.check(p.sha(PREVIOUS) == HISTORY, "0.91 告警台账已变更")
    prior = p.read(PREVIOUS)
    record = folder / "gallery/report.json"
    p.check(p.sha(record) == prior["sourceSha256"]["gallery/report.json"], "0.91 实拍报告已变更")
    gallery = p.read(record)
    p.check(gallery_sha256(record.parent, gallery["groups"], gallery["shaderStills"])
            == prior["gallerySha256"], "0.91 定格摘要不符")
    leap, _, rush = gallery["groups"]
    keys = old.SWALLOW[2][1]
    refs = {k:p.ordered(p.pack_path(folder/"rush",k)) for k in keys}
    measured = masks.multi(folder, rush, refs, old.RATING, edge_ticks=old.EDGE)
    p.check(measured == prior["occlusion"], "旧稿复算与实拍记录不符")
    alerts = regressions(measured["rows"], "gy91_a")
    # There is no blank in the old shader hero set. Use the sealed control in the same
    # session, with identical camera and illumination. Do not synthesize missing frames.
    backgrounds = {}
    def background(mode, view, slot, tick, pic):
        image = record.parent / "shaded/gy91_a" / view / "0001.png"
        p.check(pic == image.read_bytes(), "旧稿光影空场与画廊不符")
        backgrounds[mode,view] = pic
    pin = {"gy91_a":{"pack": p.sha(p.pack_path(folder/"rush","gy91_a"))}}
    blank = p.capture(folder/"shader/rush/profile.zip", "shader", keys, pin, refs, [1],
                      set(), background, blank=True)
    p.check(not blank["missing"], "缺少光影参考空场")
    hero = p.pack_path(folder/"leap","swal91")
    result = multi(folder, leap, {"swal91":p.ordered(hero)},
                   {"vanilla":[1,66,90,120,153,171,192,231,252], "shader":old.MOMENTS["leap"]},
                   backgrounds)
    return dict(format="mcfx-framing-0911-v1", minecraft="1.21.8", previousSha256=HISTORY,
                swallowPack=p.sha(hero), swallow=result, shaderBackground=blank,
                gooseReceipts=measured["receipts"], lowerEdge=measured["lowerEdge"],
                gooseBorders=measured["borders"], gooseRegressions=alerts,
                trailAlerts=[r for r in alerts if r["id"] == "gy91_c"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = calibrate()
    if args.check:
        p.check(result == p.read(LEDGER), "复算记录与封存不一致")
    else:
        write(LEDGER, result)
    print("已复算双燕", len(result["swallow"]["rows"]), "份，远航余辉退步",
          len(result["trailAlerts"]), "处，归雁近景留白", [min(t["pixels"] for t in rows.values())
          for rows in result["lowerEdge"].values()])
