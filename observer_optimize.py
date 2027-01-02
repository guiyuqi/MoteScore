"""Optional stdio bridge for bounded Observer trials on a trusted workspace.

The compiler service remains read-only, even when capture is enabled. Only
the operator chooses the project and executable. Agent calls cannot pass
commands, filesystem locations, environment variables or arbitrary ZIPs.
"""
import argparse
import fcntl
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

import build_cache
from observer_receipts import (GROUPS, ROOT, STUDIES, VIEWS, archived, check,
                               cameras, check_projection, digest, evaluate, pack_meta, read,
                               retest_window, roll, study_pack, subset_metrics)

CACHE = ROOT.parent / ".research"
HOME = CACHE / "observer-optimization"
PROFILES = CACHE / "particle-preview-1.21.8/profiles"
COMPILER = build_cache.target_root(CACHE) / "particle-target/release/mcfx"
MAX = 8 * 1024 * 1024
JOB = r"[a-f0-9]{24}"


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode()


def save(path, obj):
    data = encode(obj)
    temp = path.with_suffix(".tmp")
    temp.write_bytes(data)
    temp.replace(path)
    return digest(data)


def locate(project, job):
    check(isinstance(job, str) and re.fullmatch(JOB, job), "无效任务编号")
    folder = HOME / digest(os.fsencode(project))[:24] / job
    check(folder.resolve() == folder, "任务路径不允许链接")
    return folder


def compile_packs(compiler, root, plan):
    check_projection(plan["lines"], cameras(plan))
    paths, items = [], []
    save(root / "budget.json", plan["policy"])
    for key, text, item in zip("ABC", plan["texts"], plan["items"], strict=True):
        check(digest(text.encode()) == item["input_sha256"] and item["key"] == key, "输入修订不同")
        with TemporaryDirectory(dir=root) as tmp:
            source, pack = Path(tmp) / "input.mcfx.json", Path(tmp) / "pack"
            source.write_bytes(text.encode())
            subprocess.run([compiler, "build", source, "--namespace", "fxtrial" + key.lower(),
                            "--budget", root / "budget.json", "--out", pack], check=True, timeout=180)
            path = root / (key + ".zip")
            with ZipFile(path, "x") as z:
                for p in sorted(pack.rglob("*")):
                    if p.is_file():
                        z.writestr(ZipInfo(p.relative_to(pack).as_posix()), p.read_bytes(), ZIP_DEFLATED)
        paths.append(path)
        counts = plan["packets"][len(items)]
        check(digest(encode(counts)) == item["packet_sha256"], "逐刻预算已变化")
        items.append(pack_meta(path, dict(item, packets=counts), plan))
    return paths, items


def completed(root, state):
    check(state["phase"] == "complete", "任务尚无完整回执")
    data = (root / "result.json").read_bytes()
    check(digest(data) == state["result_sha256"], "回执摘要不同")
    result = json.loads(data)
    check(result["plan_sha256"] == state["plan_sha256"], "计划摘要不同")
    return result


