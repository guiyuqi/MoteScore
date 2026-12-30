"""Exact local colour retests for the optional Observer MCP bridge.

There is one full A/B/A exposure per lens. A single local image is never
treated as a complete observer_review or an authorisation to edit a work.
"""
from functools import cache
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

from observer_receipts import CAMERAS, COSTS, ROOT, VIEWS, check, digest, pack_meta, read


@cache
def helpers():
    sys.path[:0] = [str(ROOT / "examples"), str(ROOT / "observer-adapter")]
    try:
        import autumn80_grade
        import dispatch_table
    finally:
        del sys.path[:2]
    return autumn80_grade, dispatch_table


def verify(plan):
    views, ticks = plan["views"], plan["ticks"]
    n = plan["duration"]
    check(plan["format"] == "mcfx-grade-plan-v1" and plan["evidence"] == "grade_retest_plan"
          and plan["order"] == ["A", "B", "A"] and plan["passes"] == 3 * len(views)
          and plan["renderer"] in ("vanilla", "complementary") and plan["tail"] == 80
          and plan["lighting"] == "studio" and plan["aim"] == 3.15 and plan["deployment"] == "reload"
          and plan["policy"]["mode"] == "report_only" and 2 <= n <= 600
          and views and len(set(views)) == len(views) and all(v in VIEWS for v in views)
          and 1 <= len(ticks) <= 12 and ticks == sorted(set(ticks))
          and all(type(t) is int and 0 < t < n for t in ticks), "定向调色机位、时段或参数无效")
    packets = plan["packets"]
    delta = plan["sampling"]
    check(len(packets) == n and all(type(t) is int and 0 <= t <= 512 for t in packets)
          and sum(packets) == delta["compared"] <= 100000 and delta["output_recolored"] > 0
          and delta["identical"] is True and delta["resized"] == delta["output_resized"] == 0,
          "调色复测要求采样和尺寸完全一致且有可见颜色改动")


def build(root, compiler, plan):
    verify(plan)
    helpers()
    budget = root / "budget.json"
    budget.write_text(json.dumps(plan["policy"]), encoding="utf-8")
    ns = "fx" + plan["id"] if len(plan["id"]) <= 10 else "fxgrade"
    paths = []
    for key, text, expected in zip("AB", plan["texts"], plan["input_sha256"], strict=True):
        with TemporaryDirectory(dir=root) as temp:
            check(digest(text.encode()) == expected, "试色输入修订不同")
            src, pack = Path(temp) / "input.mcfx.json", Path(temp) / "pack"
            src.write_bytes(text.encode())
            subprocess.run([compiler, "build", src, "--namespace", ns, "--budget", budget, "--out", pack],
                           check=True, timeout=180)
            path = root / (key + ".zip")
            with ZipFile(path, "x") as z:
                for f in sorted(pack.rglob("*")):
                    if f.is_file():
                        info = ZipInfo(f.relative_to(pack).as_posix())
                        info.create_system = 3
                        z.writestr(info, f.read_bytes(), ZIP_DEFLATED)
            paths.append(path)
    inputs(paths, plan)
    return [paths[0], paths[1], paths[0]]


def inputs(paths, plan):
    grade, dispatch = helpers()
    items, commands = [], []
    for path, stamp in zip(paths, plan["input_sha256"], strict=True):
        item = dict(id=plan["id"], input_sha256=stamp, packets=plan["packets"],
                    near={k: plan["near"][k] for k in COSTS})
        row = pack_meta(path, item, plan)
        items.append(row)
        with ZipFile(path) as z:
            meta = json.loads(z.read("mcfx-manifest.json"))
            check(not meta["motion"], "调色像素复测需要固定原点")
            track = dispatch.schedule(z, row["namespace"], plan["duration"])
            check([len(x) for x in track] == plan["packets"], "逐刻预算不同")
            commands.append(track)
    diff = grade.compare_color(*commands)
    diff.pop("timeline")
    delta = plan["sampling"]
    check(diff == dict(compared=delta["compared"], recolored=delta["output_recolored"],
                       first=delta["first_output_appearance"]), "RGB 之外的发布内容或调色数量变化")
    return [*items, items[0]], commands, diff


def raw_check(data, item, plan):
    ticks = list(range(plan["duration"] + plan["tail"]))
    pkt = plan["packets"] + [0] * 80
    samples = data["samples"]
    d = data["deployment"]
    check(data["plan"]["mode"] == "exact" and data["plan"]["length"] == len(ticks)
          and data["plan"]["shots"] == plan["ticks"] and d["sourceSha256"] == d["sha256"] == item["sha256"]
          and (data["width"], data["height"], data["particles"]) == (1280, 720, "ALL")
          and [r["tick"] for r in data["fences"]] == ticks == [s["tick"] for s in samples]
          and all([r[k] for r in data["fences"]] == pkt for k in ("packets", "requested"))
          and not any(s["evicted"] for s in samples) and not samples[-1]["alive"] and not samples[-1]["pending"],
          "实收、画面条件或尾段不符")


