"""Per-event visual evidence. Production masks and isolation controls stay separate.

The 40-tick projection is an envelope of commands, not a particle lifetime.
Visibility means local RGB contrast. A missing or occluded probe is never a
perfect contour. Only two matched A/B/A receipts can suggest reviewing an edit.
"""
from collections import defaultdict
from io import BytesIO
from statistics import mean
from zipfile import ZipFile
import json

from observer_grade import helpers
from observer_receipts import check, digest

CHANNELS = ("density", "contrast", "gap")
RADIUS = 4
MIN_PIXELS = 32
OVERLAP_WARN = .50
COVERAGE_MIN = .50


def rgb(pic):
    import numpy as np
    from PIL import Image
    with Image.open(BytesIO(pic)) as im:
        check(im.format == "PNG" and im.size == (1280, 720) and im.mode in ("RGB", "RGBA"),
              "需 Observer 原分辨率 PNG")
        return np.asarray(im.convert("RGB"))


def signed(actual, ref):
    import numpy as np
    return np.max(np.abs(actual.astype(np.int16) - ref), axis=1)


def projection(clock, camera, tick, start):
    """Conservative exclusion of every neighbouring command, even on the same layer."""
    import numpy as np
    grade, _ = helpers()
    other, target = clock

    def points(group, end):
        return [p for t in range(end - grade.MEMORY + 1, end + 1) for p in group.get(t, [])]

    def project(points):
        return grade.project(points, camera) if points else np.empty((0, 2))

    def area(points):
        y, x = grade.pixels(project(points))
        return y * grade.WIDTH + x

    # For a control still inspect the future landing zone against today's
    # background. The exposure is never counted as a successful visual.
    end = max(tick, start)
    cloud = area(points(target, end))
    neighbours = area(points(other, tick))
    pulse = next((i for i in range(end, end-grade.MEMORY, -1) if target.get(i)), None)
    centers = np.rint(project(target.get(pulse, []))).astype(np.int64)
    hidden = len(np.intersect1d(cloud, neighbours, assume_unique=True))
    return dict(cloud=cloud, other=neighbours, centers=centers, last=pulse,
                overlap=round(hidden/len(cloud), 6) if len(cloud) else None)


def signal(images, area, controls):
    """Two isolation backgrounds bound the noise floor, never the A/A spread."""
    import numpy as np
    grade, _ = helpers()
    if not len(area):
        return [(np.zeros(0, bool), np.zeros(0)) for _ in images]
    y, x = np.divmod(area, grade.WIDTH)
    out = []
    for frame in images:
        actual = frame[y, x]
        if controls is None:
            bg = np.median([frame[y+v, x+u] for u, v in grade.POINTS], axis=0)
            visible = signed(actual, bg) > grade.CONTRAST
        else:
            a, b = (img[y, x] for img in controls)
            floor = np.maximum(grade.CONTRAST, signed(a, b))
            visible = np.minimum(signed(actual, a), signed(actual, b)) > floor
            bg = (a.astype(float) + b) / 2
        out.append((visible, np.linalg.norm(grade.lab(actual) - grade.lab(bg), axis=1)))
    return out


def coverage(centers, valid, visible):
    """Fraction of projected pulse samples with no local contrast in a 4 px disc."""
    import numpy as np
    grade, _ = helpers()
    x, y = centers.T
    inside = ((x >= RADIUS) & (x < grade.WIDTH - RADIUS)
              & (y >= RADIUS) & (y < grade.HEIGHT - RADIUS))
    idx = (y[inside] * grade.WIDTH + x[inside])[:, None]
    disc = np.array([i + j * grade.WIDTH for i in range(-RADIUS, RADIUS+1)
                     for j in range(-RADIUS, RADIUS+1) if i*i+j*j <= RADIUS**2])
    pixels = idx + disc
    # 'valid' is an ordered, unique set of linear pixel indices.
    ids = np.searchsorted(valid, pixels)
    allowed = np.zeros(ids.shape, bool)
    used = ids < len(valid)
    allowed[used] = valid[ids[used]] == pixels[used]
    hit = np.zeros(ids.shape, bool)
    hit[allowed] = visible[ids[allowed]]
    tested = allowed.sum(axis=1) * 2 >= len(disc)
    holes = int((tested & ~hit.any(axis=1)).sum())
    count = int(tested.sum())
    return dict(probes=len(centers), tested=count, missing=holes,
                gap=round(holes/count, 8) if count else None)


