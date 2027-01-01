"""Tick-fenced particle inspection on the dedicated 1.21.8 client."""
from collections import Counter
from contextlib import contextmanager
import datetime
import http.client
import io
import os
import json
from pathlib import Path
import re
import secrets
import shutil
import sys
import tempfile
import time
import zipfile

from PIL import Image
import batch
import clocktrace
import checkpoint
import client
import lab
import memory_guard
import review
import residency
import shaders


def request(path, body=None):
    conn = http.client.HTTPConnection("127.0.0.1", 38272, timeout=12)
    try:
        conn.request("GET" if body is None else "POST", "/" + path,
                     None if body is None else json.dumps(body),
                     {"Authorization": "Bearer " + (client.credentials() / "mcfx-observer.token").read_text().strip()})
        response = conn.getresponse()
        data = response.read()
        if response.status != 200:
            raise RuntimeError(f"Observer {path} HTTP {response.status}，检查窗口、版本和专用令牌")
        return data if path.startswith("frame/") else json.loads(data)
    except (ConnectionRefusedError, FileNotFoundError) as exc:
        raise RuntimeError("MCFX Observer 未启动，请关闭旧的专用客户端后重试 profile") from exc
    finally:
        conn.close()


def duration(path, info):
    if info["loop"]:
        raise ValueError("profile 需要非循环场景")
    if info["duration"]:
        return info["duration"]
    # Bundles store the duration in the generated scene tick, outside the manifest.
    name = "data/" + info["function"].replace(":", "/function/").removesuffix("spawn") + "tick.mcfunction"
    with zipfile.ZipFile(path) as z:
        script = z.read(name).decode()
    match = re.search(r"^execute if score @s " + re.escape(info["score"]) +
                      r"\.t matches (\d+)\.\. run function .+/cleanup$", script, re.M)
    if not match:
        raise ValueError("无法确认场景结束 Tick，请使用非循环独立 ZIP")
    return int(match[1])


def validate(plan, data):
    ticks = list(range(plan["length"]))
    if data["plan"] != plan or [f["tick"] for f in data["fences"]] != ticks:
        raise ValueError("采样任务或服务端 Tick 不连续")
    if plan["mode"] == "exact":
        if [s["tick"] for s in data["samples"]] != ticks:
            raise ValueError("精确回放丢失或重复 Tick")
        if any(s["pending"] or sum(s["layers"].values()) != s["alive"] for s in data["samples"]):
            raise ValueError("粒子队列统计不一致")
    elif not data["frames"] or not data["samples"]:
        raise ValueError("性能采样窗口过短")


def area_trace(score, info, result):
    # The pack records real per-target outcomes in pages far below the RCON
    # response limit. Preserve multiplicity, ignore entity iteration order.
    count = result["ztests"]
    if (sum(result[k] for k in ("zhit", "zout", "zheight", "zrepeat")) != count
            or result["ztrim"] != max(0, count - 4096) or result["zcall"]):
        raise RuntimeError("区域计数不一致或排练调用了外部函数")
    actual = []
    for start in range(0, min(4096, count), 128):
        reply = lab.command(f"data get storage {score}:debug pages.p{start//128}")
        row = re.search(r"\[([0-9, ]+)\]\s*$", reply)
        if not row:
            raise RuntimeError("缺少区域实测明细")
        page = [int(v) for v in row[1].split(",")]
        if len(page) != min(128, count-start) or any(v >= 2300*49152 for v in page):
            raise RuntimeError("实测判定页越界或残缺")
        actual.extend(page)
    if not result["ztrim"] and [sum(v%4 == i for v in actual) for i in range(4)] != [
            result[k] for k in ("zout", "zheight", "zrepeat", "zhit")]:
        raise RuntimeError("实测判定明细和计分板不一致")
    result["decisions"] = sorted(actual)
    expected, measured = Counter(info["predicted"]), Counter(actual)
    result["missing"] = sum((expected-measured).values())
    result["extra"] = sum((measured-expected).values())
    result["consistent"] = not (result["missing"] or result["extra"] or result["ztrim"])


def battle_stats(info, samples):
    result = _battle_stats(info, samples)
    if info.get("trial"):
        lab.observer_accord.measure_trial(info, result, lab.command)
    return result


