"""Cross-check the three policies and the four environments before writing the viewer."""
import argparse
import json
import shutil
from pathlib import Path

from clash_report import collect, check, HTML
from bounds_capture import BATCHES

STUDY=Path("dist/studies/bounds")
TITLES={"ehuntf":"避锋 · 围猎","bref1":"单技能","bref2":"联合编排","bref":"独立施法","bcalf":"共享战场"}
CASES={f"p{i}":{k:TITLES.get(k,dict(r="独立原始",o="顺序共享",f="公平调度").get(k[-1])) for k in names} for i,names in enumerate(BATCHES)}
STEMS=["braid","bwall","bturn","bseal","bseek"]


def viewer(data, ticks):
    groups=[[s+v for v in "rof"] for s in STEMS]+[["bref1","bref2","bref","bcalf"],["ehuntf","braidf"]]
    html = HTML.replace("交刃、试剑与乱战","示界与避锋").replace("交刃 <small>与</small> 试剑、乱战","示界 <small>与</small> 避锋")
    options=dict(groups=groups, titles=["八路交叠","隔墙冲击","转身扇斩","定点落印","追踪锁圈","四环境 · 凝霜","两代对照"],
        ticks=[15,15,14,14,12,30,15], version="0.33", versions={"ehuntf":"0.32"},
        labels={6:{"braidf":"示界 · 八路交叠"}}, notes=[
        "八人同刻施法。第一路遇到掩体，三档均为七次命中。查看实测边界点和每刻粒子包。",
        "墙后一人被保护，另一人被命中。右侧台阶提升粒子。侧视与俯视图见下方链接。",
        "扇区随角色转向。第 15 刻只命中正面。等距选敌使用角色顺序。",
        "固定圆阵的一侧遇到一格高台。边界随表面抬升，台上目标仍在垂直范围内。",
        "第 10 刻锁定，原目标撤出，另一名目标留在锁定范围内。",
        "同一凝霜的轨道通知和两次区域判定按时间、轨道、目标和结果逐项对齐。",
        "两版均为八路同刻施法、七次命中。示界新增预警并仅为第一路启用掩体，成本反映整个场景的变化。"])
    html=html.replace("/* OPTIONS */{}",json.dumps(options,ensure_ascii=False))
    html=html.replace("40 次采集","40 次正面采集")
    html=html.replace('<footer id="summary"></footer>','<footer id="summary"></footer><a href="angles/index.html">另看八路交叠与隔墙冲击的侧视和俯视实测 · 8 次采集，1,280 刻</a><br>')
    return html.replace("TICKCOUNT",f"{ticks:,}").replace("/* DATA */",data.replace("<","\\u003c"))


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("cli")
    p.add_argument("previous",help="0.32 mcfx")
    p.add_argument("folder",type=Path,help="bounds_capture.py output with p0.txt to p9.txt and original ehuntf ZIP")
    args=p.parse_args()
    (STUDY/"legacy").mkdir(exist_ok=True,parents=True)
    shutil.copy2(args.folder/"ehuntf-1.21.8.zip",STUDY/"legacy")
    rows={}
    for tag in CASES:
        folder=Path((args.folder/f"{tag}.txt").read_text().strip())
        for row in collect(tag,folder,args.cli,None,None,cases=CASES,study=STUDY,series="bounds",previous=args.previous):
            rows[row["id"]]=row
            print(row["id"],row["audit"])
    for stem in STEMS:
        for suffix in "ro":
            for key in ("trace","receipts","changes"):
                check(rows[stem+suffix][key]==rows[stem+"f"][key],(stem,key))
    for name in ("bref1","bref2","bref"):
        for key in ("signals","verdicts"):
            check(rows[name][key]==rows["bcalf"][key],(name,key))
    check(len(rows["bcalf"]["signals"])==18 and len(rows["bcalf"]["verdicts"])==2,"reference")
    check(len(rows)==20 and sum(r["audit"]["runs"] for r in rows.values())==40,"missing run")
    data=json.dumps(list(rows.values()),ensure_ascii=False,separators=(",",":"))
    totals={k:sum(r["audit"][k] for r in rows.values()) for k in ("ticks","decisions","notifications","runs")}
    check(totals["ticks"] == 6400, "front length")
    folder=Path((args.folder/"angles.txt").read_text().strip())
    extra=list(collect("angles",folder,args.cli,None,None,cases={"angles":CASES["p0"]},study=STUDY,series="bounds"))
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
