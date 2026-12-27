"""Reproducible isolated server memory experiments on the local Observer."""
import argparse
from contextlib import contextmanager
import datetime
import fcntl
import json
import math
import os
from pathlib import Path
import re
import shutil
import signal
import sys
import tempfile
import threading
import time


import checkpoint
import client
import clocktrace
import lab
import residency
import review
import sampling
import stalls


def progress(msg):
    print(time.strftime("%T"), msg, file=sys.stderr, flush=True)


def plan_for(sources, preset, mode, minutes, view, aim, tail):
    if preset not in lab.JVM_PRESETS or mode not in ("clean", "existing"):
        raise ValueError("未知服务器环境")
    if not 1 <= minutes <= 30 or not 1 <= len(sources) <= 3:
        raise ValueError("内存对照需 1 至 3 个独立作品，目标时长 1 至 30 分钟")
    if view not in lab.VIEWS or not -64 <= aim <= 128:
        raise ValueError("无效机位或视角")
    packs = [lab.pack_info(p) for p in sources]
    for path, info in zip(sources, packs):
        if info.get("battle") or info["duration"] != sampling.duration(path, info):
            raise ValueError("内存对照仅支持有固定时长的独立作品")
    length, _ = sampling.schedule(packs, None, tail)
    if length < 100:
        raise ValueError("长测每轮含尾段至少 100 刻")
    # Round up to entire cycles so changing the order doesn't favour a pack.
    cycles = math.ceil(minutes * 1200 / (length * len(packs)))
    order = list(range(len(packs)))
    sequence = [i for n in range(cycles) for i in (order if n % 2 == 0 else order[::-1])]
    boot = lab.current() if mode == "existing" else None
    return dict(version=lab.VERSION, schema=1, mode=mode, jvm=preset, args=list(lab.JVM_PRESETS[preset]),
                packs=packs, existing=boot, minutes=minutes, view=view, aim=aim,
                length=length, tail=tail, lighting="studio", sequence=sequence, shots=[])


def host_sample(pid):
    proc = Path("/proc") / pid
    fields = (proc/"stat").read_text().rsplit(")", 1)[1].split()
    memory = {}
    for path, keys in ((proc/"status", ("VmRSS", "VmSwap", "VmHWM")),
                       (Path("/proc/meminfo"), ("MemAvailable","SwapFree"))):
        for line in path.read_text().splitlines():
            key = line.partition(":")[0]
            if key in keys:
                memory[key] = int(line.split()[1])
    pressure = {}
    for metric in ("cpu", "memory", "io"):
        path = Path("/proc/pressure")/metric
        if path.exists():
            for line in path.read_text().splitlines():
                pressure[metric+"."+line.split()[0]] = int(line.rsplit("=",1)[1])
    return dict(monotonicNs=time.monotonic_ns(), start=fields[19], minorFaults=int(fields[7]),
                majorFaults=int(fields[9]), cpuTicks=int(fields[11])+int(fields[12]),
                memoryKiB=memory, pressureUs=pressure)


@contextmanager
def monitor(pid, out):
    first = host_sample(pid)
    stop = threading.Event()
    errors = []

    def write():
        try:
            with (out/"host.jsonl").open("x") as f:
                sample = first
                while True:
                    if sample["start"] != first["start"]:
                        raise RuntimeError("实验进程发生变化")
                    print(json.dumps(sample, separators=(",",":")), file=f, flush=True)
                    if stop.wait(.5):
                        return
                    sample = host_sample(pid)
        except Exception as e:
            errors.append(e)
    worker = threading.Thread(target=write)
    worker.start()
    try:
        yield
    finally:
        stop.set()
        worker.join()
    if errors:
        raise errors[0]