def compare(measured):
    """Sign-normalize so that a positive gain is always an improvement."""
    scores = {}
    for metric in CHANNELS:
        a, b, c = (row[metric] for row in measured)
        if None in (a, b, c):
            continue
        delta = (b - (a+c)/2) * (-1 if metric == "gap" else 1)
        spread = abs(a-c)
        scores[metric] = dict(gain=round(delta, 8), spread=round(spread, 8),
                              state="loss" if delta < -spread - 1e-9 else
                              "gain" if delta > spread + 1e-9 else "noise")
    return scores


def measure(windows, clocks, camera, view, offset, images, controls=None):
    """A,B,C come from A/B/A. Isolated A,B are compared only to two separate blanks."""
    import numpy as np
    check(len(windows) == len(clocks) == 2 and len(images) == (3 if controls is None else 2)
          and (controls is None or len(controls) == 2), "局部评价需要两版和完整对照")
    a, b = windows
    check(all(a[k] == b[k] for k in ("event", "key", "occurrence", "target")), "局部评价触点错位")
    ticks = [w["contact"] + offset for w in windows]
    controls_at = [t < w["start"] for w, t in zip(windows, ticks, strict=True)]
    prep = [projection(c, camera, t, w["start"]) for c, t, w in zip(clocks, ticks, windows, strict=True)]
    area = np.union1d(*(p["cloud"] for p in prep))
    blocked_area = np.union1d(*(p["other"] for p in prep))
    valid = np.setdiff1d(area, blocked_area, assume_unique=True)
    mask = digest(valid.astype("<i8").tobytes())
    grade, _ = helpers()
    y, x = np.divmod(area, grade.WIDTH)
    bounds = [int(x.min()), int(y.min()), int(x.max()), int(y.max())] if len(x) else None
    features = []
    for i, (vis, contrast) in enumerate(signal(images, valid, controls)):
        p = prep[i % 2]
        features.append(dict(visible=int(vis.sum()), density=round(float(vis.mean()), 8) if len(vis) else None,
                             contrast=round(float(contrast.mean()), 8) if len(vis) else None,
                             overlap=p["overlap"], pulse=p["last"], **coverage(p["centers"], valid, vis)))
    control = offset < 0 or all(controls_at)
    reasons = []
    if not control:
        if any(controls_at):
            reasons.append("moved_onset")
        if len(valid) < MIN_PIXELS:
            reasons.append("sparse")
        if any(not s["tested"] or s["tested"] < COVERAGE_MIN * s["probes"] for s in features):
            reasons.append("uncertain_contour")
        if controls is None and any((s["overlap"] or 0) >= OVERLAP_WARN for s in features):
            reasons.append("occluded")
        if controls is None and all(p["overlap"] is not None for p in prep) and (
                prep[1]["overlap"] > prep[0]["overlap"] + .02):
            reasons.append("overlap_growth")
    scores = compare(features) if controls is None and not control and len(valid) >= MIN_PIXELS else {}
    if "uncertain_contour" in reasons:
        scores.pop("gap", None)
    losses = [k for k, value in scores.items() if value["state"] == "loss"]
    return dict(layer=a["target"], event=a["event"], occurrence=a["occurrence"], key=a["key"],
                view=view, offset=offset, tick=ticks[0], candidate_tick=ticks[1],
                phase="control" if control else "impact" if ticks[0]-a["start"] <= 3 else "tail",
                control=control, mask=mask, bounds=bounds, support=len(area), pixels=len(valid),
                excluded=len(area)-len(valid), scores=scores, losses=losses, uncertainty=reasons,
                samples=features, isolated=controls is not None)