def _battle_stats(info, samples):
    score = info["score"]
    if not re.fullmatch(r"[a-z0-9_]{1,9}", score):
        raise ValueError("无效的战斗计分板")
    result = dict(info["battle"], mspt=samples)
    if info.get("melee"):
        return lab.observer_accord.measure_melee(info, result, lab.command)
    if "accord" in info:
        return lab.observer_accord.measure(info, result, lab.command, area_trace)
    fields = ("starts", "done", "max", "peak", "maxreq", "total", "events", "q0", "q1", "q2", "q3", "q4")
    if result.get("guard"):
        fields += ("need", "shown", "miss", "culled")
    if result.get("flight"):
        fields += ("hits", "walls", "expired", "lost", "probes", "blocktest", "candidates", "dropped",
                   "work", "peakops", "scans", "objects")
    if result.get("skill"):
        fields += ("shots", "arrived", "canceled", "zones", "hooks", "cut", "signals")
    if result.get("areas"):
        fields += ("ztests", "zhit", "zout", "zheight", "zrepeat", "zcall", "ztrim")
    if result.get("chain"):
        fields += ("children", "ended", "blocked", "skipped", "chpeak", "born", "impacts", "chlost")
    if result.get("anchors"):
        fields += ("locked", "hits", "checks", "dodged", "tracking", "lost")
    for name in fields:
        reply = lab.command(f"scoreboard players get #{name} {score}.b")
        value = re.search(r" has ([0-9]+) ", reply)
        if not value:
            raise RuntimeError("无法读取战斗统计 " + reply)
        result[name] = int(value[1])
    if result.get("areas"):
        area_trace(score, info, result)
    if result.get("anchors") and result["hits"] + result["dodged"] != result["checks"]:
        raise RuntimeError("锚定命中计数不一致")
    if result.get("guard") and result["shown"] + result["miss"] != result["need"]:
        raise RuntimeError("预警轮廓计数不一致")
    if result.get("flight") and result["events"] != sum(result[k] for k in ("hits","walls","expired","lost")):
        raise RuntimeError("飞行事件计数不一致")
    if result.get("chain") and (result["children"] != result["ended"] or
                                result["impacts"] + result["chlost"] > result["ended"]):
        raise RuntimeError("子效果启动与结束统计不一致")
    if result.get("skill") and (result["shots"] != result["arrived"] + result["canceled"]
                                or result["cut"] > result["starts"]):
        raise RuntimeError("技能飞行物回收或中断统计不一致")
    expected = result["instances"] * result.get("rounds",1)
    if not result["starts"] == result["done"] == expected:
        raise RuntimeError(f"战斗实例启动或结束数异常 {result}")
    return result


