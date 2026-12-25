"""Cross-check the three policies and the four environments before writing the viewer."""
import argparse
import json
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

from clash_report import collect, check, HTML
from slip_capture import BATCHES

STUDY=Path("dist/studies/slip")
TITLES={"ehuntf":"避锋 · 围猎","braidf":"示界 · 八路交叠","sref1":"单技能","sref2":"联合编排","sref":"独立施法","scalf":"共享战场"}
CASES={f"p{i}":{k:TITLES.get(k,dict(r="独立原始",o="顺序共享",f="公平调度").get(k[-1])) for k in names} for i,names in enumerate(BATCHES)}
STEMS=["sraid","sgap","sblink","sgraze","scross"]


def viewer(data, ticks):
    groups=[[s+v for v in "rof"] for s in STEMS]+[["sref1","sref2","sref","scalf"],["ehuntf","braidf","sraidf"]]
    html = HTML.replace("交刃、试剑与乱战","穿隙、示界与避锋").replace("交刃 <small>与</small> 试剑、乱战","穿隙 <small>与</small> 示界、避锋")
    options=dict(groups=groups, titles=["八路齐射","半砖双门","冲刺与瞬移","毫厘之间","高速交错","四环境 · 凝霜","三代对照"],
        ticks=[16,16,19,19,19,25,16], version="0.34", versions={"ehuntf":"0.32","braidf":"0.33"},
        labels={6:{"sraidf":"穿隙 · 八路齐射"}}, notes=[
        "八人同时移动施法，七支命中，一支被墙拦下。命中与撞墙数来自实机回调，物理权重来自预演。",
        "两枚等高箭同时进入双门。左路越过下半砖，右路在台阶高侧破碎。另有侧视与俯视实测。",
        "两人同刻从左到右。瞬移角色断开运动段，只有冲刺角色在交点受击。后续圆形区域单独结算。",
        "目标距中线 0.546875 格，箭半径 0.55。拖尾间距 0.4 仍然擦中。界外角色只受后续区域影响。",
        "移动球与箭体在第 19 刻交错。两端都未重叠，刻内存在接触。",
        "同一凝霜的 18 条轨道通知与两次区域判定逐项核对，包含箭体接触及后续区域结算。",
        "三代均为八路同刻施法，避锋、示界测区域，穿隙测飞行物。技能与画面不同，整场负载不能当成算法提速比例。"])
    html=html.replace("/* OPTIONS */{}",json.dumps(options,ensure_ascii=False))
    html=html.replace("40 次采集","44 次正面采集")
    html=html.replace('<footer id="summary"></footer>','<footer id="summary"></footer><a href="angles/index.html">另看八路齐射与半砖双门的侧视和俯视实测 · 8 次采集，1,280 刻</a> · <a href="visual-check.json">150 组视觉参数回归记录</a><br>')
    return html.replace("TICKCOUNT",f"{ticks:,}").replace("/* DATA */",data.replace("<","\\u003c"))


def captured(root, tag, scratch):
    """Accept either the original profile directory or its archived copy."""
    path = Path((root / f"{tag}.txt").read_text().strip())
    if path.is_dir():
        return path
    check(path.name == "profile.zip", tag)
    folder = scratch / tag
    folder.mkdir()
    shutil.copy2(path,folder/"profile.zip")
    with zipfile.ZipFile(folder/"profile.zip") as z:
        check(all(not Path(s).is_absolute() and ".." not in Path(s).parts
                  and s != "profile.zip" for s in z.namelist()),tag)
        z.extractall(folder)
    return folder


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("cli")
    p.add_argument("previous",help="0.32 mcfx")
    p.add_argument("folder",type=Path,help="slip_capture.py output with p0.txt to p10.txt and both archived ZIPs")
    args=p.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        generate(args,Path(tmp))


def generate(args,scratch):
    (STUDY/"legacy").mkdir(exist_ok=True,parents=True)
    shutil.copy2(args.folder/"ehuntf-1.21.8.zip",STUDY/"legacy")
    shutil.copy2(args.folder/"braidf-1.21.8.zip",STUDY/"legacy")
    controls={"ehuntf":args.previous,"braidf":args.folder/"mcfx33"}
    rows={}
    front=[]
    for tag in CASES:
        folder=captured(args.folder,tag,scratch)
        for row in collect(tag,folder,args.cli,None,None,cases=CASES,study=STUDY,series="slip",previous=controls):
            front.append(row)
            if row["id"] in rows:
                for field in ("trace","changes","receipts"):
                    check(rows[row["id"]][field]==row[field],(row["id"],field))
                continue
            rows[row["id"]]=row
            print(row["id"],row["audit"])
    for stem in STEMS:
        for suffix in "ro":
            for key in ("trace","receipts","changes"):
                check(rows[stem+suffix][key]==rows[stem+"f"][key],(stem,key))
    for name in ("sref1","sref2","sref"):
        for key in ("signals","verdicts"):
            check(rows[name][key]==rows["scalf"][key],(name,key))
    regression={}
    for stem in STEMS:
        for suffix in "rof":
            k=stem+suffix
            output=subprocess.check_output([args.cli,"trial",Path("examples/slip")/f"{k}.trial.json","--visual-check"])
            r=json.loads(output)["visual_check"]
            check(len(r["variants"])==10 and r["differences"]==0 and
                  all(v["digest"]==r["baseline"] for v in r["variants"]),(k,"visual"))
            regression[k]=r
    (STUDY/"visual-check.json").write_text(json.dumps(regression,ensure_ascii=False,indent=2)+"\n")
    check(len(rows["scalf"]["signals"])==18 and len(rows["scalf"]["verdicts"])==2,"reference")
    check(len(rows)==21 and sum(r["audit"]["runs"] for r in front)==44,"missing run")
    data=json.dumps(list(rows.values()),ensure_ascii=False,separators=(",",":"))
    totals={k:sum(r["audit"][k] for r in front) for k in ("ticks","decisions","notifications","runs")}
    check(totals["ticks"] == 7040, "front length")
    folder=captured(args.folder,"angles",scratch)
    extra=list(collect("angles",folder,args.cli,None,None,cases={"angles":CASES["p0"]},study=STUDY,series="slip"))
    for row in extra:
        for key in ("trace", "receipts", "changes"):
            check(row[key]==rows[row["id"]][key], (row["id"],key))
        check(row["audit"]["ticks"] == 640 and row["audit"]["runs"]==4,row["id"])
        for k in totals:
            totals[k]+=row["audit"][k]
    shutil.copy2(folder/"index.html",STUDY/"angles")
    (STUDY/"angles/audit.json").write_text(json.dumps({r["id"]:r["audit"] for r in extra},indent=2))
    (STUDY/"totals.json").write_text(json.dumps(totals,indent=2))
    print(totals)
    (STUDY/"report.json").write_text(data,encoding="utf-8")
    (STUDY/"index.html").write_text(viewer(data,7040),encoding="utf-8")


if __name__=="__main__":
    main()
