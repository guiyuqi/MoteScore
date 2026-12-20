"""Build an offline contact sheet and re-audit the four Observer batches from the repository root."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

CASES = {
    "fire": {"txsteel": "素刃", "txember": "炎刃"},
    "ice": {"txfrost": "霜刃", "txstorm": "雷刃"},
    "stress": {"txfour": "四相交锋"},
    "bench": {"txbench": "静止校准", "txdrift": "定向校准"},
}
STUDY = Path("dist/studies/temper")


def require(ok, what):
    if not ok:
        raise ValueError(what)


def collect(tag, root, cli):
    out = STUDY / tag
    doc = json.loads((root / "summary.json").read_text(encoding="utf-8"))
    require(not doc["warnings"] and doc["plan"]["version"] == "1.21.8", tag)
    packs = doc["plan"]["packs"]
    require([p["id"] for p in packs] == list(CASES[tag]), tag)
    out.mkdir(parents=True, exist_ok=True)
    for file in ("summary.json", "plan.json", "index.html", "profile.zip"):
        shutil.copy2(root / file, out / file)
    for m in packs:
        k = m["id"]
        digest = hashlib.sha256(Path(f"dist/temper/{k}-1.21.8.zip").read_bytes()).hexdigest()
        require(digest == m["sha256"], k)
        obj = dict(title=CASES[tag][k], id=k, group=tag, views=[])
        if tag != "bench":
            raw = subprocess.check_output([cli, "skill", f"examples/temper/{k}.skill.json",
                                           "--profile", out / "profile.zip"])
            data = json.loads(raw)
            a = data["audit"]
            require(a["differences"] == 0 and a["runs"] == 4, k)
            obj.update(estimate=data["particles"], audit=a, casts=data["casts"],
                       tests=data["area_tests"], hits=data["area_hits"])
        for row in doc["rows"]:
            if row["id"] != k:
                continue
            key, view = row["key"], row["view"]
            require(key in ("A", "B") and view in ("detail", "front", "top"), k)
            entry = dict(view=view, exact=row["exact"], live=row.get("perf", {}), shots=[])
            for tick in doc["plan"]["shots"]:
                name = f"{k}-{view}-{tick:04d}.png"
                shutil.copy2(root / key / view / "exact" / f"{tick:04d}.png", out / name)
                entry["shots"].append([tick, f"{tag}/{name}"])
            obj["views"].append(entry)
        require(len(obj["views"]) == (1 if tag == "bench" else 2), k)
        yield obj


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli")
    for group in CASES:
        parser.add_argument(group, type=Path)
    args = parser.parse_args()
    cases = [c for group in CASES for c in collect(group, getattr(args, group), args.cli)]
    ages = json.loads(Path("data/preview-1.21.8.json").read_text(encoding="utf-8"))
    data = json.dumps(dict(cases=cases, ages=ages), ensure_ascii=False, separators=(",", ":"))
    (STUDY / "report.json").write_text(data, encoding="utf-8")
    (STUDY / "index.html").write_text(HTML.replace("/* DATA */", data.replace("<", "\\u003c")), encoding="utf-8")
    print(STUDY / "index.html")


HTML = r"""<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>淬锋 · 1.21.8 实机对照</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#0b111b;color:#ecf3fd;font:15px/1.6 "Microsoft YaHei",sans-serif}
main{margin:auto;padding:32px 3vw;max-width:1500px}header,nav,.row{display:flex;align-items:center;gap:8px;flex-wrap:wrap}header,.row{justify-content:space-between}
h1{margin:4px 0;font-size:32px;letter-spacing:.05em}em,a,b{font-style:normal;color:#6de6d1}small,p{color:#aab9ca}small{font-size:13px}button,select{background:#182536;border:1px solid #2d4256;color:#d5e2f1;border-radius:6px;font:inherit;padding:6px 15px;cursor:pointer}
button:hover,button:focus-visible{border-color:#6de6d1}button[aria-pressed=true]{background:#66dbc5;color:#081422;border-color:transparent}
nav{margin:18px 0}article{display:grid;grid-template-columns:minmax(0,1fr) 335px;gap:20px}aside,figure{margin:0;background:#111d2b;border-radius:11px;padding:16px;min-width:0}
img{width:100%;display:block;aspect-ratio:16/9;object-fit:contain;background:#080e17;border-radius:5px;margin:12px 0}
h2{margin:0;font-size:20px}p{margin:10px 0}input{flex:1;min-width:60px;accent-color:#6de6d1}table{width:100%;font:14px/1.9 ui-monospace,Consolas,monospace;border-collapse:collapse}
td,th{text-align:right;color:#dce7f5;border-bottom:1px solid #283848}td:first-child,th:first-child{text-align:left}th{font-weight:400;color:#97a9c1}small a{margin-right:12px}
strong{font:600 22px/1.4 ui-monospace,Consolas,monospace}#meters{display:grid;grid-template-columns:1fr 1fr;gap:12px;margin:16px 0}#meters small{display:block}
svg{background:#0c1420;margin-top:10px;width:100%}select{width:100%;margin:8px 0}footer{border-top:1px solid #233545;margin-top:18px;padding-top:12px}
@media(max-width:960px){article{grid-template-columns:1fr}main{padding:16px}button{padding:5px 9px}}
</style><main>
<header><div><em>MoteScore　/　Observer　/　Java 1.21.8</em><h1>淬锋 · 实机对照</h1></div><small id="summary"></small></header>
<nav id="cases"></nav>
<article><figure><div class="row"><h2 id="name"></h2><div id="views" class="row"></div></div>
<a id="full" target="_blank"><img id="shot" alt="原版客户端实机截图"></a>
<div class="row"><button id="prev">上一帧</button><input id="seek" type="range" min="0" aria-label="实机截图"><button id="next">下一帧</button><b id="tick"></b></div>
<p id="tips"></p><small>左右键切换已采集的刻。切换单人样式会保留相同机位和时刻。点击图片可查看原图。</small></figure>
<aside><h2 id="panel"></h2><div id="meters"></div><div id="chart"></div><p id="detail"></p><small id="links"></small></aside></article>
<footer><small>截图按游戏刻逐帧采集。帧耗时取单独的实时运行，只代表本次设备和场地。区域判定按施法者、目标、结果与刻号核对，存活数受游戏随机性影响。<a href="report.json">汇总数据</a></small></footer>
</main>
<script>
const data=/* DATA */,cases=data.cases,$=id=>document.getElementById(id);
let idx=4,cam=0,cursor=0,kind='minecraft:flame';
const sum=key=>cases.reduce((s,c)=>s+(c.audit?.[key]||0),0);
$('summary').textContent=sum('runs')+' 次演示回放　·　'+sum('ticks')+' 刻　·　'+sum('decisions')+' 条判定　·　'+sum('differences')+' 处差异';
function buttons(id,labels,index,click){
 $(id).replaceChildren(...labels.map((label,i)=>{
 let b=document.createElement('button');b.textContent=label;b.setAttribute('aria-pressed',i===index);b.onclick=()=>click(i);return b;}));
}
function frame(n){
 let frames=cases[idx].views[cam].shots;
 cursor=Math.max(0,Math.min(frames.length-1,n));let [t,url]=frames[cursor];
 $('seek').max=frames.length-1;$('seek').value=cursor;$('shot').src=url;$('full').href=url;
 $('tick').textContent=t+' t';$('prev').disabled=!cursor;$('next').disabled=cursor===frames.length-1;
}
function trace(){
 let a=data.ages[kind],q=['不透明','半透明','地形'][a.queue];
 let points=a.ages.map((s,i)=>(i*280/a.ages.length)+','+(98-92*s[0])).join(' ');
 $('line').innerHTML='<svg viewBox="0 0 280 100"><polygon fill="#224153" points="0,98 '+points+' 280,98"/><polyline points="'+points+' 280,98" fill="none" stroke="#75e6d1" stroke-width="2"/></svg>';
 $('detail').textContent=q+'队列 · 两组合计 '+a.sampled+' 个样本。曲线从出生刻至第 '+a.ages.length+' 刻，纵轴为存活比例。';
}
function show(i,c=0,t){
 idx=i;cam=c;let obj=cases[i],v=obj.views[c],x=v.exact,p=v.live,bench=obj.group==='bench';
 buttons('cases',cases.map(k=>k.title),i,j=>show(j,Math.min(cam,cases[j].views.length-1),cases[j].group==='bench'===bench?v.shots[cursor][0]:undefined));
 buttons('views',obj.views.map(k=>({top:'俯视',detail:'近景',front:'正面'})[k.view]),cam,j=>show(i,j,v.shots[cursor][0]));
 $('name').textContent=obj.title+'　/　'+obj.id;
 $('panel').textContent=bench?'首批样本 · 存活曲线':'整次排练 · 机位实测';
 frame(Math.max(0,v.shots.findIndex(s=>s[0]===(t??(bench?5:17)))));
 $('tips').textContent=bench?'每格只发一种粒子。第 4 刻同时发射，对照静止和沿 X 轴初速 0.1 格每刻的两组。':'第 12 刻起挥剑，第 15 刻判定，第 17 刻剑弧完成。紫色小点标出训练目标。';
 let meters=[['命令包',x.packets],['请求粒子',x.requested],['精确存活峰值',x.peak],['队列挤出',x.evictions]];
 if(!bench)meters.push(['实时存活峰值',p.livePeak],['帧耗时 P95',p.frameMs.p95.toFixed(2)+' ms']);
 $('meters').innerHTML=meters.map(([k,v])=>'<div><small>'+k+'</small><strong>'+v+'</strong></div>').join('');
 if(bench){
 $('chart').innerHTML='<select aria-label="校准类型" id="kind"></select><div id="line"></div>';for(let key in data.ages)$('kind').add(new Option(key,key));$('kind').value=kind;$('kind').onchange=e=>{kind=e.target.value;trace()};trace();
 }else{
 $('chart').innerHTML='<table><tr><th>粒子</th><th>命令</th><th>请求</th></tr>'+obj.estimate.types.map(k=>'<tr><td>'+k.id.slice(10)+'</td><td>'+k.commands+'</td><td>'+k.requested+'</td></tr>').join('')+'</table>';
 $('detail').textContent=obj.casts+' 次施法，'+obj.tests+' 次区域判定，'+obj.hits+' 次命中。'+obj.estimate.queues.filter(q=>q.upper).map(q=>q.name+'队列估计峰值 '+q.expected+'，实测 '+(x.layers[{'不透明':'PARTICLE_SHEET_OPAQUE','半透明':'PARTICLE_SHEET_TRANSLUCENT','地形':'TERRAIN_SHEET'}[q.name]]||0)).join('。')+'。';
 }
 $('links').innerHTML='<a href="'+obj.group+'/index.html">原始报告</a><a href="'+obj.group+'/profile.zip">下载采样包</a>';
}
$('seek').oninput=e=>frame(+e.target.value);$('prev').onclick=()=>frame(cursor-1);$('next').onclick=()=>frame(cursor+1);
document.onkeydown=e=>{if(!['INPUT','SELECT'].includes(e.target.tagName)&&['ArrowLeft','ArrowRight'].includes(e.key)){e.preventDefault();frame(cursor+(e.key==='ArrowLeft'?-1:1));}};
show(4);
</script></html>"""

if __name__ == "__main__":
    main()