@contextmanager
def sandbox(out, plan, seed):
    """Private disposable copy. Never use the original server as a rollback target."""
    if lab.running():
        raise RuntimeError("内存实验需要专用服已正常停止")
    base = Path(tempfile.mkdtemp(prefix="vm-", dir=out))
    original = lab.ROOT, lab.PACK, lab.LOG
    lab.ROOT, lab.PACK, lab.LOG = base, base/"world/datapacks/mcfx.zip", base/"console.log"
    ok = False
    try:
        existing = plan["existing"]
        source = original[1] if existing else seed
        info = lab.fresh_world(source, (existing or plan["packs"][0])["id"])
        if existing and info != existing:
            raise RuntimeError("原部署内容与先前计划不一致")
        if not existing and info["sha256"] != checkpoint.sha(seed):
            raise RuntimeError("测试包在启动时发生变化")
        start = time.monotonic_ns()
        lab.start(jvm=plan["jvm"])
        ready = time.monotonic_ns()
        lab.ensure_owner()
        witness = lab.control_witness()
        if not witness:
            raise RuntimeError("无法确认独立实验 JVM 的控制包和进程")
        pid = witness["pid"]
        args = (Path("/proc")/pid/"cmdline").read_bytes().decode().split("\0")
        if (not all(s in args for s in plan["args"]) or
                not any(s.startswith("-XX:StartFlightRecording=name=mcfx,") for s in args)):
            raise RuntimeError("服务器 JVM 配置未生效")
        checkpoint.save(out/"jvm.json", dict(pid=pid, start=witness["start"], args=plan["args"],
            seed=info["sha256"], readyNs=ready, startupMs=round((ready-start)/1e6,3),
            clockTicksPerSecond=os.sysconf("SC_CLK_TCK")))
        progress(f"服务端已启动 {plan['jvm']}，启动 {(ready-start)/1e9:.2f} s")
        with monitor(pid, out):
            yield
            time.sleep(.6)  # keep a pressure sample after the last server interval
        ok = True
    finally:
        try:
            if lab.running():
                lab.ensure_owner()
                try:
                    if (base/"mcfx-clock.tsv").exists():
                        snapshot = clocktrace.snapshot_jfr(base, "session")
                        snapshot.replace(out/"lab.jfr")
                finally:
                    lab.stop()
            for pattern in ("mcfx-clock.tsv","mcfx-gc.log*","mcfx-memory.log*","logs/latest.log"):
                for file in base.glob(pattern):
                    file.replace(out/file.name)
            if ok and not lab.running():
                shutil.rmtree(base)
        finally:
            lab.ROOT,lab.PACK,lab.LOG = original


def checked(data, plan, i, oracle):
    info = plan["packs"][i]
    trace = stalls.trace(data, "live", plan)
    if trace != [tuple(x) for x in oracle]:
        raise ValueError("实时收包与逐刻基准不一致")
    fs = data["fences"]
    if (any(f["packets"] != f["commands"] or "main" not in f for f in fs)
            or data["serverProbe"]["dropped"]
            or data["deployment"]["sourceSha256"] != info["sha256"]):
        raise ValueError("缺少完整的主线程、发射或来源凭证")
    report = clocktrace.analyze(data, info["duration"])
    return dict(id=info["id"], nonce=data["plan"]["id"],
                packets=sum(f["packets"] for f in fs), **report)


