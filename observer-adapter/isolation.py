"""0.77.1 · repeatable playback controls with a private world and fixed renderer profiles."""
import argparse
from contextlib import contextmanager
import datetime
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import time

import checkpoint
import client
import client_jvm as cj
import client_study as study
import lab
import memory_lab as server
import residency
import shaders
import sampling
import clocktrace

ROOT = lab.HOME_LAB / "isolated-studies"
PROFILES = {
    # name -> server JVM, client JVM, renderer. Change only one switch at a time.
    "base": ("default", "default", "vanilla"),
    "server": ("generational", "default", "vanilla"),
    "client": ("default", "defer", "vanilla"),
    "warm": ("default", "warm", "vanilla"),
    "zclient": ("default", "generational", "vanilla"),
    "shader": ("default", "default", "complementary"),
}
PROTOCOL = "isolation-1"


def sequence(reverse):
    # Only the immediately preceding recording can be replayed. Never reverse
    # within a pair. The second JVM reverses the order of whole interventions.
    blocks = [["idle-record", "idle"], ["blank"], ["receive"], ["play"],
              ["record", "local"], ["play"], ["receive"], ["blank"]]
    return [mode for block in (blocks[::-1] if reverse else blocks) for mode in block]


def order(names, rounds, profiles=PROFILES):
    if (len(names) != len(set(names)) or not 1 <= len(names) <= len(profiles)
            or any(n not in profiles for n in names) or type(rounds) is not int or not 1 <= rounds <= 6):
        raise ValueError("隔离配置不能重复，轮次应在 1 到 6 之间")
    return [(i, name) for i in range(rounds) for name in (names[::-1] if i % 2 else names)]


def plans(sources, config):
    if config.get("pacing"):
        import pacing
        return pacing.plans(sources, config)
    rows = order(config["profiles"], config["rounds"])
    plan = server.plan_for(sources, "default", "clean", 1, config["view"], config["aim"], config["tail"])
    a, b = plan["packs"]
    if (a["costs"]["particle_commands"] != 0 or b["costs"]["particle_commands"] <= 0
            or a["duration"] != b["duration"] or a["loop"] or b["loop"]):
        raise ValueError("隔离测试需要等长、不循环的零粒子对照包和非空作品")
    resident = residency.digest(list(zip(sources, plan["packs"])))
    out = []
    for i, name in rows:
        vm, client_vm, render = PROFILES[name]
        out.append(dict(plan, protocol=PROTOCOL, profile=name, render=render, repetition=i,
                        jvm=vm, args=list(lab.JVM_PRESETS[vm]), resident=resident,
                        clients=study.specs(client_vm + "-light"), transport=True,
                        sequence=sequence(i % 2)))
    return out


def read(path):
    return json.loads(path.read_bytes())


def group(root, i):
    return root / f"trial-{i:02}"


def create(args):
    if not args.blank or not args.pack:
        raise ValueError("需要 --blank 和 --pack 指定对照包和作品")
    config = dict(profiles=args.profiles.split(","), rounds=args.rounds, view=args.view,
                  aim=args.aim, tail=args.tail)
    sources = [args.blank, args.pack]
    if getattr(args, "full_pack", None):
        config["pacing"] = 1
        sources.append(args.full_pack)
    trials = plans(sources, config)
    name = datetime.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    root = ROOT / name
    if ROOT.is_symlink() or ROOT.resolve() != ROOT:
        raise ValueError("隔离档案不能使用链接目录")
    root.mkdir(mode=0o700, parents=True)
    checkpoint.require_space(root, len(trials) * (384*2**20 + trials[0]["length"] * 200000))
    for i, trial in enumerate(trials):
        dest = group(root, i)
        dest.mkdir()
        for j, (src, info) in enumerate(zip(sources, trial["packs"])):
            checkpoint.snapshot(src, dest/f"source-{j}.zip", info["sha256"])
        checkpoint.save(dest/"plan.json", trial)
    checkpoint.save(root/"batch.json", dict(protocol=PROTOCOL, config=config,
                    trials=[checkpoint.sha(group(root, i)/"plan.json") for i in range(len(trials))]))
    return root, trials


