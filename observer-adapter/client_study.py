"""Dedicated Observer client matrix. A measurement unit is one complete fresh JVM."""
import argparse
from contextlib import contextmanager
import datetime
import json
import math
import os
from pathlib import Path
import re
import signal
import time

import checkpoint
import incidents
import client
import client_jvm as cj
import frames
import lab
import memory_lab as server
import residency
import presentation
import review
import sampling
import stalls

ROOT = lab.HOME_LAB / "client-studies"
MODES = ("blank", "receive", "record", "local", "play", "play", "receive", "blank")


def sequence(length, minutes, full):
    count = math.ceil(minutes * 1200 / length)
    if full:
        return ["play"] * count
    return list(MODES) * math.ceil(count / len(MODES))


def specs(matrix):
    names = matrix.split(",")
    if not 1 <= len(names) <= 16:
        raise ValueError("需要 1 到 16 组客户端参数")
    rows = []
    for name in names:
        preset = name.removesuffix("-light")
        if preset not in cj.PRESETS:
            raise ValueError("未知的客户端配置 " + name)
        rows.append(dict(preset=preset, detailed=name == preset, jfr=name == preset))
    return rows


@contextmanager
def settings():
    values = dict(MCFX_TIMING="1", MCFX_MEMORY="1", MCFX_JFR="1", MCFX_MEMORY_EXIT_DUMP="1",
                  MCFX_AVOID_SAVE="1", MCFX_PROBE_BASIC="0", MCFX_CLIENT_OFFLINE="1")
    previous = {k: os.environ.get(k) for k in values}
    try:
        os.environ.update(values)
        yield
    finally:
        for k, v in previous.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v


def check(data, mode, expected):
    counts = [(f["packets"], f["requested"]) for f in data["fences"]]
    if counts != [tuple(x) for x in expected]:
        raise ValueError("逐刻收包或本地重放数量不一致")
    if (not data.get("diagnostics") or any(s["evicted"] for s in data["samples"])
            or data["samples"][-1]["alive"] or (mode in ("receive", "blank")
            and any(s["alive"] for s in data["samples"]))):
        raise ValueError("客户端探针、粒子驱逐、空载或余辉校验失败")
    if mode != "local" and (data["serverProbe"]["dropped"] or any(
            f["packets"] != f["commands"] or "main" not in f for f in data["fences"])):
        raise ValueError("未能逐刻核对发射、接收和主线程时间")
    return frames.stats([f["intervalMs"] for f in data["frames"]])


class StopRequested(Exception):
    """Only raised at a safe boundary, never in a JVM archive."""


@contextmanager
def graceful_stop():
    requested = False

    def request(sig, frame):
        nonlocal requested
        if not requested:
            requested = True
            os.write(2, "已收到停止请求，等待当前轮结束并封存 JVM 记录。\n".encode())

    def check_stop():
        if requested:
            raise StopRequested

    old = {sig: signal.signal(sig, request) for sig in (signal.SIGINT, signal.SIGTERM)}
    try:
        yield check_stop
    finally:
        for sig, handler in old.items():
            signal.signal(sig, handler)


def treatment_for(mode):
    if mode == "full":
        return 2, None
    if mode in ("idle-record", "idle"):
        return 0, "record" if mode == "idle-record" else "local"
    if mode not in ("warmup", *MODES):
        raise ValueError("未知的客户端处理模式")
    return int(mode != "blank"), mode if mode in ("local", "record", "receive") else None


def measure(out, plan, deployment, builds, check_stop):
    view, aim, length = plan["view"], plan["aim"], plan["length"]
    review.connect(view, aim)
    if not lab.command("list").strip().endswith(f"There are 1 of a max of 6 players online: {client.PLAYER}"):
        raise RuntimeError("需要唯一专用观察者")
    lab.stage(plan["lighting"])
    oracle = []
    for i, (path, info) in enumerate(builds):
        check_stop()
        receipt = deployment.select(path, info)
        if receipt["reloaded"] or receipt["changed"]:
            raise RuntimeError("实验中出现额外部署")
        data = sampling.capture_pass(view, aim, info, [], length, out/f"exact-{i}", False)
        if "pacing" in plan:
            import pacing
            pacing.check_settings(data, plan)
        trace = stalls.trace(data, "exact", plan)
        if (any(a or b for a, b in trace[info["duration"]:])
                or sum(a for a, b in trace) != info["costs"]["particle_commands"]
                or max(a for a, b in trace) != info["costs"]["peak_sites"]):
            raise ValueError("基准与项目时长、粒子总量或峰值不符")
        oracle.append(trace)
    checkpoint.save(out/"reference.json", oracle)
    time.sleep(2)
    dimensions = None
    for n, mode in enumerate(["warmup", *plan["sequence"]]):
        check_stop()
        i, treatment = treatment_for(mode)
        path, info = builds[i]
        receipt = deployment.select(path, info)
        if receipt["reloaded"] or receipt["changed"]:
            raise RuntimeError("播放中出现重载或部署变化")
        dest = out/f"live-{n:03}"
        data = sampling.capture_pass(view, aim, info, [], length, dest, True, treatment=treatment)
        if treatment != "local":
            residency.annotate(data, receipt, dest)
        dimensions = dimensions or (data["width"], data["height"])
        if dimensions != (data["width"], data["height"]):
            raise ValueError("分辨率变化")
        result = check(data, treatment or mode, oracle[i])
        if i == 0 and any(s["alive"] for s in data["samples"]):
            raise ValueError("空场基准出现非预期粒子")
        incidents.record(dest, data, treatment or mode, info["sha256"])
        if "pacing" in plan:
            pacing.check_settings(data, plan)
            checkpoint.save(dest/"pacing.json", pacing.analyze(data, plan["render"] == "complementary"))
        checkpoint.save(dest/"checked.json", dict(mode=mode, source=info["sha256"],
            raw=checkpoint.sha(dest/"raw.json"), stats=result))
        server.progress(f'{n}/{len(plan["sequence"])} {mode} {result["count"]} 帧，'
                        f'最长 {result["worst"]} ms，超限 {result["over"]}')


