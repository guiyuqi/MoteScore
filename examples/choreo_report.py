"""Verify the motion and skeleton studies, keep first trials and optional alternating repeats."""
import argparse
import hashlib
import json
import re
import shutil
from collections import Counter
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
from rig_report import ROOT, DIST, VIEWS, corpus, timing_report

CHOREO = [('dragons',('coil','brush')),('koi',('carp','tide_r','tide'))]
OLD_TITLES = dict(coil='盘龙',brush='行墨',carp='灵鲤 · 原版',tide_r='洄游 · 整移',tide='洄游 · 逐节跟随')


POSE = [('birds',('crane','egret')),('dragons',('coil','glanceb','glance'))]
POSE_TITLES = dict(crane='惊鸿',egret='一羽',coil='盘龙 · 原版',glanceb='回眸 · 姿态',glance='回眸 · 动态约束')

RETARGET = [('birds',('luan','suling')),('dragons',('whelp_a','whelp_b','whelp'))]
RETARGET_TITLES = dict(luan='青鸾',suling='素翎',whelp_a='幼龙 · 基础映射',whelp_b='幼龙 · 比例适配',whelp='幼龙 · 接触保护')

PLUME = [('birds',('liuyu','yihen')),('dragons',('orb_a','orb_b','orb'))]
PLUME_TITLES = dict(liuyu='流羽', yihen='一痕', orb_a='衔光 · 原版', orb_b='衔光 · 固定配额', orb='衔光 · 智能调配')

FEATHER = [('birds',('luoyu','yiling')),('dragons',('tuzhu_a','tuzhu_b','tuzhu'))]
FEATHER_TITLES = dict(luoyu='落羽', yiling='一翎', tuzhu_a='吐珠 · 衔光', tuzhu_b='吐珠 · 固定配额', tuzhu='吐珠 · 智能调配')

FALL = [('birds', ('yuyu','shuyu')), ('dragons', ('beads_a','beads_b','beads')),
        ('practice', ('pop57','ember57','edge57'))]
FALL_TITLES = dict(yuyu='羽雨', shuyu='疏羽', beads_a='连珠 · 吐珠原版', beads_b='连珠 · 固定配额',
                   beads='连珠 · 智能调配', pop57='白色爆破', ember57='篝火余烬', edge57='剑锋火星')

WIND = [('birds', ('huifeng','breeze')), ('dragons', ('orbs_a','orbs_b','orbs')),
        ('practice', ('wind58','leaf58','pull58'))]
WIND_TITLES = dict(huifeng='回风',breeze='轻风',orbs_a='环珠 · 连珠原版',orbs_b='环珠 · 引力',orbs='环珠 · 智能调配',wind58='风吹余烬',leaf58='落叶回旋',pull58='灵气归心')

MIRROR = [('birds', ('xianyue', 'yuebai')),
          ('dragons', ('mz_a', 'mz_b', 'mingzhu')),
          ('practice', ('lamp59', 'stars59', 'bird59'))]
MIRROR_TITLES = dict(xianyue='衔月', yuebai='月白', mz_a='明珠 · 环珠原版',
                     mz_b='明珠 · 手工分层', mingzhu='明珠 · 动态留白',
                     lamp59='灯下浮尘', stars59='双星交错', bird59='飞鸟穿月')


CONTACT = [('water', ('dianbo', 'yidi')),
           ('swallow', ('xy_a', 'xy_b', 'xy_c')),
           ('practice', ('spark60', 'rain60', 'veil60'))]
CONTACT_TITLES = dict(dianbo='点波', yidi='一滴', xy_a='衔月 · 固定水纹',
                      xy_b='衔月 · 自动接触', xy_c='衔月 · 完整交互',
                      spark60='火星落地', rain60='雨落池塘', veil60='穿越光幕')


