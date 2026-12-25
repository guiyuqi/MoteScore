"""Repeat a flagged camera in alternating order. Never replace the first pass."""
import argparse
import json
import shutil
import tempfile
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

from rig_report import DIST, HERE, VIEWS, GROUPS, timing_report
import lab
import sampling


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('group',choices=[g[0] for g in GROUPS])
    parser.add_argument('--client',action='store_true',help='带客户端 GC 计数的独立复核')
    parser.add_argument('--quiet',action='store_true',help='在构建完成后另存两轮，优先避开自动存档')
    parser.add_argument('views',choices=VIEWS,nargs='+')
    args=parser.parse_args()
    home=HERE/args.group
    result='client' if args.client else 'quiet' if args.quiet else 'recheck'
    if args.quiet or args.client:
        import os
        os.environ['MCFX_AVOID_SAVE']='1'
    if (home/f'{result}.zip').exists():
        raise FileExistsError(f'{result} 已留档，请使用新目录')
    plan=json.loads((home/'plan.json').read_bytes())
    if len(set(args.views))!=len(args.views) or not set(args.views)<=set(plan['views']):
        raise ValueError('机位需要与首测一致')
    plan.update(views=args.views,runs=2)
    with tempfile.TemporaryDirectory(dir=lab.ROOT) as tmp:
        work=Path(tmp)
        builds=[]
        for p in plan['packs']:
            name=p['id']
            dest=work/f'{name}.zip'
            shutil.copyfile((HERE/'legacy' if name=='jin' else (home/'legacy' if (home/'legacy'/f'{name}-1.21.8.zip').exists() else DIST))/f'{name}-1.21.8.zip',dest)
            info=lab.pack_info(dest,name)
            if info['sha256']!=p['sha256']:
                raise ValueError(f'{name} 与首测不符')
            builds.append((dest,info))
        with sampling.quiet_builds(True),sampling.session(plan,work):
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
