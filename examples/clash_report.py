"""Verify live and exact runs against their original compilers and build the offline Clash viewer."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

STUDY = Path("dist/studies/clash")
CASES = {
    "p0": {
        "cfrostf": "公平调度",
        "csplitf": "公平调度"
    },
    "p1": {
        "craidf": "公平调度",
        "tduelf": "试剑 · 论剑"
    },
    "p2": {
        "mhuntf": "乱战 · 围猎",
        "craidr": "独立原始"
    },
    "p3": {
        "craido": "顺序共享",
        "cprobef": "公平调度"
    },
    "p4": {
        "cprober": "独立原始",
        "cprobeo": "顺序共享"
    },
    "p5": {
        "cfrostr": "独立原始",
        "cfrosto": "顺序共享"
    },
    "p6": {
        "csplitr": "独立原始",
        "csplito": "顺序共享"
    },
    "p7": {
        "cbreakr": "独立原始",
        "cbreako": "顺序共享"
    },
    "p8": {
        "cbreakf": "公平调度",
        "cfref": "自由施法"
    },
    "p9": {
        "cfref1": "单技能",
        "cfref2": "联合编排"
    }
}


def check(ok, what):
    if not ok:
        raise ValueError(what)


def collect(tag, root, cli, melee, trial, *, cases=CASES, study=STUDY, series="clash", previous=None):
    out = study / tag
    report = json.loads((root / "summary.json").read_text(encoding="utf-8"))
    plan = report["plan"]
    check(not report["warnings"] and plan["version"] == "1.21.8", tag)
    check([p["id"] for p in plan["packs"]] == list(cases[tag]), tag)
    out.mkdir(parents=True, exist_ok=True)
    for file in ("summary.json", "plan.json", "profile.zip"):
        shutil.copy2(root / file, out / file)
    for m in plan["packs"]:
        k = m["id"]
        control = (k in previous if isinstance(previous,dict) else k in ("craidf","ehuntf") and previous is not None)
        legacy=control or k in ("mhuntf","tduelf")
        path=(study/"legacy" if legacy else Path("dist")/series)/f"{k}-1.21.8.zip"
        check(hashlib.sha256(path.read_bytes()).hexdigest()==m["sha256"], k)
        kind="melee" if k=="mhuntf" else "trial"
        mode={"1":"solo","2":"score"}.get(k[-1],"practice")
        src=Path("examples")/({"craidf":"clash","ehuntf":"evade","braidf":"bounds"}[k] if control else kind if legacy else series)/f"{k.rstrip('12')}.{kind}.json"
        exe=(previous[k] if isinstance(previous,dict) else previous) if control else {"mhuntf":melee,"tduelf":trial}.get(k,cli)
        cmd=[exe,kind,src,"--timeline","--profile",out/"profile.zip"]
        if kind=="trial":
            cmd.extend(["--mode",mode])
        raw=subprocess.check_output(cmd)
        data = json.loads(raw)
        a = data["audit"]
        check(a["differences"] == 0 and a["runs"] == 2 * len(plan["views"]), k)
        case = dict(title=cases[tag][k], group=tag, id=k, sha256=m["sha256"], size=path.stat().st_size,
                    audit=a, views=[])
        for row in report["rows"]:
            if row["id"] != k:
                continue
            key, view = row["key"], row["view"]
            check(key in ("A", "B") and view in ("detail", "front", "top", "side"), k)
            ex = row["exact"]
            battle = row["battle"]
            if mode!="solo":
                check(ex["packets"] == data["particle_commands"] and ex["requested"] == data["requested_particles"], k)
            check(not ex["remaining"] and not ex["evictions"], k)
            field=k.startswith(("c","e","b","s")) and not k.startswith(("cfref","eref","bref","sref"))
            if field:
                if series=="slip" and not control:
                    case["physics"]=data["timeline"]["collisions"]["budget"]
                    case["arrows"]=sum(5000<=v%10000 for v in battle["slotTrace"])
                    check(case["arrows"]==data["hits"],(k,"projectiles"))
                    case["walls"]=sum(v%10000<500 and v%8==3 for v in battle["slotTrace"])
                if "wedge" in battle:
                    case["warnings"]=data["warnings"]
                    case["measured"]={q:battle[q] for q in ("wedge","wsent","wclip","wprobes","wspill")}
                    for event in [battle,*row["battleLive"]]:
                        for q,metric in zip(("wedge","wsent","wclip","wspill"),("visible","sent","clipped","missed")):
                            check(event[q]==data["warnings"][metric],(k,metric))
                    case["checks"]=data["timeline"]["warning_checks"]
                    check(all(c["status"]=="同步" for c in case["checks"]), (k,"alignment"))
                code=battle["slotTrace"]
                case["trace"]=code
                case["signals"]=[v//1000000*512+v%10000 for v in code if v%10000<500]
                case["tests"]=sum(500<=v%10000<5000 for v in code)
                case["hits"]=sum(500<=v%10000<5000 and v%4==3 for v in code)
                case["notifications"]=len(case["signals"])
                case["receipts"]=data["timeline"]["battle"]["receipts"]
                case["changes"]=data["timeline"]["battle"]["changes"]
                if k in ("cfrostf","ecalf","bcalf","scalf"):
                    # The caster is actor 0. Normalize arena target identities
                    # 1 and 2 back to fixture numbers 0 and 1 in the Skill lab.
                    case["verdicts"]=sorted(v//1000000*49152+(q%256//4)*1024+(q//256-1)*4+q%4
                        for v in code if 500<=v%10000<5000 for q in [v%10000-500])
                for b in [battle,*row["battleLive"]]:
                    check(b["starts"]==b["done"]==data["casts"],k)
                    check(b["slotTrace"]==code and b["eventTrace"]==battle["eventTrace"],k)
                check(case["hits"]==data["area_hits"] and case["tests"]==data["area_tests"],k)
            elif kind=="trial":
                for b in [battle,*row["battleLive"]]:
                    check(b["zhit"]==data["area_hits"] and b["ztests"]==data["area_tests"],k)
                    check(b["starts"]==b["done"]==data["casts"],k)
                case["verdicts"]=battle.get("members",[battle])[0]["decisions"]
                case["signals"]=battle["signalsByLane"][0]
                case["tests"]=battle["ztests"]
                case["hits"]=battle["zhit"]
                case["notifications"]=sum(map(len,battle["signalsByLane"]))
            else:
                case.update(hits=battle["contacts"],notifications=battle["events"],tests=battle["combos"])
            with (root / key / view / "ticks.csv").open(encoding="utf-8") as f:
                ticks = [[int(r[c]) for c in ("packets", "requested", "alive")] for r in csv.DictReader(f)]
            check(len(ticks) == plan["length"], k)
            entry = dict(view=view, exact=ex, live=row["perf"], shots=[], ticks=ticks,
                         costs={key: battle.get(key,0) for key in ("peak", "maxreq", "peakops", "work", "max", "starts")},
                         mspt=row["battleLive"][0]["mspt"])
            if field:
                entry["events"]=[dict(t=v//1000000,lane=v%1000000//10000,track=v%10000//8,signal=v%8)
                    for v in code if v%10000<500]
            elif kind=="trial":
                entry["events"]=[dict(t=t//512+m.get("begin",0), lane=j,track=t%512//8,signal=t%8)
                    for j,(m,signals) in enumerate(zip(battle.get("members",[battle]),battle["signalsByLane"])) for t in signals]
            for t in plan["shots"]:
                name = f"{k}-{view}-{t:04d}.png"
                shutil.copy2(root / key / view / "exact" / f"{t:04d}.png", out / name)
                entry["shots"].append([t, f"{tag}/{name}"])
            case["views"].append(entry)
        check([v["view"] for v in case["views"]] == plan["views"], k)
        yield case


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli")
    parser.add_argument("melee_cli")
    parser.add_argument("trial_cli")
    for tag in CASES:
        parser.add_argument(tag, type=Path)
    args = parser.parse_args()
    cases = [c for tag in CASES for c in collect(tag, getattr(args, tag), args.cli,args.melee_cli,args.trial_cli)]
    for c in cases:
        print(c["id"], c["audit"], c["size"], [(v["exact"]["peak"], v["live"]["livePeak"],
              v["live"]["frameMs"]["p95"]) for v in c["views"]])
    counts = [sum(c["audit"][key] for c in cases) for key in ("ticks","runs","decisions")]
    print("ticks, runs, events + legacy decisions", counts)
    check(counts[1]==40 and len(cases)==20,counts)
    by_id={c["id"]: c for c in cases}
    for a in ["cfref1","cfref2","cfref"]:
        for key in ("signals","verdicts"):
            check(by_id[a][key]==by_id["cfrostf"][key],(a,key))
    for stem in ["cprobe","cfrost","csplit","cbreak","craid"]:
        for suffix in "ro":
            for key in ["signals","receipts","changes","tests","hits"]:
                check(by_id[stem+suffix][key]==by_id[stem+"f"][key],(stem,suffix,key))
    print("18 signals + 2 area decisions match all four environments")
    data = json.dumps(cases, ensure_ascii=False, separators=(",", ":"))
    (STUDY / "report.json").write_text(data, encoding="utf-8")
    (STUDY / "index.html").write_text(HTML.replace("TICKCOUNT", f"{counts[0]:,}").replace("/* DATA */", data.replace("<", "\\u003c")), encoding="utf-8")
    print(STUDY / "index.html")


HTML = r"""<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>交刃、试剑与乱战 · Observer 实机对照</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#09111c;color:#e6eef9;font:15px/1.65 "Microsoft YaHei",sans-serif}
main{max-width:1640px;margin:auto;padding:3vh 3vw}h1{font-size:30px;margin:5px 0}h2{font-size:19px;margin:0}
header,nav,.bar{display:flex;flex-wrap:wrap;gap:9px;align-items:center}header{justify-content:space-between}
em,b,a{color:#75ead6;font-style:normal}p,small,td{color:#abc0d5}small{font-size:13px}nav{margin:12px 0}
button{color:#d9e9fa;background:#182536;border:1px solid #334458;padding:6px 15px;cursor:pointer;border-radius:7px;font:inherit}
button[aria-pressed=true]{background:#73e4cf;color:#092235}button:hover,button:focus-visible{border-color:#73e4cf}
button:disabled{opacity:.4}.rail{background:#132032;padding:12px;border-radius:10px;margin-bottom:16px}
input{flex:1;min-width:55px;accent-color:#73e4cf}output{width:65px;text-align:center;font:18px monospace}
article{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,340px),1fr));gap:16px}
section{background:#101d2d;border-radius:10px;border-top:3px solid #73e4cf;padding:14px;min-width:0}
section.old{border-color:#f2bc7c}section.old b{color:#f2bc7c}canvas{width:100%;height:74px;background:#091421;margin-top:4px;border-radius:5px}
figure{margin:12px 0;overflow:hidden;border-radius:5px}img{display:block;width:100%;aspect-ratio:16/9;object-fit:contain}
.zoom img{transform:scale(1.8);transform-origin:50% 42%}table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
td,th{padding:4px 0;border-bottom:1px solid #293749}td{text-align:left}th{text-align:right}footer{padding:14px 0;color:#b5c8da}
@media(max-width:560px){main{padding:15px 3vw}button{padding:4px 9px}h1{font-size:23px}section{padding:9px}}
</style>
<main>
<header><div><em>MoteScore  /  OBSERVER    ·    JAVA 1.21.8</em><h1>交刃 <small>与</small> 试剑、乱战</h1></div>
<div><b>40 次采集</b>　TICKCOUNT 刻　零差异<br><small>同机位同步对照   ·   每组逐刻与实时各一次</small></div></header>
<header><nav id="cases"></nav><nav id="views"></nav></header>
<div class="bar rail"><button id="prev" aria-label="前一张">‹</button><input type="range" id="seek" min="0" aria-label="同步时间">
<output id="tick"></output><button id="next" aria-label="后一张">›</button><button id="zoom" aria-pressed="false">放大细看</button></div>
<article></article>
<footer id="summary"></footer>
<small>截图来自逐刻采集。方向键切换取样时刻，点击图片查看原图。实时帧耗时取整帧 P95，每个机位实跑一遍，受后台负载影响。单次结果只用于本机观察。<br>
四环境使用同一份凝霜和两条目标轨迹。区域判定与轨道通知逐条核对，训练靶的辅助粒子只出现在前三种环境。历史包各自按原编译器核验。</small>
</main><script>
const cases=/* DATA */, $=id=>document.getElementById(id), grid=document.querySelector('article');
const options=/* OPTIONS */{};
const titles=options.titles??["围攻","碎冰","试探","凝霜","破势","四环境 · 凝霜","三代对照"];
const groups=options.groups??[["craidr","craido","craidf"],["csplitr","csplito","csplitf"],["cprober","cprobeo","cprobef"],["cfrostr","cfrosto","cfrostf"],["cbreakr","cbreako","cbreakf"],["cfref1","cfref2","cfref","cfrostf"],["mhuntf","tduelf","craidf"]];
let batch=0,view=0,index=0,items=[],frames=[];
function tabs(key,options,selected,action){
 const nav=$(key);nav.replaceChildren();
 options.forEach((t,i)=>{const b=document.createElement('button');b.textContent=t;b.setAttribute('aria-pressed',selected===i);b.onclick=()=>action(i);nav.append(b)});
}
function frame(n){
 index=Math.max(0,Math.min(frames.length-1,n));$('seek').value=index;$('tick').textContent=frames[index][0]+' t';
 $('prev').disabled=index===0;$('next').disabled=index===frames.length-1;
 const top=Math.max(...items.map(c=>c.views[view].exact.peak)),t=frames[index][0];
 grid.querySelectorAll('canvas').forEach((el,i)=>{
   const lines=items[i].views[view].ticks,[n,m,k]=lines[t],ctx=el.getContext('2d');
   el.previousElementSibling.textContent=n+' 条命令  ·  '+m+' 颗请求  ·  存活 '+k;
   const events=items[i].views[view].events;
   const now=events?.filter(e=>e.t<=t).sort((a,b)=>b.t-a.t).slice(0,4);
   el.nextElementSibling.textContent=events?('最近事件　'+(now.map(e=>e.t+'t  '+(e.lane+1)+' / 轨'+(e.track+1)+' '+['开始','结束','命中','撞墙','丢失'][e.signal]).join('　')||'等待施法')):'旧版参考 · 八人围猎，输入与时长不同';
   const last=cases.find(c=>c.id===items[i].id)?.changes?.filter(e=>e.tick<=t).at(-1);
   if(last)el.nextElementSibling.textContent+='　'+last.tick+'t  霜印'+last.reason+' · 余'+last.stacks+'层';
   ctx.clearRect(0,0,760,148);ctx.strokeStyle=i===0?'#f2bc7c':'#75ead6';ctx.lineWidth=3;ctx.beginPath();
   const x=j=>j/(Math.min(...items.map(c=>c.views[view].ticks.length))-1)*758+1;
   lines.forEach((r,j)=>ctx.lineTo(x(j),145-140*r[2]/top));ctx.stroke();
   ctx.fillStyle='white';ctx.fillRect(x(t)-1,0,2,148);
 });
 grid.querySelectorAll('img').forEach((img,i)=>{img.src=items[i].views[view].shots.find(f=>f[0]===t)[1];img.parentNode.href=img.getAttribute('src')});
}
function render(reset){
 items=groups[batch].map(k=>cases.find(x=>x.id===k));frames=items[0].views[view].shots.filter(([t])=>items.every(c=>c.views[view].shots.some(([v])=>v===t)));
 tabs('cases',titles,batch,n=>{batch=n;view=0;render(true)});
 tabs('views',items[0].views.map(v=>({front:'正面',top:'俯视',detail:'近景'})[v.view]),view,n=>{view=n;render(false)});
 $('seek').max=frames.length-1;
 grid.innerHTML=items.map(c=>{
 const old=c.id==='mhuntf', v=c.views[view], e=v.exact, p=v.live;
 const cost=v.costs, change=(100*e.packets/items[0].views[view].exact.packets-100).toFixed(1);
 const rows=[['相对首列命令量',batch===6?'不同场景':c===items[0]?'基线':change+'%'],['单刻峰值 · 命令 / 颗数',cost.peak+' / '+cost.maxreq],['函数行数 · 总计 / 峰值',cost.work?cost.work.toLocaleString()+' / '+cost.peakops:'—'],['粒子命令 / 请求量',e.packets+' / '+e.requested],['存活峰值 · 逐刻 / 实时',e.peak+' / '+p.livePeak],
 ['实时帧耗时 P95',p.frameMs.p95.toFixed(2)+' ms'],['队列淘汰 / 结束时残留',e.evictions+' / '+e.remaining],
 ['释放 / 最大并发',cost.starts+' / '+cost.max], [old?'接触 / 碎印':'区域命中 / 检查',c.hits+' / '+c.tests],[old?'战斗事件':'轨道事件',c.notifications],['数据包',c.size.toLocaleString()+' B']];
 if(c.physics)rows.push(['箭体命中 / 撞墙',c.arrows+' / '+c.walls],['预演物理峰值 / 预算',c.physics.peak+' / '+c.physics.limit]);
 if(c.measured)rows.push(['可见边界 / 可达采样',c.measured.wedge+' / '+(c.warnings.boundary-c.warnings.masked)],['预警实发 / 裁剪',c.measured.wsent+' / '+c.measured.wclip],['探测 · 实测 / 估算',c.measured.wprobes+' / '+c.warnings.probes],['轮廓保底 / 探测超限',c.warnings.protected+' / '+c.warnings.minimum+' · '+c.measured.wspill]);
 const version=options.versions?.[c.id]??options.version??(old?"0.29":c.id==="tduelf"?"0.30":"0.31");
 const label=options.labels?.[batch]?.[c.id]??(options.version?c.title:batch===5&&c.id==="cfrostf"?"正式施法入口":batch===6&&c.id==="craidf"?"交刃 · 围攻":c.title);
 return `<section class="${old||c.id==="tduelf"||options.versions?.[c.id]?"old":""}"><header><h2>${label}</h2><b>${version}</b></header>
 <figure><a target="_blank"><img alt="${label}实机截图"></a></figure>
 <b class="meter"></b><canvas width="760" height="148"></canvas><small style="display:block;min-height:4.6em"></small><table>${rows.map(([a,b])=>"<tr><td>"+a+"</td><th>"+b+"</th></tr>").join("")}</table>
 <small>${c.id}　${c.audit.ticks} 刻 · 差异 ${c.audit.differences}</small></section>`;
 }).join('');
 const note=(options.notes??['同一首领承受八次命中。三版保留同一套判定与状态。','第 8 刻未满足条件。第 20 刻命中附印，第 22 刻接力消耗，第 35 刻再试被拒。','第 5 刻冷却未结束，第 12 刻再次起手。','第 20 刻命中移动靶，第 30 刻检查两名目标。','第 6 刻打断，第 12 刻重新蓄力。','四环境的 18 个轨道通知和 2 次区域判定一致。','同为八路并发。三组技能、时长和施法顺序不同，不能直接计算优化比例。'])[batch];
 $('summary').innerHTML=note+Array.from(new Set(items.map(c=>c.group))).map(g=>'　<a href="'+g+'/profile.zip">记录 '+g+'</a>').join('');
 frame(reset?frames.findIndex(f=>f[0]===(options.ticks??[16,36,15,30,32,30,16])[batch]):index);
}
$('prev').onclick=()=>frame(index-1);$('next').onclick=()=>frame(index+1);$('seek').oninput=e=>frame(+e.target.value);
$('zoom').onclick=()=>{$('zoom').setAttribute('aria-pressed',grid.classList.toggle('zoom'))};
document.onkeydown=e=>{if(e.target.tagName!=='INPUT'&&['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();frame(index+(e.key==='ArrowLeft'?-1:1))}};
render(true);
</script></html>"""

if __name__ == "__main__":
    main()