def record(info, mode, shots, length, dest, *, treatment=None, guard=None):
    if mode == "live" and os.getenv("MCFX_CLIENT_CLOCK") == "1":
        memory_guard.require_live_clock()
    if guard is None and os.getenv("MCFX_MEMORY_GUARD") == "1":
        guard = memory_guard.gate()
    plan = dict(id=secrets.token_hex(8), mode=mode, length=length, shots=shots)
    if treatment:
        if treatment not in ('receive', 'record', 'local') or mode != 'live' or info.get('battle'):
            raise ValueError("仅支持独立粒子实时实验")
        plan["treatment"] = treatment
    if mode == "exact" and info.get("calibrate"):
        plan["calibrate"] = True
    probe = dict(nonce=plan["id"], score=info["score"], last=info["duration"]-1,
                 duration=info["duration"], length=length)
    window = None
    if treatment != "local" and mode == "live" and os.getenv("MCFX_AVOID_SAVE") == "1":
        window = clocktrace.wait_window(lab.ROOT / "mcfx-clock.tsv",length)
    lab.command("scoreboard players set #busy mcfx_lab 1")
    try:
        lab.clear()
        lab.command("data modify storage mcfx_lab:state probe set value " + json.dumps(probe))
        transport = mode == "live" and treatment != "local" and os.getenv("MCFX_TRANSPORT") == "1"
        request("arm", dict(plan, transport=True) if transport else plan)
        if treatment != "local":
            reply = lab.command("function mcfx_lab:record with storage mcfx_lab:state probe")
            if "returned 1" not in reply:
                raise RuntimeError("采样启动失败 " + reply)
        samples = []
        started = time.monotonic()
        next_query = started + 3
        deadline = started + 35 + length / 5
        while time.monotonic() < deadline:
            time.sleep(.4)
            if guard:
                memory_guard.check_signal()
            status = request("status")
            if status.get("id") != plan["id"] or status["state"] == "error":
                raise RuntimeError(f"Observer 采样异常 {status}")
            now = time.monotonic()
            if (mode == "live" and info.get("battle") and next_query <= now < started + info["duration"] / 20):
                reply = lab.command("tick query")
                value = re.search(r"Average time per tick: ([0-9.]+)ms", reply)
                if value:
                    samples.append(dict(seconds=round(now-started, 2), meanMs=float(value[1])))
                next_query = now + 2
            if status["state"] == "done":
                break
        else:
            raise RuntimeError(f"Observer 超时 {status}")
        data = request("result")
        if transport:
            # Keep the public plan wire-compatible with all existing profile
            # readers. The separate receipt must attest the opt-in activation.
            if (data["plan"].pop("transport", None) is not True
                    or data.get("transport", {}).get("version") != 1
                    or len(data["transport"].get("pulses", [])) < 2):
                raise RuntimeError("缺少网络计时收据，请重建并重启专用 Observer 客户端")
        if info.get("battle"):
            data["battle"] = battle_stats(info, samples)
        if plan.get("calibrate") and not data.get("calibration"):
            raise RuntimeError("没有取得校准样本，请检查 Observer 客户端版本和粒子投递")
        data["plan"]["shots"].sort()
        validate(plan, data)
        if guard:
            data["memoryGuard"] = guard
        if mode == "live":
            import safepoint
            safepoint.attach(data)
            if os.getenv("MCFX_CLIENT_CLOCK") == "1" and not data.get(
                    "diagnostics", {}).get("clientClock", {}).get("logRead"):
                print("缺少独立客户端时钟日志，本轮的 GC 归因不可用", file=sys.stderr, flush=True)
        if window is not None:
            data["saveWindow"] = window
        paired = treatment != "local" and clocktrace.join(lab.ROOT / "mcfx-clock.tsv", plan, data["fences"], data)
        if transport and os.getenv("MCFX_DELIVERY") == "1":
            from transport_report import delivery
            receipt = delivery(data["fences"])
            if not receipt or receipt["missingTicks"] or receipt["clientMs"] is None or receipt["serverMs"] is None:
                raise RuntimeError("投递分析缺少分帧字节或双端计时，请确认使用更新的 Observer 和专用计时服")
            data["delivery"] = receipt
        if treatment != "local" and os.getenv("MCFX_TIMING") == "1" and (not paired or any(f.get("queueMs",-1)<0 for f in data["fences"])):
            raise RuntimeError("缺少双端时钟，请用 --timing 启动独立服并更新 Observer 至 0.3.0")
        dest.mkdir(parents=True)
        for t in shots:
            png = request(f"frame/{t}")
            with Image.open(io.BytesIO(png)) as image:
                if image.format != "PNG" or image.size != (data["width"], data["height"]):
                    raise ValueError("客户端截图格式或尺寸异常")
                image.verify()
            (dest / f"{t:04}.png").write_bytes(png)
        if plan["mode"] == "live":
            data["frameJoin"] = 2
        (dest / "raw.json").write_text(json.dumps(data, separators=(",", ":")))
        return data
    finally:
        try:
            lab.command("scoreboard players set #record mcfx_lab 0")
            lab.clear()
        finally:
            lab.command("scoreboard players set #busy mcfx_lab 0")
            request("abort", {})


def schedule(packs, ticks, tail):
    scene = max(p["duration"] for p in packs)
    length = scene + tail
    if tail < 0 or not 1 <= length <= 2400 or min(p["duration"] for p in packs) < 1:
        raise ValueError("场景及非负余辉总长需要在 1 至 2400 Tick 之间")
    if ticks is not None:
        shots = [int(t) for t in ticks.split(",")]
    elif all(p["id"] in ("twins", "twins_shift", "twins_smart") for p in packs):
        shots = [t for t in (0, 30, 80, 86, 93, 147, 170, 174, 182, 219, 250, 300) if t < length]
    else:
        shots = sorted({int((scene-1)*r) for r in (0, .25, .5, .75, 1)} | {length-1})
    if not 1 <= len(shots) <= 32 or shots != sorted(set(shots)) or shots[0] < 0 or shots[-1] >= length:
        raise ValueError(f"请给出 1 至 32 个严格递增的截图 Tick（0 至 {length-1}）")
    return length, shots


@contextmanager
def quiet_builds(enabled):
    if not enabled:
        yield
        return
    import fcntl
    with (lab.ROOT.parent / "mcfx-build.lock").open("a+b") as lock:
        print("等待工作区构建结束，再独占采样",file=sys.stderr,flush=True)
        fcntl.flock(lock,fcntl.LOCK_EX)
        yield


