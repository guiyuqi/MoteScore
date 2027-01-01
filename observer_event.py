"""Event-relative A/B/A Observer receipts.

The two edits may hit at different moments and emit different numbers of
particles. Bind the contact clocks and the ordinal of every response command
to the compiler plan. Only compare offsets present in both edits. Re-open
the actual three passes on each review, even in a new read-only session.
"""
from collections import Counter
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

from observer_grade import helpers, raw_check
from observer_receipts import CAMERAS, VIEWS, check, digest, pack_meta


def fingerprint(plan):
    """The compiler emits a sorted map without the embedded source texts."""
    body = {k: v for k, v in plan.items() if k not in ("texts", "plan_sha256")}
    return digest(json.dumps(body, ensure_ascii=False, sort_keys=True,
                             allow_nan=False, separators=(",", ":")).encode())


def sequence(plan):
    return plan["format"] == "mcfx-event-plan-v2"


def grouped(plan, field):
    """v1 has exactly one contact. v2 has a list per version."""
    return plan[field] if sequence(plan) else [[item] for item in plan[field]]


def verify(plan):
    n, ticks, views = plan["duration"], plan["ticks"], plan["views"]
    check(plan["format"] in ("mcfx-event-plan-v1", "mcfx-event-plan-v2") and plan["evidence"] == "event_retest_plan"
          and plan["order"] == ["A", "B", "A"] and plan["passes"] == 3 * len(views)
          and plan["renderer"] in ("vanilla", "complementary") and plan["tail"] == 80
          and plan["lighting"] == "studio" and plan["aim"] == 3.15 and plan["deployment"] == "reload"
          and plan["policy"]["mode"] == "report_only" and type(n) is int and 2 <= n <= 600
          and type(views) is list and views and len(set(views)) == len(views) and all(v in VIEWS for v in views)
          and 1 <= len(ticks) <= 12 and ticks == sorted(set(ticks))
          and all(type(t) is int and 0 < t < n for t in ticks)
          and plan["scope"] == "local" and plan["recommended"] is None,
          "事件复测机位、时间或采集条件不符")
    check(len(plan["windows"]) == len(plan["packets"]) == len(plan["target_ordinals"]) ==
          len(plan["input_sha256"]) == 2 and plan["revision"] == plan["input_sha256"][0]
          and all(re.fullmatch(r"[a-f0-9]{64}", k) for k in plan["input_sha256"]),
          "缺少原稿或候选的完整事件计划")
    windows, groups = grouped(plan, "windows"), grouped(plan, "target_ordinals")
    check(all(type(a) is list and len(a) == len(windows[0]) for a in [*windows, *groups])
          and (2 if sequence(plan) else 1) <= len(windows[0]) <= 12, "两版触发序列长度不同")
    check(ticks == sorted({t for row in windows for win in row for t in win["ticks"]}),
          "触发序列与采集刻不符")
    for a, b in zip(*windows, strict=True):
        # 0.83.1 archives predate stable keys. A deleted contact cannot be
        # replaced by a different splash with the same ordinal.
        check((not sequence(plan) and plan["compiler"] == "0.83.1" and "key" not in a and "key" not in b)
              or (isinstance(a.get("key"), str) and a["key"] and a["key"] == b.get("key")),
              "触发实例标识变化")
        shared = set(a["offsets"]).intersection(b["offsets"])
        check(a["event"] == b["event"] == windows[0][0]["event"] and a["target"] == b["target"]
              and plan["emitters"] == [a["target"]]
              and a["occurrence"] == b["occurrence"] and a["occurrence"] >= 1
              and sorted(a["offsets"] + a["omitted"]) == sorted(b["offsets"] + b["omitted"])
              and shared and (not sequence(plan) or max(shared) >= 0),
              "两版需要同一事件和对应的相对阶段")
    for row, packets, owners in zip(windows, plan["packets"], groups, strict=True):
        if sequence(plan):
            numbers = [w["occurrence"] for w in row]
            contacts = [w["contact"] for w in row]
            check(numbers == sorted(set(numbers)) and contacts == sorted(set(contacts))
                  and len({w["key"] for w in row}) == len(row),
                  "序列标识冲突或次序有误")
        check(len(packets) == n and all(type(x) is int and 0 <= x <= 512 for x in packets)
              and sum(packets) <= 100000, "事件逐刻粒子数不符")
        taken = set()
        for win, targets in zip(row, owners, strict=True):
            offsets, omitted = win["offsets"], win["omitted"]
            contact = win["contact"]
            check(type(contact) is int and 0 <= contact < n and type(win["start"]) is int and 0 <= win["start"] < n
                  and type(win["occurrence"]) is int and 1 <= len(offsets) + len(omitted) <= 12
                  and all(type(i) is int and abs(i) <= 71999 for i in offsets + omitted)
                  and offsets == sorted(set(offsets)) and omitted == sorted(set(omitted))
                  and all(not 0 < contact + i < n for i in omitted)
                  and win["ticks"] == [contact + i for i in offsets], "触发刻、偏移和拍摄刻不一致")
            check(len(targets) == n
                  and all(ids == sorted(set(ids)) and all(type(i) is int and 0 <= i < count for i in ids)
                          for count, ids in zip(packets, targets, strict=True)), "事件目标下标不符")
            for tick, ids in enumerate(targets):
                check(taken.isdisjoint((tick, i) for i in ids), "同一发射行属于多个触点")
                taken.update((tick, i) for i in ids)
    check(plan["plan_sha256"] == fingerprint(plan), "事件复测计划内容变化")