def retest_plan(project, args):
    """Only repeat a previously observed camera + frame, with the original local packs."""
    source = {k: args[k] for k in ("study", "job") if k in args}
    check(len(source) == 1 and set(args) - source.keys() in (set(), {"view", "tick"}),
          "请选择一份档案或任务，可同时指定机位和中心刻")
    if "study" in source:
        check(source["study"] in STUDIES, "未知档案")
        ref = {}
        result = archived(source["study"], reference=ref)
    else:
        root = locate(project, source["job"])
        state = read(root / "status.json")
        result = completed(root, state)
        check(state.get("reference_sha256"), "旧任务缺少同刻原始测量，需重新建立计划")
        raw = (root / "reference.json").read_bytes()
        check(digest(raw) == state["reference_sha256"], "原始测量摘要不同")
        ref = json.loads(raw)
    if "view" in args:
        view, tick = args["view"], args["tick"]
        check(view in result["views"], "原记录无此机位")
    else:
        check(result["retests"], "没有明显退步，请同时指定原记录中的机位和中心刻")
        first = result["retests"][0]
        view, tick = first["view"], first["tick"]
    window = retest_window(result["segments"], tick)
    shots = sorted(window["slow"] + window["fast"])
    lines = {str(t): ref["lines"][str(t)] for t in shots}
    items = [{k: v for k, v in item.items() if k != "proposal"} for item in result["inputs"]]
    scope = dict(window, views=[view], emitters=result["emitters"])
    previous = subset_metrics(scope, items, ref["frames"])
    retest = dict(source=source, tick=tick, previous=previous, prior_alerts=len(result["alerts"]))
    plan = dict(scope, compiler=ref["compiler"], duration=ref["duration"], policy=ref["policy"],
                max_loss_px=result["max_loss_px"], revision=None, evidence="retest_plan",
                settings=ref["settings"], deployment=ref["deployment"],
                passes=18, rotations=["ABC", "BCA", "CAB"], items=items,
                reference_sha256=digest(encode(lines)), schedule_sha256=digest(encode(ref["packets"])),
                retest=retest)
    plan["plan_sha256"] = digest(encode(plan))
    return dict(plan, lines=lines, packets=ref["packets"])


def staged_packs(root, plan):
    """Copy only the bytes bound to the approved receipt. No path arguments from MCP."""
    source = plan["retest"]["source"]
    if "job" in source:
        check(re.fullmatch(JOB, source["job"]), "任务编号无效")
    check_projection(plan["lines"], cameras(plan))
    paths, items = [], []
    for slot, item, counts in zip("ABC", plan["items"], plan["packets"], strict=True):
        if "study" in source:
            original = study_pack(source["study"], slot)
        else:
            original = root.parent / source["job"] / (slot + ".zip")
        check(original.resolve() == original, "复测包路径不允许链接")
        raw = original.read_bytes()
        check(digest(raw) == item["sha256"], "原始实测包已变化，取消复测")
        path = root / (slot + ".zip")
        with path.open("xb") as handle:
            handle.write(raw)
        paths.append(path)
        items.append(pack_meta(path, dict(item, packets=counts), dict(plan, id=item["id"])))
    return paths, items


def capture_folder(log):
    directories = [Path(row.removeprefix("输出目录 ")) for row in log.read_text().splitlines()
                   if row.startswith("输出目录 ")]
    if not directories:
        return None
    check(len(directories) == 1 and directories[0].resolve().parent == PROFILES
          and re.fullmatch(r"[0-9]{8}-[0-9]{6}-[0-9]{6}", directories[0].name), "未知采集目录")
    return directories[0].resolve()


def progress(root, state):
    """Inspect the committed pass count without touching the lab or restarting work."""
    if state["phase"] in ("complete", "failed"):
        return state
    capturing = state["phase"] == "capturing"
    with (HOME / "capture.lock").open("rb") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_SH | fcntl.LOCK_NB)
        except BlockingIOError:
            active = lock.read().decode() == root.name
        else:
            active = False
    if not active:
        latest = read(root / "status.json")
        if latest["phase"] in ("complete", "failed"):
            return latest
        state.update(phase="interrupted", error="后台任务已中止，请检查采集日志与预览服恢复状态")
    if capturing and state.get("group") in (*GROUPS, "grade", "event"):
        log = root / (state["group"] + ".log")
        folder = capture_folder(log) if log.is_file() else None
        if folder and (folder / "checkpoint.json").is_file():
            state["archives"][state["group"]] = folder.name
            state["completed"] += len(read(folder / "checkpoint.json")["passes"])
    return state


