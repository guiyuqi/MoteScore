"""Audit and package the 0.78.1 multiplayer matrix with its independent live receipts."""
import argparse
import collections
from html import escape
import json
import math
from pathlib import Path
import re
import statistics
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
from audience import BASE, MODES, DISTANCES, POLICY, output, read_pack, require, sha

import transport_report
import server_probe

TITLES = dict(snow78="芦雪",ear78="一穗",linear="原始",routed="分段",split="逐人")
SIZES = (1,4,8,16)


def read(path):
    return json.loads(path.read_bytes())


def percentile(items, fraction):
    ordered = sorted(items)
    return ordered[math.ceil(len(ordered)*fraction)-1]


def summary(ticks):
    def stat(key):
        values = [key(t) for t in ticks]
        return {k:round(v,4) for k,v in (
            ("median",statistics.median(values)),("p95",percentile(values,.95)),
            ("p99",percentile(values,.99)),("max",max(values)))}
    return dict(tickMs=stat(lambda t:t["tickCostMs"]),
                cpuMs=stat(lambda t:t["main"]["cpuMs"]),
                emissionMs=stat(lambda t:t["particleMs"]),
                allocationKiB=stat(lambda t:t["main"]["allocatedBytes"]/1024),
                beforeMarkerMs=stat(lambda t:t["main"]["beforeMarkerMs"]))


def check_trial(data, expected, records, seen):
    key, mode, n = data["name"], data["mode"], data["copies"]
    nonce = data["id"]
    require(nonce not in seen and re.fullmatch("[a-f0-9]{16}",nonce), "实机标记重复")
    seen.add(nonce)
    require(key in BASE and mode in MODES and n in SIZES, "实机组别无效")
    require(len(data["viewers"])==len(DISTANCES) and len(data["fences"])==320,"接收端或 Tick 不全")
    for i,(distance, row) in enumerate(zip(DISTANCES.values(),data["viewers"],strict=True)):
        counts = [v*n for v in expected[key,mode,i]]
        require(row["ticks"] == counts and row["frames"] == row["requests"] == sum(counts),
                f"{key} 逐刻收包不匹配")
        require(row["wire"] == row["decoded"]+2*row["frames"] and
                (row["wire"]>0)==(row["frames"]>0), f"{key} 长度或压缩头不一致")
        require(re.fullmatch("[a-f0-9]{64}",row["sha"]), "接收流缺少摘要")
    require([t["commands"] for t in data["fences"]] == data["viewers"][0]["ticks"], "服务端时钟不一致")
    for f in data["fences"]:
        require(0<=f["particleMs"]<=f["tickCostMs"] and f["main"]["commands"]==f["commands"]
                and f["main"]["cpuMs"]>=0 and f["main"]["allocatedBytes"]>=0, "时钟或 CPU 计数异常")
    records[key,n,mode].append(data)


def annotate(folder, records, alerts):
    """Keep trigger ticks and merge overlapping intervals only for incident counts."""
    lines=(folder/"mcfx-clock.tsv").read_text().splitlines()
    ticks={}
    masks={item["id"] for item in alerts}
    for line in lines:
        if line[:16] in masks and " write " in line:
            key,_,timestamp,*_=line.split()
            run,tick=key.split("|")
            ticks[run,int(tick)]=int(timestamp)
    by_id={r["id"]:r for runs in records.values() for r in runs}
    previous=None
    count=0
    for row in alerts:
        run,t=row["id"],row["tick"]
        data=by_id[run]
        current=data["fences"][t]
        a=ticks[run,t-1] if row["intervalMs"]>100 else ticks[run,t]
        b=ticks[run,t]+int(current["tickCostMs"]*1e6)
        if previous is None or run!=previous[0] or a>previous[1]+1_000_000:
            count+=1
        previous=(run,b)
        evidence=server_probe.extract(lines,folder/"mcfx-gc.log",a,b)
        def overlap(key):
            ms=(b-a)/1e6
            return round(sum(max(0,min(item["endMs"],ms)-max(0,item["endMs"]-item["ms"]))
                             for item in evidence[key]),3)
        row.update(window=count,mode=data["mode"],name=data["name"],instances=data["copies"],
                   cpuMs=round(current["main"]["cpuMs"],3),emissionMs=round(current["particleMs"],3),
                   autoSaveMs=round(sum(f["autoSaveMs"] for f in data["fences"][t-int(row["intervalMs"]>100):t+1]),3),
                   commands=current["commands"],
                   gcOverlapMs=overlap("gc"),safepointOverlapMs=overlap("safepoints"))
    return count