def collect(out, plan, builds, oracle=None):
    policy = "resident" if len(builds)>1 else "auto"
    deployment = residency.Deployment(policy, builds, out)
    seed = deployment.resident or builds[0][0]
    with sandbox(out, plan, seed), client.visible_observer():
        view, aim = plan["view"], plan["aim"]
        review.connect(view, aim)
        if not lab.command("list").strip().endswith(f"There are 1 of a max of 6 players online: {client.PLAYER}"):
            raise RuntimeError("需要唯一专用观察者")
        lab.stage(plan["lighting"])
        enabled = lab.command("datapack list enabled")
        if not 0 <= enabled.find("file/mcfx.zip") < enabled.find("file/mcfx_lab"):
            raise RuntimeError("需要按顺序加载作品包及采集控制包")
        receipt = deployment.select(*builds[0])
        checkpoint.save(out/"deployment.json", receipt)
        if receipt["reloaded"] != bool(plan["existing"] and receipt["changed"]):
            raise RuntimeError("开播前重载情况与配置不符")
        if oracle is None:
            oracle = []
            for i,(path,info) in enumerate(builds):
                deployment.select(path,info)
                data = sampling.capture_pass(view, aim, info, [], plan["length"], out/f"exact-{i}", False)
                oracle.append(stalls.trace(data, "exact", plan))
        if len(oracle) != len(builds):
            raise ValueError("逐刻基准与输入包数量不一致")
        for (_, info), expected in zip(builds, oracle):
            if (len(expected)!=plan["length"]
                    or any(a or b for a,b in expected[info["duration"]:])
                    or sum(a for a,b in expected)!=info["costs"]["particle_commands"]
                    or max(a for a,b in expected)!=info["costs"]["peak_sites"]):
                raise ValueError("逐刻基准与作品命令总数、峰值或时长不符")
        checkpoint.save(out/"reference.json", oracle)
        time.sleep(2)
        for n,i in enumerate(plan["sequence"]):
            path,info = builds[i]
            dest = out/f"live-{n:03}"
            receipt = deployment.select(path,info)
            if receipt["reloaded"]:
                raise RuntimeError("常驻包在长测过程中意外重载")
            data = sampling.capture_pass(view, aim, info, [], plan["length"], dest, True)
            residency.annotate(data, receipt, dest)
            row = checked(data, plan, i, oracle[i])
            checkpoint.save(dest/"checked.json", row)
            progress(f'{n+1}/{len(plan["sequence"])} {row["id"]} {row["packets"]} 包 '
                     f'间隔 {row["longest"]["elapsedMs"]} ms，超限 {len(row["stalls"])}，'
                     f'长帧 {row["clientFrames"]["over"][0]}')
    checkpoint.save(out/"completed.json", dict(plays=len(plan["sequence"])))


def run(plan, sources, out, oracle=None):
    out = out.resolve()
    out.mkdir(parents=True)
    checkpoint.save(out/"plan.json",plan)
    builds = []
    for i, (source, info) in enumerate(zip(sources, plan["packs"])):
        target = out/f"source-{i}.zip"
        checkpoint.snapshot(source,target,info["sha256"])
        builds.append((target,info))
    checkpoint.require_space(out, len(plan["sequence"])*plan["length"]*16000)
    values = dict(MCFX_TIMING="1", MCFX_MEMORY="1", MCFX_JFR="1",
                  MCFX_AVOID_SAVE="1", MCFX_PROBE_BASIC="0")
    previous = {k:os.environ.get(k) for k in values}
    try:
        os.environ.update(values)
        collect(out, plan, builds, oracle)
    finally:
        for key, value in previous.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value


@contextmanager
def exclusive():
    def interrupt(sig, frame):
        signal.signal(sig,signal.SIG_DFL)
        raise SystemExit("长测已中止，保留完整轮次，关闭副本")
    previous=signal.signal(signal.SIGTERM,interrupt)
    try:
        with (lab.HOME_LAB/"lock").open("a+b") as lock, sampling.quiet_builds(True):
            fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
            lab.ensure_owner()
            if lab.running():
                raise RuntimeError("内存实验要求本机专用服已停止")
            yield
    finally:
        signal.signal(signal.SIGTERM,previous)


def matrix_choices(text, preset, mode):
    if text is None:
        return [(mode or "clean",preset or "default")]
    if preset is not None or mode is not None:
        raise ValueError("批量长测使用 --matrix 单独指定每组环境与 JVM")
    selected=[]
    for cell in text.split(","):
        env,sep,jvm=cell.partition(":")
        if not sep or env not in ("clean","existing") or jvm not in lab.JVM_PRESETS:
            raise ValueError("无效的对照配置，格式如 existing:default,clean:latency")
        selected.append((env,jvm))
    if not 1<=len(selected)<=12:
        raise ValueError("单个长测批次需要 1 至 12 组")
    return selected


def matrix_save(root, plans, sources):
    root.mkdir(parents=True)
    checkpoint.save(root/"matrix.json",plans)
    for i,(path,info) in enumerate(zip(sources,plans[0]["packs"],strict=True)):
        checkpoint.snapshot(path,root/f"source-{i}.zip",info["sha256"])
    checkpoint.save(root/"state.json",dict(matrix=checkpoint.sha(root/"matrix.json")))


