"""Audit pairs of archived real-time runs against the exact oracle; no lab required."""
import csv
import json
import sys
from pathlib import Path
from zipfile import ZipFile

from clocktrace import analyze
from stalls import trace


def audit(archive, label):
    with ZipFile(archive) as z:
        plan=json.loads(z.read('plan.json'))
        for k,p in zip('ABC',plan['packs']):
            for view in plan['views']:
                directory=f'{k}/{view}'
                ref=json.loads(z.read(directory+'/exact/raw.json'))
                counts=trace(ref,'exact',plan)
                if sum(f[0] for f in counts)!=p['costs']['particle_commands']:
                    raise ValueError(f"{p['id']} 精确模式的包数与编译器不符")
                for n in range(1,plan['runs']+1):
                    d=json.loads(z.read(f'{directory}/live-{n}/raw.json'))
                    if trace(d,'live',plan)!=counts:
                        raise ValueError(f"{p['id']} 第 {n} 轮逐刻负载不一致")
                    c=analyze(d,p['duration'])
                    fs=d['fences']
                    if not c or not c['server'] or not c['network']:
                        raise ValueError('需要完整的双端原始数据')
                    if any(f['commands']!=f['packets'] for f in fs):
                        raise ValueError('适用于单人近景，每命令应收到一包')
                    yield dict(test=label, id=p['id'], view=view, trial=n,
                               packets=sum(f['packets'] for f in fs),
                               maxFrame=round(max(r['intervalMs'] for r in d['frames']),3),
                               maxParticle=round(max(f['particleMs'] for f in fs),3),
                               maxFunctions=round(max(f['functionToFenceMs'] for f in fs),3),
                               **c)


def report(dest, archives):
    rows=[r for path in archives for r in audit(path,path.stem)]
    dest.mkdir(exist_ok=True,parents=True)
    (dest/'diagnosis.json').write_text(json.dumps(rows,indent=2,ensure_ascii=False))
    with (dest/'diagnosis.csv').open('w',encoding='utf-8-sig',newline='') as stream:
        w=csv.writer(stream)
        evidence=any('serverProbe' in r for r in rows)
        threads=any('main' in r.get('serverProbe',{}) for r in rows)
        columns=['提交到完成 ms','记录线程心跳 ms','事件循环 ms','安全点 ms','服务端 GC 暂停 ms','丢记录','同窗证据']
        thread_keys={'maxCpuMs':'主线程 CPU 峰值 ms','maxAllocatedBytes':'主线程分配峰值字节','maxBlockedMs':'锁阻塞峰值 ms',
                'maxWaitedMs':'等待峰值 ms','maxBeforeMarkerMs':'函数至标记入口峰值 ms','maxMarkerMs':'标记入口至入队峰值 ms',
                'maxRunQueueMs':'Linux 采样排队增量峰值 ms','runQueueMs':'Linux 采样排队增量合计 ms','maxTicksPerFrame':'单帧最多刻数'}
        if threads:
            columns.extend(thread_keys.values())
        w.writerow(['测试','作品','机位','轮次','包数','最长游戏刻','粒子执行','函数至标记','服务端推进','入队','写包','网络回调','主线程','主线程排队','帧间隔','自动存档 ms','客户端 GC 增量 ms','超限次数','刻与主要等待位置']+(columns if evidence else []))
        for r in rows:
            probe=r.get('serverProbe',{})
            extra=[probe.get(k) for k in ('maxWriteMs','maxHeartbeatMs','maxLoopMs','maxSafepointMs','maxGcMs','dropped')]
            extra.append(' / '.join(str(g['tick'])+' '+msg for g in r['stalls'] for msg in g.get('evidence',[])))
            if threads:
                extra.extend(probe.get("main",{}).get(k) for k in thread_keys)
            w.writerow([r[k] for k in ('test','id','view','trial','packets','maxTickMs','maxParticle','maxFunctions')]+
                       [r['longest'][k] for k in ('serverMs','enqueueMs','writeMs','networkMs','elapsedMs')]+
                       [r['maxQueueMs'],r['maxFrame'],r['maxSaveMs'],r['maxGcMs'],len(r['stalls']),' '.join(str(g['tick'])+' '+g['stage'] for g in r['stalls'])]+(extra if evidence else []))
    print(len(rows),'轮',sum(len(r['stalls']) for r in rows),'处停顿')


if __name__ == '__main__':
    report(Path(sys.argv[1]), map(Path,sys.argv[2:]))
