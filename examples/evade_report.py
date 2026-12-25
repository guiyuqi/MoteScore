"""Cross-check the three policies and the four environments before writing the viewer."""
import argparse
import json
import shutil
from pathlib import Path

from clash_report import collect, check, HTML
from evade_capture import BATCHES

STUDY=Path("dist/studies/evade")
TITLES={"craidf":"交刃 · 围攻","eref1":"单技能","eref2":"联合编排","eref":"独立施法","ecalf":"共享战场"}
CASES={f"p{i}":{k:TITLES.get(k,dict(r="独立原始",o="顺序共享",f="公平调度").get(k[-1])) for k in names} for i,names in enumerate(BATCHES)}
STEMS=["ehunt","ewall","edash","efeint","eturn"]


def viewer(data, ticks):
    groups=[[s+v for v in "rof"] for s in STEMS]+[["eref1","eref2","eref","ecalf"],["craidf","ehuntf"]]
    html = HTML.replace("交刃、试剑与乱战","避锋与交刃").replace("交刃 <small>与</small> 试剑、乱战","避锋 <small>与</small> 交刃")
    options=dict(groups=groups, titles=["围猎","掩体","错身","折返","转身","四环境 · 凝霜","两代对照"],
        ticks=[17,16,15,20,16,30,17], version="0.32", versions={"craidf":"0.31"},
        labels={6:{"ehuntf":"避锋 · 围猎"}}, notes=[
        "八路同时起手，正前方的掩体挡下一击。三档均保留七次命中。",
        "第 15 刻撞墙，碎片在墙背面。侧视图可见接触位置。",
        "第 12 刻冲过首领，转身后第 15 刻命中。蓝色残影留在经过的位置。",
        "第 14 刻后反向加速，飞剑未击中目标。",
        "第 15 刻只命中转身后的正面目标。",
        "同一凝霜在四个环境下的 18 个轨道通知和 2 次判定逐项一致。",
        "两代均为八路同刻起手。避锋增加了走位、残影和掩体，命令量仅作参考。"])
    html=html.replace("/* OPTIONS */{}",json.dumps(options,ensure_ascii=False))
    html=html.replace("40 次采集","40 次正面采集")
    html=html.replace('<footer id="summary"></footer>','<footer id="summary"></footer><a href="angles/index.html">另看围猎与掩体的侧视和俯视实测 · 8 次采集，1,280 刻</a><br>')
    return html.replace("TICKCOUNT",f"{ticks:,}").replace("/* DATA */",data.replace("<","\\u003c"))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("cli")
    p.add_argument("previous",help="0.31 mcfx")
    p.add_argument("folder",type=Path,help="evade_capture.py output with p0.txt to p9.txt and original craidf ZIP")
    args=p.parse_args()
    (STUDY/"legacy").mkdir(exist_ok=True,parents=True)
    shutil.copy2(args.folder/"craidf-1.21.8.zip",STUDY/"legacy")
    rows={}
    for tag in CASES:
        folder=Path((args.folder/f"{tag}.txt").read_text().strip())
        for row in collect(tag,folder,args.cli,None,None,cases=CASES,study=STUDY,series="evade",previous=args.previous):
            rows[row["id"]]=row
            print(row["id"],row["audit"])
    for stem in STEMS:
        for suffix in "ro":
            for key in ("trace","receipts","changes"):
                check(rows[stem+suffix][key]==rows[stem+"f"][key],(stem,key))
    for name in ("eref1","eref2","eref"):
        for key in ("signals","verdicts"):
            check(rows[name][key]==rows["ecalf"][key],(name,key))
    check(len(rows["ecalf"]["signals"])==18 and len(rows["ecalf"]["verdicts"])==2,"reference")
    check(len(rows)==20 and sum(r["audit"]["runs"] for r in rows.values())==40,"missing run")
    data=json.dumps(list(rows.values()),ensure_ascii=False,separators=(",",":"))
    totals={k:sum(r["audit"][k] for r in rows.values()) for k in ("ticks","decisions","notifications","runs")}
    check(totals["ticks"] == 6400, "front length")
    folder=Path((args.folder/"angles.txt").read_text().strip())
    extra=list(collect("angles",folder,args.cli,None,None,cases={"angles":CASES["p0"]},study=STUDY,series="evade"))
    for row in extra:
        for key in ("trace", "receipts", "changes"):
            check(row[key]==rows[row["id"]][key], (row["id"],key))
        check(row["audit"]["ticks"] == 640 and row["audit"]["runs"]==4,row["id"])
        for k in totals:
            totals[k]+=row["audit"][k]
    shutil.copy2(folder/"index.html",STUDY/"angles")
    (STUDY/"angles/audit.json").write_text(json.dumps({r["id"]:r["audit"] for r in extra},indent=2))
    print(totals)
    (STUDY/"report.json").write_text(data,encoding="utf-8")
    (STUDY/"index.html").write_text(viewer(data,6400),encoding="utf-8")


if __name__=="__main__":
    main()
