"""One approved measurement per step. Neither proposal creation nor replay writes a project."""
import json
import time

from observer_receipts import ROOT, check, digest, read


def adjustment(plan):
    if "adjustment" in plan:
        return plan["adjustment"]
    # The previous compiler predates plan.adjustment. Never guess an edit
    # from the project ID: both source strings and captured packs must agree.
    record = read(ROOT / "docs/grading-0810.json")
    check(plan["input_sha256"] == [record["original"], record["candidate"]],
          "需要有光区调整记录的调色计划")
    ev = record["evaluation"]
    q = ev["query"]
    delta, = [v["delta"] for v in ev["variants"] if v["name"] == ev["recommended"]]
    return dict(style=q["style"], background=q["background"], guard=q["guard"],
                span=q["span"], tolerance=ev["tolerance"], delta=delta, round=1, protected=None)


def next_trial(plans, results, args, now):
    """Merge aligned observations. Holdouts can stop a run but cannot become training points."""
    ref = plans[0]
    old = ref.get("cycle", {})
    edit = adjustment(ref)
    step = edit["round"]
    check(len({p["renderer"] for p in plans}) == len(plans) == len(results), "渲染条件须各不相同")
    for p, r in zip(plans, results, strict=True):
        check(p["revision"] and not r.get("obsolete") and r["revision"] == p["revision"]
              and r["input_sha256"] == p["input_sha256"] and r["plan_sha256"] == p["plan_sha256"]
              and r["renderer"] == p["renderer"] and r["evidence"] == "observer_grade_exact",
              "需源工程未变的已保存光区试色实拍")
        check(all(ref.get(k) == p.get(k) for k in ("input_sha256", "views", "ticks", "revision", "id",
              "emitters", "policy", "packets", "inspection")) and adjustment(p) == edit
              and {k:v for k,v in old.items() if k!="started"} == {k:v for k,v in p.get("cycle",{}).items() if k!="started"},
              "迭代的原稿、候选、机位、时间或预算不一致")
    def limit(key, default, low, high):
        v = args.get(key, old.get(key, default))
        check(type(v) is int and low <= v <= high, "迭代预算无效")
        return min(v, old.get(key, v))

    max_rounds = limit("max_rounds", 3, 1, 4)
    seconds = limit("seconds", 1800, 30, 7200)
    started = min(p.get("cycle", {}).get("started", now) for p in plans)
    holdout = old.get("holdout", ref.get("inspection", {}).get("holdout"))
    changed = ref["input_sha256"][1]
    history = [*old.get("seen", []), changed]
    check(len(history) == step and len(history) == len(set(history)), "迭代历史不完整或候选重复")
    losses = [dict(d, renderer=r["renderer"]) for r in results for d in r["drops"]]
    train = sorted({v["tick"] for v in losses if v["tick"] != holdout})
    value = sum(x["delta"] * -1 - x["spread"] for x in losses if x["tick"] != holdout)
    held = [x for x in losses if x["tick"] == holdout]
    renderers = sorted(p["renderer"] for p in plans)
    check(old.get("renderers", renderers) == renderers, "后续轮次须复测相同的渲染组合")
    status = dict(evidence="observer_grade_iteration", id=ref["id"], round=step,
                  recommended=None, revision=ref["revision"], reports=[r["profile"] for r in results],
                  observations=losses, training_loss=value, holdout=holdout, holdout_losses=held,
                  unmeasured=sum(r["unmeasured"] for r in results))
    # Never turn a missing view into an improvement.
    supported = sorted([r["renderer"], f["view"], f["tick"]] for r in results
                       for f in r["frames"] if f["pixels"] >= 32)
    if not supported or any(not r["summary"] for r in results):
        stop = "no_support"
    elif "supported" in old and not all(k in supported for k in old["supported"]):
        stop = "coverage_lost"
    elif now < started or now >= started + seconds:
        stop = "time_limit"
    elif not train:
        stop = "holdout_loss" if held else "manual_review"
    elif step >= max_rounds:
        stop = "round_limit"
    elif "loss" in old and value >= old["loss"] - 1e-8:
        stop = "no_progress"
    else:
        stop = None
    if stop:
        return dict(status, stop=stop), None
    # Preserve previous shields when a different view starts to regress.
    protected = sorted(set(train) | set(edit.get("protected") or ()))
    check(holdout not in protected and len(protected) <= 12, "抽检时刻须独立于校正时刻")
    cycle = dict(started=started, seconds=seconds, max_rounds=max_rounds, holdout=holdout,
                 seen=history, supported=supported, renderers=renderers, loss=value,
                 parents=sorted(p["plan_sha256"] for p in plans))
    request = dict(id=ref["id"], revision=ref["revision"], mode="color", scope="light",
                   **{k: edit[k] for k in ("style", "background", "guard", "span", "tolerance")},
                   repair=dict(ticks=protected, delta=edit["delta"], round=step + 1))
    return dict(status, correction_ticks=protected), (request, cycle)


