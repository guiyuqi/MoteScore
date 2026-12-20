"""Audit 15 joint scores and the unmodified 0.27 Veil stress test. Build a portable comparison viewer."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

STUDY = Path("dist/studies/accord")
CASES = {
    "p0": {
        "veightd": "藏锋 · 八方交锋",
        "astormf": "智能调度"
    },
    "p1": {
        "astormr": "独立原始",
        "astormo": "顺序共享"
    },
    "p2": {
        "araidr": "独立原始",
        "araido": "顺序共享"
    },
    "p3": {
        "araidf": "智能调度",
        "acombof": "智能调度"
    },
    "p4": {
        "acombor": "独立原始",
        "acomboo": "顺序共享"
    },
    "p5": {
        "aduelr": "独立原始",
        "aduelo": "顺序共享"
    },
    "p6": {
        "aduelf": "智能调度",
        "ahuntf": "智能调度"
    },
    "p7": {
        "ahuntr": "独立原始",
        "ahunto": "顺序共享"
    }
}


def check(ok, what):
    if not ok:
        raise ValueError(what)


def collect(tag, root, cli, old):
    out = STUDY / tag
    report = json.loads((root / "summary.json").read_text(encoding="utf-8"))
    plan = report["plan"]
    check(not report["warnings"] and plan["version"] == "1.21.8", tag)
    check([p["id"] for p in plan["packs"]] == list(CASES[tag]), tag)
    out.mkdir(parents=True, exist_ok=True)
    for file in ("summary.json", "plan.json", "profile.zip"):
        shutil.copy2(root / file, out / file)
    for m in plan["packs"]:
        k = m["id"]
        legacy = k == "veightd"
        path = (STUDY / "legacy" if legacy else Path("dist/accord")) / f"{k}-1.21.8.zip"
        check(hashlib.sha256(path.read_bytes()).hexdigest() == m["sha256"], k)
        kind = "skill" if legacy else "accord"
        src = Path("examples") / ("veil" if legacy else "accord") / f"{k}.{kind}.json"
        raw = subprocess.check_output([old if legacy else cli, kind, src, "--profile", out / "profile.zip"])
        data = json.loads(raw)
        a = data["audit"]
        check(a["differences"] == 0 and a["runs"] == 2 * len(plan["views"]), k)
        case = dict(title=CASES[tag][k], group=tag, id=k, sha256=m["sha256"], size=path.stat().st_size,
                    audit=a, tests=data["area_tests"], hits=data["area_hits"], views=[])
        for row in report["rows"]:
            if row["id"] != k:
                continue
            key, view = row["key"], row["view"]
            check(key in ("A", "B") and view in ("detail", "front", "top"), k)
            ex = row["exact"]
            check(ex["packets"] == data["particle_commands"] and ex["requested"] == data["requested_particles"], k)
            battle = row["battle"]
            check(battle["peak"] == data["peak_sites"] and battle["maxreq"] == data["peak_requested"], k)
            check(not battle["dropped"] and not ex["remaining"] and not ex["evictions"], k)
            check(battle["zhit"] == data["area_hits"] and battle["ztests"] == data["area_tests"], k)
            with (root / key / view / "ticks.csv").open(encoding="utf-8") as f:
                ticks = [[int(r[c]) for c in ("packets", "requested", "alive")] for r in csv.DictReader(f)]
            check(len(ticks) == plan["length"], k)
            entry = dict(view=view, exact=ex, live=row["perf"], shots=[], ticks=ticks,
                         costs={key: battle[key] for key in ("peak", "maxreq", "peakops", "work", "scans")},
                         mspt=row["battleLive"][0]["mspt"])
            if not legacy:
                entry["lanes"] = [dict(id=r["id"], ticks=[[x//262145, x%262145] for x in r["ticks"]])
                                  for r in battle["members"]]
                for i, (packets, requested, _) in enumerate(ticks[:m["duration"]]):
                    check([sum(row["ticks"][i][k] for row in entry["lanes"]) for k in range(2)]
                          == [packets, requested], (k, i))
            for t in plan["shots"]:
                name = f"{k}-{view}-{t:04d}.png"
                shutil.copy2(root / key / view / "exact" / f"{t:04d}.png", out / name)
                entry["shots"].append([t, f"{tag}/{name}"])
            case["views"].append(entry)
        check(len(case["views"]) == 1, k)
        yield case


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli")
    parser.add_argument("legacy_cli")
    for tag in CASES:
        parser.add_argument(tag, type=Path)
    args = parser.parse_args()
    cases = [c for tag in CASES for c in collect(tag, getattr(args, tag), args.cli, args.legacy_cli)]
    for c in cases:
        print(c["id"], c["audit"], c["size"], [(v["exact"]["peak"], v["live"]["livePeak"],
              v["live"]["frameMs"]["p95"]) for v in c["views"]])
    for key, expected in (("ticks", 8772), ("runs", 32), ("decisions", 1386)):
        check(sum(c["audit"][key] for c in cases) == expected, key)
    data = json.dumps(cases, ensure_ascii=False, separators=(",", ":"))
    (STUDY / "report.json").write_text(data, encoding="utf-8")
    (STUDY / "index.html").write_text(HTML.replace("/* DATA */", data.replace("<", "\\u003c")), encoding="utf-8")
    print(STUDY / "index.html")


HTML = r"""<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>合击与藏锋 · Observer 实机对照</title>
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
<header><div><em>MoteScore  /  OBSERVER    ·    JAVA 1.21.8</em><h1>合击 <small>与</small> 藏锋</h1></div>
<div><b>32 次采集</b>　8,772 刻　1,386 次区域判定<br><small>同机位同步对照   ·   每组逐刻与实时各一次</small></div></header>
<header><nav id="cases"></nav><nav id="views"></nav></header>
<div class="bar rail"><button id="prev" aria-label="前一张">‹</button><input type="range" id="seek" min="0" aria-label="同步时间">
<output id="tick"></output><button id="next" aria-label="后一张">›</button><button id="zoom" aria-pressed="false">放大细看</button></div>
<article></article>
<footer id="summary"></footer>
<small>截图来自逐刻采集。方向键切换取样时刻，点击图片查看原图。实时帧耗时取整帧 P95，每个机位实跑一遍，受后台负载影响。单次结果只用于本机观察。<br>
总命令、请求与存活数取自客户端逐刻记录。分路开销来自服务端计分板。下图展示整段存活量，纵轴组内统一。函数行数按进入的函数长度保守计量，提前返回也计全长。每组原始记录含完整报告。</small>
</main><script>
const cases=/* DATA */, $=id=>document.getElementById(id), grid=document.querySelector('article');
const titles=["破军","围攻","连斩","交锋","追击"];
const groups=[["astormr","astormo","astormf","veightd"],["araidr","araido","araidf"],["acombor","acomboo","acombof"],["aduelr","aduelo","aduelf"],["ahuntr","ahunto","ahuntf"]];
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
   const lanes=items[i].views[view].lanes;
   el.nextElementSibling.textContent=lanes?'本刻 / 全程命令　'+lanes.map(r=>r.id+' '+(r.ticks[t]?.[0]||0)+'/'+r.ticks.reduce((n,s)=>n+s[0],0)).join('　'):'旧版参考 · 八人同技能';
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
 const old=c.id==='veightd', v=c.views[view], e=v.exact, p=v.live;
 const cost=v.costs, change=(100*e.packets/items[0].views[view].exact.packets-100).toFixed(1);
 const rows=[['相对首列命令量',old?'不同场景':c===items[0]?'基线':change+'%'],['单刻峰值 · 命令 / 颗数',cost.peak+' / '+cost.maxreq],['函数行数 · 总计 / 峰值',cost.work.toLocaleString()+' / '+cost.peakops],['粒子命令 / 请求量',e.packets+' / '+e.requested],['存活峰值 · 逐刻 / 实时',e.peak+' / '+p.livePeak],
 ['实时帧耗时 P95',p.frameMs.p95.toFixed(2)+' ms'],['队列淘汰 / 结束时残留',e.evictions+' / '+e.remaining],
 ['命中 / 判定',c.hits+' / '+c.tests],['数据包',c.size.toLocaleString()+' B']];
 return `<section class="${old?'old':''}"><header><h2>${c.title}</h2><b>${old?"0.27":"0.28"}</b></header>
 <figure><a target="_blank"><img alt="${c.title}实机截图"></a></figure>
 <b class="meter"></b><canvas width="760" height="148"></canvas><small style="display:block;min-height:4.6em"></small><table>${rows.map(([a,b])=>"<tr><td>"+a+"</td><th>"+b+"</th></tr>").join("")}</table>
 <small>${c.id}　${c.audit.ticks} 刻 · 差异 ${c.audit.differences}</small></section>`;
 }).join('');
 const note=['八人加首领预警，六轮。藏锋为原版八人阵列，技能和目标不同，仅供参考。','四路围攻同一位置，各自执行判定，六轮。c1、c4 为同款曲刃。全程命令差距由顺序共享的 306 条降至轮换的 6 条。','轻斩、曲刃、断空依次衔接，预算不足时保留轮廓。','双向交锋。同级分配每两刻轮换一次。','箭命中才触发霜印，曲刃同时接近。保留实时计算。'][batch];
 $('summary').innerHTML=note+Array.from(new Set(items.map(c=>c.group))).map(g=>'　<a href="'+g+'/profile.zip">记录 '+g+'</a>').join('');
 frame(reset?frames.findIndex(f=>f[0]===[16,16,20,16,21][batch]):index);
}
$('prev').onclick=()=>frame(index-1);$('next').onclick=()=>frame(index+1);$('seek').oninput=e=>frame(+e.target.value);
$('zoom').onclick=()=>{$('zoom').setAttribute('aria-pressed',grid.classList.toggle('zoom'))};
document.onkeydown=e=>{if(e.target.tagName!=='INPUT'&&['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();frame(index+(e.key==='ArrowLeft'?-1:1))}};
render(true);
</script></html>"""

if __name__ == "__main__":
    main()