def summary(rows):
    pool = [r for r in rows if not r["control"]]
    def feature(name):
        values = [r["scores"][name] for r in pool if name in r["scores"]]
        return dict(count=len(values), loss=sum(s["state"] == "loss" for s in values),
                    gain=sum(s["state"] == "gain" for s in values),
                    mean=round(mean(s["gain"] for s in values), 8) if values else None,
                    spread=round(mean(s["spread"] for s in values), 8) if values else None)
    # Isolation has AB and two backgrounds but no second A. Summarize
    # observations separately, without assigning wins to these samples.
    def observed(index):
        samples = [r["samples"][index] for r in pool if r["pixels"] >= MIN_PIXELS]
        contours = [s for s in samples if s["tested"] and s["tested"] >= COVERAGE_MIN * s["probes"]]
        def avg(rows, key):
            values = [s[key] for s in rows if s[key] is not None]
            return round(mean(values), 8) if values else None
        return dict(count=len(samples), contours=len(contours), density=avg(samples, "density"),
                    contrast=avg(samples, "contrast"), overlap=avg(samples, "overlap"), gap=avg(contours, "gap"))
    return dict(active=len(pool), controls=len(rows)-len(pool),
                observations={"A":observed(0),"B":observed(1)},
                losses=sum(bool(r["losses"]) for r in pool), uncertain=sum(bool(r["uncertainty"]) for r in pool),
                **{k: feature(k) for k in CHANNELS})


def breakdown(rows):
    groups = {}
    for field in ("layer", "key", "view", "phase"):
        by = defaultdict(list)
        for row in rows:
            by[row[field]].append(row)
        groups[field] = {k: summary(v) for k,v in by.items()}
    return dict(frames=rows, summary=summary(rows), groups=groups)


def reasons(report):
    rows = report["frames"]
    blocked = []
    for r in rows:
        if r["isolated"]:
            blocked.append("isolation_only")
        if r["losses"]:
            blocked.append("regression")
        if r["uncertainty"]:
            blocked.append("uncertain")
    if not rows or any(not group["active"] for by in ("layer", "key", "view")
                       for group in report["groups"][by].values()):
        blocked.append("incomplete")
    if not any(report["summary"][k]["gain"] and report["summary"][k]["mean"] > 0 for k in CHANNELS):
        blocked.append("no_gain")
    return sorted(set(blocked))


def choose(reports, query=None):
    """Rank coverage failures first. The retest uses a relative, bounded 3-tick neighbourhood."""
    query = query or {}
    work = []
    for renderer, report in reports.items():
        for r in report["frames"]:
            if r["control"] or r["isolated"] or any(r[k] != v for k,v in query.items()):
                continue
            noisy = any(s["state"] == "noise" and s["spread"] > 0 for s in r["scores"].values())
            priority = 3 if r["uncertainty"] else 2 if r["losses"] else 1 if noisy else 0
            if priority:
                work.append((priority, len(r["uncertainty"]), len(r["losses"]), renderer, r))
    if not work:
        return None
    priority, _, _, renderer, r = max(work, key=lambda item:item[:3])
    offsets = [r["offset"]+i for i in (-1,0,1)
               if min(r["tick"], r["candidate_tick"])+i > 0]
    return dict(reason={3:"uncertain", 2:"regression", 1:"noise"}[priority], renderer=renderer,
                view=r["view"], event=r["event"], layer=r["layer"], occurrence=r["occurrence"],
                key=r["key"], center=r["offset"], offsets=offsets, tick=r["tick"],
                candidate_tick=r["candidate_tick"], guidance="isolate" if "occluded" in r["uncertainty"] else "repeat")


def measure_plan(plan, layers, archive):
    """Called after the native event receipt validates every pack, exposure, camera and count."""
    rows = []
    with ZipFile(archive) as z:
        for view in plan["views"]:
            cam = json.loads(z.read(f"A/{view}/exact/camera.json"))
            for wins, clocks in zip(zip(*plan["windows"], strict=True), zip(*layers, strict=True), strict=True):
                for offset in sorted(set(wins[0]["offsets"]).intersection(wins[1]["offsets"])):
                    images = [rgb(z.read(f'{slot}/{view}/exact/{wins[i%2]["contact"]+offset:04}.png'))
                              for i, slot in enumerate("ABC")]
                    rows.append(measure(wins, clocks, cam, view, offset, images))
    return breakdown(rows)


def paired(reports):
    check(set(reports) == {"vanilla", "complementary"}, "需要原版和光影两份同版本的分层评价")
    def identity(report):
        return [(r["layer"], r["event"], r["occurrence"], r["key"], r["view"], r["offset"],
                 r["tick"], r["candidate_tick"], r["mask"], r["isolated"]) for r in report["frames"]]
    check(identity(reports["vanilla"]) == identity(reports["complementary"]), "分层评价机位、触点或区域错位")
    blocked = [k+":"+why for k,v in reports.items() for why in reasons(v)]
    return dict(blocked=blocked, followup=choose(reports))