def attach(plan, cycle, encode):
    """Bind stop conditions, held-out data and parent receipts to approval."""
    check(time.time() < cycle["started"] + cycle["seconds"], "迭代时间已到，未启动采集")
    plan["cycle"] = cycle
    plan["plan_sha256"] = digest(encode([plan["plan_sha256"], cycle]))
    return plan


def iterate(server, args, locate, encode):
    server.last = None
    jobs = args.get("jobs")
    check(set(args) <= {"jobs", "renderer", "max_rounds", "seconds"} and isinstance(jobs, list)
          and 1 <= len(jobs) <= 2 and all(isinstance(j, str) for j in jobs)
          and len(jobs) == len(set(jobs)), "请选择一至两个已完成的试色任务")
    # Read through the normal archive verifier. Do not trust a caller's
    # metrics, a cache of previous results or an unchecked local plan.
    plans, rows = [], []
    for job in jobs:
        root = locate(server.args.project, job)
        row = server.local("observer_compare", {"job": job})
        check(row.get("evidence") == "observer_grade_exact", "需要调色任务")
        data = (root / "plan.json").read_bytes()
        check(digest(data) == read(root / "status.json")["saved_plan_sha256"], "调色计划已变更")
        plans.append(json.loads(data))
        rows.append(row)
    target = args.get("renderer", plans[0]["renderer"])
    check(target in {p["renderer"] for p in plans}, "新一轮只能复测已有渲染条件")
    status, follow = next_trial(plans, rows, args, int(time.time()))
    if not follow:
        return status
    request, cycle = follow
    report = server.call("appearance_compare", request)
    status.update(variants=[{k: v.get(k) for k in ("name", "rank_change", "blocked", "error", "sampling")}
                            for v in report["trials"]])
    if not report["recommended"]:
        return dict(status, stop="no_safe_candidate")
    token = report["recommended"]
    choice, = [r for r in report["trials"] if r.get("proposal") == token]
    if choice["input_sha256"] in cycle["seen"]:
        return dict(status, stop="duplicate")
    server.call("appearance_preview", dict(proposal=token))
    params = dict(proposal=token, views=plans[0]["views"], ticks=plans[0]["ticks"], renderer=target)
    if time.time() >= cycle["started"] + cycle["seconds"]:
        return dict(status, stop="time_limit")
    plan = server.call("appearance_retest", params)
    check(plan["input_sha256"][0] == plans[0]["input_sha256"][0]
          and plan["revision"] == plans[0]["revision"] and plan["packets"] == plans[0]["packets"]
          and plan["policy"] == plans[0]["policy"], "本轮原稿或预算已改变")
    attach(plan, cycle, encode)
    server.last = plan["plan_sha256"], params, cycle
    return dict(status, stop=None, next_plan=plan, choice=choice["name"], proposal=token,
                guidance="review_then_approve_capture", project_written=False)