def matrix_load(root):
    root=root.absolute()
    if (root.parent != lab.HOME_LAB/"memory" or root.resolve() != root or not root.is_dir()
            or not re.fullmatch(r"\d{8}-\d{6}-\d{6}",root.name)):
        raise ValueError("续测仅接受本机内存实验批次")
    if any(p.is_symlink() or not (p.is_file() or p.is_dir()) for p in root.rglob("*")):
        raise ValueError("实验目录含链接或其他非常规文件")
    if checkpoint.sha(root/"matrix.json") != json.loads((root/"state.json").read_bytes())["matrix"]:
        raise ValueError("实验矩阵已变动")
    plans=json.loads((root/"matrix.json").read_bytes())
    if not 1<=len(plans)<=12:
        raise ValueError("长测组数不合法")
    paths=[root/f"source-{i}.zip" for i in range(len(plans[0]["packs"]))]
    for plan in plans:
        expected=plan_for(paths,plan["jvm"],plan["mode"],plan["minutes"],
                          plan["view"],plan["aim"],plan["tail"])
        if plan!=expected:
            raise ValueError("实验配置、源包或启动环境与原批次不同")
    return plans, paths


def attempt(root,n,plan):
    """Only a full process lifetime is a valid unit for a continuous trial."""
    group=root/f"{n:02}-{plan['mode']}-{plan['jvm']}"
    runs=sorted(group.glob("attempt-*"))
    complete=[d for d in runs if (d/"completed.json").is_file()]
    if complete:
        if len(complete)!=1 or json.loads((complete[0]/"plan.json").read_bytes()) != plan:
            raise ValueError("已完成的内存长测与计划不匹配")
        return complete[0],True
    return group/f"attempt-{len(runs):03}",False


def main(argv):
    import memory_report
    p=argparse.ArgumentParser(description="在隔离场地进行服务端内存和播放稳定性长测")
    p.add_argument("packs",type=Path,nargs="*",help="1–3 个可信的独立效果 ZIP")
    p.add_argument("--minutes",type=int,default=5)
    p.add_argument("--jvm",choices=lab.JVM_PRESETS)
    p.add_argument("--mode",choices=("clean","existing"))
    p.add_argument("--matrix",help="逐组重启实验服，如 existing:default,clean:default,clean:latency")
    p.add_argument("--resume",type=Path,help="继续中断的对照矩阵，未完成的 JVM 组将整体重测")
    p.add_argument("--view",choices=lab.VIEWS,default="side")
    p.add_argument("--aim",type=float,default=3.15)
    p.add_argument("--tail",type=int,default=80)
    args=p.parse_args(argv)
    if args.resume and not (len(argv)==2 and argv[0]=="--resume"):
        p.error("续测只接受 --resume 批次目录")
    if lab.ROOT!=lab.HOME_LAB:
        p.error("memory 自行建立隔离场地，请取消 MCFX_PREVIEW")
    os.umask(0o077)
    reports=[]
    with exclusive():
        if args.resume:
            root=args.resume.absolute()
        else:
            configs=matrix_choices(args.matrix,args.jvm,args.mode)
            plans=[plan_for(args.packs,jvm,mode,args.minutes,args.view,args.aim,args.tail)
                   for mode,jvm in configs]
            root=lab.HOME_LAB/"memory"/datetime.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
            matrix_save(root,plans,args.packs)
        progress(f"输出目录 {root}")
        plans,paths=matrix_load(root)
        for n,plan in enumerate(plans):
            out,reused=attempt(root,n,plan)
            if reused:
                progress(f"复核已完成组 {out}")
            else:
                progress(f"启动 {out}")
                run(plan,paths,out)
            report=memory_report.summarize(out)
            reports.append(dict(group=out.relative_to(root).as_posix(),summary=report))
            memory_report.publish(root,[root/item["group"] for item in reports])
    return dict(path=str(root),groups=reports)