def build(root, compiler, plan):
    verify(plan)
    budget = root / "budget.json"
    budget.write_text(json.dumps(plan["policy"]), encoding="utf-8")
    ns = "fx" + plan["id"] if len(plan["id"]) <= 10 else "fxevent"
    paths = []
    for key, text, expected in zip("AB", plan["texts"], plan["input_sha256"], strict=True):
        check(digest(text.encode()) == expected, "事件源文件修订不同")
        with TemporaryDirectory(dir=root) as tmp:
            source, output = Path(tmp) / "input.mcfx.json", Path(tmp) / "pack"
            source.write_bytes(text.encode())
            subprocess.run([compiler, "build", source, "--namespace", ns, "--budget", budget, "--out", output],
                           check=True, timeout=180)
            path = root / (key + ".zip")
            with ZipFile(path, "x") as z:
                for f in sorted(output.rglob("*")):
                    if f.is_file():
                        entry = ZipInfo(f.relative_to(output).as_posix())
                        entry.create_system = 3
                        z.writestr(entry, f.read_bytes(), ZIP_DEFLATED)
            paths.append(path)
    # Validate supported pack layout and projection inputs before entering the lab.
    inputs(paths, plan)
    return [*paths, paths[0]]


def inputs(paths, plan):
    grade, dispatch = helpers()
    items, layers = [], []
    for path, sha, packets, targets in zip(paths, plan["input_sha256"], plan["packets"],
                                            grouped(plan, "target_ordinals"), strict=True):
        near = dict(peak_sites=max(packets), peak_requested=max(packets),
                    requested_particles=sum(packets), particle_commands=sum(packets))
        info = pack_meta(path, dict(id=plan["id"], input_sha256=sha, packets=packets, near=near), plan)
        items.append(info)
        with ZipFile(path) as z:
            check(not json.loads(z.read("mcfx-manifest.json"))["motion"], "事件复测需要固定播放原点")
            track = dispatch.schedule(z, info["namespace"], plan["duration"])
        check(list(map(len, track)) == packets, "事件逐刻预算不同")
        # Ordinals retain multiplicity even when a background grain and an
        # event grain occupy the same position with precisely the same RGB.
        owner = {(tick, i): contact for contact, events in enumerate(targets)
                 for tick, ids in enumerate(events) for i in ids}
        parts = [Counter() for _ in range(len(targets) + 1)]
        for t, row in enumerate(track):
            for i, command in enumerate(row):
                check(command.startswith(b"particle minecraft:dust{"), "仅支持静止单点彩尘")
                if command.endswith(b" force"):
                    command = command[:-6] + b" normal"
                parts[owner.get((t, i), -1)][t, command] += 1
        # Parse once. For a selected ring all of its siblings remain
        # neighbours, including other rings on this very same emitter.
        positions = [grade.emissions(part)[0] for part in parts]
        clocks = []
        for i, points in enumerate(positions[:-1]):
            other = {}
            for j, neighbours in enumerate(positions):
                if i != j:
                    for t, xyz in neighbours.items():
                        other.setdefault(t, []).extend(xyz)
            clocks.append((other, points))
        layers.append(clocks if sequence(plan) else clocks[0])
    return [*items, items[0]], layers