def retest(bridge, args):
    """Only re-use an approved proposal through the existing native planning path."""
    allowed = {"jobs", "renderer", "proposal", "view", "key", "offset"}
    check(set(args) <= allowed and args.get("renderer") in ("vanilla", "complementary")
          and isinstance(args.get("proposal"), str) and args["proposal"].startswith("ride-")
          and ("offset" not in args or (type(args["offset"]) is int and 0 <= args["offset"] < 600))
          and ("view" not in args or args["view"] in ("front", "detail", "side", "top"))
          and ("key" not in args or isinstance(args["key"], str)), "请指定两端同一对照的任务编号、候选与渲染器")
    pair = bridge.local("observer_compare", {"jobs":args.get("jobs")})
    check(not any("source_changed" in key for key in pair["blocked"]), "来源已改变，请重新试算")
    reports = {k:r.get("layers") for k,r in pair["renderers"].items()}
    check(all(reports.values()), "旧回执无分层证据，请先试算新的序列计划")
    target = choose(reports, {k:args[k] for k in ("key","view","offset") if k in args})
    if not target:
        return dict(guidance="no_target", recommended=None), None
    request = dict(proposal=args["proposal"], renderer=args["renderer"], views=[target["view"]],
                   focus=dict(event=target["event"], occurrence=target["occurrence"], offsets=target["offsets"]))
    plan = bridge.call("ride_retest", request)
    check(plan["input_sha256"] == pair["input_sha256"] and plan["revision"] == pair["revision"]
          and all(w["event"] == target["event"] and w["key"] == target["key"]
                  and w["target"] == target["layer"] and w["occurrence"] == target["occurrence"]
                  and w["contact"] + target["center"] == target[t] and target["center"] in w["offsets"]
                  for w,t in zip(plan["windows"], ("tick", "candidate_tick"), strict=True)),
          "候选、触点身份或复测时钟变化")
    return dict(plan_sha256=plan["plan_sha256"], plan=plan, focus_reason=target,
                prior_blocked=pair["blocked"], recommended=None), request


def isolated_source(original, target, retained):
    """Keep the single measured layer and its declared dependencies. Never alter the work."""
    doc = json.loads(original)
    ids = {r["id"] for r in doc["emitters"]}
    keep = set(retained)
    check(keep <= ids and (target is None or (target in ids and target not in keep)),
          "保留层与目标层冲突或不存在")
    for e in doc["emitters"]:
        if e["id"] not in keep and e["id"] != target:
            e["enabled"] = False
    return (json.dumps(doc, ensure_ascii=False, allow_nan=False, indent=2) + "\n").encode()


def isolate_pack(compiler, folder, data, policy):
    from pathlib import Path
    import subprocess
    from tempfile import TemporaryDirectory
    from zipfile import ZipInfo, ZIP_DEFLATED
    with TemporaryDirectory(dir=folder) as name:
        tmp = Path(name)
        src, out, budget = tmp/"test.mcfx.json", tmp/"pack", tmp/"budget.json"
        src.write_bytes(data)
        budget.write_text(json.dumps(policy), encoding="utf8")
        ns = json.loads(data)["id"]
        subprocess.run([compiler, "build", src, "--namespace", "fx"+ns if len(ns) <= 10 else "fxevent",
                       "--budget", budget, "--out", out], check=True, stdout=subprocess.DEVNULL, timeout=180)
        dst = tmp / "test.zip"
        with ZipFile(dst, "x") as z:
            for f in sorted(out.rglob("*")):
                if f.is_file():
                    zi = ZipInfo(f.relative_to(out).as_posix())
                    zi.create_system = 3
                    z.writestr(zi, f.read_bytes(), ZIP_DEFLATED)
        return dst.read_bytes()


def commands(pack):
    with ZipFile(pack) as z:
        meta = json.loads(z.read("mcfx-manifest.json"))
        return helpers()[1].schedule(z, meta["namespace"], meta["duration_ticks"])


