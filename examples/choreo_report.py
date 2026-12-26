"""Verify the motion and skeleton studies, keep first trials and optional alternating repeats."""
import argparse
import json
import shutil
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
    parser.add_argument('--mirror', action='store_true')
    parser.add_argument('--wind',action='store_true')
    parser.add_argument('--fall',action='store_true')
    parser.add_argument('--feather',action='store_true')
    parser.add_argument('--plume',action='store_true')
    args=parser.parse_args()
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
    HERE=DIST/"studies"/kind
    GALLERY=HERE/"gallery"
    if len(args.profiles) not in (0,len(GROUPS)):
        parser.error(f"请按顺序提供 {len(GROUPS)} 个系列的实测目录")
    archives,groups=[],[]
    for i,(name,ids) in enumerate(GROUPS):
        home=HERE/name
        home.mkdir(exist_ok=True,parents=True)
        if args.profiles:
            for file in ["profile.zip","plan.json","summary.json"]:
                src=args.profiles[i]/file
                if (home/file).exists():
                    if not (home/file).samefile(src) and (home/file).read_bytes()!=src.read_bytes():
                        raise ValueError("请保留首测，使用复测脚本")
                else:
                    shutil.copyfile(src,home/file)
        archives.append(home/"profile.zip")
        # The last lamp spark can survive 72 ticks at a grain multiplier of 1.8.
        tail = 80 if args.mirror and name == "practice" else 40
        groups.append(corpus(name, ids, archives[-1], home=HERE, titles=TITLES,
                             duration=durations[i], tail=tail))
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
                for view in a["views"]:
                    for key in "ABC"[:len(a["packs"])]:
                        file=f"{key}/{view}/exact/raw.json"
                        if z.read(file)!=first.read(file):
                            raise ValueError("精确基准改变")
            archives.append(extra)
            timing_report.report(HERE/group/stage,[extra])
            rows.extend(json.loads((HERE/group/stage/"diagnosis.json").read_bytes()))
    from collections import Counter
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
                out.writestr(Path(path).name,guide)
            out.write(ROOT.parent/"servers/observer/README.md","OBSERVER.md")

if __name__=="__main__":
    main()
