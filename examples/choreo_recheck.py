"""Repeat a flagged camera in alternating order. Never replace the first pass."""
import argparse
import json
import shutil
import tempfile
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

from choreo_report import (
    DIST, VIEWS, CHOREO, POSE, FALL, CONTACT, EAVES, BAMBOO, LOTUS, BLOSSOM,
    BINDI, LANTERNS, STREAMS, INK, BRUSH, PEN, CLOUD, SWIFT, CONTOUR, EDGE,
    LEAP, KITE, WILLOW, REED, SNOW, FROST, AUTUMN, LAMP, FERRY, SKIFF,
    PEARL, RAIN, BELL, HALL, PUFF, BLOOM, FLOCK, SWALLOW, WING, SKIM, pack_path, timing_report,
)
import lab
import sampling


# Each era added one constraint to the receipt. Retain older capture formats
# without making every new study opt in separately to all three safeguards.
ARCHIVED = {
    "pen70": PEN, "cloud71": CLOUD, "swift72": SWIFT + CONTOUR, "edge73": EDGE,
    "leap74": LEAP, "kite75": KITE, "willow76": WILLOW, "reed77": REED,
    "snow78": SNOW, "frost79": FROST, "autumn80": AUTUMN, "lamp81": LAMP,
    "ferry82": FERRY, "skiff83": SKIFF, "pearl84": PEARL, "rain85": RAIN, "bell86": BELL, "hall87": HALL, "puff88": PUFF,
    "skim93": SKIM, "wing92": WING, "swallow91": SWALLOW, "flock90": FLOCK, "bloom89": BLOOM,
}
ORDERED = {"brush69": BRUSH, **ARCHIVED}
TIMED = {"twins65": BINDI, "lantern66": LANTERNS, "stream67": STREAMS, "ink68": INK, **ORDERED}
STUDIES = {"bamboo": BAMBOO, "lotus": LOTUS, "blossom": BLOSSOM, **TIMED}
LEGACY = ("eaves", "contact", "mirror", "wind", "fall", "feather", "plume", "retarget", "pose")


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    series = parser.add_mutually_exclusive_group()
    for name in (*LEGACY, *STUDIES):
        series.add_argument("--" + name, dest="study", action="store_const", const=name)
    parser.set_defaults(study="choreo")
    groups = [CHOREO, POSE, FALL, CONTACT, EAVES, *STUDIES.values()]
    parser.add_argument("group", choices=sorted({name for catalog in groups for name, _ in catalog}))
    treatment = parser.add_mutually_exclusive_group()
    treatment.add_argument('--pressure', action='store_true', help='单独保存允许并行构建的压力对照，不计入正式结果')
    treatment.add_argument('--client',action='store_true',help='带客户端 GC 计数的独立复核')
    treatment.add_argument('--quiet',action='store_true',help='在构建完成后另存两轮，优先避开自动存档')
    parser.add_argument('views',choices=VIEWS,nargs='+')
    args = parser.parse_args(argv)
    if args.study in STUDIES:
        allowed = dict(STUDIES[args.study])
        if args.group not in allowed:
            parser.error(f"--{args.study} 复测组为 {'、'.join(allowed)}")
    if args.pressure and args.study != "lotus":
        parser.error('--pressure 仅用于 --lotus')
    return args


def main():
    args = parse_args()
    study = args.study
    home = DIST / "studies" / study / args.group
    result='pressure' if args.pressure else 'client' if args.client else 'quiet' if args.quiet else 'recheck'
    if args.quiet or args.client:
        import os
        os.environ['MCFX_AVOID_SAVE']='1'
    if (home/f'{result}.zip').exists():
        raise FileExistsError(f'{result} 已留档，请使用新目录')
    plan=json.loads((home/'plan.json').read_bytes())
    if study in ARCHIVED:
        with ZipFile(home/'profile.zip') as first:
            if plan != json.loads(first.read('plan.json')):
                raise ValueError("复测设置与首测留档不一致")
    expected = ORDERED.get(study)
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
        if study in TIMED:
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