def profile(root, group, paths, ticks, views, deployment, renderer=None):
    env = dict(os.environ, MCFX_PREVIEW="1", MCFX_SHADER="", PYTHONDONTWRITEBYTECODE="1")
    if renderer is not None:
        check(renderer in ("vanilla","complementary"), "未知调色呈现模式")
        env["MCFX_SHADER"] = "complementary" if renderer == "complementary" else ""
    tool = [sys.executable, "-B", ROOT.parent / "mc.py", "server", "lab"]
    args = [*tool, "profile", paths[0], paths[2], "--middle", paths[1],
            "--views", ",".join(views), "--deployment", deployment, "--lighting", "studio",
            "--aim", "3.15", "--ticks", ",".join(map(str, ticks)), "--tail", "80",
            "--runs", "0" if renderer else "1", "--compact", "--timing", "--quiet-builds", "--avoid-save"]
    # Let the lab's existing lock, checkpoint and rollback logic finish. Killing
    # a live profile on an RPC timeout could leave a temporary pack deployed.
    log = root / (group + ".log")
    with log.open("xb") as output:
        subprocess.run(args, check=True, env=env, stderr=output)
    folder = capture_folder(log)
    check(folder is not None, "采集未输出批次编号")
    result = subprocess.run([*tool, "profile-status", folder], check=True, env=env, stdout=subprocess.PIPE)
    status = json.loads(result.stdout)
    check(status["verified"] == (3 if renderer else 6) * len(views) and not status["pending"] and status["needsRollback"] is False,
          "采集未通过检查或未恢复原部署")
    return folder


def worker(root, compiler, request_sha):
    status = root / "status.json"
    snapshot = root / "snapshot.json"
    state = read(status)

    def update(phase, **fields):
        state.update(phase=phase, **fields)
        save(status, state)

    try:
        data = snapshot.read_bytes()
        check(digest(data) == request_sha, "采集请求已发生变更")
        plan = json.loads(data)
        snapshot.unlink()
        update("building")
        if plan.get("evidence") in ("grade_retest_plan", "event_retest_plan"):
            if plan["evidence"] == "event_retest_plan":
                from observer_event import run
            else:
                from observer_grade import run
            result = run(root, compiler, plan, update, profile)
            update("complete", result_sha256=save(root / "result.json",result))
            return
        views = cameras(plan)
        deployment = plan.get("deployment", "reload")
        check(deployment in ("auto", "reload"), "未知部署方式")
        if "retest" in plan:
            paths, items = staged_packs(root, plan)
        else:
            paths, items = compile_packs(compiler, root, plan)
        folders, ticks = {}, sorted([1, *plan["slow"], *plan["fast"]])
        for i, group in enumerate(GROUPS):
            update("capturing", group=group, completed=6*len(views)*i)
            folders[group] = profile(root, group, roll(paths, i), ticks, views, deployment)
            state["archives"][group] = folders[group].name
        update("measuring", completed=18*len(views))
        reference = {}
        result = evaluate(plan, items, folders, reference=reference)
        result.update(plan_sha256=plan["plan_sha256"], revision=plan["revision"], policy=plan["policy"])
        update("complete", result_sha256=save(root / "result.json", result),
               reference_sha256=save(root / "reference.json", reference))
    except Exception as exc:
        update("failed", error=f"{type(exc).__name__}: {exc}"[:480])
        raise


def enqueue(project, compiler, plan):
    exact = plan.get("evidence") in ("grade_retest_plan", "event_retest_plan")
    if exact:
        if plan["evidence"] == "event_retest_plan":
            from observer_event import verify
        else:
            from observer_grade import verify
        verify(plan)
    root = locate(project, secrets.token_hex(12))
    HOME.mkdir(exist_ok=True)
    with (HOME / "capture.lock").open("a+b") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise ValueError("已有实机任务运行，稍后重试") from None
        root.mkdir(parents=True)
        lock.truncate(0)
        lock.write(root.name.encode())
        lock.flush()
        status = dict(job=root.name, phase="queued", completed=0, passes=plan["passes"] if exact else 18*len(cameras(plan)), archives={},
                      plan_sha256=plan["plan_sha256"])
        save(root / "status.json", status)
        sha = save(root / "snapshot.json", plan)
        with (root / "worker.log").open("xb") as log:
            try:
                subprocess.Popen([sys.executable, "-B", Path(__file__).resolve(),
                                  "--project", project, "--compiler", compiler,
                                  "--allow-capture", "--worker", root.name, sha],
                                 cwd=ROOT, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                                 pass_fds=(lock.fileno(),), start_new_session=True)
            except OSError:
                (root / "snapshot.json").unlink()
                save(root / "status.json", dict(status, phase="failed", error="后台任务未启动"))
                raise
    return status


