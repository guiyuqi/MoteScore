"""Compare the three impacts of 蜓戏 · 叠波 at the same phase, lens and renderer."""
import argparse
import json
from hashlib import sha256
from zipfile import ZipFile

import inspect811 as atlas
import observer_event
from frost79_report import ordered
from observer_receipts import VIEWS, check, read
from swift72_report import digest, source
from visibility831 import background

HOME = atlas.BASE / "dist/studies/rhythm841"
LEDGER = atlas.BASE / "docs/grading-0841.json"
CONTACTS = [123, 183, 225]
OFFSETS = [-6, 0, 9, 30]
SHOTS = [contact + k for contact in CONTACTS for k in OFFSETS]


def separate(track, targets):
    """Identify each occurrence by command ordinal, even at coincident positions."""
    by_tick = [sorted(i for indices in row for i in indices) for row in zip(*targets, strict=True)]
    fixed = background(track, by_tick)
    count = [sum(map(len, entry)) for entry in targets]
    check(len(count) == 3 and min(count) > 0, "三次触水均需有响应")
    return fixed, count


def preflight(root):
    event = read(root / "event-plan.json")
    check(event["contacts"] == CONTACTS and event["ticks"] == SHOTS and event["source"] == "win84_c"
          and event["event"] == "splash", "蜓戏复测触发序列或定格时段不符")
    packs = [root / f"{key}.zip" for key in "AB"]
    refs = [digest(source("win84_c")), digest(root / "candidate.mcfx.json")]
    plans = {}
    for mode, renderer in atlas.MODES:
        plan = plans[mode] = read(root / f"{renderer}-plan.json")
        observer_event.verify(plan)
        check(plan["id"] == "win84_c" and plan["duration"] == 320 and plan["ticks"] == SHOTS
              and plan["views"] == list(VIEWS) and plan["renderer"] == renderer
              and plan["input_sha256"] == refs and plan["compiler"] == "0.84.1",
              "源文件、版本或拍摄条件变化")
        for windows in plan["windows"]:
            check([win["contact"] for win in windows] == CONTACTS
                  and [win["occurrence"] for win in windows] == [1, 2, 3]
                  and all(win["offsets"] == OFFSETS and win["event"] == "splash" and win["target"] == "water"
                          for win in windows), "复测序号或水纹时刻变化")
    plain, shaded = plans["vanilla"], plans["shader"]
    check(all(plain.get(k) == shaded.get(k) for k in plain.keys() | shaded.keys()
              if k not in ("renderer", "plan_sha256")), "两套渲染计划内容不一致")
    details = event["details"]
    chosen, = [c for c in details["candidates"] if c["name"] == details["chosen"]]
    check(event["plan"] == plain["plan_sha256"] and details["windows"] == plain["windows"][0]
          and chosen["name"] != "original" and chosen["eligible"] and not chosen["blocked"]
          and chosen["budget"]["upper"] <= 488, "候选与已评估方案不同，或预算超限")
    _, layers = observer_event.inputs(packs, plain)
    tracks = [ordered(p) for p in packs]
    check(tracks[0] != tracks[1] and all(max(map(len, t)) <= 45 and sum(map(len, t)) == 9138
                                       for t in tracks), "候选未改变发射内容，或改变了原预算")
    (left, first), (right, second) = [separate(t, ids) for t, ids in zip(tracks, plain["target_ordinals"], strict=True)]
    check(left == right and first == [196] * 3 and sum(second) == sum(first), "三次触水以外的输出或总量变化")
    locked = [[(tick, t[tick][i]) for tick, row in enumerate(ids[1]) for i in row]
              for t, ids in zip(tracks, plain["target_ordinals"], strict=True)]
    check(locked[0] == locked[1], "第二次触水为受保护实例")
    return plans, tracks, layers, [first, second]