EAVES = [('roof', ('yanyu', 'yudi')),
         ('pond', ('pond_a', 'pond_b', 'pond_c')),
         ('practice', ('wall61', 'slip61', 'leaf61'))]
EAVES_TITLES = dict(yanyu='檐雨', yudi='余滴', pond_a='雨落池塘 · 原版',
                    pond_b='雨落池塘 · 独立发射', pond_c='雨落池塘 · 风与石',
                    wall61='火星撞墙', slip61='水珠滑落', leaf61='落叶归根')


BAMBOO = [('reed', ('tingzhu', 'yiqing')),
          ('ramp', ('slip_a', 'slip_b', 'slip_c')),
          ('practice', ('edge62', 'spin62', 'flow62'))]
BAMBOO_TITLES = dict(tingzhu='听竹', yiqing='一倾', slip_a='水珠滑落 · 原版',
                     slip_b='水珠滑落 · 绑定', slip_c='水珠滑落 · 倾转',
                     edge62='斜面描边', spin62='旋盾弹火', flow62='两段引流')


def contact_resume(directory, archive):
    """Verify the paused camera pass against the final archive, including images."""
    def read(file):
        return json.loads((directory / file).read_bytes())

    interrupted = (directory / "interrupted.json").is_file()
    start = read("interrupted.json" if interrupted else "pass-one.json")
    finish = read("checkpoint.json")
    pause = read("pause.json")
    resumed = read("resumed.json")
    confirmed = read("verified.json")
    kept = start["passes"]
    remaining = set(finish["passes"]) - set(kept)
    if (not kept or not remaining or len(finish["passes"]) != 24
            or (not interrupted and set(kept) != {"A/front/exact"})
            or any(finish["passes"].get(phase) != evidence for phase, evidence in kept.items())
            or start["plan"] != finish["plan"]
            or pause["verified"] != len(kept) or pause["pending"] != sorted(remaining)
            or pause["needsRollback"] != interrupted
            or resumed["verified"] != 24 or resumed["reused"] != len(kept)
            or confirmed["verified"] != 24
            or any(step["needsRollback"] or step["pending"] for step in (resumed, confirmed))):
        raise ValueError("续测前后已提交的轮次或采集计划不一致")
    with ZipFile(archive) as z:
        if hashlib.sha256(z.read("plan.json")).hexdigest() != start["plan"]:
            raise ValueError("首次采集计划与留档不符")
        for phase, evidence in finish["passes"].items():
            for name, digest in evidence["files"].items():
                if hashlib.sha256(z.read(f"{phase}/{name}")).hexdigest() != digest:
                    raise ValueError(f"{phase}/{name} 与已复核的采集记录不符")


def contact_samples(archive, group, *, timeline=False):
    """Use the same exact pass as the gallery PNG for every displayed count."""
    with ZipFile(archive) as z:
        plan = json.loads(z.read("plan.json"))
        if plan["version"] != "1.21.8" or plan["lighting"] != "studio" or plan["aim"] != 3.15:
            raise ValueError("接触实测版本、灯光或瞄准高度不同")
        if timeline and (len(plan["shots"]) != 27 or plan["shots"] != sorted(set(plan["shots"]))
                         or plan["shots"][0] < 0 or plan["shots"][-1] >= plan["length"]):
            raise ValueError("采样画面须有 27 个按时间排列且不重复的刻")
        for key, item, pack in zip("ABC", group["ids"], plan["packs"]):
            expected = None
            for view in VIEWS:
                for phase in ("exact", "live-1"):
                    raw = json.loads(z.read(f"{key}/{view}/{phase}/raw.json"))
                    if (raw["width"], raw["height"], raw["maxFps"]) != (1280, 720, 120):
                        raise ValueError("实机画面尺寸或帧率设置不符")
                    if timeline and any(f["tick"] != i for i, f in enumerate(raw["fences"])):
                        raise ValueError(f"{item['id']} / {view} / {phase} 收包时间轴缺帧或错位")
                    counts = [(f["packets"], f["requested"]) for f in raw["fences"]]
                    if len(counts) != plan["length"] or (expected is not None and counts != expected):
                        raise ValueError(f"{item['id']} 不同机位逐刻发射不一致")
                    packets = [p for p, _ in counts]
                    if sum(packets) != item["particle_commands"] or max(packets) != item["peak_sites"]:
                        raise ValueError(f"{item['id']} 实收粒子包总量或峰值与编译清单不一致")
                    if any(p or n for p, n in counts[pack["duration"]:]):
                        raise ValueError("停发后尾段仍有发包")
                    expected = counts
                    if phase == "exact":
                        if timeline:
                            ticks = list(range(plan["length"]))
                            if [row["tick"] for row in raw["samples"]] != ticks:
                                raise ValueError(f"{item['id']} 逐刻回放的时间轴缺帧或错位")
                            item["packets"] = packets
                            item["views"][view]["alive"] = [sample["alive"] for sample in raw["samples"]]
                        item["views"][view]["at"] = [
                            [counts[t][0], raw["samples"][t]["alive"]] for t in plan["shots"]]