def create(args):
    views = batch.check_views(args.views or args.view)
    runs = 2 if args.runs is None else args.runs
    if not 0 <= runs <= 10:
        raise ValueError("--runs 需要在 0 至 10 之间")
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    root = lab.ROOT / "profiles" / stamp
    with tempfile.TemporaryDirectory(dir=lab.ROOT) as work:
        tmp = Path(work)
        if not args.pack and not args.project:
            lab.start()
        builds = batch.sources(args, tmp)
        packs = [p for _, p in builds]
        for path, info in builds:
            info["duration"] = duration(path, info)
            if getattr(args,"calibrate",False):
                info["calibrate"] = True
        length, shots = schedule(packs, args.ticks, 100 if args.tail is None else args.tail)
        plan = dict(version=client.VERSION, date=stamp, views=views, shots=shots, length=length,
                    runs=runs, packs=packs, lighting=args.lighting or "studio", aim=args.aim)
        if os.getenv("MCFX_CLIENT_CLOCK") == "1" and runs:
            memory_guard.require_live_clock()
            plan["clientClock"] = 1
        if os.getenv("MCFX_MEMORY_GUARD") == "1":
            plan["memoryGuard"] = 1
        if os.getenv("MCFX_TRANSPORT") == "1" and runs:
            plan["transport"] = 1
            if os.getenv("MCFX_DELIVERY") == "1":
                plan["delivery"] = 1
        if shaders.active():
            plan["renderer"] = shaders.PROFILE
        policy = getattr(args, "deployment", None)
        if policy:
            plan["deployment"] = policy
        if policy == "resident":
            plan["residentSha256"] = residency.digest(builds)
        checkpoint.initialize(root, plan, builds, getattr(args, "quiet_builds", False),
                              getattr(args, "compact", False))
    return root


def run(args):
    if getattr(args, "resume", None):
        root = checkpoint.local_root(args.resume)
    else:
        checkpoint.require_space(lab.ROOT)
        root = create(args)
    print(f"输出目录 {root}", file=sys.stderr, flush=True)
    state, plan, builds = checkpoint.load(root)
    progress = checkpoint.Progress(root, state, plan)
    print(f"已复核 {progress.reused} 轮，待采集 {len(progress.todo)} 轮", file=sys.stderr, flush=True)
    if getattr(args, "action", "profile") == "profile-status":
        return progress.summary()
    if progress.todo and plan.get("renderer", "") != (shaders.PROFILE if shaders.active() else ""):
        raise ValueError("续测必须沿用原批次的 MCFX_SHADER 配置，请切换专用客户端后重试")
    if getattr(args,"resume",None) and plan.get("delivery"):
        os.environ["MCFX_DELIVERY"] = os.environ["MCFX_TRANSPORT"] = "1"
    if progress.todo and plan.get("runs") and bool(plan.get("delivery")) != (os.getenv("MCFX_DELIVERY") == "1"):
        raise ValueError("续测必须沿用原批次的投递诊断配置")
    if progress.todo and plan.get("runs") and bool(plan.get("transport")) != (os.getenv("MCFX_TRANSPORT") == "1"):
        raise ValueError("续测必须沿用原批次的 MCFX_TRANSPORT 配置")
    for key, option in (("MCFX_TIMING", "timing"), ("MCFX_AVOID_SAVE", "avoid_save")):
        os.environ[key] = "1" if state[option] else "0"
    with quiet_builds(state["quiet"]):
        checkpoint.restore(root, plan)
        progress.reserve()
        if progress.todo:
            with session(plan, root, persist=True):
                measure(plan, builds, root, progress=progress, stop_after=getattr(args, "stop_after", None))
    if progress.todo:
        return progress.summary()
    progress.reserve()
    from telemetry import build
    return dict(build(root, compact=state.get("compact", False)), **progress.summary())


@contextmanager
def session(plan, tmp, *, persist=False):
    """Share one rollback boundary across any number of candidate deployments."""
    # A targeted recheck can open a session directly, without profile.run.
    with memory_guard.protect(plan), _deployment(plan, tmp, persist):
        yield


