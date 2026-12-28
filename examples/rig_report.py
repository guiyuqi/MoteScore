"""Build the offline 0.51 gallery from the two hash-verified Observer studies."""
import argparse
import json
import hashlib
import shutil
import sys
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / 'dist'
HERE = DIST / 'studies/rig'
GALLERY = HERE / 'gallery'
sys.path.insert(0, str(ROOT.parent / 'servers/observer'))
import timing_report

GROUPS = [('dragons', ('dragon','inkline')), ('koi', ('jin','carp_n','carp'))]
TITLES = dict(dragon='游龙', inkline='一笔', jin='锦游 · 原版', carp_n='灵鲤 · 骨架', carp='灵鲤 · 骨架与轮廓')
VIEWS = ['front', 'side', 'detail', 'top']


def corpus(name, ids, archive, *, home=HERE, titles=TITLES, duration=184, tail=40, frame_dir="frames",
           shot_count=27):
    data = []
    with ZipFile(archive) as z:
        plan = json.loads(z.read('plan.json'))
        shots = plan['shots']
        if (tuple(p['id'] for p in plan['packs']) != ids or plan['views'] != VIEWS
                or plan["length"] != duration + tail or plan['runs'] != 1 or len(set(shots)) != shot_count):
            raise ValueError(f'机位、版本或采样刻不符 {name}')
        for key, p in zip('ABC', plan['packs']):
            effect = p['id']
            filename = f"{effect}-1.21.8.zip"
            paths = [home/name/"legacy"/filename, home/"legacy"/filename, DIST/filename]
            pack = next(path for path in paths if path.is_file())
            if hashlib.sha256(pack.read_bytes()).hexdigest() != p['sha256']:
                raise ValueError(f'数据包发生变化 {effect}')
            if p["duration"] != duration or p['loop']:
                raise ValueError(effect)
            views = {}
            for view in VIEWS:
                prefix = f'{key}/{view}'
                dest = home/"gallery"/frame_dir/effect/view
                dest.mkdir(exist_ok=True, parents=True)
                for tick in shots:
                    filename = f'{tick:04d}.png'
                    img = z.read(f'{prefix}/exact/{filename}')
                    if img[:8] != b'\x89PNG\r\n\x1a\n':
                        raise ValueError(filename)
                    (dest / filename).write_bytes(img)
                item = {}
                for mode in ('exact','live-1'):
                    raw = json.loads(z.read(f'{prefix}/{mode}/raw.json'))
                    samples = raw['samples']
                    if any(s['evicted'] for s in samples) or samples[-1]['alive'] or samples[-1]['pending']:
                        raise ValueError(f'{name} / {prefix} / {mode} 发现驱逐或残留')
                    item[mode] = max(s['alive'] for s in samples)
                views[view] = item
            data.append(dict(id=effect,title=titles[effect],sha=p['sha256'],views=views,**p['costs']))
    return dict(ids=data,shots=shots)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('profiles', type=Path, nargs='*', help='按游龙、灵鲤顺序指定 profile 目录，省略则用归档')
    args = parser.parse_args()
    if len(args.profiles) not in (0,2):
        parser.error('请同时提供两组实验目录')
    archives, groups = [], []
    for i,(label, ids) in enumerate(GROUPS):
        dest = HERE / label
        dest.mkdir(exist_ok=True,parents=True)
        if args.profiles:
            for name in ('plan.json','profile.zip','summary.json'):
                src = args.profiles[i]/name
                if src.resolve() != (dest/name).resolve():
                    shutil.copyfile(src,dest/name)
        archives.append(dest/'profile.zip')
        groups.append(corpus(label,ids,archives[-1]))
    # Pair every live trace with its exact reference. Keep the raw archives intact.
    timing_report.report(HERE, archives)
    rows = json.loads((HERE/'diagnosis.json').read_bytes())
    for g in groups:
        for p in g['ids']:
            for view, item in p['views'].items():
                match, = [r for r in rows if r['id']==p['id'] and r['view']==view]
                item.update(gap=match['longest']['elapsedMs'],stalls=len(match['stalls']),
                            server=match['maxTickMs'],frame=match['maxFrame'])
            print(p['id'],p['particle_commands'],p['peak_sites'],
                  *(f"{min(v[k] for v in p['views'].values())}–{max(v[k] for v in p['views'].values())}"
                    for k in ('exact','live-1','gap')))
    (HERE/'art.json').write_text(json.dumps(groups,ensure_ascii=False,indent=2))
    template = Path(__file__).with_name('rig_gallery.html').read_text()
    notes = []
    all_rows = list(rows)
    extra = []
    for group,_ in GROUPS:
        for stage,label in [('recheck','复测'),('quiet','存档保护复核'),('client','客户端计数复核')]:
            archive=HERE/group/f'{stage}.zip'
            if not archive.is_file():
                continue
            with ZipFile(archive) as trial, ZipFile(HERE/group/'profile.zip') as base:
                plan=json.loads(trial.read('plan.json'))
                original=json.loads(base.read('plan.json'))
                if plan['packs']!=original['packs'] or plan['runs'] != 2:
                    raise ValueError('复测包和轮数不匹配')
                for key in 'ABC'[:len(plan['packs'])]:
                    for view in plan['views']:
                        file=f'{key}/{view}/exact/raw.json'
                        if trial.read(file) != base.read(file):
                            raise ValueError('复测基准发生变化')
            extra.append(archive)
            timing_report.report(HERE/group/stage,[archive])
            data=json.loads((HERE/group/stage/'diagnosis.json').read_text())
            all_rows.extend(data)
            if stage=='client' and any(r['maxGcMs'] is None for r in data):
                raise ValueError('客户端复核缺少回收计数')
            for n in [1,2]:
                parts=[f"{TITLES[r['id']]}　{r['longest']['elapsedMs']:.3f}" for r in data if r['trial']==n]
                notes.append(f"{label} {n}　"+'　/　'.join(parts)+' ms')
                for r in data:
                    if r['trial']!=n:
                        continue
                    for stall in r['stalls']:
                        notes.append(f"{TITLES[r['id']]} 第 {stall['tick']} 刻　{stall['stage']} · 该刻最长帧 {stall['longestFrameMs']:.3f} ms")
                    if r['window'] and r['window']['status']=='waited':
                        notes.append(f"{TITLES[r['id']]} 采集前等候自动存档 {r['window']['seconds']} 秒")

    from collections import Counter
    history=Counter((r['id'],phase) for r in all_rows for phase in {s['phase'] for s in r['stalls']})
    blocked=[dict(id=k[0],phase=k[1],runs=v) for k,v in history.items() if v>=2]
    (HERE/'gaps.json').write_text(json.dumps(dict(blocked=bool(blocked),repeated=blocked,runs=all_rows),ensure_ascii=False,indent=2))
    (GALLERY/'index.html').write_text(template.replace('/*ART*/[]',json.dumps(groups,ensure_ascii=False))
                                       .replace('/*REPEATS*/[]',json.dumps(notes,ensure_ascii=False)))
    if not (ROOT/'examples/RIG.md').is_file():
        return
    if (HERE/'rig.mp4').exists():
        meta = json.loads((HERE/'film.json').read_bytes())
        if meta['sha256'] != groups[0]['ids'][0]['sha'] or len(meta['ticks'])!=192:
            raise ValueError('短片源包或帧数不符')
        shutil.copyfile(HERE/'rig.mp4',GALLERY/'rig.mp4')
        with ZipFile(DIST/'MCFX-Observer-0.51.0-rig.zip','w',ZIP_DEFLATED,compresslevel=2) as out:
            for src in GALLERY.rglob('*'):
                if src.is_file():
                    out.write(src,src.relative_to(GALLERY))
            for f in [*archives, *extra, *HERE.glob("save-*"), HERE/'film.json', HERE/'gaps.json', HERE/'diagnosis.csv', HERE/'diagnosis.json', HERE/'art.json']:
                out.write(f,'measurements/'+str(f.relative_to(HERE)))
            for f in (DIST/'studies/clock').glob('*'):
                if f.is_file() and f.suffix in ('.zip','.html','.json','.csv'):
                    out.write(f,'clock/'+f.name)
            for name in ('index.html','diagnosis.csv','profile.zip','window.json'):
                saved=DIST/'studies/clock/save'/name
                if saved.is_file():
                    out.write(saved,'clock/save/'+name)
            for name in TITLES:
                out.write(ROOT/f'examples/{name}.mcfx.json',f'sources/{name}.mcfx.json')
            out.write(HERE/'legacy/jin-1.21.8.zip','sources/jin-1.21.8.zip')
            out.writestr('RIG.md',(ROOT/'examples/RIG.md').read_text().replace('observation/rig/index.html','index.html'))
            out.write(ROOT.parent/'servers/observer/README.md','OBSERVER.md')
            notes=(ROOT/'docs/CLOCK.md').read_text().replace('../../servers/observer/README.md','OBSERVER.md')
            notes=notes.replace('../dist/studies/clock/','clock/')
            out.writestr('CLOCK.md',notes.replace('../dist/studies/rig/gallery/index.html','index.html'))


if __name__ == '__main__':
    main()