def emission_track(archive, run):
    """Compare fenced emissions, not the random lifetime of client dust."""
    raw = json.loads(archive.read(f"{run}/raw.json"))
    samples = raw["samples"]
    if (not samples or any(s["evicted"] for s in samples)
            or samples[-1]["alive"] or samples[-1]["pending"]):
        raise ValueError(f"{run} 发现粒子驱逐或尾段残留")
    fences = raw["fences"]
    if any(f["tick"] != i for i, f in enumerate(fences)):
        raise ValueError(f"{run} 逐刻记录缺帧或错位")
    return [(f["tick"], f["packets"], f["requested"]) for f in fences]


def slip_reference(reference, current):
    """The same effect changed from slot B in the 0.61 exercises to slot A."""
    with ZipFile(reference) as old, ZipFile(current) as new:
        a, b = [json.loads(z.read("plan.json")) for z in (old, new)]
        for field in ("version", "views", "shots", "length", "runs", "lighting", "aim"):
            if a[field] != b[field]:
                raise ValueError(f"水珠滑落两版的采集设置不同 · {field}")
        before, after = a["packs"][1], b["packs"][0]
        if (before["id"], after["id"]) != ("slip61", "slip_a") or before["costs"] != after["costs"]:
            raise ValueError("基准应为 0.61 练习组的水珠滑落，且命令预算应与原版相同")
        for view in VIEWS:
            for phase in ("exact", "live-1"):
                run = f"{view}/{phase}"
                if emission_track(old, f"B/{run}") != emission_track(new, f"A/{run}"):
                    raise ValueError(f"水珠滑落与 0.61 的逐刻发射不同 · {run}")
    print("水珠滑落与 0.61 四机位的逐刻、实时收包及发射数量一致")


def verify_static_binding(folder, variants):
    """Binding may reorder layers. Each tick must still emit identical particles."""
    def particles(item):
        name, packets = item["id"], item["packets"]
        rows = Counter()
        with ZipFile(pack_path(folder, name)) as pack:
            # Several ticks may share a compiled frame, including non-adjacent ticks.
            ns = json.loads(pack.read("mcfx-manifest.json"))["namespace"]
            root = f"data/{ns}/function"
            schedule = pack.read(f"{root}/tick.mcfunction").decode("utf-8")
            rule = re.compile(r"matches (\d+)(?:\.\.(\d+))? run function "
                              + re.escape(ns) + r":frames/(\d+)$", re.MULTILINE)
            for start, end, frame in rule.findall(schedule):
                if not 0 <= int(start) <= int(end or start) < len(packets):
                    raise ValueError(f"{name} 帧调度范围越界")
                commands = pack.read(f"{root}/frames/{frame}.mcfunction").splitlines()
                for tick in range(int(start), int(end or start) + 1):
                    rows.update((tick, line) for line in commands if line.startswith(b"particle "))
        counts = [0] * len(packets)
        for (tick, _), count in rows.items():
            counts[tick] += count
        if counts != packets:
            raise ValueError(f"{name} 逐刻调度与实收包数不同")
        return rows

    source, bound = map(particles, variants[:2])
    if source != bound:
        raise ValueError("水珠滑落绑定前后的逐刻粒子指令不一致")
    print(f"水珠滑落原版与静态绑定版逐刻一致，共 {sum(source.values())} 条粒子指令")