@contextmanager
def _deployment(plan, tmp, persist):
    views = plan["views"]
    lab.start()
    packs_enabled = lab.command("datapack list enabled")
    if not 0 <= packs_enabled.find("file/mcfx.zip") < packs_enabled.find("file/mcfx_lab"):
        raise RuntimeError("独立服需先加载 mcfx.zip，再加载 mcfx_lab")
    original = lab.current()
    backup = tmp / "original.zip"
    if persist:
        checkpoint.snapshot(lab.PACK, backup, original["sha256"])
    else:
        shutil.copyfile(lab.PACK, backup)
    previous_light = lab.stage(None)
    with client.visible_observer():
        request("status")
        if persist:
            checkpoint.save(tmp / "active.json", dict(id=original["id"], sha256=original["sha256"],
                                                      lighting=previous_light))
        try:
            refreshed = lab.refresh_controls(force=plan.get("deployment") == "reload")
            print("实验室控制包已重载" if refreshed else "沿用已确认加载的控制包", file=sys.stderr)
            lab.stage(plan["lighting"])
            yield
        finally:
            try:
                lab.select(lab.deploy(backup, original["id"]))
            except Exception as exc:
                saved = lab.ROOT / f"recovery-{original['sha256']}.zip"
                shutil.copyfile(backup, saved)
                raise RuntimeError(f"恢复原部署失败，原包保留在 {saved}，场景 {original['id']}") from exc
            if previous_light != plan["lighting"]:
                lab.stage(previous_light)
            if persist:
                (tmp / "active.json").unlink()
            if client.PLAYER in lab.command("list"):
                lab.position(views[0], plan["aim"])


def capture_pass(view, aim, info, shots, length, dest, live, *, treatment=None):
    # A wait lasting minutes can outlive the camera's HTTP connection.
    # Finish it before touching the window, outside the minimize retry.
    options = {"treatment": treatment} if treatment else {}
    if os.getenv("MCFX_MEMORY_GUARD") == "1":
        options["guard"] = memory_guard.gate()
    inspector = review.connect(view, aim)
    for attempt in range(2):
        before = inspector.state()
        sampled_at = time.monotonic()
        try:
            if not before["window"]["mouseWidth"]:
                raise RuntimeError("观察窗口已最小化")
            data = record(info, "live" if live else "exact", [] if live else shots, length, dest, **options)
            break
        except memory_guard.PressureError:
            raise
        except RuntimeError:
            if attempt or dest.exists() or inspector.state()["window"]["mouseWidth"]:
                raise
            print("观察窗口最小化，丢弃中断数据，恢复后从本轮 Tick 0 重测一次", file=sys.stderr, flush=True)
            client._window(True)
            inspector = review.connect(view, aim)
    # MC-Inspector may close an idle HTTP connection during long captures.
    # Retry only the read. Never reposition the camera between the two checks.
    # A wait for autosave plus one pass can outlive the idle connection.
    # A fresh MCP session performs no game actions. Check the actual view.
    if time.monotonic() - sampled_at >= 30:
        after = client.Inspector().state()
    else:
        try:
            after = inspector.state()
        except (ConnectionError, TimeoutError):
            after = client.Inspector().state()
    if not after.get("inWorld") or not after["window"]["mouseWidth"]:
        raise RuntimeError("采样结束时观察窗口或连接已失效")
    if any(abs(before["player"][k]-after["player"][k]) > .1 for k in ("x","y","z","yaw","pitch")):
        raise RuntimeError("采样期间观察机位发生变化")
    (dest / "camera.json").write_text(json.dumps(before["player"]))
    return data


def measure(plan, builds, root, *, keys="ABC", phases=None, progress=None, stop_after=None):
    if len(keys) < len(builds):
        raise ValueError("每个测试包都需要独立的记录编号")
    runs, length, shots = plan["runs"], plan["length"], plan["shots"]
    deployment = residency.Deployment(plan.get("deployment", "auto"), builds, root, plan.get("residentSha256"))
    # First pass warms the client. Subsequent rounds alternate A/B and B/A.
    for n in (range(runs+1) if phases is None else phases):
        order = list(range(len(builds)))
        if n and n % 2 == 0:
            order.reverse()
        for index in order:
            source, info = builds[index]
            key = keys[index]
            phase = f"live-{n}" if n else "exact"
            views = [v for v in plan["views"] if not progress or f"{key}/{v}/{phase}" in progress.todo]
            if not views:
                continue
            for view in views:
                print(f"{key} {info['id']} {view} {phase}", file=sys.stderr, flush=True)
                dest = root / key / view / phase
                if progress:
                    progress.prepare(dest)
                receipt = deployment.select(source, info)
                data = capture_pass(view, plan["aim"], info, shots, length, dest, n)
                residency.annotate(data, receipt, dest)
                if progress:
                    progress.complete(dest)
                print(f"  {len(data['fences'])} ticks, {sum(f['packets'] for f in data['fences'])} packets,"
                      f" peak {max(s['alive'] for s in data['samples'])}", file=sys.stderr, flush=True)
                if stop_after and progress and len(progress.done) - progress.reused >= stop_after:
                    return