def analyze(root=HOME, dest=None):
    plans, tracks, layers, counts = preflight(root)
    data = dict(format="mcfx-event-rhythm-v1", id="win84_c", event="splash", contacts=CONTACTS,
                shots=SHOTS, views=list(VIEWS), water=counts, plan=digest(root / "event-plan.json"),
                original=digest(source("win84_c")), candidate=digest(root / "candidate.mcfx.json"),
                packets=[sum(map(len, t)) for t in tracks], peak=[max(map(len, t)) for t in tracks],
                recommended=None)
    trial = read(root / "event-plan.json")["details"]
    data.update(chosen=trial["chosen"], weights=trial["weights"],
                predictions=[{k:v for k,v in row.items() if k != "events"} for row in trial["candidates"]])
    if dest:
        dest.mkdir(exist_ok=True, parents=True)
    panels, seen, masks = {}, set(), None
    for mode, _ in atlas.MODES:
        plan = plans[mode]
        archive = root / mode / "profile.zip"
        sample = data[mode] = observer_event.evaluate(plan, [root/"A.zip", root/"B.zip"], archive)
        frames = sample["frames"]
        frames.sort(key=lambda r:(VIEWS.index(r["view"]), r["tick"]))
        check([(r["view"], r["tick"]) for r in frames] == [(v, t) for v in VIEWS for t in SHOTS],
              "有缺失或重复的机位、触点或时刻")
        with ZipFile(archive) as z:
            cameras = {v:json.loads(z.read(f"A/{v}/exact/camera.json")) for v in VIEWS}
            if masks is None:
                masks = {(v, row["tick"]): mask for v, cam in cameras.items()
                         for row, mask in observer_event.phases(plan, cam, layers)}
            for v in VIEWS:
                for slot in "ABC":
                    raw = json.loads(z.read(f"{slot}/{v}/exact/raw.json"))
                    uid = raw["plan"]["id"]
                    check(uid not in seen and max(x["alive"] for x in raw["samples"]) <= 488,
                          "复测批次重复或在场预算超限")
                    seen.add(uid)
            for r in frames:
                view, t = r["view"], r["tick"]
                support = masks[view, t]
                check(r["pixels"] == len(support) and r["mask"] == sha256(support.astype("<i8").tobytes()).hexdigest(),
                      "复测区域与事件计划不符")
                name = f"{mode}-{view}-{t}"
                pics = []
                for slot in "ABC":
                    pic = z.read(f"{slot}/{view}/exact/{t:04}.png")
                    check(r[slot+"Sha"] == sha256(pic).hexdigest(), "复测帧与回执不符")
                    pics.append(pic)
                    if dest:
                        (dest / f"{name}-{slot}.png").write_bytes(pic)
                if dest:
                    panels[name] = atlas.tile_map(support, pics)
    check(len(seen) == 24, "复测次数不符")
    data["stop"] = ("renderer_regression" if any(data[m]["drops"] for m in plans) else
                    "no_support" if any(data[m]["unmeasured"] for m in plans) else "manual_review")
    return data, panels


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--publish", action="store_true")
    mode.add_argument("--preflight", action="store_true")
    args = parser.parse_args()
    if args.preflight:
        print(preflight(HOME)[-1], "三次触水预检通过")
    else:
        gallery = HOME / "gallery" if args.publish else None
        payload, panels = analyze(dest=gallery)
        if gallery and not LEDGER.exists():
            with LEDGER.open("x", encoding="utf-8") as f:
                json.dump(payload, f, ensure_ascii=False, indent=2, allow_nan=False)
                f.write("\n")
        check(read(LEDGER) == payload, "实拍结果与存档不符")
        if gallery:
            atlas.publish(payload, panels, gallery, "蜓戏 · 叠波　三次触水复测", "rhythm841.html")
        print(payload["stop"])
        for key, _ in atlas.MODES:
            print(key, payload[key]["summary"], len(payload[key]["drops"]), "项局部退步")
