"""Repeat a flagged camera in alternating order. Never replace the first pass."""
import argparse
import json
import shutil
import tempfile
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

from choreo_report import DIST, VIEWS, CHOREO, POSE, FALL, CONTACT, EAVES, BAMBOO, LOTUS, BLOSSOM, BINDI, LANTERNS, STREAMS, INK, BRUSH, PEN, CLOUD, PEARL, SKIFF, FERRY, LAMP, AUTUMN, FROST, SNOW, REED, WILLOW, KITE, LEAP, EDGE, SWIFT, CONTOUR, pack_path, timing_report
import lab
import sampling


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--contact', action='store_true')
    parser.add_argument('--eaves', action='store_true')
    parser.add_argument('--twins65', action='store_true')
    parser.add_argument('--lantern66', action='store_true')
    parser.add_argument('--stream67', action='store_true')
    parser.add_argument('--ink68', action='store_true')
    parser.add_argument('--brush69', action='store_true')
    parser.add_argument('--pen70', action='store_true')
    parser.add_argument('--pearl84', action='store_true')
    parser.add_argument('--skiff83', action='store_true')
    parser.add_argument('--ferry82', action='store_true')
    parser.add_argument('--lamp81', action='store_true')
    parser.add_argument('--autumn80', action='store_true')
    parser.add_argument('--frost79', action='store_true')
    parser.add_argument('--snow78', action='store_true')
    parser.add_argument('--reed77', action='store_true')
    parser.add_argument('--willow76', action='store_true')
    parser.add_argument('--kite75', action='store_true')
    parser.add_argument('--leap74', action='store_true')
    parser.add_argument('--edge73', action='store_true')
    parser.add_argument('--swift72', action='store_true')
    parser.add_argument('--cloud71', action='store_true')
    parser.add_argument('--blossom', action='store_true')
    parser.add_argument('--lotus', action='store_true')
    parser.add_argument('--bamboo', action='store_true')
    parser.add_argument('--mirror', action='store_true')
    parser.add_argument('--wind',action='store_true')
    parser.add_argument('--fall',action='store_true')
    parser.add_argument('--feather',action='store_true')
    parser.add_argument('--plume',action='store_true')
    parser.add_argument('--retarget',action='store_true')
    parser.add_argument('--pose',action='store_true')
    parser.add_argument('group',choices=sorted({g[0] for g in CHOREO+POSE+FALL+CONTACT+EAVES+BAMBOO+LOTUS+BLOSSOM+BINDI+LANTERNS+STREAMS+INK+BRUSH+PEN+CLOUD+SWIFT+CONTOUR+EDGE+LEAP+KITE+WILLOW}))
    treatment = parser.add_mutually_exclusive_group()
    treatment.add_argument('--pressure', action='store_true', help='单独保存允许并行构建的压力对照，不计入正式结果')
    treatment.add_argument('--client',action='store_true',help='带客户端 GC 计数的独立复核')
    treatment.add_argument('--quiet',action='store_true',help='在构建完成后另存两轮，优先避开自动存档')
    parser.add_argument('views',choices=VIEWS,nargs='+')
    args=parser.parse_args()
    if args.twins65 and args.group not in dict(BINDI):
        parser.error('--twins65 复测组为 duel、timing 或 practice')
    if args.blossom and args.group not in dict(BLOSSOM):
        parser.error('--blossom 复测组为 time、petals 或 practice')
    if args.lotus and args.group not in dict(LOTUS):
        parser.error('--lotus 复测组为 bloom、drop 或 practice')
    if args.bamboo and args.group not in dict(BAMBOO):
        parser.error('--bamboo 复测组为 reed、ramp 或 practice')
    if args.lantern66 and args.group not in dict(LANTERNS):
        parser.error('--lantern66 复测组为 lamps、depth 或 practice')
    if args.stream67 and args.group not in dict(STREAMS):
        parser.error('--stream67 复测组为 flow、lantern 或 practice')
    if args.ink68 and args.group not in dict(INK):
        parser.error('--ink68 复测组为 fish、wake 或 practice')
    if args.brush69 and args.group not in dict(BRUSH):
        parser.error('--brush69 复测组为 stroke、koi、practice 或 moon')
    if args.pen70 and args.group not in dict(PEN):
        parser.error('--pen70 复测组为 orchid、carp 或 practice')
    if args.cloud71 and args.group not in dict(CLOUD):
        parser.error('--cloud71 复测组为 cloud、orchid、practice 或 rush')
    if args.swift72 and args.group not in dict(SWIFT + CONTOUR):
        parser.error('--swift72 复测组为 swift、practice、rush、echo、reprise、guard 或 reverse')
    if args.pearl84 and args.group not in dict(PEARL):
        parser.error('未知跳珠分组')
    if args.skiff83 and args.group not in dict(SKIFF):
        parser.error("未知蜓戏分组")
    if args.ferry82 and args.group not in dict(FERRY):
        parser.error("未知渡萤分组")
    if args.lamp81 and args.group not in dict(LAMP):
        parser.error("未知枫灯分组")
    if args.autumn80 and args.group not in dict(AUTUMN):
        parser.error("未知染秋分组")
    if args.frost79 and args.group not in dict(FROST):
        parser.error("未知霜菊分组")
    if args.snow78 and args.group not in dict(SNOW):
        parser.error("未知芦雪分组")
    if args.reed77 and args.group not in dict(REED):
        parser.error("未知风竹分组")
    if args.willow76 and args.group not in dict(WILLOW):
        parser.error("未知风柳分组")
    if args.kite75 and args.group not in dict(KITE):
        parser.error("未知纸鸢分组")
    if args.leap74 and args.group not in dict(LEAP):
        parser.error('--leap74 复测组为 leap、practice、rush、echo 或 reprise')
    if args.edge73 and args.group not in dict(EDGE):
        parser.error('--edge73 复测组为 edge、practice、rush、echo 或 reprise')
    studies = ("pearl84", "skiff83", "ferry82", "lamp81", "autumn80", "frost79", "snow78", "reed77", "willow76", "kite75", "leap74", "edge73", "swift72", "cloud71", "pen70", "brush69", "ink68", "stream67", "lantern66", "twins65", "blossom", "lotus", "bamboo", "eaves", "contact", "mirror",
               "wind", "fall", "feather", "plume", "retarget", "pose")
    if sum(getattr(args, name) for name in studies) > 1:
        parser.error("每次请选择一个系列复测")
    study = next((name for name in studies if getattr(args, name)), "choreo")
    home = DIST / "studies" / study / args.group
    if args.pressure and not args.lotus:
        parser.error('--pressure 仅用于 --lotus')
    result='pressure' if args.pressure else 'client' if args.client else 'quiet' if args.quiet else 'recheck'
    if args.quiet or args.client:
        import os
        os.environ['MCFX_AVOID_SAVE']='1'
    if (home/f'{result}.zip').exists():
        raise FileExistsError(f'{result} 已留档，请使用新目录')
    plan=json.loads((home/'plan.json').read_bytes())
    if args.pen70 or args.cloud71 or args.swift72 or args.edge73 or args.leap74 or args.kite75 or args.willow76 or args.reed77 or args.snow78 or args.frost79 or args.autumn80 or args.lamp81 or args.ferry82 or args.skiff83 or args.pearl84:
        with ZipFile(home/'profile.zip') as first:
            if plan != json.loads(first.read('plan.json')):
                raise ValueError("复测设置与首测留档不一致")
    expected = {"pearl84": PEARL, "skiff83": SKIFF, "ferry82": FERRY, "lamp81": LAMP, "autumn80": AUTUMN, "frost79": FROST, "snow78": SNOW, "reed77": REED, "willow76": WILLOW, "kite75": KITE, "leap74": LEAP, "edge73": EDGE, "brush69": BRUSH, "pen70": PEN, "cloud71": CLOUD, "swift72": SWIFT + CONTOUR}.get(study)
    if expected and tuple(p["id"] for p in plan["packs"]) != dict(expected)[args.group]:
        raise ValueError("复测作品顺序与组别不符")
    if len(set(args.views))!=len(args.views) or not set(args.views)<=set(plan['views']):
        raise ValueError('机位需要与首测一致')
    plan.update(views=args.views,runs=2)
    with tempfile.TemporaryDirectory(dir=lab.ROOT) as tmp:
        work=Path(tmp)
        builds=[]
        for p in plan['packs']:
            name=p['id']
            dest=work/f'{name}.zip'
            shutil.copyfile(pack_path(home,name),dest)
            info=lab.pack_info(dest,name)
            if info['sha256']!=p['sha256']:
                raise ValueError(f'{name} 与首测不符')
            builds.append((dest,info))
        if args.twins65 or args.lantern66 or args.stream67 or args.ink68 or args.brush69 or args.pen70 or args.cloud71 or args.swift72 or args.edge73 or args.leap74 or args.kite75 or args.willow76 or args.reed77 or args.snow78 or args.frost79 or args.autumn80 or args.lamp81 or args.ferry82 or args.skiff83 or args.pearl84:
            from wings_film import timed_study
            capture = timed_study()
        else:
            capture = sampling.quiet_builds(not args.pressure)
        with capture, sampling.session(plan,work):
            sampling.measure(plan,builds,work,phases=[1,2])
        with ZipFile(home/'profile.zip') as first, ZipFile(work/'recheck.zip','x',ZIP_DEFLATED) as out:
            out.writestr('plan.json',json.dumps(plan))
            for key in 'ABC'[:len(builds)]:
                for view in plan['views']:
                    folder=f'{key}/{view}'
                    ref=folder+'/exact/raw.json'
                    out.writestr(ref,first.read(ref))
                    for n in (1,2):
                        for f in (work/folder/f'live-{n}').iterdir():
                            out.write(f,f.relative_to(work))
        timing_report.report(home/result,[work/'recheck.zip'])
        shutil.copyfile(work/'recheck.zip',home/f'{result}.zip')


if __name__=='__main__':
    main()
