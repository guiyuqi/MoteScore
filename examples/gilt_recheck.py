"""Repeat one 0.39–0.50 camera comparison twice, keeping the first run intact."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import shutil
import sys
import tempfile
from zipfile import ZipFile, ZIP_DEFLATED

from glow_report import DIST, FIN_PAIRS, SHOAL_PAIRS, RIPPLE_PAIRS, RAIN_PAIRS, METEOR_PAIRS, EVER_PAIRS, ASTER_PAIRS, CROWN_PAIRS, TEMPO_PAIRS, RIVER_PAIRS, FIREFLY_PAIRS, GILT_PAIRS, ROOT, VIEWS, measured

sys.path.insert(0, str(ROOT.parent / "servers/observer"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("group", choices=sorted({pair[0] for pair in (*GILT_PAIRS, *FIREFLY_PAIRS, *RIVER_PAIRS, *TEMPO_PAIRS, *CROWN_PAIRS, *ASTER_PAIRS, *EVER_PAIRS, *METEOR_PAIRS, *RAIN_PAIRS, *RIPPLE_PAIRS, *SHOAL_PAIRS)}))
    parser.add_argument("view", choices=VIEWS, nargs="+")
    mode=parser.add_mutually_exclusive_group()
    mode.add_argument("--fin",action="store_true",help="原版、外观与智能采样三组对照")
    mode.add_argument("--shoal",action="store_true",help="动态附着 · 游鳞、一尾与逐香")
    mode.add_argument("--ripple",action="store_true",help="子图案 · 星漪、微澜与香痕")
    mode.add_argument("--rain", action="store_true", help="粒子事件 · 星雨、点星与留香")
    mode.add_argument("--meteor", action="store_true", help="接力与离场 · 星落、余芒与风种")
    mode.add_argument("--ever", action="store_true", help="驻留与接力 · 长明、六芒与凝光")
    mode.add_argument("--aster",action="store_true",help="连续编队 · 星绽、月弦与露华")
    mode.add_argument("--crown",action="store_true",help="复测编队组")
    mode.add_argument("--tempo",action="store_true",help="复测合星组")
    mode.add_argument("--river",action="store_true",help="复测灯河组")
    mode.add_argument("--firefly", action="store_true", help="复测流萤组")
    parser.add_argument("--quiet-check", action="store_true", help="另存一组停用并行构建后的实测")
    args = parser.parse_args()
    pairs = FIN_PAIRS if args.fin else SHOAL_PAIRS if args.shoal else RIPPLE_PAIRS if args.ripple else RAIN_PAIRS if args.rain else METEOR_PAIRS if args.meteor else EVER_PAIRS if args.ever else ASTER_PAIRS if args.aster else CROWN_PAIRS if args.crown else TEMPO_PAIRS if args.tempo else RIVER_PAIRS if args.river else FIREFLY_PAIRS if args.firefly else GILT_PAIRS
    if args.group not in {p[0] for p in pairs}:
        parser.error("请选择当前版本中的对照组")
    group = DIST / "studies" / ("fin" if args.fin else "shoal" if args.shoal else "ripple" if args.ripple else "rain" if args.rain else "meteor" if args.meteor else "ever" if args.ever else "aster" if args.aster else "crown" if args.crown else "tempo" if args.tempo else "river" if args.river else "firefly" if args.firefly else "gilt") / args.group
    result = "quiet" if args.quiet_check else "recheck"
    if args.quiet_check and not (group / "recheck.json").exists():
        parser.error("请先完成常规复测")
    if (group / f"{result}.json").exists() or (group / f"{result}.zip").exists():
        parser.error("已有复测，先另行归档以保留记录")
    plan = json.loads((group / "plan.json").read_bytes())
    ids = next(pair[1] for pair in pairs if pair[0] == args.group)
    if tuple(pack["id"] for pack in plan["packs"]) != ids or not set(args.view).issubset(plan["views"]) or len(set(args.view)) != len(args.view):
        parser.error("作品或机位与原始计划不符")
    plan.update(views=args.view, runs=2)
    import lab
    import sampling

    with tempfile.TemporaryDirectory(dir=lab.ROOT) as temp:
        work = Path(temp)
        builds = []
        for name, pack in zip(ids, plan["packs"]):
            target = work / f"{name}.zip"
            source = group / "legacy" / f"{name}-1.21.8.zip"
            shutil.copyfile(source if source.is_file() else DIST / source.name, target)
            info = lab.pack_info(target, name)
            if info["sha256"] != pack["sha256"]:
                raise ValueError(f"{name} 与首测数据包不同")
            builds.append((target, info))
        with sampling.session(plan, work):
            sampling.measure(plan, builds, work, phases=[1, 2])
        rows = []
        with ZipFile(group / "profile.zip") as first, ZipFile(work / "recheck.zip", "x", ZIP_DEFLATED) as archive:
            for view in args.view:
                for key, name in zip("ABC", ids):
                    prefix = f"{key}/{view}"
                    base = json.loads(first.read(f"{prefix}/exact/raw.json"))
                    expected = [(t["tick"], t["packets"], t["requested"]) for t in base["fences"]]
                    runs = [measured(json.loads(first.read(f"{prefix}/live-1/raw.json")))]
                    for n in (1, 2):
                        path = work / prefix / f"live-{n}"
                        for file in path.iterdir():
                            archive.write(file, file.relative_to(work))
                        raw = json.loads((path / "raw.json").read_bytes())
                        if expected != [(t["tick"], t["packets"], t["requested"]) for t in raw["fences"]]:
                            raise ValueError(f"{name} 第 {n} 轮逐刻收包不匹配")
                        runs.append(measured(raw))
                    rows.append(dict(id=name, view=view, first=runs[0], repeats=runs[1:]))
                    print(rows[-1])
            archive.writestr("plan.json", json.dumps(plan))
        shutil.copyfile(work / "recheck.zip", group / f"{result}.zip")
        (group / f"{result}.json").write_text(json.dumps(rows, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