def tools(capture):
    job = dict(type="string", pattern="^" + JOB + "$")
    study = dict(type="string", enum=list(STUDIES))

    def tool(name, text, properties, write=False, **extra):
        return dict(name=name, description=text,
                    inputSchema=dict(type="object", properties=properties, additionalProperties=False, **extra),
                    annotations=dict(readOnlyHint=not write, destructiveHint=False, openWorldHint=False))
    yield tool("observer_status", "Read one job status. Check at most once per minute.",
               dict(job=job), required=["job"])
    yield tool("observer_compare", "Compare original Observer receipts. Pass one study, completed job or a matched pair of vanilla and shader sequence jobs. "
               "Use recommended, not visual_order, for decisions. A null result means keep the baseline.",
               dict(study=study, job=job, jobs=dict(type="array", items=job, minItems=2, maxItems=2, uniqueItems=True)),
               oneOf=[dict(required=[name]) for name in ("study", "job", "jobs")])
    yield tool("observer_retest", "Plan a local 18-pass replay of a verified study or job. "
               "Use the highest-priority observed loss or specify both view and tick. No capture.",
               dict(study=study, job=job, view=dict(type="string", enum=list(VIEWS)),
                    tick=dict(type="integer", minimum=2, maximum=599)),
               oneOf=[dict(required=["study"]), dict(required=["job"])],
               dependencies={"view": ["tick"], "tick": ["view"]})
    yield tool("observer_layer_retest", "Reopen a matched original and shader event sequence. Plan a 3-tick neighbourhood around an uncertain or regressed contact in one view. Requires the original live proposal and a separate capture approval.",
        dict(jobs=dict(type="array", items=job, minItems=2, maxItems=2, uniqueItems=True),
             renderer=dict(type="string", enum=["vanilla","complementary"]),
             proposal=dict(type="string"), view=dict(type="string", enum=list(VIEWS)),
             key=dict(type="string"), offset=dict(type="integer", minimum=0, maximum=599)),
             required=["jobs","proposal","renderer"])
    yield tool("observer_iterate","Recheck one completed light-grade job or a matched vanilla / shader pair. Build a narrowed grade and a new plan only if local losses remain within the iteration limits. Each capture needs separate approval. Never writes a project.",
        dict(jobs=dict(type="array", items=job, minItems=1, maxItems=2, uniqueItems=True),
            renderer=dict(type="string", enum=["vanilla","complementary"]),
            strategy=dict(type="string", enum=["vanilla","balanced","contour","atmosphere","conservative"],
                          description="Optional first-round grading policy. balanced requires both actual renderers. Follow-ups retain the original policy and independent checks."),
            max_rounds=dict(type="integer", minimum=1, maximum=4),
            seconds=dict(type="integer", minimum=30, maximum=7200)),required=["jobs"])
    if capture:
        yield tool("observer_enqueue", "After explicit user approval of the latest observer_plan, observer_retest, appearance_retest or ride_retest, "
                   "launch the specified local trial in the preview lab. Colour and event retests use three exact passes per view and require the selected renderer already running. "
                   "Temporarily deploys packs. Never writes project sources.",
                   dict(plan_sha256=dict(type="string", pattern="^[a-f0-9]{64}$"),
                        approve=dict(type="boolean", const=True)), True, required=["plan_sha256", "approve"])