def evaluate(plan, paths, archive):
    verify(plan)
    grade, _ = helpers()
    items, commands, diff = inputs(paths, plan)
    taken, exposures = set(), []
    with ZipFile(archive) as z:
        check(len(z.namelist()) == len(set(z.namelist())), "复测档案存在重名条目")
        report = json.loads(z.read("plan.json"))
        check(report["version"] == "1.21.8" and report["views"] == plan["views"] and not report["runs"]
              and report["length"] == plan["duration"] + 80 and report["shots"] == plan["ticks"]
              and report["lighting"] == "studio" and report["deployment"] == "reload" and report["aim"] == 3.15
              and report.get("renderer", "vanilla") == plan["renderer"]
              and [r["sha256"] for r in report["packs"]] == [r["sha256"] for r in items],
              "实测条件与审批计划不同")
        cams = {v: json.loads(z.read(f"A/{v}/exact/camera.json")) for v in plan["views"]}
        for view, cam in cams.items():
            check(tuple(cam[k] for k in ("x", "y", "z", "yaw", "pitch")) == CAMERAS[VIEWS.index(view)]
                  and cam["dimension"] == "minecraft:overworld" and cam["gamemode"] == "SPECTATOR",
                  "固定机位不符")
        masks = grade.masks(*commands, cams, plan["ticks"])
        for view in plan["views"]:
            rows = [dict(view=view, tick=t, pixels=len(masks[view, t])) for t in plan["ticks"]]
            for slot, item in zip("ABC", items, strict=True):
                key = f"{slot}/{view}/exact/"
                check(json.loads(z.read(key + "camera.json")) == cams[view], "机位漂移")
                raw = json.loads(z.read(key + "raw.json"))
                raw_check(raw, item, plan)
                run = raw["plan"]["id"]
                check(run and run not in taken, "复用或缺少采集编号")
                taken.add(run)
                for row in rows:
                    tick = row["tick"]
                    pic = z.read(key + f"{tick:04}.png")
                    row[slot] = grade.screen_sample(pic, masks[view, tick])
                    row[slot + "Sha"] = digest(pic)
            exposures.extend(rows)
    check(len(taken) == plan["passes"], "定向复测缺轮")
    usable = [r for r in exposures if r["pixels"] >= 32]
    drops = []
    for r in usable:
        for metric in ("contrast", "density"):
            x, y, z = (r[k][metric] for k in "ABC")
            change = y - (x + z) / 2
            if change < -abs(x-z):
                drops.append(dict(view=r["view"], tick=r["tick"], metric=metric, delta=change, spread=abs(x-z)))
    return dict(evidence="observer_grade_exact", plan_sha256=plan["plan_sha256"],
                revision=plan["revision"], emitters=plan["emitters"], policy=plan["policy"], id=plan["id"],
                scope="local", recommended=None, renderer=plan["renderer"], views=plan["views"],
                ticks=plan["ticks"], frames=exposures, profile=digest(archive.read_bytes()),
                input_sha256=plan["input_sha256"], packs=[r["sha256"] for r in items],
                summary=grade.summarize(usable) if usable else None,
                drops=drops, unmeasured=len(exposures)-len(usable),
                guidance="no_support" if not usable else "review_loss" if drops else "review_local",
                note="A and C are independent originals. B is the grade. No live performance or global verdict.",
                **diff)


def run(root, compiler, plan, update, capture):
    paths = build(root, compiler, plan)
    plan.pop("texts")
    sealed = json.dumps(plan, ensure_ascii=False, allow_nan=False).encode()
    (root / "plan.json").write_bytes(sealed)
    update("capturing", group="grade", completed=0, saved_plan_sha256=digest(sealed))
    folder = capture(root, "grade", paths, plan["ticks"], plan["views"], "reload", plan["renderer"])
    update("measuring", completed=plan["passes"], archives={"grade": folder.name})
    return evaluate(plan, paths[:2], folder / "profile.zip")


def recheck(root, state, result, profiles):
    data = (root / "plan.json").read_bytes()
    check(state["saved_plan_sha256"] == digest(data), "复测计划内容发生变化")
    plan = json.loads(data)
    check(state["plan_sha256"] == plan["plan_sha256"], "复测计划已变更")
    archive = profiles / state["archives"]["grade"]
    check(archive.resolve().parent == profiles.resolve(), "复测目录错误")
    actual = evaluate(plan, [root / "A.zip", root / "B.zip"], archive / "profile.zip")
    check(result == actual, "逐帧复测结果无法复算")
    return actual