def finished(root, index):
    marker = root/f"ok-{index:02}.json"
    if not marker.exists():
        return False
    ok = json.loads(marker.read_bytes())
    if (ok["plan"] != checkpoint.sha(root/"plan.json")
            or not re.fullmatch(r"session-\d{3}",ok["session"])):
        raise ValueError("客户端对照计划与封存组不一致")
    folder = root/ok["session"]
    # A hard interruption may have left a complete client but no server dump.
    # Preserve that attempt, and measure this group in a new process.
    if not (folder/"archive.json").is_file():
        return False
    manifest = folder/f"client-{index:02}"/"client-jvm"/"manifest.json"
    if json.loads(manifest.read_bytes())["vm"]["generation"] != ok["generation"]:
        raise ValueError("客户端实例编号不符")
    return True


def resume(root):
    if root.resolve() != root or root.parent != ROOT or any(p.is_symlink() for p in root.rglob("*")):
        raise ValueError("只接受专用客户端实验目录，不能通过链接续写")
    plan = json.loads((root/"plan.json").read_bytes())
    sources = [root/f"source-{i}.zip" for i in range(2)]
    expected = server.plan_for(sources, plan["jvm"], "clean", plan["minutes"],
                               plan["view"], plan["aim"], plan["tail"])
    clients = specs(",".join(c["preset"] + ("" if c["detailed"] else "-light") for c in plan["clients"]))
    expected.update(protocol="client-1", clients=clients,
                    sequence=sequence(expected["length"],plan["minutes"],plan["sequence"][0:1] == ["play"]),
                    resident=residency.digest(list(zip(sources,expected["packs"]))))
    if plan != expected:
        raise ValueError("客户端对照计划与当前版本、固定播放顺序或原包不符")
    return plan


def session(root, plan, check_stop):
    builds = [(root/f"source-{i}.zip", p) for i, p in enumerate(plan["packs"])]
    if any(checkpoint.sha(p) != info["sha256"] for p, info in builds):
        raise ValueError("实验源包校验失败")
    pending = [i for i in range(len(plan["clients"])) if not finished(root, i)]
    if not pending:
        return
    check_stop()
    if cj.status() is not None:
        raise RuntimeError("已有专用客户端在运行，未关闭已有实例")
    if any(plan["clients"][i]["preset"] == "generational" for i in pending) and not cj.supports_generational():
        raise RuntimeError("当前客户端 JDK 不支持分代 ZGC，请从矩阵中去除该项")
    checkpoint.require_space(root, len(pending)*(len(plan["sequence"])*plan["length"]*16000 + 256*2**20))
    folder = root/f"session-{len(list(root.glob('session-*'))):03}"
    folder.mkdir()
    deployment = residency.Deployment("resident", builds, folder, plan["resident"])
    with server.sandbox(folder, plan, deployment.resident):
        for i in pending:
            check_stop()
            spec = plan["clients"][i]
            out = folder/f"client-{i:02}"
            out.mkdir()
            server.progress(f"第 {i+1} 组 {spec}")
            vm = cj.launch(**spec)
            try:
                checkpoint.save(out/"startup.json", vm)
                with client.visible_observer(), presentation.monitor(vm, out, server.progress) as display:
                    measure(out, plan, deployment, builds, check_stop)
                    if plan.get("protocol") == "isolation-1":
                        import isolation
                        checkpoint.save(out/"renderer.json", isolation.renderer(vm, plan["render"]))
            finally:
                cj.archive(vm, out)
            checkpoint.save(root/f"ok-{i:02}.json", dict(session=folder.name,
                generation=vm["generation"], plan=checkpoint.sha(root/"plan.json"), presentation=display))
            server.progress(f"第 {i+1} 组已归档")
    checkpoint.save(folder/"complete.json", dict(groups=pending))


