"""Recheck the actual two-renderer MCP jobs for 染秋 · 随枝映光."""
import argparse
from copy import deepcopy
import json
from pathlib import Path
from statistics import mean
import sys

BASE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(BASE))
from observer_grade import evaluate
from autumn80_grade import publish, page as render
from lamp81_report import HOME, digest, read, source

LEDGER = BASE / "docs/grading-0810.json"
QUERY = dict(id="qiu81_c", mode="color", scope="light", style="pool",
             guard="vanilla", background="ink", intent="contrast", span=32)
SHOTS = [95, 134, 167, 171, 195, 232]


def check(ok, text):
    if not ok:
        raise ValueError(text)


def describe(row, baseline):
    r = [v["readability"] for v in row["views"] if v["exposures"]]
    check(len(r) == 5, "五个参考机位需要全部可见")
    result = {k: round(mean(t[k] for t in r), 8) for k in ("contrast", "glare")}
    if baseline:
        result.update(cost=row["guard_settings"]["source_cost"])
    else:
        result.update(name=row["name"], cost=row["rank_cost"], delta=row["delta"],
                      vetoes=row["time_review"]["vetoes"], blocked=row["blocked"],
                      rankable=row["rankable"], recolored=row["sampling"]["output_recolored"])
    return result


def trial(root):
    # All inputs are copied from the trusted local worker. Paths and session
    # tokens never enter the portable ledger.
    request = read(root / "source-query.json")
    data = read(root / "candidates.json")
    check(request == dict(query=QUERY, choice="contrast-bold", recommended=True)
          and data["guidance"] == "review_visual_gain" and len(data["trials"]) == 6
          and all(data[k] == v for k,v in QUERY.items() if k != "span")
          and data["guard_settings"]["span"] == QUERY["span"], "MCP 调色请求或候选记录不符")
    chosen, = (i for i in data["trials"] if i["proposal"] == data["recommended"])
    check(data["guard_settings"]["tolerance"] == .01
          and data["guard_settings"]["backgrounds"] == ["ink"]
          and chosen["guard_settings"] == data["guard_settings"]
          and len(chosen["conditions"]) == 64
          and all(row["conditions"] == chosen["conditions"] for row in data["trials"]),
          "保护窗口或参考机位条件不一致")
    a = root / "original.mcfx.json"
    b = root / "candidate.mcfx.json"
    check(a.read_bytes() == source(QUERY["id"]).read_bytes()
          and data["revision"] == digest(a) and chosen["input_sha256"] == digest(b)
          and chosen["name"] == request["choice"] and chosen["rankable"] and chosen["eligible"]
          and chosen["time_review"]["safe"] and not chosen["blocked"], "测量对象或修订不符")
    source_doc = read(a)
    target = deepcopy(source_doc)
    light, = target["color_score"]["lighting"]["layers"]
    tone = light["grade"]["tone"]
    change = chosen["delta"]["lightness"]
    tone["lightness"] += change
    check(light["id"] == "pool" and read(b) == target and change > 0
          and chosen["delta"] == dict(hue=0,lightness=change,mix=1,saturation=1,warmth=0),
          "候选越过光区的调色边界")
    variants = [describe(row, False) for row in data["trials"]]
    baseline = describe(data, True)
    selected = next(row for row in variants if row["name"] == request["choice"])
    check(selected["cost"] < min([baseline["cost"]] + [row["cost"] for row in variants
          if row["name"] != request["choice"] and row["rankable"]]), "离线候选没有胜过原稿")
    return dict(query=QUERY, baseline=baseline, variants=variants, recommended=selected["name"],
                conditions=chosen["conditions"], tolerance=data["guard_settings"]["tolerance"])


def analyze(root):
    evaluation = trial(root)
    default = read(root / "automatic.json")
    base = read(root / "vanilla-plan.json")
    check(base["ticks"] == SHOTS and base["views"] == ["front", "side", "detail", "top"]
          and default["ticks"] == [169,171,173] and default["selection"] == "strongest_change"
          and default["input_sha256"] == base["input_sha256"] == [
              digest(root / (key + ".mcfx.json")) for key in ("original","candidate")]
          and base["compiler"] == "0.81.0" and base["id"] == QUERY["id"]
          and base["revision"] == base["input_sha256"][0], "定向复测计划或输入不符")
    study = dict(format="mcfx-light-a-b-a-v1", evaluation=evaluation, original=base["revision"],
                 candidate=base["input_sha256"][1], views=base["views"], shots=base["ticks"],
                 automatic={k:default[k] for k in ("selection","ticks","views")})
    archives = [root / "A.zip",root / "B.zip"]
    check(digest(archives[0]) == next(row["sha"] for row in
          read(root.parent/"gallery/report.json")["groups"][2]["ids"] if row["id"]==QUERY["id"]),
          "定向复测原稿不同于主实验")
    for mode, renderer in [("vanilla","vanilla"),("shader","complementary")]:
        plan = read(root / (renderer + "-plan.json"))
        check(plan["renderer"] == renderer and all(plan[k] == v for k,v in base.items()
              if k not in ("plan_sha256","renderer")), "两版实机复测计划不一致")
        result = evaluate(plan, archives, root / mode / "profile.zip")
        check(result == read(root/(renderer+"-result.json")) and result["recommended"] is None
              and result["summary"] and len(result["frames"]) == 24
              and (result["first"],result["recolored"],result["compared"]) == (54,1328,9138),
              "像素复算与原始 MCP 回执不符")
        study.update({k:result[k] for k in ("packs","first","recolored","compared")})
        study[mode] = {k:result[k] for k in ("frames","profile","drops","unmeasured","guidance","plan_sha256")}
        study[mode].update(result["summary"])
    check(study["vanilla"]["profile"] != study["shader"]["profile"], "两次采集必须独立")
    return study


def page(report):
    return render(report, "lamp81_grade.html")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true")
    opts = parser.parse_args()
    data = analyze(HOME / "grade")
    if opts.publish and not LEDGER.exists():
        LEDGER.write_text(json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False)+"\n", encoding="utf-8")
    check(read(LEDGER) == data, "封存的实机对照与复算不符")
    if opts.publish:
        publish(HOME / "grade", data, HOME / "gallery/grade", page)
    for mode in ("vanilla", "shader"):
        print(mode, data[mode]["contrast"], "退步项", len(data[mode]["drops"]))
