"""Build an offline contact sheet from three complete Observer profile directories."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import shutil
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
OUT = DIST / "studies/glow"
PAIRS = (
    ("full", ("wing", "glow"), ("振羽", "流光"), 72, "展翅时看金环，收翅时看翅脉的余辉。"),
    ("lite", ("airwing", "glint"), ("轻羽", "微光"), 72, "尾羽和金环都从已有点数中分配，留意细线的间隔。"),
    ("flower", ("flora", "pollen"), ("重绽", "朝露"), 105, "从花心向外看两轮色波，内外瓣随副本错拍。"),
)
FAN_PAIRS = (
    ("folds", ("fan", "silk"), ("游金", "素金"), 76, "看扇缘金线如何跨过七道折痕。两边的展扇、收扇和分支时刻相同。"),
    ("rings", ("glow", "halo"), ("流光", "回环"), 80, "逐刻比较 78–82 刻的上翅金环。两版位置、点数和其他色层相同，只有沿线的环行方式变化。"),
    ("light", ("glint", "halo"), ("微光", "回环"), 80, "微光用更少的点画金环。这里同时改变了密度与流光方式，可切到流光组单独比较环行。"),
)
GILT_PAIRS = (
    ("full", ("fan", "gilt"), ("游金", "飞金"), 105, "留意 78–132 刻，飞金加了挥扇动作，脱离的亮点沿挥动方向飞出。看侧面可以分辨扇缘和散点。"),
    ("lite", ("silk", "fleck"), ("素金", "疏金"), 114, "同样的挥扇，疏金每刻最多新增一条轨迹。对照素金看扇面留白。"),
    ("wings", ("halo", "scales"), ("回环", "鳞光"), 105, "振翅、金环与色层保持原样。两侧上翅各让出 16 个点，给随环飘落的鳞光。"),
)
FIN_PAIRS = (
    ("full", ("shoal","jin_p","jin"), ("游鳞 · 原版","锦游 · 仅外观","锦游 · 智能"), 105, "鱼头和叉尾保持逐刻绘制。先看近景的亮点，再切俯视看三条轨迹如何错开。"),
    ("lite", ("koi","bai_p","bai"), ("一尾 · 原版","白描 · 仅外观","白描 · 智能"), 105, "白描保留单尾鱼。第 99 至 110 刻切换侧面和近景，观察银白鱼尾和余辉的间距。"),
    ("flower", ("nectar","wake_p","wake"), ("逐香 · 原版","蝶醒 · 仅外观","蝶醒 · 智能"), 110, "留意花瓣上方的冷色翼尖。仅外观版保持全部发射，智能版复用较慢的翅根余辉。"),
)
SHOAL_PAIRS = (
    ("full", ("starlet","shoal"), ("星漪","游鳞"), 105, "从第 99 刻起，三尾鱼先后离开花尖。第 105 刻看尾鳍和转向，第 110 至 112 刻看共用的涟漪。"),
    ("lite", ("eddy","koi"), ("微澜","一尾"), 105, "第 99 至 110 刻，沿一颗花尖的轨迹摆尾转弯。切到正面或近景看鱼身朝向。"),
    ("flower", ("aroma","nectar"), ("香痕","逐香"), 110, "第 106 至 114 刻，三枚种子分别带动光蝶。先看错开的振翅节奏，再看脱离后的惯性。"),
)
RIPPLE_PAIRS = (
    ("full", ("rain","starlet"), ("星雨","星漪"), 109, "看第 107 至 111 刻。原作的六束星雨共用一个中心，24 点组成一圈展开的斜金环。第 159 刻可对照单闪。"),
    ("lite", ("twinkle","eddy"), ("点星","微澜"), 159, "第 159 刻的六个点组成一条弯弧。切换正面和侧面，观察这一刻与自然余辉的区别。"),
    ("flower", ("scent","aroma"), ("留香","香痕"), 116, "第 111 至 117 刻，三颗种子各放出两点，沿两侧分开再合拢。近景可逐刻查看轮廓。"),
)
RAIN_PAIRS = (
    ("full", ("meteor","rain"), ("星落","星雨"), 109, "沿着第 106 刻的六个花尖看向外散开的金点。第 107 至 111 刻，每刻用 24 个星芒位置画短短的雨丝。"),
    ("lite", ("vesper","twinkle"), ("余芒","点星"), 111, "对照第 110、111、112 刻。六点暖光只发射一刻，后续是游戏中的自然余辉。"),
    ("flower", ("zephyr","scent"), ("风种","留香"), 116, "第 110 刻，三枚风种在途中分出两缕暖色花粉。切换近景和侧面看花粉上浮。"),
)
METEOR_PAIRS = (
    ("full", ("ever","meteor"), ("长明","星落"), 103, "看第 80 刻会合的花尖如何在第 99 刻之后继续下落。第 103 刻这批金点还剩 12 个，第 106 刻留下 6 个尖点。"),
    ("lite", ("six","vesper"), ("六芒","余芒"), 106, "只留一股灯流。比较第 99 至 110 刻，注意六个金点旋转、下坠和变暗的方向。"),
    ("flower", ("gleam","zephyr"), ("凝光","风种"), 174, "相同花面与出生时刻。沿右上方向看多批离开花冠的种子，第 180 刻开始最后一次收束。"),
)
EVER_PAIRS = (
    ("full", ("aster","ever"), ("星绽","长明"), 97, "沿第 80 刻的金蓝双流，观察第 90 至 99 刻六瓣轮廓和星心的变化。金色花尖与两侧共保护 18 个位置。"),
    ("lite", ("bow","six"), ("月弦","六芒"), 98, "同一条灯河，月弦在到达前拉弓，六芒分拍汇聚。看第 94 至 99 刻留下的六个金色尖点。"),
    ("flower", ("pearl","gleam"), ("露华","凝光"), 180, "观察最后一批萤点。凝光提前收束，在第 183 刻前留出花冠驻留与退场时间。"),
)
ASTER_PAIRS = (
    ("full", ("crown","aster"), ("星冕","星绽"), 90, "从第 80 刻的星心到第 84 刻的双环，两版同步。第 90 刻金环开成六瓣，蓝环收在花心，随后散开。"),
    ("lite", ("lune","bow"), ("月弧","月弦"), 105, "在侧面和近景观察，流动的月弧先拉成弦，弯成弓，再汇入箭形。"),
    ("flower", ("dew","pearl"), ("凝露","露华"), 183, "对照第 177、180、183 刻，同一批萤光先聚成露珠，再打开一朵三瓣小花。"),
)
CROWN_PAIRS = (
    ("full", ("tempo","crown"), ("合星","星冕"), 84, "先看第 80 刻共同落点，再看第 84 刻。原来停在星心的 68 个点向两道倾斜的环展开。"),
    ("lite", ("line","lune"), ("一线","月弧"), 105, "金线在抵达前逐渐分开。切到近景观察弧线两端的留白，侧面看弧面的倾斜。"),
    ("flower", ("chime","dew"), ("归萤 · 同步版","凝露"), 183, "第 105 刻看花蕊周围的萤点。第 183 刻，最后六颗直接落到环上。原版粉尘会在旧位置短暂残留。"),
)
TEMPO_PAIRS = (
    ("full", ("even", "tempo"), ("引星 · 等距版", "合星"), 80, "两色灯流从不同岸边出发。比较第 78–82 刻，合星的两条光束在同一拍收进星心。"),
    ("meter", ("river","even"), ("引星", "引星 · 等距版"), 65, "只改变路径的行进方式。沿下方长弯和中间急转看同一时刻的点距。"),
    ("lite", ("reed","line"), ("疏星","一线"), 76, "暖金一路保持相同发射量。比较收窄光带和调整节拍前后的轮廓。"),
    ("flower", ("home","chime"), ("归萤","归萤 · 同步版"), 105, "对比花蕊上方的落点。从第 78 刻起每九刻一批，最后六颗在第 183 刻一起回归。"),
)
RIVER_PAIRS = (
    ("full", ("reed", "river"), ("疏星", "引星"), 80, "第 80 刻看两股光流从星芒下方交会。疏星只留暖金一路，引星叠入冷色，末段有余烬。"),
    ("lite", ("drift", "reed"), ("直升", "疏星"), 80, "底稿只差一条路径引导。两边每刻发射一样多，切换俯视看汇流范围。"),
    ("flower", ("firefly", "home"), ("流萤", "归萤"), 105, "只给萤点添加归心弧。花瓣、掠光、萤点释放位置与寿命保持原样，近景观察尖端到花心的回旋。"),
)
FIREFLY_PAIRS = (
    ("full", ("pollen", "firefly"), ("朝露", "流萤"), 105, "看花瓣的明暗交界与外缘。流萤从亮带释放金点，另一组萤点离开花尖后向上漂。试试近景和侧面。"),
    ("lite", ("pollen", "ember"), ("朝露", "萤火"), 116, "萤火保留开花与扩散动画，改用稀疏轮廓，只保留花瓣尖端的萤点。留意花心和花瓣间的留白。"),
    ("wings", ("scales", "stars"), ("鳞光", "星屑"), 105, "星屑的两片上翅各让出 14 点，保留鳞光，再叠加随金环转向的冷色星屑和翅尖暖色星尘。"),
)
VIEWS = ["front", "side", "detail", "top"]


def measured(raw):
    fences, samples = raw["fences"], raw["samples"]
    gap = max(b["elapsedMs"] - a["elapsedMs"] for a, b in zip(fences, fences[1:]))
    return dict(max_gap_ms=round(gap, 2), packets=sum(f["packets"] for f in fences),
                peak=max(s["alive"] for s in samples), evicted=sum(s["evicted"] for s in samples),
                remaining=samples[-1]["alive"])


def verify_repeats(dest, rows, plan, archive="recheck.zip"):
    # Check the first run against the original profile and both repeats against
    # the saved raw measurements, before publishing a short summary.
    with ZipFile(dest / "profile.zip") as original, ZipFile(dest / archive) as extra:
        repeat_plan = json.loads(extra.read("plan.json"))
        if (repeat_plan["packs"] != plan["packs"] or repeat_plan["runs"] != 2
                or len(rows) != len(repeat_plan["views"]) * len(plan["packs"])):
            raise ValueError("复测计划与首测不匹配")
        for key, pack in zip("ABC", plan["packs"]):
            for view in repeat_plan["views"]:
                row, = [r for r in rows if r["id"] == pack["id"] and r["view"] == view]
                base = json.loads(original.read(f"{key}/{view}/exact/raw.json"))["fences"]
                expected = [(f["tick"], f["packets"], f["requested"]) for f in base]
                if len(row["repeats"]) != 2 or len(expected) != plan["length"]:
                    raise ValueError("复测不完整")
                for i, label in enumerate([row["first"], *row["repeats"]]):
                    raw = json.loads((extra if i else original).read(f"{key}/{view}/live-{i or 1}/raw.json"))
                    fences = raw["fences"]
                    stats = measured(raw)
                    if (expected != [(f["tick"], f["packets"], f["requested"]) for f in fences]
                            or stats != label or stats["evicted"] or stats["remaining"]):
                        raise ValueError(f"复测统计异常 {key} {view} {i}")


def collect(folder, spec):
    name, ids, titles, tick, note = spec
    dest = OUT / name
    summary = json.loads((folder / "summary.json").read_bytes())
    plan = json.loads((folder / "plan.json").read_bytes())
    if (summary["plan"] != plan or summary["warnings"] or plan["views"] != VIEWS
            or tuple(p["id"] for p in plan["packs"]) != ids or tick not in plan["shots"]
            or plan["version"] != "1.21.8" or plan["length"] != 224 or plan["runs"] < 1):
        raise ValueError(f"不完整或错误的实验组 {folder}")
    rows = summary["rows"]
    files = ["profile.zip", "index.html", "plan.json", "summary.json"]
    panels = []
    for key, title, info in zip("ABC", titles, plan["packs"]):
        path = DIST / (info["id"] + "-1.21.8.zip")
        if (folder / "legacy" / path.name).is_file():
            path = folder / "legacy" / path.name
        archived = dest / "legacy" / path.name
        if archived.is_file() and not (folder / "legacy" / path.name).is_file():
            path = archived
        if hashlib.sha256(path.read_bytes()).hexdigest() != info["sha256"]:
            raise ValueError(f"数据包与采集时不同 {path}")
        if OUT.name in {"gilt", "firefly"} and key == "A" and not archived.exists():
            archived.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, archived)
        view_data = {}
        for view in VIEWS:
            row, = [r for r in rows if r["view"] == view and r["key"] == key]
            exact = row["exact"]
            if (row["id"] != info["id"] or exact["remaining"] or exact["evictions"]
                    or exact["packets"] != info["costs"]["particle_commands"]):
                raise ValueError(f"观察统计异常 {name} {view} {key}")
            view_data[view] = [exact["peak"], row["perf"]["livePeak"], row["perf"]["fps"]]
            files.extend(f"{key}/{view}/exact/{t:04d}.png" for t in plan["shots"])
        panels.append(dict(key=key, title=title, stats=info["costs"], kb=round(path.stat().st_size / 1000),
                           views=view_data))
    with ZipFile(folder / "profile.zip") as z:
        if z.testzip() is not None:
            raise ValueError("实测压缩包有损坏")
        if OUT.name == "fin":
            for panel in panels:
                raw = json.loads(z.read(f"{panel['key']}/detail/exact/raw.json"))
                panel["ticks"] = [f["packets"] for f in raw["fences"]]
                if len(panel["ticks"]) != plan["length"]:
                    raise ValueError("近景逐刻发射记录不完整")
    for f in files:
        source, target = folder / f, dest / f
        if source.resolve() != target.resolve():
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
        if target.suffix == ".png":
            with target.open("rb") as stream:
                if stream.read(8) != b"\x89PNG\r\n\x1a\n":
                    raise ValueError(f"截图有损坏 {f}")
    recheck = dest / "recheck.json"
    repeats = []
    if recheck.exists() and folder.resolve() == dest.resolve():
        rows = json.loads(recheck.read_bytes())
        if OUT.name in {"gilt", "firefly","river","tempo","crown","aster","ever","meteor","rain","ripple","shoal","fin"}:
            verify_repeats(dest, rows, plan)
        for row in rows:
            i = ids.index(row["id"])
            if row["first"]["peak"] != panels[i]["views"][row["view"]][1]:
                raise ValueError("复测记录与首测不一致")
            repeats.append(dict(key="ABC"[i], view=row["view"], peaks=[r["peak"] for r in row["repeats"]],
                                gaps=[r["max_gap_ms"] for r in [row["first"], *row["repeats"]]]))
        quiet = dest / "quiet.json"
        if quiet.is_file():
            rows = json.loads(quiet.read_bytes())
            verify_repeats(dest, rows, plan, "quiet.zip")
            for row in rows:
                key = "ABC"[ids.index(row["id"])]
                item, = [r for r in repeats if r["key"] == key and r["view"] == row["view"]]
                item["quiet"] = [r["max_gap_ms"] for r in row["repeats"]]
                item["quietPeaks"] = [r["peak"] for r in row["repeats"]]
    return dict(name=name, note=note, panels=panels, tick=tick, shots=plan["shots"], repeats=repeats)


def bundle(path, items):
    """Include only the shots used by the viewer, leaving the raw profiles local."""
    film = json.loads((OUT / "film.json").read_bytes())
    fan = items[0]["name"] == "folds"
    name = items[0]["name"]
    source = json.loads((OUT / name / "plan.json").read_bytes())["packs"][0 if fan else -1]
    if film["sha256"] != source["sha256"] or len(film["ticks"]) != 192:
        raise ValueError("影片与实机采集档案不一致")
    files = ["film.json", OUT.name + ".mp4", "index.html"]
    if OUT.name in {"shoal","fin"}:
        files.append("gaps.json")
    if OUT.name in {"fan", "gilt"}:
        files.append("continuity.json")
    for group in items:
        name = group["name"]
        files.extend([name + "/plan.json", name + "/summary.json"])
        if group["repeats"]:
            files.append(name + "/recheck.json")
            if any("quiet" in r for r in group["repeats"]):
                files.append(name + "/quiet.json")
        files.extend(f"{name}/{key}/{view}/exact/{t:04d}.png"
                     for key in (p["key"] for p in group["panels"]) for view in VIEWS for t in group["shots"])
    with ZipFile(path, "x") as z:
        for rel in sorted(files):
            z.write(OUT / rel, rel)


def main():
    global OUT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profiles", nargs="*", type=Path, help="按展页顺序提供各组采集目录")
    parser.add_argument("--bundle", type=Path, help="将影片和网页用到的图片打入新 ZIP")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--fin",action="store_true",help="原版、外观与智能采样三组对照")
    mode.add_argument("--shoal",action="store_true",help="动态附着 · 游鳞、一尾与逐香")
    mode.add_argument("--ripple",action="store_true",help="子图案 · 星漪、微澜与香痕")
    mode.add_argument("--rain", action="store_true", help="粒子事件 · 星雨、点星与留香")
    mode.add_argument("--meteor", action="store_true", help="接力与离场 · 星落、余芒与风种")
    mode.add_argument("--ever", action="store_true", help="驻留与接力 · 长明、六芒与凝光")
    mode.add_argument("--aster",action="store_true",help="连续编队 · 星绽、月弦与露华")
    mode.add_argument("--crown",action="store_true",help="星冕、月弧与凝露")
    mode.add_argument("--tempo",action="store_true",help="合星、等距、一线与同步回归")
    mode.add_argument("--river",action="store_true",help="引星、疏星与归萤")
    mode.add_argument("--firefly", action="store_true", help="流萤、萤火、星屑三组对照")
    mode.add_argument("--gilt", action="store_true", help="飞金、疏金、鳞光三组对照")
    mode.add_argument("--fan", action="store_true", help="游金、流光、微光三组对照")
    args = parser.parse_args()
    pairs = FIN_PAIRS if args.fin else SHOAL_PAIRS if args.shoal else RIPPLE_PAIRS if args.ripple else RAIN_PAIRS if args.rain else METEOR_PAIRS if args.meteor else EVER_PAIRS if args.ever else ASTER_PAIRS if args.aster else CROWN_PAIRS if args.crown else TEMPO_PAIRS if args.tempo else RIVER_PAIRS if args.river else FIREFLY_PAIRS if args.firefly else GILT_PAIRS if args.gilt else FAN_PAIRS if args.fan else PAIRS
    OUT = DIST / "studies" / ("fin" if args.fin else "shoal" if args.shoal else "ripple" if args.ripple else "rain" if args.rain else "meteor" if args.meteor else "ever" if args.ever else "aster" if args.aster else "crown" if args.crown else "tempo" if args.tempo else "river" if args.river else "firefly" if args.firefly else "gilt" if args.gilt else "fan" if args.fan else "glow")
    dirs = args.profiles or [OUT / p[0] for p in pairs]
    if len(dirs) != len(pairs):
        parser.error(f"按顺序提供 {len(pairs)} 份实机目录，或留空重建已有展页")
    items = [collect(d, p) for d, p in zip(dirs, pairs)]
    template = Path(__file__).with_name("glow_report.html").read_text(encoding="utf-8")
    if args.fin:
        template = (template.replace("蝶梦与花信","锦游、白描与蝶醒").replace("0.37","0.50")
                    .replace("glow.mp4","fin.mp4").replace("流光近景","锦游近景")
                    .replace("repeat(2,minmax","repeat(3,minmax").replace("两边为","三栏为")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。锦游近景由六轮逐刻采集各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.shoal:
        template = (template.replace("蝶梦与花信","灯河与花信 · 动态附着").replace("0.37","0.49")
                    .replace("glow.mp4","shoal.mp4").replace("流光近景","游鳞近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。游鳞近景由六轮逐刻采集各取 32 帧，按每秒 20 帧合成，无声。"))
    if args.ripple:
        template = (template.replace("蝶梦与花信","灯河与花信 · 子图案").replace("0.37","0.48")
                    .replace("glow.mp4","ripple.mp4").replace("流光近景","星漪近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。星漪近景取自六轮逐刻采集，各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.rain:
        template = (template.replace("蝶梦与花信","灯河与花信 · 粒子事件").replace("0.37","0.47")
                    .replace("glow.mp4","rain.mp4").replace("流光近景","星雨近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。星雨近景取自六轮逐刻采集，各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.meteor:
        template = (template.replace("蝶梦与花信","灯河与花信 · 接力与离场").replace("0.37","0.46")
                    .replace("glow.mp4","meteor.mp4").replace("流光近景","星落近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。星落近景取自六轮逐刻采集，各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.ever:
        template = (template.replace("蝶梦与花信","灯河与花信 · 驻留与接力").replace("0.37","0.45")
                    .replace("glow.mp4","ever.mp4").replace("流光近景","长明近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。长明近景取自六轮逐刻采集，各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.aster:
        template = (template.replace("蝶梦与花信","灯河与花信 · 连续编队").replace("0.37","0.44")
                    .replace("glow.mp4","aster.mp4").replace("流光近景","星绽近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。星绽近景取自六轮逐刻采集，各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.crown:
        template = (template.replace("蝶梦与花信","灯河与花信 · 编队对照").replace("0.37","0.43")
                    .replace("glow.mp4","crown.mp4").replace("流光近景","星冕近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。星冕近景从六轮逐刻采集各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.tempo:
        template = (template.replace("蝶梦与花信","灯河与花信 · 同步对照").replace("0.37","0.42")
                    .replace("glow.mp4","tempo.mp4").replace("流光近景","合星近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。合星近景从 6 轮逐刻采集各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.river:
        template = (template.replace("蝶梦与花信","灯河与花信").replace("0.37","0.41")
                    .replace("glow.mp4","river.mp4").replace("流光近景","引星近景")
                    .replace("帧率上限 120 FPS。","帧率上限 120 FPS。引星近景从 6 轮逐刻采集各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.firefly:
        template = (template.replace("蝶梦与花信", "花信与蝶梦").replace("0.37", "0.40")
                    .replace("glow.mp4", "firefly.mp4").replace("流光近景", "流萤近景")
                    .replace("帧率上限 120 FPS。", "帧率上限 120 FPS。流萤近景从 6 轮逐刻采集各取 32 帧，以每秒 20 帧合成，无声。"))
    if args.fan or args.gilt:
        scans = json.loads((OUT / "continuity.json").read_bytes())
        for group, spec in zip(items, pairs):
            for panel, name in zip(group["panels"], spec[1]):
                scan = scans[name]
                source = ROOT / "examples" / (name + ".mcfx.json")
                if (hashlib.sha256(source.read_bytes()).hexdigest() != scan["source"]
                        or len(scan["counts"]) != 184 or scan["threshold"] != 0.015):
                    raise ValueError(f"需要重新计算流光覆盖 {name}")
                panel["scan"] = scan
        template = (template.replace("蝶梦与花信", "折扇与蝶梦").replace("0.37", "0.38")
                    .replace("glow.mp4", "fan.mp4").replace("流光近景", "游金近景")
                    .replace("<footer>", '<footer><a href="continuity.json">逐刻覆盖</a>')
                    .replace("</footer>", "<p>高亮数由引擎逐刻比较开启和关闭所选光带时的最终发射色，任一 RGB 通道变化超过 0.015 即计入。只统计扇缘或单只上翅金环。实机画面还含上几刻残留的粒子。</p></footer>"))
        if args.gilt:
            if args.bundle and any(not item["repeats"] for item in items):
                raise ValueError("请从已归档的首测及复测目录生成交付包")
            template = (template.replace("0.38", "0.39").replace("fan.mp4", "gilt.mp4")
                        .replace("帧率上限 120 FPS。", "帧率上限 120 FPS。飞金近景由 6 轮逐刻采集各取连续 32 帧，以每秒 20 帧合成，无声。")
                        .replace("游金近景", "飞金近景").replace("折扇与蝶梦", "离开曲面的光")
                        .replace("实机画面还含", "高亮数不含独立轨迹。实机画面还含"))
    if args.shoal or args.fin:
        import sys
        sys.path.insert(0, str(ROOT.parent / "servers" / "observer"))
        import stalls
        gaps = stalls.study(OUT)
        (OUT / "gaps.json").write_text(json.dumps(gaps, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        template = template.replace("</footer>", stalls.panel(gaps) + "</footer>")
        if gaps["blocked"]:
            print("收包回归需要复核，原始数据与告警全部保留。")
    page = template.replace("/*STUDIES*/[]", json.dumps(items, ensure_ascii=False))
    (OUT / "index.html").write_text(page, encoding="utf-8")
    if args.bundle:
        bundle(args.bundle, items)
    print(OUT / "index.html")


if __name__ == "__main__":
    main()