def phases(plan, camera, layers):
    """A common support mask excludes either edit's projected neighbours."""
    if sequence(plan):
        for windows, clocks in zip(zip(*plan["windows"], strict=True), zip(*layers, strict=True), strict=True):
            for row, area in phases(dict(plan, format="mcfx-event-plan-v1", windows=windows), camera, clocks):
                yield dict(row, occurrence=windows[0]["occurrence"], key=windows[0]["key"]), area
        return
    grade, _ = helpers()
    import numpy as np

    def region(points, tick):
        xyz = [p for t in range(tick - grade.MEMORY + 1, tick + 1) for p in points.get(t, ())]
        y, x = grade.pixels(grade.project(xyz, camera) if xyz else [])
        return y * grade.WIDTH + x

    a, b = plan["windows"]
    for offset in sorted(set(a["offsets"]).intersection(b["offsets"])):
        ticks = [win["contact"] + offset for win in (a, b)]
        background, support = [], []
        for win, tick, (other, event) in zip((a, b), ticks, layers, strict=True):
            # Pre-contact stills probe the later impact area as a negative
            # control. Exclude neighbours visible at the captured tick, not
            # future neighbours present only once the impact has occurred.
            key = max(win["start"], tick) if offset < 0 else tick
            support.append(region(event, key))
            background.append(region(other, tick))
        area = np.setdiff1d(np.union1d(*support), np.union1d(*background), assume_unique=True)
        check(len(area) <= 150000, "局部测量范围过大，请缩小响应图案")
        yield dict(offset=offset, tick=ticks[0], candidate_tick=ticks[1], pixels=len(area),
                   mask=digest(area.astype("<i8").tobytes()), control=offset < 0), area


def exposure(z, slot, view, cam, plan, item, taken, rows):
    from PIL import Image
    grade, _ = helpers()
    prefix = f"{slot}/{view}/exact/"
    check(json.loads(z.read(prefix + "camera.json")) == cam, "机位漂移")
    raw = json.loads(z.read(prefix + "raw.json"))
    raw_check(raw, item, dict(plan, packets=item["packets"]))
    check(not raw["serverProbe"]["dropped"], "事件复测服务端时钟丢失")
    run = raw["plan"]["id"]
    check(run and run not in taken, "采集编号重复或缺失")
    taken.add(run)
    planned = {prefix + f"{t:04}.png" for t in plan["ticks"]}
    check(planned == {n for n in z.namelist() if n.startswith(prefix) and n.endswith(".png")},
          "定格总数或时间点不符")
    # One still may be both the first ring's tail and the next ring's
    # onset. Evaluate every mask, but read and hash each exposure just once.
    selected = {}
    for row, area in rows:
        selected.setdefault(row["candidate_tick" if slot == "B" else "tick"], []).append((row, area))
    hashes = []
    for tick in plan["ticks"]:
        # Every union tick is captured in all three runs, including stills
        # needed only by the other clock. Verify and bind even unused images.
        pic = z.read(prefix + f"{tick:04}.png")
        with Image.open(BytesIO(pic)) as im:
            check(im.format == "PNG" and im.size == (1280, 720), "复测定格需要 1280 × 720 PNG")
            im.load()
        hashes.append(digest(pic))
        for row, area in selected.get(tick, ()):
            row[slot] = grade.screen_sample(pic, area)
            row[slot + "Sha"] = hashes[-1]
    return dict(view=view, slot=slot, run=run, images=hashes)


