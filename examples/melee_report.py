"""Verify live and exact runs against their original compilers and build the offline Melee viewer."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

STUDY = Path("dist/studies/melee")
CASES = {
    "p0": {
        "astormf": "合击 · 破军",
        "mhuntf": "动态智能"
    },
    "p1": {
        "mhuntr": "独立原始",
        "mhunto": "顺序共享"
    },
    "p2": {
        "mclashr": "独立原始",
        "mclasho": "顺序共享"
    },
    "p3": {
        "mclashf": "动态智能",
        "mchainf": "动态智能"
    },
    "p4": {
        "mchainr": "独立原始",
        "mchaino": "顺序共享"
    },
    "p5": {
        "mchaser": "独立原始",
        "mchaseo": "顺序共享"
    },
    "p6": {
        "mchasef": "动态智能",
        "micef": "动态智能"
    },
    "p7": {
        "micer": "独立原始",
        "miceo": "顺序共享"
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
        legacy = k == "astormf"
        path = (STUDY / "legacy" if legacy else Path("dist/melee")) / f"{k}-1.21.8.zip"
        check(hashlib.sha256(path.read_bytes()).hexdigest() == m["sha256"], k)
        kind = "accord" if legacy else "melee"
        src = Path("examples") / kind / f"{k}.{kind}.json"
        if legacy:
            # 0.28 cannot read 0.29 battle summaries. Give it the independent
            # A half with the original pack hash, screenshots and raw samples.
            # The archive linked in the viewer remains byte-for-byte intact.
            with tempfile.TemporaryDirectory(dir=out) as tmp:
                single = Path(tmp) / "legacy.zip"
                with zipfile.ZipFile(out/"profile.zip") as z, zipfile.ZipFile(single, "w") as dest:
                    meta = json.loads(z.read("summary.json"))
                    check(meta["plan"]["packs"][0] == m, k)
                    meta["plan"]["packs"] = [m]
                    meta["rows"] = [r for r in meta["rows"] if r["key"] == "A"]
                    dest.writestr("summary.json", json.dumps(meta))
                    for name in z.namelist():
                        if name.startswith("A/"):
                            dest.writestr(name, z.read(name))
                raw = subprocess.check_output([old, kind, src, "--profile", single])
        else:
            raw = subprocess.check_output([cli, kind, src, "--profile", out/"profile.zip"])
        data = json.loads(raw)
        a = data["audit"]
        check(a["differences"] == 0 and a["runs"] == 2 * len(plan["views"]), k)
        case = dict(title=CASES[tag][k], group=tag, id=k, sha256=m["sha256"], size=path.stat().st_size,
                    audit=a, views=[], hits=data["area_hits" if legacy else "hits"],
                    combos=data.get("combos"), events=data.get("events"), missing=data.get("missing"))
        if not legacy:
            tape_file = path.with_name(k + ".replay.json")
            tape = json.loads(tape_file.read_text(encoding="utf-8"))
            restored = json.loads(subprocess.check_output([cli, kind, tape_file]))
            check(restored["digest"] == data["digest"] == tape["result"]["digest"], k)
            check(a["decisions"] == data["events"] * a["runs"], k)
        for row in report["rows"]:
            if row["id"] != k:
                continue
            key, view = row["key"], row["view"]
            check(key in ("A", "B") and view in ("detail", "front", "top"), k)
            ex = row["exact"]
            check(ex["packets"] == data["particle_commands"] and ex["requested"] == data["requested_particles"], k)
            battle = row["battle"]
            check(battle["peak"] == data["peak_sites"] and battle["maxreq"] == data["peak_requested"], k)
            check(not ex["remaining"] and not ex["evictions"], k)
            if legacy:
                check(not battle["dropped"] and battle["zhit"] == data["area_hits"] == 66
                      and battle["ztests"] == data["area_tests"] == 72, k)
            else:
                for b in [battle, *row["battleLive"]]:
                    for left, right in (("contacts","hits"), ("combos","combos"), ("marks","marks"),
                                        ("events","events"), ("max","instances"), ("cut","cut"),
                                        ("missing","missing"), ("starts","casts"), ("done","done"),
                                        ("walls","walls"), ("lost","lost"), ("rejected","rejected")):
                        check(b[left] == data[right], (k, left, b[left], data[right]))
            with (root / key / view / "ticks.csv").open(encoding="utf-8") as f:
                ticks = [[int(r[c]) for c in ("packets", "requested", "alive")] for r in csv.DictReader(f)]
            check(len(ticks) == plan["length"], k)
            entry = dict(view=view, exact=ex, live=row["perf"], shots=[], ticks=ticks,
                         costs={key: battle[key] for key in ("peak", "maxreq", "peakops", "work", "max", "starts")},
                         mspt=row["battleLive"][0]["mspt"])
            if not legacy:
                # Attribute measured slot costs to the skill occupying it at that tick.
                lanes = [dict(id=a["name"], ticks=[[0, 0] for _ in ticks]) for a in tape["source"]["skills"]]
                occupancy = {(i,c["slot"]): c["skill"] for i,f in enumerate(tape["result"]["ticks"]) for c in f["casts"]}
                for v in battle["slotTrace"]:
                    t, v = divmod(v, 1000000)
                    slot, v = divmod(v, 65536)
                    cmd, particles = divmod(v, 256)
                    dest = lanes[occupancy.pop((t, slot))]["ticks"][t]
                    dest[0] += cmd
                    dest[1] += particles
                check(not occupancy, k)
                entry["lanes"] = [lane for lane in lanes if any(row[0] for row in lane["ticks"])]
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
    counts = [sum(c["audit"][key] for c in cases) for key in ("ticks","runs","decisions")]
    print("ticks, runs, events + legacy decisions", counts)
    check(counts[1] == 32 and len(cases) == 16, counts)
    print("events", sum(c["audit"]["decisions"] for c in cases[1:]))
    data = json.dumps(cases, ensure_ascii=False, separators=(",", ":"))
    (STUDY / "report.json").write_text(data, encoding="utf-8")
    (STUDY / "index.html").write_text(HTML.replace("TICKCOUNT", f"{counts[0]:,}").replace("/* DATA */", data.replace("<", "\\u003c")), encoding="utf-8")
    print(STUDY / "index.html")


HTML = r"""<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>乱战与合击 · Observer 实机对照</title>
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
<header><div><em>MoteScore  /  OBSERVER    ·    JAVA 1.21.8</em><h1>乱战 <small>与</small> 合击</h1></div>
<div><b>32 次采集</b>　TICKCOUNT 刻　零差异<br><small>同机位同步对照   ·   每组逐刻与实时各一次</small></div></header>
<header><nav id="cases"></nav><nav id="views"></nav></header>
<div class="bar rail"><button id="prev" aria-label="前一张">‹</button><input type="range" id="seek" min="0" aria-label="同步时间">
<output id="tick"></output><button id="next" aria-label="后一张">›</button><button id="zoom" aria-pressed="false">放大细看</button></div>
<article></article>
<footer id="summary"></footer>
<small>截图来自逐刻采集。方向键切换取样时刻，点击图片查看原图。实时帧耗时取整帧 P95，每个机位实跑一遍，受后台负载影响。单次结果只用于本机观察。<br>
总命令、请求与存活数取自客户端逐刻记录。逐技能开销按实测槽位分配汇总。命中数包括范围技能的一次多目标命中。下图展示整段存活量，纵轴组内统一。函数行数按进入的函数长度保守计量，提前返回也计全长。每组原始记录含完整报告。</small>
</main><script>
const cases=/* DATA */, $=id=>document.getElementById(id), grid=document.querySelector('article');
const titles=["围猎","混战","连击","追猎","碎冰"];
const groups=[["mhuntr","mhunto","mhuntf","astormf"],["mclashr","mclasho","mclashf"],["mchainr","mchaino","mchainf"],["mchaser","mchaseo","mchasef"],["micer","miceo","micef"]];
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
   el.nextElementSibling.textContent=lanes?'本刻 / 全程命令　'+lanes.map(r=>r.id+' '+(r.ticks[t]?.[0]||0)+'/'+r.ticks.reduce((n,s)=>n+s[0],0)).join('　'):'旧版参考 · 预先编排的九路技能';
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
 const old=c.id==='astormf', v=c.views[view], e=v.exact, p=v.live;
 const cost=v.costs, change=(100*e.packets/items[0].views[view].exact.packets-100).toFixed(1);
 const rows=[['相对首列命令量',old?'不同场景':c===items[0]?'基线':change+'%'],['单刻峰值 · 命令 / 颗数',cost.peak+' / '+cost.maxreq],['函数行数 · 总计 / 峰值',cost.work.toLocaleString()+' / '+cost.peakops],['粒子命令 / 请求量',e.packets+' / '+e.requested],['存活峰值 · 逐刻 / 实时',e.peak+' / '+p.livePeak],
 ['实时帧耗时 P95',p.frameMs.p95.toFixed(2)+' ms'],['队列淘汰 / 结束时残留',e.evictions+' / '+e.remaining],
 ['释放 / 最大并发',cost.starts+' / '+cost.max], [old?'区域命中 / 判定':'命中 / 碎印',c.hits+' / '+(old?72:c.combos)], ['轮廓缺口',old?'—':c.missing],['数据包',c.size.toLocaleString()+' B']];
 return `<section class="${old?'old':''}"><header><h2>${c.title}</h2><b>${old?"0.28":"0.29"}</b></header>
 <figure><a target="_blank"><img alt="${c.title}实机截图"></a></figure>
 <b class="meter"></b><canvas width="760" height="148"></canvas><small style="display:block;min-height:4.6em"></small><table>${rows.map(([a,b])=>"<tr><td>"+a+"</td><th>"+b+"</th></tr>").join("")}</table>
 <small>${c.id}　${c.audit.ticks} 刻 · 差异 ${c.audit.differences}</small></section>`;
 }).join('');
 const note=['八人围猎同一首领，六轮交锋。合击是独立的旧作，时长、技能与输入不同。只在前三列比较调度策略。','四人独立节奏，插入暂停、恢复和打断。','同一角色连续出手，观察同技能实例重叠。','横移追踪、撞墙与目标离场。','一名角色附印，另一名角色用曲刃消耗。过期的印记无法引爆。'][batch];
 $('summary').innerHTML=note+Array.from(new Set(items.map(c=>c.group))).map(g=>'　<a href="'+g+'/profile.zip">记录 '+g+'</a>').join('');
 frame(reset?frames.findIndex(f=>f[0]===[105,24,7,10,13][batch]):index);
}
$('prev').onclick=()=>frame(index-1);$('next').onclick=()=>frame(index+1);$('seek').oninput=e=>frame(+e.target.value);
$('zoom').onclick=()=>{$('zoom').setAttribute('aria-pressed',grid.classList.toggle('zoom'))};
document.onkeydown=e=>{if(e.target.tagName!=='INPUT'&&['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();frame(index+(e.key==='ArrowLeft'?-1:1))}};
render(true);
</script></html>"""

if __name__ == "__main__":
    main()