def diagnose(folder, rounds):
    records=collections.defaultdict(list)
    seen, warnings = set(), []
    builds = read(folder/"sources.json")
    expected={}
    for key, variants in builds.items():
        copied=None
        for mode,record in variants.items():
            path=folder/f"packs/{key}-{mode}.zip"
            meta, frames=read_pack(path,mode=="split")
            require(meta==record, f"{key} {mode} 源包改变")
            if mode == "linear":
                copied=frames
            else:
                require(copied==[[p.rsplit(b" @a",1)[0] for p in row] for row in frames],
                        f"{key} 逐刻指令改变")
            if key in BASE:
                for i,d in enumerate(DISTANCES.values()):
                    expected[key,mode,i] = [sum(mode!="split" or d<=int(p.split(b"..")[-1][:-1]) for p in row)
                                           for row in frames]
    for f in sorted(folder.glob("trial-*.json")):
        data=read(f)
        check_trial(data,expected,records,seen)
        prev=None
        for t,row in enumerate(data["fences"]):
            interval=0 if prev is None else row["serverMs"]-prev
            if row["tickCostMs"]>50 or interval>100:
                warnings.append(dict(id=data["id"],tick=t,ms=round(row["tickCostMs"],3),intervalMs=round(interval,3)))
            prev=row["serverMs"]
    require(len(seen)==rounds*24,"四观众压力测试组不完整")
    matrix=[]
    for key in BASE:
        for n in SIZES:
            baseline=records[key,n,"linear"][0]["viewers"][0]
            for mode in MODES:
                runs=records[key,n,mode]
                require(sorted(t["round"] for t in runs)==list(range(rounds)), "轮次缺失或重复")
                viewers=runs[0]["viewers"]
                for r in runs:
                    require(r["viewers"]==viewers, "重复测量中粒子内容改变")
                require(all(r==baseline for r in (viewers if mode!="split" else viewers[:1])),
                        "原版、分段或逐人近景改变了包序列")
                ticks=[f for run in runs for f in run["fences"]]
                matrix.append(dict(name=key,instances=n,mode=mode,ids=[run["id"] for run in runs],
                    packets=[r["frames"] for r in viewers], bytes=[r["wire"] for r in viewers],
                    nearSha256=baseline["sha"],**summary(ticks)))
    boot = ([s[11:] for s in (folder/"latest.log").read_text().splitlines() if "Can't keep up" in s]
            if (folder/"latest.log").is_file() else read(folder/"warnings.json"))
    return dict(format="mcfx-vanilla-781",version="0.78.1",minecraft="1.21.8",rounds=rounds,receivers=list(DISTANCES.values()),
        policy=POLICY, trials=len(seen), ticks=len(seen)*320,
        packets=sum(sum(r["packets"]) for r in matrix)*rounds, bytes=sum(sum(r["bytes"]) for r in matrix)*rounds,
        builds=builds, matrix=matrix, overBudget=warnings, consoleWarnings=boot,
        windows=annotate(folder,records,warnings))


