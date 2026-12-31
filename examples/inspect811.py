"""Rebuild the local A/B/A picture atlas from sealed, independent Observer jobs."""
from collections import Counter
from hashlib import sha256
from io import BytesIO
import argparse
import json
from pathlib import Path
import sys
from zipfile import ZipFile

import numpy as np
from PIL import Image

BASE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(BASE))
from observer_grade import evaluate, inputs
from observer_iteration import next_trial
from observer_receipts import check, read
from autumn80_grade import CONTRAST, HEIGHT, WIDTH, POINTS, lab, masks

PREV = BASE / "dist/studies/lamp81/grade"
HOME = BASE / "dist/studies/inspect811"
LEDGER = BASE / "docs/grading-0811.json"
MODES = (("vanilla", "vanilla"), ("shader", "complementary"))
CELL = 24


def samples(pic, indexes):
    """Per-pixel channel values in the same mask as screen_sample()."""
    y, x = np.divmod(indexes, WIDTH)
    with Image.open(BytesIO(pic)) as im:
        check(im.size == (WIDTH, HEIGHT), "复测分辨率变化")
        rgb = np.asarray(im.convert("RGB"))
    fg = rgb[y, x]
    bg = np.median([rgb[y+v, x+u] for u, v in POINTS], axis=0)
    return np.array([np.linalg.norm(lab(fg) - lab(bg), axis=1),
                     np.max(np.abs(fg - bg), axis=1) > CONTRAST])


def classify(a, b, c):
    change = b - (a + c) / 2
    spread = abs(a - c)
    return 1 if change > spread else -1 if change < -spread else 0


def tile_map(indexes, pics):
    """Return sparse cells and two signed changes. Suppress small or globally unsupported cells."""
    if not len(indexes):
        return []
    y, x = np.divmod(indexes, WIDTH)
    stride = (WIDTH + CELL - 1) // CELL
    ids = y // CELL * stride + x // CELL
    values = np.array([samples(pic, indexes) for pic in pics])
    rows = []
    for label in np.unique(ids):
        chosen = ids == label
        n = int(chosen.sum())
        rating = [None, None]
        if n >= 16 and len(indexes) >= 32:
            rating = [classify(*v) for v in values[:, :, chosen].mean(axis=2).T]
        rows.append([int(label % stride), int(label // stride), n, *rating])
    return rows


def extract(root, plan, result, mode, dest):
    _, rows, _ = inputs([root / "A.zip", root / "B.zip"], plan)
    panels = {}
    with ZipFile(root / mode / "profile.zip") as z:
        cams = {view:json.loads(z.read(f"A/{view}/exact/camera.json")) for view in plan["views"]}
        mask = masks(*rows, cams, plan["ticks"])
        for row in result["frames"]:
            view, t = row["view"], row["tick"]
            name = f"{mode}-{view}-{t}"
            pixels = mask[view, t]
            check(len(pixels) == row["pixels"], "复测区域变化")
            pics = []
            for slot in "ABC":
                data = z.read(f"{slot}/{view}/exact/{t:04}.png")
                check(sha256(data).hexdigest() == row[slot+"Sha"], "原始照片已变更")
                if dest:
                    (dest / f"{name}-{slot}.png").write_bytes(data)
                pics.append(data)
            panels[name] = tile_map(pixels, pics)
    return panels


def measurement(root):
    plans, jobs = [], []
    for label, renderer in MODES:
        plan = read(root / (renderer + "-plan.json"))
        check(plan["renderer"] == renderer, "渲染器不同")
        observed = evaluate(plan, [root/"A.zip", root/"B.zip"], root/label/"profile.zip")
        check(observed == read(root/(renderer+"-result.json")) and observed["recommended"] is None,
              "实拍复算与 MCP 回执不符")
        plans.append(plan)
        jobs.append(observed)
    return plans, jobs


def analyze(before=PREV, after=HOME, dest=None):
    original, baseline = measurement(before)
    updated, actual = measurement(after)
    start = min(p["cycle"]["started"] for p in updated)
    initial, (request, cycle) = next_trial(original, baseline, {}, start)
    # Replay the actual default policy at the recorded epoch. Wall time since archival
    # must not retroactively change the decision into a timeout.
    final, more = next_trial(updated, actual, {}, start)
    check(not more and final["stop"] == "no_progress", "复测退步后应停止")
    plan = updated[0]
    record = dict(format="mcfx-visual-retest-v1", id=plan["id"], shots=plan["ticks"],
                  views=plan["views"], original=plan["input_sha256"][0],
                  first=original[0]["input_sha256"][1], candidate=plan["input_sha256"][1],
                  corrected=initial["correction_ticks"], adjustment=plan["adjustment"],
                  measured=[initial["training_loss"], final["training_loss"]],
                  stop=final["stop"], recommended=None, sampling=plan["sampling"])
    panels = {}
    if dest:
        dest.mkdir(parents=True, exist_ok=True)
    for i, (label, _) in enumerate(MODES):
        prev, p = original[i], updated[i]
        a, b = baseline[i], actual[i]
        check(all(p[k] == prev[k] for k in ("id", "views", "ticks", "packets", "policy", "revision", "emitters"))
              and p["input_sha256"][0] == prev["input_sha256"][0] and p["input_sha256"][1] != prev["input_sha256"][1]
              and p["adjustment"]["protected"] == request["repair"]["ticks"]
              and all(p["cycle"][k] == v for k, v in cycle.items() if k != "started")
              and all((x["tick"], x["view"], x["pixels"]) == (y["tick"], y["view"], y["pixels"])
                      for x, y in zip(a["frames"], b["frames"], strict=True)), "不可直接对比两轮计划")
        panels.update(extract(after, p, b, label, dest))
        record[label] = {k:b[k] for k in ("plan_sha256", "profile", "frames", "summary", "guidance",
                                             "drops", "packs", "unmeasured")}
        record[label].update(previous=a["profile"], prior_summary=a["summary"], prior_drops=a["drops"])
    return record, panels


def publish(record, panels, dest, title="染秋 · 逐处复测", name="inspect811.html"):
    data = json.dumps(dict(report=record, cells=panels, unit=CELL, title=title), ensure_ascii=False,
                      separators=(",", ":"), allow_nan=False).replace("<", "\\u003c")
    html = Path(__file__).with_name(name).read_text(encoding="utf-8")
    check(html.count("__EXPOSURES__") == 1, "复测页面模板不符")
    (dest/"index.html").write_text(html.replace("__EXPOSURES__", data), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    folder = HOME / "gallery" if args.publish else None
    report, panels = analyze(dest=folder)
    if args.publish and not LEDGER.exists():
        LEDGER.write_text(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False)+"\n", encoding="utf-8")
    check(read(LEDGER) == report, "封存的调色复测与原始实拍不符")
    if folder:
        publish(report, panels, folder)
    print(report["measured"], report["stop"], "frames", len(panels))
    for mode, _ in MODES:
        print(mode, report[mode]["summary"], "previous", len(report[mode]["prior_drops"]),
              "drops", len(report[mode]["drops"]), Counter(x["metric"] for x in report[mode]["drops"]))