def evaluate(plan, paths, archive, *, with_layers=False):
    verify(plan)
    grade, _ = helpers()
    items, layers = inputs(paths, plan)
    taken, passes, frames = set(), [], []
    with ZipFile(archive) as z:
        check(len(z.namelist()) == len(set(z.namelist())), "复测档案存在重名条目")
        report = json.loads(z.read("plan.json"))
        check(report["version"] == "1.21.8" and report["views"] == plan["views"] and report["runs"] == 0
              and report["length"] == plan["duration"] + 80 and report["shots"] == plan["ticks"]
              and report["lighting"] == "studio" and report["deployment"] == "reload" and report["aim"] == 3.15
              and report.get("renderer", "vanilla") == plan["renderer"], "实测条件与审批计划不同")
        for actual, item in zip(report["packs"], items, strict=True):
            check(actual["sha256"] == item["sha256"] and actual["id"] == item["id"]
                  and actual["duration"] == plan["duration"] and actual["loop"] is False
                  and actual["score"] == item["namespace"] and actual["function"] == item["namespace"] + ":spawn"
                  and actual["costs"] == {k: item["near"][k] for k in ("particle_commands", "peak_sites")},
                  "对照包次序、来源或预算不符")
        for view in plan["views"]:
            cam = json.loads(z.read(f"A/{view}/exact/camera.json"))
            check(tuple(cam[k] for k in ("x", "y", "z", "yaw", "pitch")) == CAMERAS[VIEWS.index(view)]
                  and cam["dimension"] == "minecraft:overworld" and cam["gamemode"] == "SPECTATOR",
                  "固定机位不符")
            rows = [(dict(r, view=view), area) for r, area in phases(plan, cam, layers)]
            for slot, item in zip("ABC", items, strict=True):
                passes.append(exposure(z, slot, view, cam, plan, item, taken, rows))
            frames.extend(r for r, _ in rows)
    check(len(taken) == plan["passes"], "事件复测缺轮")
    if with_layers and sequence(plan):
        # A positive layer delay leaves the contact still empty. Account for
        # this planned silence separately from an unobservable active phase.
        starts = {a["key"]: min(win["start"] - win["contact"] for win in (a, b))
                  for a, b in zip(*plan["windows"], strict=True)}
        for r in frames:
            r["control"] |= r["offset"] < starts[r["key"]]
    usable = [r for r in frames if not r["control"] and r["pixels"] >= 32]
    drops = []
    for row in usable:
        for metric in ("contrast", "density"):
            a, b, c = (row[k][metric] for k in "ABC")
            delta = b - (a + c) / 2
            if delta < -abs(a - c):
                drops.append(dict(view=row["view"], offset=row["offset"], tick=row["tick"],
                                  candidate_tick=row["candidate_tick"], metric=metric,
                                  delta=delta, spread=abs(a - c)))
                if sequence(plan):
                    drops[-1].update(occurrence=row["occurrence"], key=row["key"])
    unpaired, by_occurrence = [], {}
    for a, b in zip(*grouped(plan, "windows"), strict=True):
        offsets = sorted(set(a["offsets"]) ^ set(b["offsets"]))
        if sequence(plan):
            group = [r for r in usable if r["key"] == a["key"]]
            by_occurrence[str(a["occurrence"])] = grade.summarize(group) if group else None
            if offsets:
                unpaired.append(dict(occurrence=a["occurrence"], key=a["key"], offsets=offsets))
        else:
            unpaired = offsets
    by_view = {}
    for view in plan["views"]:
        group = [r for r in usable if r["view"] == view]
        by_view[view] = grade.summarize(group) if group else None
    result = dict(evidence="observer_event_exact", plan_sha256=plan["plan_sha256"],
                revision=plan["revision"], emitters=plan["emitters"], policy=plan["policy"], id=plan["id"],
                scope="local", recommended=None, renderer=plan["renderer"], views=plan["views"],
                ticks=plan["ticks"], windows=plan["windows"], frames=frames, passes=passes,
                profile=digest(archive.read_bytes()), input_sha256=plan["input_sha256"],
                packs=[r["sha256"] for r in items], summary=grade.summarize(usable) if usable else None,
                by_view=by_view, drops=drops, unpaired=unpaired, unmeasured=sum(not r["control"] and r["pixels"] < 32 for r in frames),
                guidance="no_support" if not usable else "review_loss" if drops else "review_local",
                note="A/C are independent originals. B is the edit. Only matching contact offsets are compared. "
                     "No live performance measurement, full-work recommendation or automatic save.")
    if sequence(plan):
        if with_layers:
            from observer_layers import measure_plan
            result["layers"] = measure_plan(plan, layers, archive)
        result["by_occurrence"] = by_occurrence
        if drops:
            result["guidance"] = "review_loss"
        elif not all(by_occurrence.values()) or unpaired or result["unmeasured"]:
            result["guidance"] = "insufficient_coverage" if usable else "no_support"
        else:
            result["guidance"] = "review_sequence"
    return result


