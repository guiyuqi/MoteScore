"""Replay the two observed lighting rounds for the firefly. No project writes or new game sessions."""
import argparse
import json
from zipfile import ZipFile

import numpy as np

import inspect811 as atlas
from observer_grade import inputs
from observer_iteration import next_trial
from observer_receipts import check, read

PREV = atlas.BASE / "dist/studies/ferry82/grade"
HOME = atlas.BASE / "dist/studies/adaptive821"
LEDGER = atlas.BASE / "docs/grading-0821.json"


def footprints(root, plan, mode):
    """Compare actual projected support sets. Equal pixel counts alone are insufficient."""
    _, rows, _ = inputs([root / "A.zip", root / "B.zip"], plan)
    with ZipFile(root / mode / "profile.zip") as z:
        cameras = {v: json.loads(z.read(f"A/{v}/exact/camera.json")) for v in plan["views"]}
    return atlas.masks(*rows, cameras, plan["ticks"])


def iteration(original, baseline, updated, actual):
    """Recalculate the recorded decision without advancing either project or clock."""
    plan = updated[0]
    start = min(p["cycle"]["started"] for p in updated)
    initial, next_step = next_trial(original, baseline, dict(strategy="balanced", seconds=7200), start)
    check(next_step is not None, "上一轮未生成可复测的局部修正")
    request, cycle = next_step
    final, further = next_trial(updated, actual, {}, start)
    check(plan["compiler"] == "0.82.1" and plan["id"] == "den82_c"
          and final["strategy"] == initial["strategy"] == "balanced"
          and initial["holdout"] == final["holdout"] and final["holdout"] in plan["ticks"]
          and not set(initial["correction_ticks"]).intersection(final["holdout_ticks"]),
          "独立抽检刻或跨渲染器策略已改变")
    for p, prior in zip(updated, original, strict=True):
        check(all(p[k] == prior[k] for k in ("id", "views", "ticks", "policy", "revision", "emitters",
                                             "packets", "renderer", "duration", "order", "tail"))
              and prior["compiler"] == "0.82.0" and p["compiler"] == plan["compiler"]
              and p["input_sha256"][0] == prior["input_sha256"][0]
              and p["input_sha256"][1] != prior["input_sha256"][1]
              and p["sampling"]["compared"] == 9138 and max(p["packets"]) == 45
              and p["adjustment"]["protected"] == request["repair"]["ticks"]
              and all(p["cycle"][k] == v for k, v in cycle.items() if k != "started"),
              "复测条件、预算或上一轮回执发生变化")
    return dict(format="mcfx-visual-retest-v1", id=plan["id"], shots=plan["ticks"], views=plan["views"],
                original=plan["input_sha256"][0], first=original[0]["input_sha256"][1],
                candidate=plan["input_sha256"][1], corrected=initial["correction_ticks"],
                adjustment=plan["adjustment"], strategy=final["strategy"], holdout=final["holdout"],
                holdout_ticks=final["holdout_ticks"], holdout_views=final["holdout_views"],
                measured=[initial["training_loss"], final["training_loss"]],
                by_renderer=[initial["by_renderer"], final["by_renderer"]],
                stop=final.get("stop"), next_available=further is not None, recommended=None,
                sampling=plan["sampling"])


def analyze(before=PREV, after=HOME, dest=None):
    original, baseline = atlas.measurement(before)
    updated, actual = atlas.measurement(after)
    record = iteration(original, baseline, updated, actual)
    prior = read(atlas.BASE / "docs/grading-0820.json")
    check(record["original"] == prior["original"] and record["first"] == prior["candidate"]
          and record["holdout"] == prior["holdout"], "原稿、首轮候选或独立抽检与封存不符")
    panels = {}
    if dest:
        dest.mkdir(parents=True, exist_ok=True)
    for (mode, _), first, a, p, b in zip(atlas.MODES, original, baseline, updated, actual, strict=True):
        check(a["profile"] == prior[mode]["profile"] and a["frames"] == prior[mode]["frames"]
              and b["packs"] == actual[0]["packs"], "两次复测的原始证据不匹配")
        old, new = footprints(before, first, mode), footprints(after, p, mode)
        changed = [dict(view=v, tick=t, previous=len(old[v,t]), current=len(new[v,t]))
                   for v,t in old if not np.array_equal(old[v,t], new[v,t])]
        panels.update(atlas.extract(after, p, b, mode, dest))
        record[mode] = {k:b[k] for k in ("plan_sha256", "profile", "frames", "summary", "guidance",
                                         "drops", "packs", "unmeasured")}
        record[mode].update(previous=a["profile"], prior_summary=a["summary"], prior_drops=a["drops"],
                            changed_support=changed)
    return record, panels


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    folder = HOME / "gallery" if args.publish else None
    report, panels = analyze(dest=folder)
    if folder and not LEDGER.exists():
        with LEDGER.open("x", encoding="utf-8") as f:
            json.dump(report, f, ensure_ascii=False, indent=2, allow_nan=False)
            f.write("\n")
    atlas.check(read(LEDGER) == report, "封存的二次复测与实拍复算不一致")
    if folder:
        name = "枫灯 · 映夜　双环境复测"
        if any(report[m]["changed_support"] for m, _ in atlas.MODES):
            name += "（部分投影区域已改变）"
        atlas.publish(report, panels, folder, name)
    print("training", report["measured"], "holdout", report["holdout"], "stop", report["stop"],
          "would continue", report["next_available"])
    for m, _ in atlas.MODES:
        print(m, "changed_support", len(report[m]["changed_support"]),
              "prior drops", len(report[m]["prior_drops"]), "current", len(report[m]["drops"]))