def open_batch(name, *, verify=True):
    if not re.fullmatch(r"\d{8}-\d{6}-\d{6}", name):
        raise ValueError("无效的隔离测试批次")
    root = ROOT/name
    if root.resolve() != root or (root/"batch.json").is_symlink():
        raise ValueError("隔离测试不能通过链接读写")
    batch = read(root/"batch.json")
    if batch["protocol"] != PROTOCOL or not 1 <= len(batch["trials"]) <= (48 if batch.get("config", {}).get("pacing") else 36):
        raise ValueError("无效的隔离计划")
    trials = []
    for i, digest in enumerate(batch["trials"]):
        dest = group(root, i)
        if (dest.is_symlink() or (dest/"plan.json").is_symlink()
                or checkpoint.sha(dest/"plan.json") != digest
                or verify and any(p.is_symlink() for p in dest.rglob("*"))):
            raise ValueError("隔离计划或目录已改变，拒绝使用")
        trial = read(dest/"plan.json")
        if verify:
            for j, pack in enumerate(trial["packs"]):
                if checkpoint.sha(dest/f"source-{j}.zip") != pack["sha256"]:
                    raise ValueError("隔离组原包已变化")
        trials.append(trial)
    if verify and plans([group(root, 0)/f"source-{i}.zip" for i in range(3 if batch["config"].get("pacing") else 2)], batch["config"]) != trials:
        raise ValueError("配置与封存的测试矩阵不一致")
    return root, trials


@contextmanager
def environment(render, isolated=True, pacing=""):
    changes = dict(MCFX_ISOLATED=str(int(isolated)), MCFX_SHADER="" if render == "vanilla" else render,
                   MCFX_TRANSPORT="1", MCFX_STEADY="0", MCFX_PACING=pacing)
    if pacing:
        changes["MCFX_PHASES"] = "1"
    old = {key: os.environ.get(key) for key in changes}
    try:
        os.environ.update(changes)
        yield
    finally:
        for key, val in old.items():
            if val is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = val


def renderer(vm, render):
    # Read only the dedicated profile log. Preserve known shader warnings as counts.
    stamp = json.loads(cj._ps(cj._guard(vm) + r"""
$f = [IO.File]::Open("$game\logs\latest.log",'Open','Read',[IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)
try {
    $reader = [IO.StreamReader]::new($f)
    try { $log = $reader.ReadToEnd() } finally { $reader.Dispose() }
} finally { $f.Dispose() }
@{ backend=$log.Contains('Backend library: LWJGL')
   iris=$log.Contains('iris 1.9.6+mc1.21.8')
   sodium=$log.Contains('sodium 0.7.2+mc1.21.8')
   pack=$log.Contains('Using shaderpack: ComplementaryReimagined_r5.10.1.zip')
   pipeline=$log.Contains('Creating pipeline for dimension minecraft:overworld')
   failed=($log -match '(?i)shader compilation failed|failed to create shader rendering pipeline|falling back to vanilla')
   warnings=[regex]::Matches($log,'Failed to resolve uniform').Count
   gpu=[regex]::Match($log,'OpenGL Renderer: ([^\r\n]+)').Groups[1].Value
} | ConvertTo-Json -Compress
"""))
    if (not shaders.isolated() or not stamp["backend"] or stamp["failed"]
            or (render == "complementary" and not stamp["gpu"])
            or any(stamp[key] != (render == "complementary") for key in ("iris", "sodium", "pack", "pipeline"))):
        raise RuntimeError(f"渲染器与计划不符，保留当前现场 {stamp}")
    return dict(stamp, render=render)


def workspace_stamp():
    result = hashlib.sha256()
    for base in (lab.HOME_LAB, lab.PREVIEW):
        for path in sorted([*list((base/"world").rglob("*")), base/"lighting", base/"selection.json"]):
            if path.is_symlink():
                raise ValueError("实验室场地不能含链接")
            if path.is_file():
                result.update(str(path.relative_to(base.parent)).encode() + b"\0")
                result.update(bytes.fromhex(checkpoint.sha(path)))
    return result.hexdigest()


