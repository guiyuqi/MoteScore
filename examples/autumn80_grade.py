"""Measure a shared colour trial between two captures of the untouched piece.

The two original runs estimate the scale of variation from the game. Only
the common support of the changed commands is probed. Keep dark or empty
pixels inside the mask to avoid measuring only visually successful dots.
"""
import argparse
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from statistics import mean, median
from zipfile import ZipFile

import numpy as np
from PIL import Image

from autumn80_report import HOME, MOMENTS, compare_color
from autumn80_tones import lab, pixels, POINTS, MEMORY
from choreo_report import VIEWS
from frost79_report import ordered
from swift72_report import digest, read, source
from temporal_pixels import CONTRAST, HEIGHT, WIDTH, emissions, project

SHOTS = MOMENTS["leap"]
LEDGER = Path(__file__).resolve().parents[1] / "docs/grading-0800.json"
QUERY = dict(id="maple80", mode="color", scope="shared", style="bark", intent="contrast", background="ink")


def screen_sample(pic, indexes):
    if not len(indexes):
        return None
    y, x = np.divmod(indexes, WIDTH)
    with Image.open(BytesIO(pic)) as image:
        if image.size != (WIDTH, HEIGHT):
            raise ValueError("调色复测需要原分辨率")
        frame = np.asarray(image.convert("RGB"))
    bg = np.median([frame[y+v, x+u] for u, v in POINTS], axis=0)
    fg = frame[y, x]
    colors = lab(fg)
    diff = np.linalg.norm(lab(bg) - colors, axis=1)
    visible = np.max(np.abs(fg - bg), axis=1) > CONTRAST
    return dict(contrast=round(float(diff.mean()), 8), visible=int(visible.sum()),
                density=round(float(visible.mean()), 8), bright=int((colors[:, 0] >= .85).sum()))


def masks(original, candidate, cameras, shots=SHOTS):
    same, changed = Counter(), Counter()
    for t, (a, b) in enumerate(zip(original, candidate, strict=True)):
        for x, y in zip(a, b, strict=True):
            (same if x == y else changed)[t, x] += 1
    other, target = (emissions(rows)[0] for rows in (same, changed))

    def area(locations, cam, t):
        pts = [p for k in range(t - MEMORY + 1, t + 1) for p in locations.get(k, ())]
        y, x = pixels(project(pts, cam) if pts else [])
        return y * WIDTH + x

    return {(view, t): np.setdiff1d(area(target, cam, t), area(other, cam, t), assume_unique=True)
            for view, cam in cameras.items() for t in shots}


def summarize(rows):
    """Compare B with the midpoint and spread of A and A' on matched frames."""
    usable = [r for r in rows if r["pixels"] >= 32]
    if not usable:
        raise ValueError("没有足够的枝干像素")
    summary = dict(count=len(usable))
    for key in ("contrast", "density"):
        base = [(r["A"][key] + r["C"][key]) / 2 for r in usable]
        trial = [r["B"][key] for r in usable]
        change = [b - a for a, b in zip(base, trial, strict=True)]
        spread = [abs(r["A"][key] - r["C"][key]) for r in usable]
        summary[key] = dict(above=sum(c > 0 for c in change),
                            aboveSpread=sum(c > s for c, s in zip(change, spread, strict=True)),
                            belowSpread=sum(c < -s for c, s in zip(change, spread, strict=True)),
                            baseline=round(mean(base), 8), candidate=round(mean(trial), 8),
                            medianChange=round(median(change), 8), medianSpread=round(median(spread), 8))
    return summary


def confirm_query(root, original, candidate, diff):
    native, after = source("maple80"), root / "candidate.mcfx.json"
    for src, pack in ((native, original), (after, candidate)):
        with ZipFile(pack) as z:
            meta = json.loads(z.read("mcfx-manifest.json"))
            if (meta["input_sha256"] != digest(src) or meta["compiler_version"] != "0.80.0"
                    or meta["id"] != QUERY["id"] or meta["minecraft_version"] != "1.21.8"):
                raise ValueError("MCP 试色真源、版本和导出不一致")
    result, = [r for r in read(root / "mcp.json") if r["query"] == QUERY]
    options = result["variants"]
    chosen, = [r for r in options if r["name"] == result["recommended"]]
    if (result["source"] != digest(native) or result["guidance"] != "review_visual_gain"
            or len({v["name"] for v in options}) != len(options) or len(options) != 6
            or chosen["cost"] >= result["baseline"]["cost"]
            or chosen["cost"] != min(v["cost"] for v in options)
            or any(diff[k] != chosen[k] for k in ("recolored", "first"))):
        raise ValueError("自动调色推荐与实际差异不符")
    doc = read(native)
    bark, = [a for a in doc["color_score"]["assets"] if a["id"] == QUERY["style"]]
    bark["grade"]["tone"]["lightness"] += chosen["delta"]["lightness"]
    if doc != read(after):
        raise ValueError("候选除枝干明度外还有其他改动")
    return dict(original=digest(native), candidate=digest(after), evaluation=result)