def check_isolation(original, foreground, retained, targets):
    """Every emitted command must be an unmodified subsequence of the full scene.

    Partition the published row, including repeated, byte-identical emissions.
    Refuse to attribute points after automatic resampling of another layer.
    """
    for t, (row, observed, blank) in enumerate(zip(original, foreground, retained, strict=True)):
        owns = {i for contact in targets for i in contact[t]}
        check(len(observed) == len(blank) + len(owns), "单层发射数不同，请选择全部有效触点")
        # Repeated byte-identical particles can straddle the target on either
        # side. Only accept a merge that keeps every *owned ordinal* and the
        # retained emissions in order. A Counter and subsequence test alone
        # would accept [Y, X] in [X, Y, X] when the *first* X is mandatory.
        used, lengths = 0, {0}
        for i, point in enumerate(row):
            if i in owns:
                lengths = {k for k in lengths if observed[used+k] == point}
                used += 1
            else:
                lengths |= {k+1 for k in lengths if k < len(blank) and blank[k] == point == observed[used+k]}
        check(used == len(owns) and len(blank) in lengths,
              "单层与完整作品输出不同，请确认保留层并检查自动抽稀")


def isolate(plan, paths, compiler, retained, dest):
    """Build candidate, baseline and a common zero-response reference with verified time clocks."""
    from io import BytesIO
    from pathlib import Path
    import observer_event as event
    from tempfile import TemporaryDirectory
    event.verify(plan)
    check(event.sequence(plan) and len(plan.get("texts", [])) == 2, "需要含真源的序列计划和明确的保留层")
    event.inputs(paths, plan)
    check(not dest.exists(), "请使用尚不存在的新目录")
    target, = plan["emitters"]
    with TemporaryDirectory() as folder:
        def build(i, layer):
            text = plan["texts"][i]
            check(digest(text.encode()) == plan["input_sha256"][i], "序列真源已改变")
            data = isolated_source(text, layer, retained)
            blob = isolate_pack(compiler, Path(folder), data, plan["policy"])
            with ZipFile(BytesIO(blob)) as z:
                meta = json.loads(z.read("mcfx-manifest.json"))
                check(meta["compiler_version"] == plan["compiler"] and meta["input_sha256"] == digest(data),
                      "请使用原计划的编译器版本")
            return blob
        packs = [build(0,target), build(1,target), build(0,None)]
        ref = commands(BytesIO(packs[2]))
        check(commands(BytesIO(build(1,None))) == ref, "原稿与候选的隔离参照层不一致")
        for i,p in enumerate(paths):
            check_isolation(commands(p), commands(BytesIO(packs[i])), ref, plan["target_ordinals"][i])
    dest.mkdir(parents=True)
    for k, data in zip("ABC",packs,strict=True):
        with (dest / (k + ".zip")).open("xb") as f:
            f.write(data)
    return dict(layer=target, retained=retained, plan_sha256=plan["plan_sha256"], sha256=list(map(digest,packs)),
                order=["original","candidate","reference"], recommended=None)


if __name__ == "__main__":
    import argparse
    import observer_event as event
    from pathlib import Path
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plan", type=Path)
    parser.add_argument("original", type=Path)
    parser.add_argument("candidate", type=Path)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--archive", type=Path, help="Observer profile.zip for this A/B/A plan")
    modes.add_argument("--isolate", type=Path, help="output directory for new diagnostic A/B/control packs")
    parser.add_argument("--compiler", type=Path)
    parser.add_argument("--keep", action="append", default=[], help="retain an emitter in all three packs")
    args = parser.parse_args()
    plan = json.loads(args.plan.read_bytes())
    check(event.sequence(plan), "需要 mcfx-event-plan-v2")
    paths = [args.original, args.candidate]
    if args.isolate:
        check(args.compiler, "请指定匹配的编译器")
        result = isolate(plan, paths, args.compiler, args.keep, args.isolate)
    else:
        receipt = event.evaluate(plan, paths, args.archive, with_layers=True)
        report = receipt["layers"]
        result = dict(layer_report=report, followup=choose({plan["renderer"]:report}),
                      plan_sha256=plan["plan_sha256"], recommended=None, profile=receipt["profile"])
    print(json.dumps(result, allow_nan=False, ensure_ascii=False))