def verify_profiles(dst, doc):
    clients=[]
    for key in BASE:
        path=dst/key/"profile.zip"
        with ZipFile(path) as z:
            plan=json.loads(z.read("plan.json"))
            require(len(plan["packs"])==3 and plan.get("delivery")==1 and plan["views"]==["front"],
                    "图形端采集机位或计时缺失")
            for i,(letter,mode) in enumerate(zip("ABC", MODES, strict=True)):
                entry=doc["builds"][key][mode]
                require(plan["packs"][i]["sha256"]==entry["sha256"],"图形端导出不同")
                available=json.loads(z.read(f"{letter}/front/exact/raw.json"))
                require(sum(t["packets"] for t in available["fences"])==entry["commands"],"逐刻回放数量改变")
                for n in range(1,plan["runs"]+1):
                    d=json.loads(z.read(f"{letter}/front/live-{n}/raw.json"))
                    metric=transport_report.diagnose(d)
                    wire=metric["delivery"]
                    ref=next(r for r in doc["matrix"] if r["name"]==key and r["mode"]==mode and r["instances"]==1)
                    require(metric["packets"]==entry["commands"] and wire and wire["bytes"]==ref["bytes"][0]
                        and wire["missingTicks"]==0 and wire["serverMs"] is not None and wire["clientMs"] is not None,
                        "双端投递采集不完整")
                    clients.append(dict(name=key, mode=mode, trial=n, run=metric["runId"], packets=metric["packets"],
                        maxGapMs=metric["maxHandleMs"], gaps=metric["stalls"], longFrames=metric["longFrames"],
                        maxFrameMs=max(x["intervalMs"] for x in d["frames"]),
                        peak=max(x["alive"] for x in d["samples"]), evicted=sum(x["evicted"] for x in d["samples"]),
                        residue=d["samples"][-1]["alive"], **wire))
    details=transport_report.report([dst/name/"profile.zip" for name in BASE])
    output(dst/"transport.json", details)
    (dst/"transport.html").write_text(transport_report.page(details))
    doc.update(graphics=clients,profiles={k:sha(dst/k/"profile.zip") for k in BASE})


def compact(folder,dest):
    with ZipFile(dest,"w") as z:
        files=[*sorted(folder.glob("trial-*.json")),folder/"sources.json",folder/"warnings.json",folder/"mcfx-clock.tsv",
               folder/"mcfx-gc.log",*sorted((folder/"packs").glob("*"))]
        for p in files:
            info=ZipInfo(p.relative_to(folder).as_posix())
            info.create_system=3
            z.writestr(info,p.read_bytes(),compress_type=ZIP_DEFLATED,compresslevel=6)
    return sha(dest)


