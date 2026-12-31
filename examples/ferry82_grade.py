"""Verify and publish the two independent vanilla and shader colour trials on the common shot grid."""
import argparse
import json
from pathlib import Path
from hashlib import sha256
import inspect811 as atlas
from observer_iteration import next_trial
from observer_receipts import check, read

HOME=atlas.BASE/"dist/studies/ferry82"
LEDGER=atlas.BASE/"docs/grading-0820.json"


def analyze(root=HOME/"grade", dest=None):
    plans, results = atlas.measurement(root)
    plan=plans[0]
    settings=read(root/"source-query.json")
    query=settings["query"]
    trials=read(root/"candidates.json")
    item,=[x for x in trials["trials"] if x["name"]==settings["choice"]]
    check(plan["compiler"]=="0.82.0" and plan["id"]==query["id"] and query["scope"]=="light"
          and all(p["input_sha256"]==plan["input_sha256"] for p in plans)
          and [sha256((root/(k+".mcfx.json")).read_bytes()).hexdigest() for k in ("original","candidate")]==plan["input_sha256"]
          and plan["input_sha256"][1]==item["input_sha256"] and item["within_budget"] and item["lock_preserved"]
          and item["proposal"]==trials["recommended"] and settings["recommended"],
          "复测与 MCP 候选不符")
    original, candidate=[read(root/(k+".mcfx.json")) for k in ("original","candidate")]
    mark=lambda doc: next(x for x in doc["color_score"]["lighting"]["layers"] if x["id"]==query["style"])
    mark(original)["grade"]=mark(candidate)["grade"]
    check(original==candidate and original["color_score"]["lighting"]["unified"],"变更超出所选光区")
    status,_=next_trial(plans,results,{},0)
    check(sum(plan["packets"])==9138 and max(plan["packets"])==45 and
          len(plan["views"])==4 and len(plan["ticks"])==6 and
          plan["inspection"]["holdout"] in plan["ticks"], "需要原预算和独立抽检刻")
    record=dict(format="mcfx-unified-retest-v1",id=plan["id"],shots=plan["ticks"],views=plan["views"],
                holdout=status["holdout"],inspection=plan["inspection"],sampling=plan["sampling"],
                original=plan["input_sha256"][0],candidate=plan["input_sha256"][1],
                query=query,choice=settings["choice"],training_loss=status["training_loss"],
                recommended=None,corrected=[],packs=results[0]["packs"],
                holdout_losses=status["holdout_losses"],observations=status["observations"])
    cells={}
    if dest:
        dest.mkdir(exist_ok=True,parents=True)
    for (mode,_),p,obs in zip(atlas.MODES,plans,results,strict=True):
        check(obs["packs"]==record["packs"],"两次运行需要同一数据包")
        record[mode]={k:obs[k] for k in ("plan_sha256","profile","summary","frames","drops","unmeasured","guidance")}
        cells.update(atlas.extract(root,p,obs,mode,dest))
    return record,cells


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish",action="store_true")
    args=parser.parse_args()
    dest=HOME/"gallery/grade" if args.publish else None
    record,panels=analyze(dest=dest)
    if args.publish and not LEDGER.exists():
        LEDGER.write_text(json.dumps(record,ensure_ascii=False,indent=2,allow_nan=False)+"\n",encoding="utf8")
    check(read(LEDGER)==record,"实拍复算与存档不一致")
    if dest:
        atlas.publish(record,panels,dest,"光色联动 · 逐处复测")
    for mode,_ in atlas.MODES:
        print(mode,record[mode]["summary"],"drops",len(record[mode]["drops"]))