class Bridge:
    def __init__(self, process, args):
        self.process = process
        self.args = args
        self.last = None
        self.submitted = {}
        self.extra = {t["name"]: t for t in tools(args.allow_capture)}
        self.ready = self.initialized = False

    def relay(self, message):
        data = encode(message) + b"\n"
        check(len(data) <= MAX, "MCP 请求超过 8 MiB")
        self.process.stdin.write(data)
        self.process.stdin.flush()
        if "id" not in message:
            return None
        line = self.process.stdout.readline()
        if not line:
            raise EOFError("mcfx mcp closed")
        return json.loads(line)

    def call(self, name, args):
        reply = self.relay(dict(jsonrpc="2.0", id="observer-internal", method="tools/call",
                                params=dict(name=name, arguments=args)))
        result = reply["result"]
        check(not result["isError"], result["content"][0]["text"])
        return result["structuredContent"]

    def check_source(self, result):
        """Keep verified receipts readable if the artist has since edited or removed the source."""
        if result["revision"] is None:
            return
        effect = result["id"] if result.get("evidence") in ("observer_grade_exact", "observer_event_exact") else result["inputs"][0]["id"]
        try:
            current = self.call("selection_read", {"id": effect, "emitters": result["emitters"]})
        except ValueError:
            result.update(recommended=None, obsolete=True, guidance="source_unavailable")
            return
        if current["revision"] != result["revision"] or current["policy"] != result["policy"]:
            result.update(recommended=None, obsolete=True, guidance="source_changed")

    def local(self, name, args):
        check(isinstance(args, dict), "需要对象参数")
        if name == "observer_layer_retest":
            from observer_layers import retest
            self.last = None
            response, request = retest(self, args)
            if request:
                self.last = response["plan_sha256"], request, "ride_retest"
            return response
        if name == "observer_iterate":
            from observer_iteration import iterate
            return iterate(self, args, locate, encode)
        if name == "observer_retest":
            plan = retest_plan(self.args.project, args)
            self.last = plan["plan_sha256"], dict(args)
            return {k: v for k, v in plan.items() if k not in ("lines", "packets")}
        if name == "observer_enqueue":
            check(self.args.allow_capture and set(args) == {"plan_sha256", "approve"} and
                  args["approve"] is True and self.last and args["plan_sha256"] == self.last[0],
                  "需启用采集并明确批准当前计划")
            previous = self.last[1]
            if len(self.last) == 3 and self.last[2] == "ride_retest":
                plan = self.call("ride_retest", dict(previous, include_inputs=True))
            elif "proposal" in previous:
                plan = self.call("appearance_retest", dict(previous, include_inputs=True))
                if len(self.last) == 3:
                    from observer_iteration import attach
                    attach(plan, self.last[2], encode)
            elif "study" in previous or "job" in previous:
                plan = retest_plan(self.args.project, previous)
            else:
                plan = self.call("observer_plan", dict(previous, include_inputs=True))
            check(plan["plan_sha256"] == args["plan_sha256"], "计划已变更，请重新预览")
            status = enqueue(self.args.project, self.args.compiler, plan)
            if "proposals" in plan:
                self.submitted[status["job"]] = plan["proposals"]
            self.last = None
            return status
        if name == "observer_compare" and set(args) == {"jobs"}:
            from observer_event import compare_sequence
            jobs = args["jobs"]
            check(type(jobs) is list and len(jobs) == 2 and jobs[0] != jobs[1]
                  and all(isinstance(k, str) and re.fullmatch(JOB, k) for k in jobs),
                  "请提供两个不同的事件序列复测编号")
            return compare_sequence([self.local(name, {"job": k}) for k in jobs])
        if name == "observer_compare" and set(args) == {"study"}:
            check(args["study"] in STUDIES, "未知档案")
            return archived(args["study"])
        check(set(args) == {"job"}, "只能选择一项实机档案或指定一个任务编号")
        root = locate(self.args.project, args["job"])
        state = read(root / "status.json")
        if name == "observer_status":
            return progress(root, state)
        result = completed(root, state)
        if result.get("evidence") in ("observer_grade_exact", "observer_event_exact"):
            if result["evidence"] == "observer_event_exact":
                from observer_event import recheck
            else:
                from observer_grade import recheck
            result = recheck(root, state, result, PROFILES)
            self.check_source(result)
            return result
        self.check_source(result)
        runs = result.pop("runs")
        tokens = self.submitted.get(args["job"])
        if tokens and result.get("scope") != "local" and not result.get("obsolete"):
            try:
                for item, proposal in zip(result["inputs"][1:], tokens, strict=True):
                    with ZipFile(root / (item["key"] + ".zip")) as z:
                        manifest = json.loads(z.read("mcfx-manifest.json"))
                    pack = dict(id=item["id"], sha256=item["sha256"], duration=manifest["duration_ticks"],
                                loop=False, costs=item["near"])
                    receipts = [dict(group=r["group"], test="profile", view=r["view"], trial=1,
                                     id=item["id"], sha256=item["sha256"], packets=item["near"]["particle_commands"],
                                     stalls=r["receive_ticks"], clientIncidents=r["frame_ticks"],
                                     maxFrame=r["max_frame_ms"], intervalMs=r["max_interval_ms"])
                                for r in runs if r["id"] == item["key"]]
                    self.call("observer_review", dict(proposal=proposal, manifest=manifest, pack=pack, runs=receipts))
                    item["proposal"] = proposal
            except ValueError:
                result["session_expired"] = True
        return result

    def dispatch(self, message):
        method, params = message.get("method"), message.get("params") or {}
        check(isinstance(method, str) and message.get("jsonrpc") == "2.0", "Invalid request")
        name = params.get("name") if method == "tools/call" else None
        args = params.get("arguments", {})
        if (self.ready and name in self.extra and message.get("jsonrpc") == "2.0" and
                type(message.get("id")) in (int, str)):
            try:
                output = self.local(name, args)
                result = dict(isError=False, structuredContent=output,
                              content=[dict(type="text", text=encode(output).decode())])
            except Exception as exc:
                result = dict(isError=True, content=[dict(type="text", text=str(exc)[:512])])
            return dict(jsonrpc="2.0", id=message["id"], result=result)
        if method == "notifications/initialized" and self.initialized and "id" not in message:
            self.ready = True
        reply = self.relay(message)
        if reply and "result" in reply:
            result = reply["result"]
            if method == "initialize":
                self.initialized = True
                result["instructions"] += (" Preview observer_plan, observer_retest, appearance_retest or ride_retest first. "
                                           "Only enqueue the current plan with explicit approval. No automatic saving.")
            if method == "tools/list":
                result["tools"].extend(self.extra.values())
            if name == "ride_retest" and not result["isError"]:
                plan = result["structuredContent"]
                self.last = plan["plan_sha256"], dict(args), "ride_retest"
            if name == "appearance_retest" and not result["isError"]:
                plan = result["structuredContent"]
                self.last = plan["plan_sha256"], dict(args)
            if name == "observer_plan" and not result["isError"]:
                plan = result["structuredContent"]
                self.last = plan["plan_sha256"], dict(args, proposals=plan["proposals"])
        return reply


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--compiler", type=Path, default=COMPILER)
    parser.add_argument("--allow-capture", action="store_true")
    parser.add_argument("--worker", nargs=2, help=argparse.SUPPRESS)
    args = parser.parse_args()
    os.umask(0o077)
    args.project, args.compiler = args.project.resolve(), args.compiler.resolve()
    if args.worker:
        check(args.allow_capture, "未授权采集")
        worker(locate(args.project, args.worker[0]), args.compiler, args.worker[1])
        return
    with subprocess.Popen([args.compiler, "mcp", "--project", args.project],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as engine:
        bridge = Bridge(engine, args)
        while data := sys.stdin.buffer.readline(MAX + 1):
            try:
                if len(data) > MAX:
                    while not data.endswith(b"\n") and data:
                        data = sys.stdin.buffer.readline(MAX)
                    raise ValueError("Request exceeds 8 MiB")
                reply = bridge.dispatch(json.loads(data))
            except (AttributeError, TypeError, ValueError, RecursionError):
                reply = dict(jsonrpc="2.0", id=None, error=dict(code=-32600, message="Invalid request"))
            if reply is not None:
                sys.stdout.buffer.write(encode(reply) + b"\n")
                sys.stdout.buffer.flush()


if __name__ == "__main__":
    main()