def page(doc):
    def table(labels,rows):
        tr=lambda r,t: "<tr>"+"".join(f"<{t}>{escape(str(cell))}</{t}>" for cell in r)+"</tr>"
        return '<div><table><thead>'+tr(labels,'th')+'</thead><tbody>'+''.join(tr(row,'td') for row in rows)+'</tbody></table></div>'
    html=["""<!doctype html><html lang="zh-Hans"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>四人同观 · 星尘谱</title><style>
body{font:16px/1.6 system-ui,sans-serif;color:#e3edf0;background:#0b1921;margin:4% auto;padding:0 5%;max-width:1220px}
h1{font-size:2.3em;margin-bottom:0}h2,b,a{color:#8fe1cb}p{max-width:72ch}div{overflow:auto}table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
td,th{padding:8px 10px;text-align:right;white-space:nowrap;border-bottom:1px solid #27404b}th,td:first-child{color:#f7ce92}tbody tr:nth-child(3n){background:#102631}
</style><header>星尘谱 · 原版 1.21.8 · 0.78.1</header><h1>四人同观</h1>
<p>四位协议观众站在 12、20、24、25 格。每组播放完整 320 刻，按正反顺序轮换。第一档边界为 12 格，第二档为 20 格，最远 24 格。比较原始与分段的全体收包，并检验逐人分档的近景包内容和顺序。</p>"""]
    html.append(f"<b>{doc['trials']} 次施放测试　{doc['ticks']:,} 刻　实际收到 {doc['packets']:,} 条粒子消息</b>")
    for key in BASE:
        html.append(f"<h2>{TITLES[key]}</h2>")
        rows=[]
        for r in doc["matrix"]:
            if r["name"]!=key:continue
            rows.append([r["instances"],TITLES[r["mode"]],*r["packets"],f"{sum(r['bytes'])/1048576:.3f}",
                        *(f"{r['tickMs'][k]:.3f}" for k in ("median","p95","p99","max")),
                        f"{r['emissionMs']['p95']:.3f}"])
        html.append(table(("实例","分发","近","中","远","界外","合计 MiB","中位 ms","P95","P99","最大","发射 P95"),rows))
    html.append("<p>消息数和字节按一次播放计算，Minecraft 协议字节含长度和压缩标志，不含 TCP/IP 及其他消息。服务端毫秒数合并各轮所有刻，含空闲刻、探针和控制函数。末列仅统计粒子命令。多客户端均在回环网络，不推算公网延迟。</p>")
    html.append(f"<p>超过 50 ms 的服务端刻或相邻推进间隔超过 100 ms 共 {len(doc['overBudget'])} 处。保留独立控制台告警 {len(doc['consoleWarnings'])} 条。</p>")
    if doc["windows"]:
        html.append(f"<p>合并连续重叠时间段后共 {doc['windows']} 个窗口。单位毫秒。回收和安全点往往重叠，不能相加。重叠支持关联分析，无法单独证明停顿的根因。</p>")
        html.append(table(("窗口","作品","分发","实例","刻","刻耗时","推进间隔","本刻 CPU","GC 重叠","安全点重叠","自动存档","本刻发射数"),
                          ([w["window"],TITLES[w["name"]],TITLES[w["mode"]],w["instances"],w["tick"],w["ms"],
                            w["intervalMs"],w["cpuMs"],w["gcOverlapMs"],w["safepointOverlapMs"],
                            w["autoSaveMs"],w["commands"]] for w in doc["overBudget"])))
    if doc.get("graphics"):
        html.append("<h2>单台图形客户端</h2><p>在独立场地对照原版渲染。下表为单实例每轮实际处理时间之和，游戏线程的粒子处理也包含被原版过滤的请求。客户端长帧和标记停顿分别按 50、100 ms 计。</p>")
        html.append(table(("作品","分发","轮次","字节","发射 ms","处理 ms","间隔峰值","帧长峰值","停顿","长帧"),
                          ([TITLES[r['name']],TITLES[r['mode']],r["trial"],r["bytes"],r["serverMs"],r["clientMs"],
                            r["maxGapMs"],round(r["maxFrameMs"],2),r["gaps"],r["longFrames"]] for r in doc["graphics"])))
        html.append('<p><a href="transport.html">逐刻异常与双端计时</a>　<a href="transport.json">Studio 可读报告</a></p>')
    html.append('<p><a href="summary.json">实测摘要</a>　<a href="matrix.zip">四人逐刻记录及原包</a></p></html>')
    return "\n".join(html)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder",type=Path)
    parser.add_argument("out",type=Path)
    parser.add_argument("--rounds",type=int,default=2)
    parser.add_argument("--graphics",action="store_true")
    args=parser.parse_args()
    doc=diagnose(args.folder,args.rounds)
    output(args.folder/"warnings.json",doc["consoleWarnings"])
    args.out.mkdir(parents=True,exist_ok=True)
    f=args.out/"matrix.zip"
    doc["archiveSha256"]=compact(args.folder,f)
    if args.graphics:
        verify_profiles(args.out,doc)
    output(args.out/"summary.json",doc)
    (args.out/"index.html").write_text(page(doc))
    print(doc["trials"],doc["ticks"],doc["packets"],doc["bytes"],len(doc["overBudget"]))


if __name__=="__main__":
    main()