def verify_raw(r, sha, counts):
    if (r["plan"]["mode"] != "exact" or r["plan"]["length"] != 400 or r["plan"]["shots"] != SHOTS
            or r["deployment"]["sourceSha256"] != sha or r["deployment"]["sha256"] != sha
            or r["particles"] != "ALL" or (r["width"], r["height"]) != (WIDTH, HEIGHT)
            or [f["tick"] for f in r["fences"]] != list(range(400))
            or any([f[key] for f in r["fences"]] != counts for key in ("packets", "requested"))
            or any(s["evicted"] for s in r["samples"]) or r["samples"][-1]["tick"] != 399
            or r["samples"][-1]["alive"] or r["samples"][-1]["pending"]):
        raise ValueError("与数据包、采集设置或实际收包不符")


def analyze(root):
    a, b = root / "original.zip", root / "candidate.zip"
    native, candidate = ordered(a), ordered(b)
    diff = compare_color(native, candidate)
    diff.pop("timeline")
    counts = [len(x) for x in native] + [0] * 80
    hashes = [digest(a), digest(b), digest(a)]
    if len(counts) != 400 or sum(counts) != 9138 or max(counts) != 45 or diff["recolored"] <= 0:
        raise ValueError("实际修改与预算不符")
    proof = confirm_query(root, a, b, diff)
    taken, stats, cameras, frames = set(), {}, {}, {}
    for render in ("vanilla", "shader"):
        src = root / render / "profile.zip"
        with ZipFile(src) as z:
            plan = json.loads(z.read("plan.json"))
            if (plan["version"] != "1.21.8" or plan["shots"] != SHOTS or plan["length"] != 400
                    or plan["views"] != list(VIEWS) or plan["aim"] != 3.15 or plan["lighting"] != "studio"
                    or plan.get("renderer", "vanilla") != ("complementary" if render == "shader" else render)
                    or plan["runs"] or plan["deployment"] != "reload"
                    or [x["sha256"] for x in plan["packs"]] != hashes):
                raise ValueError("对照包或机位不一致")
            if not cameras:
                cameras = {v: json.loads(z.read(f"A/{v}/exact/camera.json")) for v in VIEWS}
                frames = masks(native, candidate, cameras)
            rows = []
            for view in VIEWS:
                shots = {t: dict(tick=t, view=view, pixels=len(frames[view, t])) for t in SHOTS}
                for slot, sha in zip("ABC", hashes, strict=True):
                    base = f"{slot}/{view}/exact/"
                    r = json.loads(z.read(base + "raw.json"))
                    verify_raw(r, sha, counts)
                    if json.loads(z.read(base + "camera.json")) != cameras[view] or r["plan"]["id"] in taken:
                        raise ValueError("同一机位发生变化或采集编号重复")
                    taken.add(r["plan"]["id"])
                    for t, row in shots.items():
                        pic = z.read(base + f"{t:04}.png")
                        row[slot] = screen_sample(pic, frames[view, t])
                        row[f"{slot}Sha"] = sha256(pic).hexdigest()
                rows.extend(shots.values())
            stats[render] = dict(profile=digest(src), frames=rows, **summarize(rows))
    return dict(format="mcfx-colour-a-b-a-v1", packs=hashes, shots=SHOTS, views=list(VIEWS),
                memory=MEMORY, threshold=CONTRAST, **proof, **diff, **stats)


def page(report, template="autumn80_grade.html"):
    text = Path(__file__).with_name(template).read_text(encoding="utf-8")
    if text.count("__GRADE_DATA__") != 1:
        raise ValueError("调色页数据插槽错误")
    return text.replace("__GRADE_DATA__", json.dumps(report, ensure_ascii=False, separators=(",", ":"),
                                                   allow_nan=False).replace("<", "\\u003c"))


def publish(root, report, dest, render_page=page):
    """Render only verified stills and the portable report, never raw client data."""
    dest.mkdir(exist_ok=True, parents=True)
    for render in ("vanilla", "shader"):
        with ZipFile(root / render / "profile.zip") as z:
            for row in report[render]["frames"]:
                for slot in "ABC":
                    view, t = row["view"], row["tick"]
                    pic = z.read(f"{slot}/{view}/exact/{t:04}.png")
                    if sha256(pic).hexdigest() != row[f"{slot}Sha"]:
                        raise ValueError("定格复测原件发生变化")
                    (dest / f"{render}-{view}-{t}-{slot}.png").write_bytes(pic)
    (dest / "index.html").write_text(render_page(report), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    report = analyze(HOME / "grade")
    if not LEDGER.exists() and args.publish:
        LEDGER.write_text(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    if read(LEDGER) != report:
        raise ValueError("与已封存的复测不一致")
    if args.publish:
        publish(HOME / "grade", report, HOME / "gallery/grade")
    for key in ("vanilla", "shader"):
        print(key, report[key]["count"], report[key]["contrast"])