def status(root):
    """Read only atomic receipts. No JVM calls or sampling lock required."""
    if root.resolve() != root or root.parent != ROOT:
        raise ValueError("只接受专用客户端实验目录")
    plan = json.loads((root/"plan.json").read_bytes())
    if plan.get("protocol") != "client-1":
        raise ValueError("无效的客户端对照计划")
    groups = []
    total = len(plan["sequence"])
    for index, spec in enumerate(plan["clients"]):
        sealed = finished(root, index)
        selected = json.loads((root/f"ok-{index:02}.json").read_bytes())["session"] if sealed else None
        attempts = []
        for folder in sorted(root.glob("session-[0-9][0-9][0-9]")):
            out = folder/f"client-{index:02}"
            if folder.is_symlink() or out.is_symlink() or not out.is_dir():
                continue
            n = 0
            while n < total and (out/f"live-{n+1:03}/checked.json").is_file():
                n += 1
            last = out/f"live-{n:03}/checked.json"
            if folder.name == selected:
                phase = "已封存"
            elif (out/"client-jvm/manifest.json").is_file():
                phase = "客户端已归档" if n == total else "中断留档"
            elif last.is_file():
                phase = "等待归档" if n == total else "已预热" if not n else "已采样"
            else:
                phase = "启动或逐刻基准"
            item = dict(session=folder.name, phase=phase, completed=n)
            if last.is_file():
                stats = json.loads(last.read_bytes())["stats"]
                item.update(lastFrameMaxMs=stats["worst"], lastOver50=stats["over"][0],
                            lastCheckedAt=datetime.datetime.fromtimestamp(last.stat().st_mtime).isoformat(timespec="seconds"))
            attempts.append(item)
        groups.append(dict(index=index, preset=spec["preset"], total=total, sealed=sealed, attempts=attempts))
    return dict(batch=root.name, groups=groups)


def create(args):
    if not args.blank or not args.pack:
        raise ValueError("需要零粒子对照包和作品 ZIP")
    sources = [args.blank, args.pack]
    plan = server.plan_for(sources, args.server_jvm, "clean", args.minutes, args.view, args.aim, args.tail)
    if (plan["packs"][0]["costs"]["particle_commands"] or not plan["packs"][1]["costs"]["particle_commands"]
            or plan["packs"][0]["duration"] != plan["packs"][1]["duration"]):
        raise ValueError("需要等长的空载包和非空作品")
    plan.update(clients=specs(args.matrix), sequence=sequence(plan["length"], args.minutes, args.full),
                resident=residency.digest(list(zip(sources, plan["packs"]))), protocol="client-1")
    root = ROOT/datetime.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    root.mkdir(parents=True)
    for i, (source, info) in enumerate(zip(sources, plan["packs"])):
        checkpoint.snapshot(source, root/f"source-{i}.zip", info["sha256"])
    checkpoint.save(root/"plan.json", plan)
    return root, plan


def arguments(argv):
    parser = argparse.ArgumentParser(description="专用 Observer 客户端 JVM 对照，按完整进程断点续测")
    parser.add_argument("--blank", type=Path)
    parser.add_argument("--pack", type=Path)
    parser.add_argument("--server-jvm", choices=lab.JVM_PRESETS, default="default",
                        help="只在本次隔离服使用。对比服务端时保持 --matrix 不变")
    parser.add_argument("--matrix", default=",".join(cj.PRESETS), help="逗号分组，可加 -light 关闭细分日志与 JFR")
    parser.add_argument("--minutes", type=int, default=2, help="每组最低播放分钟数，混合实验补齐完整周期")
    parser.add_argument("--full", action="store_true", help="只测正常播放")
    parser.add_argument("--view", choices=lab.VIEWS, default="front")
    parser.add_argument("--aim", type=float, default=3.15)
    parser.add_argument("--tail", type=int, default=80)
    parser.add_argument("--resume", help="已有批次编号，以已封存计划为准")
    parser.add_argument("--status", help="只读查看每组已检查的正式轮数和归档状态")
    return parser.parse_args(argv)


def main(argv):
    args = arguments(argv)
    if args.status is not None:
        if not re.fullmatch(r"\d{8}-\d{6}-\d{6}", args.status) or len(argv) != 2:
            raise ValueError("请只给 --status 批次编号")
        return status(ROOT/args.status)
    if lab.ROOT != lab.HOME_LAB:
        raise ValueError("客户端对照不能使用预览服")
    with server.exclusive(), settings(), graceful_stop() as check_stop:
        if args.resume:
            if not re.fullmatch(r"\d{8}-\d{6}-\d{6}", args.resume) or len(argv) != 2:
                raise ValueError("续测时请只给 --resume 批次编号")
            root = ROOT/args.resume
            plan = resume(root)
        else:
            root, plan = create(args)
        server.progress(f"批次 {root.name}")
        try:
            session(root, plan, check_stop)
        except StopRequested:
            server.progress(f"已停止，保留批次 {root.name}。下次用 --resume {root.name} 续测")
            raise SystemExit(130) from None
    return dict(batch=root.name, groups=len(plan["clients"]))