def run(root, compiler, plan, update, capture):
    paths = build(root, compiler, plan)
    sealed = json.dumps({k: v for k, v in plan.items() if k != "texts"},
                        ensure_ascii=False, allow_nan=False).encode()
    (root / "plan.json").write_bytes(sealed)
    update("capturing", group="event", completed=0, saved_plan_sha256=digest(sealed))
    folder = capture(root, "event", paths, plan["ticks"], plan["views"], "reload", plan["renderer"])
    update("measuring", completed=plan["passes"], archives={"event": folder.name})
    return evaluate(plan, paths[:2], folder / "profile.zip", with_layers=True)


def recheck(root, state, result, profiles):
    data = (root / "plan.json").read_bytes()
    check(state["saved_plan_sha256"] == digest(data), "事件复测计划内容发生变化")
    plan = json.loads(data)
    check(state["plan_sha256"] == plan["plan_sha256"], "事件复测计划已变更")
    archive = profiles / state["archives"]["event"]
    check(archive.resolve().parent == profiles.resolve(), "复测目录错误")
    # Older sealed receipts predate contour measurements. Do not rewrite their verdicts.
    actual = evaluate(plan, [root / "A.zip", root / "B.zip"], archive / "profile.zip",
                      with_layers="layers" in result)
    check(result == actual, "逐帧事件复测无法复算")
    return actual


def compare_sequence(receipts):
    """Collapse two rechecked, matched, renderer-specific sequence receipts.

    A winning static-frame trial still needs author review. Never use an
    improved mean to override a single loss beyond baseline variation.
    """
    check(len(receipts) == 2 and all(r["evidence"] == "observer_event_exact"
          and "by_occurrence" in r for r in receipts), "需要两项事件序列复测")
    both = {r["renderer"]: r for r in receipts}
    check(set(both) == {"vanilla", "complementary"}, "需原版和光影各一份")
    a, b = both["vanilla"], both["complementary"]
    check(all(a[k] == b[k] for k in ("id", "revision", "policy", "input_sha256", "packs",
              "windows", "ticks", "views", "emitters")), "两端的事件序列、机位或作品不同")
    check(a["profile"] != b["profile"] and
          {p["run"] for p in a["passes"]}.isdisjoint(p["run"] for p in b["passes"]),
          "两端需独立采集")
    check([(f["view"], f["key"], f["offset"], f["mask"]) for f in a["frames"]] ==
          [(f["view"], f["key"], f["offset"], f["mask"]) for f in b["frames"]],
          "两端的触点测量范围不同")
    blocked = []
    details = {}
    if any(w["omitted"] for version in a["windows"] for w in version):
        blocked.append("omitted_phases")
    for renderer, r in both.items():
        if r.get("obsolete"):
            blocked.append(renderer + ":source_changed")
        if r["drops"]:
            blocked.append(renderer + ":regression")
        if (r["unpaired"] or r["unmeasured"] or not all(r["by_occurrence"].values())
                or not all(r["by_view"].values())):
            blocked.append(renderer + ":incomplete")
        # A single strong frame cannot make up for a worse sequence mean
        # on that same metric, even if each small loss is within noise.
        if not r["summary"] or not any(r["summary"][metric]["aboveSpread"]
                                      and r["summary"][metric]["candidate"] > r["summary"][metric]["baseline"]
                                      for metric in ("contrast", "density")):
            blocked.append(renderer + ":no_gain")
        details[renderer] = {k: r[k] for k in ("plan_sha256", "profile", "guidance",
                  "summary", "by_occurrence", "by_view", "drops", "unmeasured", "unpaired")}
    followup = None
    if any("layers" in r for r in receipts):
        from observer_layers import paired
        analysis = paired({k: r["layers"] for k, r in both.items() if "layers" in r})
        blocked.extend(x for x in analysis["blocked"] if x not in blocked)
        followup = analysis["followup"]
        for renderer, r in both.items():
            details[renderer]["layers"] = r["layers"]
    if a["input_sha256"][0] == a["input_sha256"][1]:
        blocked.append("identical_inputs")
    return dict(evidence="observer_event_pair", id=a["id"], revision=a["revision"],
                scope="local", views=a["views"], input_sha256=a["input_sha256"],
                blocked=blocked, renderers=details, followup=followup, recommended=None if blocked else "B",
                guidance="keep_original" if blocked else "review_sequence",
                note="Only the selected contact windows and views were compared. No automatic save.")
