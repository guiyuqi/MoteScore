"""Measure real static-guide stem coverage in the three retimed Observer captures."""
import argparse
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np

_prev = sys.path[:]
try:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import phase881 as p
    from bloom89_report import HOME, TICKS, MOMENTS, start_offsets, verify_editions
finally:
    sys.path[:] = _prev

LEDGER = p.ROOT / "docs/stems-0890.json"
ORDER = ("pf89_a", "pf89_b", "pf89_c")
LAYERS = ("stem", "mid_stem", "east_stem")


def matches(ticks, lag):
    """Only truly available pairs in the common fully written, non-fading window."""
    return [(t, t+lag) for t in ticks if 57 <= t <= 248-lag and t+lag in ticks]


def sources(folder=HOME):
    history = p.read(p.LEDGER)["inputs"][p.PUFF]
    old_path = p.ROOT / f"examples/{p.PUFF}.mcfx.json"
    old_pack = p.pack_path(folder.parent / "puff88/leap", p.PUFF)
    p.check(history == dict(source=p.sha(old_path), pack=p.sha(old_pack)), "原作已变化")
    old = p.read(old_path)
    ids = {}
    tracks = {}
    drafts = []
    for key in ORDER:
        path = p.ROOT / f"examples/{key}.mcfx.json"
        package = p.pack_path(folder / "rush", key)
        p.manifest(package, key, p.sha(path))
        ids[key] = dict(source=p.sha(path), pack=p.sha(package))
        drafts.append(p.read(path))
        tracks[key] = p.ordered(package)
    starts = start_offsets(old, drafts)
    verify_editions(p.ordered(old_pack), *(tracks[k] for k in ORDER))
    reference = p.stems(old)
    p.check(list(reference) == list(LAYERS), "弓茎标识有变")
    lines = {v:{k:p.project(x, camera) for k,x in reference.items()} for v,camera in p.CAMS.items()}
    return ids, tracks, starts, lines


def summarize(frames, starts, ticks):
    """One renderer and one measurement method. Keep each instance visible in the evidence."""
    def query(key, layers, times):
        rows = [dict(layer=l, view=v, tick=t, **frames[key,l,v,t])
                for l in layers for t in times for v in p.VIEWS]
        p.check(all(row["sites"] == 255 for row in rows), "存在裁出屏幕的采样点")
        return p.stem_summary(rows)

    phase = {}
    for key in ORDER[1:]:
        for layer, lag in zip(LAYERS, starts[key], strict=True):
            if not lag:
                continue
            pairs = matches(ticks, lag)
            item = dict(shift=lag, pairs=pairs, measured=bool(pairs))
            if pairs:
                a, b = zip(*pairs)
                item["reference"] = query(ORDER[0], [layer], a)
                item["candidate"] = query(key, [layer], b)
            phase[key+"/"+layer] = item
    return dict(clock={k:query(k, LAYERS, p.STEADY) for k in ORDER}, phase=phase,
                instances={k:{l:query(k, [l], p.STEADY) for l in LAYERS} for k in ORDER})


def analyze(folder=HOME, modes=p.MODES):
    ids, tracks, starts, lines = sources(folder)
    seen, result = set(), {}
    for mode in modes:
        data = {"empty":{}, "local":{}}
        blank = {}

        def consume(renderer, view, slot, tick, pic):
            key = ORDER["ABC".index(slot)]
            if tick == 1:
                blank.clear()
                blank[key,view] = np.asarray(p.rgb(BytesIO(pic)))
                return
            for method, bg in (("empty", blank[key,view]), ("local", None)):
                for layer, row in p.thin_frame(pic, lines[view], bg).items():
                    data[method][key,layer,view,tick] = row

        ticks = (MOMENTS if mode == "shader" else TICKS)["rush"]
        wanted = {1,*p.STEADY}
        for lag in {t for values in starts.values() for t in values if t}:
            wanted.update(t for pair in matches(ticks, lag) for t in pair)
        archive = folder / ("shader" if mode == "shader" else "") / "rush/profile.zip"
        receipt = p.capture(archive, mode, ORDER, ids, tracks, sorted(wanted), seen, consume, blank=True)
        p.check(not receipt["missing"] and receipt["peak"] <= 488, "蒲风复测缺帧或存活超限")
        result[mode] = dict(receipt=receipt, shots=sorted(wanted),
                            **{k:summarize(v, starts, ticks) for k,v in data.items()})
    return dict(format="mcfx-stem-review-v1", version="0.89.0", minecraft="1.21.8",
                inputs=ids, offsets=starts, steady=p.STEADY, radius=p.RADIUS,
                threshold=p.CONTRAST, intervals=255, modes=result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true", help="seal a new two-renderer ledger once")
    args = parser.parse_args()
    result = analyze()
    if args.publish and not LEDGER.exists():
        with LEDGER.open("xb") as f:
            f.write(p.encode(result))
    if LEDGER.exists():
        p.check(LEDGER.read_bytes() == p.encode(result), "0.89 蒲风轮廓复算不符")
    print(json.dumps({m:r["empty"]["clock"] for m,r in result["modes"].items()}))