def host_cpu(stamp, warnings):
    """Compare aggregate CPU time to an independent load sample, without averaging them."""
    load, busy, idle = (stamp.get(k) for k in ("cpu", "processorTime", "idleTime"))
    def valid(value):
        return type(value) in (float, int) and 0 <= value <= 100
    if valid(busy) and valid(idle) and abs(busy + idle - 100) <= 15:
        # The two WMI samples need not be simultaneous. A high LoadPercentage
        # alone is inconclusive, particularly on a large logical CPU count.
        pressure = max(busy, 100 - idle)
        if valid(load) and abs(load - pressure) >= 30:
            warnings.append("CPU 负载与总占用读数相差较大")
    else:
        warnings.append("总占用缺失或与空闲时间不符")
        pressure = load if valid(load) else None
    if pressure is None or pressure > 70:
        warnings.append("宿主 CPU 较忙或不可读")
    return pressure


def host():
    # Inspect only aggregate counters. No window titles or other process details.
    stamp = json.loads(cj._ps(r"""
Add-Type -AssemblyName System.Windows.Forms
$os = Get-CimInstance Win32_OperatingSystem
$cpu = Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average
$all = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -ErrorAction SilentlyContinue
@{ availableMiB=[int]($os.FreePhysicalMemory/1024)
   power=[int][Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus
   cpu=$cpu.Average
   processorTime=$all.PercentProcessorTime
   idleTime=$all.PercentIdleTime
} | ConvertTo-Json -Compress
"""))
    guest = server.host_sample(str(os.getpid()))
    stamp.update(guestAvailableMiB=guest["memoryKiB"]["MemAvailable"]//1024,
                 pressureUs=guest["pressureUs"], epochMs=time.time_ns()//1000000)
    warnings = []
    if stamp["power"] != 1:
        warnings.append("未确认接通电源")
    stamp["cpuBusy"] = host_cpu(stamp, warnings)
    if stamp["availableMiB"] < 3072 or stamp["guestAvailableMiB"] < 3072:
        warnings.append("可用内存较低")
    return dict(stamp, warnings=warnings)


def ready():
    for isolated in (False, True):
        for render in ("vanilla", "complementary"):
            with environment(render, isolated):
                if cj.status() is not None:
                    raise RuntimeError("已有专用客户端在运行，未关闭已有实例")
    if not client.JAR.is_file():
        raise ValueError("请先构建专用 Observer 模组")


def session_dir(dest):
    return dest/read(dest/"ok-00.json")["session"]


def sealed(dest):
    return study.finished(dest, 0) and (session_dir(dest)/"isolation.json").is_file()


def controller_id(root):
    """A dead controller cannot leave a live lease, even after an unclean exit."""
    lock = root/"controller.lock"
    if not lock.is_file():
        return None
    with os.fdopen(os.open(lock, os.O_RDONLY | os.O_NOFOLLOW), "rb") as stream:
        try:
            fcntl.flock(stream, fcntl.LOCK_SH | fcntl.LOCK_NB)
        except BlockingIOError:
            generation = stream.read(33).decode("ascii")
            if re.fullmatch("[0-9a-f]{32}", generation):
                return generation
    return None


def pause_pending(root, generation):
    path = root/"pause.json"
    return bool(generation and path.is_file() and not path.is_symlink()
                and read(path)["generation"] == generation)


def request_pause(root):
    generation = controller_id(root)
    if generation is None:
        raise ValueError("该批次没有运行中的调度器，请用 --status 检查")
    checkpoint.save(root/"pause.json", dict(generation=generation, epochMs=time.time_ns()//1000000))
    return dict(batch=root.name, requested=True, message="当前轮结束后归档并关闭本次双端进程")


@contextmanager
def controller(root, stop):
    generation = secrets.token_hex(16)
    fd = os.open(root/"controller.lock", os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "r+b") as lease:
        fcntl.flock(lease, fcntl.LOCK_EX | fcntl.LOCK_NB)
        lease.truncate(0)
        lease.write(generation.encode("ascii"))
        lease.flush()

        def check():
            stop()
            if pause_pending(root, generation):
                raise study.StopRequested
        yield check


def status(root, trials):
    rows = []
    for i, plan in enumerate(trials):
        dest = group(root, i)
        done = sealed(dest)
        last = next(iter(sorted(dest.glob("session-[0-9][0-9][0-9]"), reverse=True)), None)
        count = 0
        if last and not last.is_symlink():
            count = sum((last/f"client-00/live-{j:03}/checked.json").is_file()
                        for j in range(1, 1+len(plan["sequence"])))
        rows.append(dict(index=i, profile=plan["profile"], repetition=plan["repetition"],
                         checked=count, total=len(plan["sequence"]), sealed=done))
    generation = controller_id(root)
    return dict(batch=root.name, running=generation is not None,
                pauseRequested=pause_pending(root, generation), groups=rows)


def fingerprint(folder):
    # A receipt includes the complete attempt. Never silently merge interrupted trials.
    return {str(p.relative_to(folder)): checkpoint.sha(p) for p in sorted(folder.rglob("*"))
            if p.is_file() and p.name not in ("lab.jfr", "isolation.json")}


def interrupted(root, trials):
    """Only the latest attempt of the first unsealed trial may still own processes."""
    for i, trial in enumerate(trials):
        dest = group(root, i)
        if sealed(dest):
            continue
        attempt = max(dest.glob("session-[0-9][0-9][0-9]"), default=None)
        if (not attempt or (attempt/"recovered.json").exists()
                or not (attempt/"jvm.json").is_file()):
            break
        private = list(attempt.glob("vm-*"))
        if len(private) != 1 or private[0].is_symlink() or not private[0].is_dir():
            break
        return trial, attempt, private[0]
    raise ValueError("没有可收尾的中断副本，请用 --status 查看进度")


def check_server(folder):
    lab.ensure_owner()
    witness = lab.control_witness()
    recorded = read(folder/"jvm.json")
    if not witness or any(witness[key] != recorded[key] for key in ("pid", "start")):
        raise RuntimeError("专用服进程或启动时间已变，保留现场")


def recover(root, trials):
    with (lab.HOME_LAB/"lock").open("a+b") as lock, sampling.quiet_builds(True):
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        trial, folder, base = interrupted(root, trials)
        original = lab.ROOT, lab.PACK, lab.LOG
        out = folder/"client-00"
        lab.ROOT, lab.PACK, lab.LOG = base, base/"world/datapacks/mcfx.zip", base/"console.log"
        try:
            with environment(trial["render"]), study.settings():
                if lab.running():
                    check_server(folder)
                vm = cj.status()
                if vm is not None:
                    if not (out/"startup.json").is_file() or vm != read(out/"startup.json"):
                        raise RuntimeError("当前客户端与中断记录不一致，未关闭实例")
                    cj.archive(vm, out)
                if lab.running():
                    check_server(folder)
                    try:
                        clocktrace.snapshot_jfr(base, "session")
                    except Exception as exc:
                        server.progress(f"快照失败，保留退出录制。{exc}")
                    check_server(folder)
                    lab.stop()
                if not (folder/"archive.json").exists() and not (folder/"mcfx-clock.tsv").exists():
                    server.archive_trial(base, folder)
                receipt = dict(batch=root.name, attempt=str(folder.relative_to(root)),
                               checked=len(list(out.glob("live-*/checked.json"))),
                               archived=(folder/"archive.json").exists(), sealed=False)
                checkpoint.save(folder/"recovered.json", receipt)
                return receipt
        finally:
            lab.ROOT, lab.PACK, lab.LOG = original


def run(root, trials, stop, min_free_mib=0):
    pending = [i for i in range(len(trials)) if not sealed(group(root, i))]
    if pending:
        ready()
    for i, plan in enumerate(trials):
        dest = group(root, i)
        if i not in pending:
            continue
        stop()
        with environment(plan["render"], pacing=plan["profile"] if "pacing" in plan else ""):
            attempt = len(list(dest.glob("session-*")))
            witness = dest/f"witness-{attempt:03}.json"
            stamp = host()
            server.progress(f'隔离 {i+1}/{len(trials)} {plan["profile"]}，预检 {stamp["warnings"] or "正常"}')
            if min(stamp["availableMiB"], stamp["guestAvailableMiB"]) < min_free_mib:
                checkpoint.save(root/f"low-memory-{time.time_ns()}.json",
                                dict(index=i, host=stamp, minFreeMiB=min_free_mib))
                server.progress(f"可用内存低于设定的 {min_free_mib} MiB，未启动新一组")
                raise study.StopRequested
            stop()
            before = workspace_stamp()
            checkpoint.save(witness, dict(before=before, host=stamp))
            # An interrupted final seal is an incomplete JVM attempt too.
            marker = dest/"ok-00.json"
            if marker.exists():
                marker.rename(dest/f"incomplete-{attempt:03}.json")
            try:
                study.session(dest, plan, stop)
            finally:
                after = workspace_stamp()
                checkpoint.save(witness, dict(before=before, after=after, host=stamp))
                if before != after:
                    raise RuntimeError("常用场地在采样期间发生变化，停止后续批次")
            folder = session_dir(dest)
            checkpoint.save(folder/"isolation.json", fingerprint(folder))


def main(argv):
    parser = argparse.ArgumentParser(description="独立场地、独立配置，按双端 JVM 代次复测播放稳定性",
                                     allow_abbrev=False)
    parser.add_argument("--blank", type=Path)
    parser.add_argument("--pack", type=Path)
    parser.add_argument("--full-pack", type=Path, help="另加完整作品进入帧同步实验，--pack 为简约版")
    parser.add_argument("--profiles", help="常规 " + ",".join(PROFILES) + "。帧同步 window,cap60,vsync,fullscreen 及 shader- 同名组，默认不进全屏")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--view", choices=lab.VIEWS, default="side")
    parser.add_argument("--aim", type=float, default=3.15)
    parser.add_argument("--tail", type=int, default=80)
    parser.add_argument("--min-free-mib", type=int, default=0, help="每组启动前 Windows 与 WSL 所需可用内存，默认只记录")
    action = parser.add_mutually_exclusive_group()
    action.add_argument("--recover")
    action.add_argument("--resume")
    action.add_argument("--status")
    action.add_argument("--pause")
    action.add_argument("--report")
    args = parser.parse_args(argv)
    if not args.profiles:
        args.profiles = ("window,cap60,vsync,shader-window,shader-cap60,shader-vsync"
                         if args.full_pack else "base,server,client,shader")
    name = args.status or args.resume or args.report or args.recover or args.pause
    if args.min_free_mib < 0:
        raise ValueError("可用内存下限不能为负数")
    if name is not None:
        options = [a.split("=", 1)[0] for a in argv if a.startswith("--")]
        if args.resume is not None and "--min-free-mib" in options:
            options.remove("--min-free-mib")
        if len(options) != 1:
            raise ValueError("已有批次不能改变采样计划，续测可设置 --min-free-mib")
    if args.status is not None:
        return status(*open_batch(args.status, verify=False))
    if args.pause is not None:
        return request_pause(open_batch(args.pause, verify=False)[0])
    if args.report is not None:
        import isolation_report
        root, trials = open_batch(args.report)
        if "pacing" in trials[0]:
            import pacing
            return pacing.write(root, trials)
        return isolation_report.write(root, trials)
    if lab.ROOT != lab.HOME_LAB:
        raise ValueError("隔离测试不能在预览模式下运行")
    if args.recover is not None:
        return recover(*open_batch(args.recover))
    with server.exclusive(), study.settings(), study.graceful_stop() as stop:
        root, trials = open_batch(args.resume) if args.resume is not None else create(args)
        server.progress(f"隔离批次 {root.name}")
        try:
            with controller(root, stop) as check:
                run(root, trials, check, args.min_free_mib)
            return status(root, trials)
        except study.StopRequested:
            server.progress(f"已安全停止，续测请使用 --resume {root.name}")
            raise SystemExit(130) from None
