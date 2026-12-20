"""Re-audit the seven exact pack hashes and build a portable paired Observer viewer."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

STUDY = Path("dist/studies/shade")
CASES = {
    "duel": {"txfour": "四相交锋", "shfour": "四式合练"},
    "arc": {"txsteel": "素刃", "shcut": "横斩"},
    "pair": {"shrise": "上挑", "shspin": "回旋"},
    "cross": {"shcross": "交锋"},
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
    for file in ("summary.json", "plan.json", "index.html", "profile.zip"):
        shutil.copy2(root / file, out / file)
    for m in plan["packs"]:
        k = m["id"]
        legacy = k.startswith("tx")
        path = (STUDY / "legacy" if legacy else Path("dist/shade")) / f"{k}-1.21.8.zip"
        check(hashlib.sha256(path.read_bytes()).hexdigest() == m["sha256"], k)
        src = Path("examples") / ("temper" if legacy else "shade") / f"{k}.skill.json"
        raw = subprocess.check_output([old if legacy else cli, "skill", src, "--profile", out / "profile.zip"])
        data = json.loads(raw)
        a = data["audit"]
        check(a["differences"] == 0 and a["runs"] == 4, k)
        case = dict(title=CASES[tag][k], group=tag, id=k, sha256=m["sha256"], size=path.stat().st_size,
                    audit=a, tests=data["area_tests"], hits=data["area_hits"], views=[])
        for row in report["rows"]:
            if row["id"] != k:
                continue
            key, view = row["key"], row["view"]
            check(key in ("A", "B") and view in ("detail", "front", "top"), k)
            ex = row["exact"]
            check(ex["packets"] == data["particle_commands"] and ex["requested"] == data["requested_particles"], k)
            entry = dict(view=view, exact=ex, live=row["perf"], shots=[])
            for t in plan["shots"]:
                name = f"{k}-{view}-{t:04d}.png"
                shutil.copy2(root / key / view / "exact" / f"{t:04d}.png", out / name)
                entry["shots"].append([t, f"{tag}/{name}"])
            case["views"].append(entry)
        check(len(case["views"]) == 2, k)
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
    data = json.dumps(cases, ensure_ascii=False, separators=(",", ":"))
    (STUDY / "report.json").write_text(data, encoding="utf-8")
    (STUDY / "index.html").write_text(HTML.replace("/* DATA */", data.replace("<", "\\u003c")), encoding="utf-8")
    print(STUDY / "index.html")


HTML = r"""<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>掠影与淬锋 · Observer 实机对照</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#09111c;color:#e6eef9;font:15px/1.65 "Microsoft YaHei",sans-serif}
main{max-width:1640px;margin:auto;padding:3vh 3vw}h1{font-size:30px;margin:5px 0}h2{font-size:19px;margin:0}
header,nav,.bar{display:flex;flex-wrap:wrap;gap:9px;align-items:center}header{justify-content:space-between}
em,b,a{color:#75ead6;font-style:normal}p,small,td{color:#abc0d5}small{font-size:13px}nav{margin:12px 0}
button{color:#d9e9fa;background:#182536;border:1px solid #334458;padding:6px 15px;cursor:pointer;border-radius:7px;font:inherit}
button[aria-pressed=true]{background:#73e4cf;color:#092235}button:hover,button:focus-visible{border-color:#73e4cf}
button:disabled{opacity:.4}.rail{background:#132032;padding:12px;border-radius:10px;margin-bottom:16px}
input{flex:1;min-width:55px;accent-color:#73e4cf}output{width:65px;text-align:center;font:18px monospace}
article{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,440px),1fr));gap:16px}
section{background:#101d2d;border-radius:10px;border-top:3px solid #73e4cf;padding:14px;min-width:0}
section.old{border-color:#f2bc7c}section.old b{color:#f2bc7c}
figure{margin:12px 0;overflow:hidden;border-radius:5px}img{display:block;width:100%;aspect-ratio:16/9;object-fit:contain}
.zoom img{transform:scale(1.8);transform-origin:50% 42%}table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
td,th{padding:4px 0;border-bottom:1px solid #293749}td{text-align:left}th{text-align:right}footer{padding:14px 0;color:#b5c8da}
@media(max-width:560px){main{padding:15px 3vw}button{padding:4px 9px}h1{font-size:23px}section{padding:9px}}
</style>
<main>
<header><div><em>MoteScore  /  OBSERVER    ·    JAVA 1.21.8</em><h1>掠影 <small>与</small> 淬锋</h1></div>
<div><b>28 次采集</b>　6,072 刻　788 次区域判定<br><small>两机位  ·  逐刻与实时各一次</small></div></header>
<header><nav id="cases"></nav><nav id="views"></nav></header>
<div class="bar rail"><button id="prev" aria-label="前一张">‹</button><input type="range" id="seek" min="0" aria-label="同步时间">
<output id="tick"></output><button id="next" aria-label="后一张">›</button><button id="zoom" aria-pressed="false">放大细看</button></div>
<article></article>
<footer id="summary"></footer>
<small>截图来自逐刻采集。方向键切换取样时刻，点击图片查看原图。实时帧耗时取整帧 P95，每个机位实跑一遍，受后台负载影响。单次结果只用于本机观察。<br>
粒子请求量含一条命令发出的多个粒子。峰值由 Observer 读取客户端队列。命中和区域判定来自同一套技能规则。</small>
</main><script>
const cases=/* DATA */, $=id=>document.getElementById(id), grid=document.querySelector('article');
const titles=['四路并发','单人横斩','上挑与回旋','交锋'];
let batch=0,view=0,index=0,items=[],frames=[];
function tabs(key,options,selected,action){
 const nav=$(key);nav.replaceChildren();
 options.forEach((t,i)=>{const b=document.createElement('button');b.textContent=t;b.setAttribute('aria-pressed',selected===i);b.onclick=()=>action(i);nav.append(b)});
}
function frame(n){
 index=Math.max(0,Math.min(frames.length-1,n));$('seek').value=index;$('tick').textContent=frames[index][0]+' t';
 $('prev').disabled=index===0;$('next').disabled=index===frames.length-1;
 grid.querySelectorAll('img').forEach((img,i)=>{img.src=items[i].views[view].shots[index][1];img.parentNode.href=img.getAttribute('src')});
}
function render(reset){
 items=cases.filter(x=>x.group===['duel','arc','pair','cross'][batch]);frames=items[0].views[view].shots;
 tabs('cases',titles,batch,n=>{batch=n;view=0;render(true)});
 tabs('views',[batch===0?'正面':'近景','俯视'],view,n=>{view=n;render(false)});
 $('seek').max=frames.length-1;
 grid.innerHTML=items.map(c=>{
 const old=c.id.startsWith('tx'), v=c.views[view], e=v.exact, p=v.live;
 const rows=[['粒子命令 / 请求量',e.packets+' / '+e.requested],['存活峰值 · 逐刻 / 实时',e.peak+' / '+p.livePeak],
 ['实时帧耗时 P95',p.frameMs.p95.toFixed(2)+' ms'],['队列淘汰 / 结束时残留',e.evictions+' / '+e.remaining],
 ['命中 / 判定',c.hits+' / '+c.tests],['数据包',c.size.toLocaleString()+' B']];
 return `<section class="${old?'old':''}"><header><h2>${c.title}</h2><b>${old?"0.25 · 淬锋":"0.26 · 掠影"}</b></header>
 <figure><a target="_blank"><img alt="${c.title}实机截图"></a></figure>
 <table>${rows.map(([a,b])=>"<tr><td>"+a+"</td><th>"+b+"</th></tr>").join("")}</table>
 <small>${c.id}　${c.audit.ticks} 刻 · 差异 ${c.audit.differences}</small></section>`;
 }).join('');
 const g=items[0].group;
 $('summary').innerHTML=['四路同时释放，间隔 44 刻，重复 6 轮。','同一命中时刻与施法位置，比较单次挥击。','观察曲线上挑、回旋扫过和逐渐消散的尾部。','两道反向斜弧错开 2 刻，命中判定保持独立。'][batch]+
 '　<a href="'+g+'/index.html">批次详情</a>　<a href="'+g+'/profile.zip">原始记录</a>';
 frame(reset?frames.findIndex(f=>f[0]===17):index);
}
$('prev').onclick=()=>frame(index-1);$('next').onclick=()=>frame(index+1);$('seek').oninput=e=>frame(+e.target.value);
$('zoom').onclick=()=>{$('zoom').setAttribute('aria-pressed',grid.classList.toggle('zoom'))};
document.onkeydown=e=>{if(e.target.tagName!=='INPUT'&&['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();frame(index+(e.key==='ArrowLeft'?-1:1))}};
render(true);
</script></html>"""

if __name__ == "__main__":
    main()