def pack_path(folder, name):
    for path in [folder/"legacy",DIST]:
        file=path/f"{name}-1.21.8.zip"
        if file.exists():
            return file
    raise FileNotFoundError(name)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('profiles',type=Path,nargs='*')
    parser.add_argument('--archive',action='store_true')
    parser.add_argument('--pose',action='store_true')
    parser.add_argument('--retarget',action='store_true')
    parser.add_argument('--contact', action='store_true')
    parser.add_argument('--eaves', action='store_true')
    parser.add_argument('--bamboo', action='store_true')
    parser.add_argument('--slip61', type=Path, help='为 --bamboo 指定 0.61 练习组的 profile.zip，逐刻核对水珠滑落')
    parser.add_argument('--mirror', action='store_true')
    parser.add_argument('--wind',action='store_true')
    parser.add_argument('--fall',action='store_true')
    parser.add_argument('--feather',action='store_true')
    parser.add_argument('--plume',action='store_true')
    args=parser.parse_args()
    if args.slip61 and not args.bamboo:
        parser.error('--slip61 需配合 --bamboo')
    version,kind,durations,passes=("0.53.0","pose",[240,260],8) if args.pose else ("0.52.0","choreo",[260,184],9)
    GROUPS,TITLES=(POSE,POSE_TITLES) if args.pose else (CHOREO,OLD_TITLES)
    if args.retarget:
        version,kind,durations,passes="0.54.0","retarget",[240,260],8
        GROUPS,TITLES=RETARGET,RETARGET_TITLES
    if args.plume:
        version,kind,durations,passes="0.55.0","plume",[240,260],8
        GROUPS,TITLES=PLUME,PLUME_TITLES
    if args.feather:
        version,kind,durations,passes="0.56.0","feather",[240,260],8
        GROUPS,TITLES=FEATHER,FEATHER_TITLES
    if args.wind:
        version,kind,durations,passes="0.58.0","wind",[240,260,184],8
        GROUPS,TITLES=WIND,WIND_TITLES
    if args.fall:
        version,kind,durations,passes="0.57.0","fall",[240,260,184],8
        GROUPS,TITLES=FALL,FALL_TITLES
    if args.mirror:
        version,kind,durations,passes="0.59.0","mirror",[240,260,184],8
        GROUPS,TITLES=MIRROR,MIRROR_TITLES
    if args.contact:
        version, kind, durations, passes = "0.60.0", "contact", [240, 240, 184], 8
        GROUPS, TITLES = CONTACT, CONTACT_TITLES
    if args.eaves:
        version, kind, durations, passes = "0.61.0", "eaves", [240, 184, 184], 8
        GROUPS, TITLES = EAVES, EAVES_TITLES
    if args.bamboo:
        version, kind, durations, passes = "0.62.0", "bamboo", [240, 184, 184], 8
        GROUPS, TITLES = BAMBOO, BAMBOO_TITLES
    contact_study = kind in {"contact", "eaves", "bamboo"}
    timeline_study = kind in {"eaves", "bamboo"}
    HERE=DIST/"studies"/kind
    GALLERY=HERE/"gallery"
    if len(args.profiles) not in (0,len(GROUPS)):
        parser.error(f"请按顺序提供 {len(GROUPS)} 个系列的实测目录")
    archives,groups=[],[]
    for i,(name,ids) in enumerate(GROUPS):
        home=HERE/name
        home.mkdir(exist_ok=True,parents=True)
        if args.profiles:
            files = ["profile.zip", "plan.json", "summary.json"]
            if contact_study and (args.profiles[i] / "checkpoint.json").exists():
                files.append("checkpoint.json")
            for file in files:
                src=args.profiles[i]/file
                if (home/file).exists():
                    if not (home/file).samefile(src) and (home/file).read_bytes()!=src.read_bytes():
                        raise ValueError("请保留首测，使用复测脚本")
                else:
                    shutil.copyfile(src,home/file)
        archives.append(home/"profile.zip")
        # The last lamp spark can survive 72 ticks at a grain multiplier of 1.8.
        tail = 80 if contact_study or (args.mirror and name == "practice") else 40
        groups.append(corpus(name, ids, archives[-1], home=HERE, titles=TITLES,
                             duration=durations[i], tail=tail))
        if contact_study:
            contact_samples(archives[-1], groups[-1], timeline=timeline_study)
            if (home / "pass-one.json").is_file() or (home / "interrupted.json").is_file():
                contact_resume(home, archives[-1])
    if args.bamboo:
        verify_static_binding(HERE / "ramp", groups[1]["ids"])
    if args.slip61:
        slip_reference(args.slip61, HERE / "ramp" / "profile.zip")
    timing_report.report(HERE,archives)
    rows=json.loads((HERE/'diagnosis.json').read_bytes())
    for g in groups:
        for p in g['ids']:
            for view,item in p['views'].items():
                row,=[r for r in rows if r["id"]==p["id"] and r["view"]==view]
                item.update(gap=row["longest"]["elapsedMs"],stalls=len(row["stalls"]),
                            server=row["maxTickMs"],frame=row["maxFrame"],low=row["clientFrames"]["low"])
            print(p["id"],p["peak_sites"],p["particle_commands"],max(x["live-1"] for x in p["views"].values()))
    (HERE/"art.json").write_text(json.dumps(groups,ensure_ascii=False,indent=2))
    for group,_ in GROUPS:
        for stage in ["recheck","quiet","client"]:
            extra=HERE/group/(stage+".zip")
            if not extra.exists():
                continue
            with ZipFile(extra) as z,ZipFile(HERE/group/"profile.zip") as first:
                a=json.loads(z.read("plan.json"))
                b=json.loads(first.read("plan.json"))
                if a["packs"]!=b["packs"] or a["runs"]!=2:
                    raise ValueError("复测与首测数据包不同")
                if timeline_study:
                    # Only camera selection and repeat count may differ. Preserve
                    # the original lighting, timeline and shot list for comparison.
                    if (not a["views"] or not set(a["views"]) <= set(b["views"])
                            or len(set(a["views"])) != len(a["views"])
                            or a != dict(b, views=a["views"], runs=2)):
                        raise ValueError("复测机位或采集设置与首测不一致")
                for view in a["views"]:
                    for key in "ABC"[:len(a["packs"])]:
                        file=f"{key}/{view}/exact/raw.json"
                        if z.read(file)!=first.read(file):
                            raise ValueError("精确基准改变")
                        if args.bamboo:
                            expected = emission_track(first, f"{key}/{view}/exact")
                            for repeat in (1, 2):
                                run = f"{key}/{view}/live-{repeat}"
                                if emission_track(z, run) != expected:
                                    raise ValueError(f"{group}/{run} 与首测的逐刻发射不同")
            archives.append(extra)
            timing_report.report(HERE/group/stage,[extra])
            rows.extend(json.loads((HERE/group/stage/"diagnosis.json").read_bytes()))
    counts=Counter((r['id'],phase) for r in rows for phase in {s['phase'] for s in r['stalls']})
    repeated=[dict(id=k[0],phase=k[1],runs=v) for k,v in counts.items() if v>=2]
    (HERE/'gaps.json').write_text(json.dumps(dict(blocked=bool(repeated),repeated=repeated,runs=rows),ensure_ascii=False,indent=2))
    notes=[]
    for r in rows:
        if r["stalls"] or r["maxFrame"]>50 or r["test"]!="profile":
            if kind != "choreo":
                notes.append(dict(id=r["id"],view=r["view"],test=r["test"],trial=r["trial"],
                                  gap=r["longest"]["elapsedMs"],frame=r["maxFrame"],
                                  stalls=[f"第 {h['tick']} 刻 · {h['stage']}" for h in r["stalls"]]))
                continue
            notes.append(f"{TITLES[r['id']]} · {r['view']} · {r['test']} #{r['trial']}　最长标记间隔 {r['longest']['elapsedMs']} ms　最长帧 {r['maxFrame']} ms")
    template=Path(__file__).with_name(kind+"_gallery.html").read_text()
    if args.bamboo:
        trials = []
        for test, title in (("profile", "首测"), ("recheck", "正逆序复测"),
                            ("quiet", "追加复测"), ("client", "客户端复核")):
            runs = [r for r in rows if r["test"] == test]
            if runs:
                trials.append(dict(title=title, runs=len(runs),
                                   gaps=sum(len(r["stalls"]) for r in runs),
                                   frames=sum(r["clientFrames"]["over"][0] for r in runs)))
        warnings = []
        for issue in repeated:
            first = next(r for r in rows if r["id"] == issue["id"]
                         and any(s["phase"] == issue["phase"] for s in r["stalls"]))
            warnings.append(dict(issue, view=first["view"]))
        history = dict(warnings=warnings, trials=trials)
        template = template.replace("/*HISTORY*/{}", json.dumps(history, ensure_ascii=False))
    if args.mirror:
        # Keep the complete first take, which ended before the last large
        # particles had expired. Never splice independent Observer sessions.
        short = HERE / "practice/tail40/profile.zip"
        with ZipFile(short) as original, ZipFile(HERE / "practice/profile.zip") as longer:
            first = json.loads(original.read("plan.json"))
            second = json.loads(longer.read("plan.json"))
            if (first["length"] != 224 or second["length"] != 264 or
                    any(first[k] != second[k] for k in ("views", "packs", "lighting", "aim", "version", "runs"))):
                raise ValueError("练习尾段对照的机位、时长或版本不符")
            for angle in first["views"]:
                for key in "ABC":
                    for phase in ("exact", "live-1"):
                        path = f"{key}/{angle}/{phase}/raw.json"
                        a = json.loads(original.read(path))
                        b = json.loads(longer.read(path))
                        def trace(run):
                            return [(t["tick"], t["packets"], t["requested"]) for t in run["fences"]]
                        if (a["plan"]["id"] == b["plan"]["id"] or len(a["fences"]) != 224 or
                                trace(a) != trace(b)[:224] or any(t["packets"] or t["requested"] for t in b["fences"][184:])):
                            raise ValueError(f"练习尾段证据不一致 {path}")
        archives.append(short)
        archives.extend((HERE / "dragons/interrupted").glob("*/raw.json"))
        pixels=HERE/"dragons/pixels.json"
        if args.archive or pixels.exists():
            import mirror_pixels
            with ZipFile(HERE/"dragons/profile.zip") as base:
                first=json.loads(base.read("plan.json"))
            mirror_pixels.verify_packs(first)
            actual=mirror_pixels.audit(first)
            if actual != json.loads(pixels.read_bytes()):
                raise ValueError("侧面实拍像素统计已变化，请重新运行 mirror_pixels.py")
            template=template.replace("/*PIXELS*/[]",json.dumps(actual["summary"]))
            archives.extend([pixels,HERE/"dragons/side-2.zip",HERE/"dragons/side-3.zip"])
    (GALLERY/"index.html").write_text(template.replace('/*ART*/[]',json.dumps(groups,ensure_ascii=False))
                                    .replace('/*REPEATS*/[]',json.dumps(notes,ensure_ascii=False)))
    if not (HERE/"film.json").exists():
        return
    film=json.loads((HERE/"film.json").read_text())
    if film["sha256"]!=groups[0]["ids"][0]["sha"] or len(film["ticks"])!=32*passes or len(film["passes"])!=passes:
        raise ValueError("录制版本或时长不同")
    if contact_study:
        with ZipFile(archives[0]) as first:
            live = json.loads(first.read("A/front/live-1/raw.json"))
        expected = [[f["packets"], f["requested"]] for f in live["fences"][:32 * passes]]
        if (film["view"], film["aim"], film["fps"], film["ticks"]) != ("front", 3.15, 20, expected):
            raise ValueError(f"{TITLES[GROUPS[0][1][0]]}短片与实时首测的拍摄设置或逐刻发射数不一致")
        for name, _ in GROUPS:
            for record in ("checkpoint", "pass-one", "interrupted", "pause", "resumed", "verified"):
                evidence = HERE / name / f"{record}.json"
                if evidence.is_file():
                    archives.append(evidence)
    shutil.copyfile(HERE/(kind+".mp4"),GALLERY/(kind+".mp4"))
    if args.archive:
        with ZipFile(DIST/f'MCFX-Observer-{version}-{kind}.zip','w',ZIP_DEFLATED,compresslevel=2) as out:
            for path in GALLERY.rglob('*'):
                if path.is_file():
                    out.write(path,path.relative_to(GALLERY))
            for path in [*archives,*[HERE/name for name in ["art.json","gaps.json","diagnosis.csv","diagnosis.json","film.json"]]]:
                out.write(path,"measurements/"+str(path.relative_to(HERE)))
            for path in ([] if kind != "choreo" else (DIST/"studies/frames").rglob("*")):
                if path.is_file():
                    out.write(path,path.relative_to(DIST/"studies"))
            for name in TITLES:
                path=pack_path(HERE/next(g for g,ids in GROUPS if name in ids),name)
                out.write(path,"packs/"+path.name)
                out.write(ROOT/f"examples/{name}.mcfx.json",f"sources/{name}.mcfx.json")
            for path in [f"examples/{kind.upper()}.md"] + (["docs/FRAMES.md"] if kind == "choreo" else []):
                guide=(ROOT/path).read_text(encoding="utf-8")
                guide=guide.replace(f"../dist/studies/{kind}/gallery/","")
                guide=guide.replace("../dist/studies/frames/","frames/")
                guide=guide.replace("../../servers/observer/README.md","OBSERVER.md")
                if contact_study:
                    tool = {"contact": "CONTACT", "eaves": "INDEPENDENT", "bamboo": "SURFACE"}[kind]
                    handbook = f"{kind.upper()}-TOOLS.md"
                    guide = guide.replace(f"../docs/{tool}.md", handbook)
                    manual = (ROOT / f"docs/{tool}.md").read_text(encoding="utf-8")
                    manual = manual.replace(f"../examples/{kind.upper()}.md", f"{kind.upper()}.md")
                    if timeline_study:
                        # The portable gallery only ships this study's assets.
                        manual = re.sub(r"\[([^\]]+)\]\((?:CONTACT|INDEPENDENT)\.md\)", r"「\1」", manual)
                        guide = guide.replace(f"../dist/studies/{kind}/", "measurements/")
                    out.writestr(handbook, manual.replace(f"../dist/studies/{kind}/gallery/", ""))
                    for resource in (f"images/{kind}.png", "RECOVERY.md"):
                        out.write(ROOT / "docs" / resource, resource)
                out.writestr(Path(path).name,guide)
            out.write(ROOT.parent/"servers/observer/README.md","OBSERVER.md")

if __name__=="__main__":
    main()
