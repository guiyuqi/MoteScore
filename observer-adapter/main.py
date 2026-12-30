"""Automate a dedicated MoteScore lab and its Windows observer."""
import argparse
import fcntl
import json
import os
import signal
from pathlib import Path
import subprocess
import sys
import zipfile

import client
import client_jvm
import batch
import lab
import review


def main():
    if sys.argv[1:2] == ["incident-report"]:
        import anomaly
        return anomaly.main(sys.argv[2:])
    if sys.argv[1:2] == ["isolate"]:
        import isolation
        return isolation.main(sys.argv[2:])
    if sys.argv[1:2] == ["pulse-report"]:
        import pulse
        return pulse.main(sys.argv[2:])
    if sys.argv[1:2] == ["transport-report"]:
        import transport_report
        return transport_report.main(sys.argv[2:])
    if sys.argv[1:2] == ["marker-study"]:
        import marker_study
        return marker_study.main(sys.argv[2:])
    if sys.argv[1:2] == ["jobs"]:
        import jobs
        return jobs.main(sys.argv[2:])
    if sys.argv[1:2] == ["io-report"]:
        import io_report
        return io_report.main(sys.argv[2:])
    if sys.argv[1:2] == ["allocation-report"]:
        import allocation_report
        return allocation_report.main(sys.argv[2:])
    if sys.argv[1:2] == ["client-report"]:
        import client_report
        return client_report.main(sys.argv[2:])
    if sys.argv[1:2] == ["client-study"]:
        import client_study
        return client_study.main(sys.argv[2:])
    if sys.argv[1:2] == ["memory"]:
        import memory_lab
        return memory_lab.main(sys.argv[2:])
    parser = argparse.ArgumentParser(description="MCFX 本地粒子调试服和 Windows 观察者。内存长测使用 memory --help")
    parser.add_argument("action", choices=["terrain","start", "status", "stop", "clear", "deploy", "play",
                                           "client", "join", "shot", "review", "compare", "report",
                                           "build-mod", "profile", "profile-status", "profile-report", "optimize"])
    parser.add_argument("pack", nargs="?", type=Path, help="已信任的 MCFX ZIP，省略则沿用上次部署")
    parser.add_argument("after", nargs="?", type=Path, help="compare 修改后的 ZIP")
    parser.add_argument("--before-scene", help="compare 修改前场景 ID")
    parser.add_argument("--views", help="多机位列表，逗号分隔")
    parser.add_argument("--project", type=Path, help="直接从 MCFX 工程发布指定场景")
    parser.add_argument("--scene", help="选中一个场景 ID")
    parser.add_argument("--view", choices=lab.VIEWS)
    parser.add_argument("--aim", type=float, default=2, help="相对效果原点的对焦高度，单位为格")
    parser.add_argument("--lighting", choices=["studio", "day", "night"])
    parser.add_argument("--times", help="相对播放开始的秒数，逗号分隔")
    parser.add_argument("--ticks", help="profile 精确截图的零基 Tick，逗号分隔")
    parser.add_argument("--fresh", action="store_true", help="MCFX_PREVIEW=1 下用当前 ZIP 建立隔离场地，仅首次 start")
    parser.add_argument("--client-jvm", choices=client_jvm.PRESETS,
                        help="client 专用播放配置，只对本次新启动的观察者生效，不启用详细记录")
    parser.add_argument("--jvm", choices=lab.JVM_PRESETS, help="专用实验服初始堆和回收器配置，仅用于 start")
    parser.add_argument("--jfr", action="store_true", help="start --timing 时启用滚动 JFR")
    parser.add_argument("--deployment", choices=("auto", "reload", "resident"),
                        help="profile 部署策略，逐包复用、每轮强制重载或多包常驻")
    parser.add_argument("--timing", action="store_true", help="启用双端时钟，需要从停服状态启动或已带探针")
    parser.add_argument("--delivery", action="store_true", help="实测粒子协议字节、服务端发射与客户端逐刻生成耗时，自动启用双端时钟")
    parser.add_argument("--avoid-save", action="store_true", help="实时采样前避开即将发生的自动存档，最多等 30 秒，需要实验服计时探针")
    build_policy = parser.add_mutually_exclusive_group()
    build_policy.add_argument("--concurrent-builds", action="store_true", help="压力对照允许并发构建，覆盖 --timing 默认的独占采样")
    build_policy.add_argument("--quiet-builds", action="store_true", help="采样时独占工作区构建锁，避免并行构建干扰")
    parser.add_argument("--calibrate",action="store_true",help="在 profile 精确回放记录各粒子首批寿命、颜色、位移和渲染队列")
    parser.add_argument("--tail", type=int, help="余辉观测 Tick 数，默认 100")
    parser.add_argument("--runs", type=int, help="每个机位性能测试次数，默认 2，0 仅精确采样")
    parser.add_argument("--max-rounds", type=int, help="优化候选轮数上限，默认 3")
    parser.add_argument("--baseline", type=Path, help="复用同一真源、依赖和采样设置的完整 baseline 目录")
    parser.add_argument("--resume", type=Path, help="profile 按批次目录复核并续测，optimize 复用完整基线和相同候选")
    parser.add_argument("--compact", action="store_true", help="profile 预览引用批次内图片，节省磁盘空间")
    parser.add_argument("--stop-after", type=int, help="profile 新完成指定轮数后暂停并恢复实验服，可接着续测")
    parser.add_argument("--retention", type=float, help="最低关键帧亮区与色彩能量保留比例，默认 0.78")
    parser.add_argument("--frame-ms", type=float, help="帧间隔 P95 目标，默认 16.67 ms")
    parser.add_argument("--region", type=int, nargs=6, metavar=("X","Y","Z","R","DOWN","UP"),
                        help="terrain 采集中心、水平半径、下方和上方层数")
    parser.add_argument("--local-world", action="store_true",
                        help="仅从专用 Observer 已打开的单人世界读取，不连接实验服")
    parser.add_argument("--middle", type=Path, help="profile 两个 ZIP 中间加入一个独立对照包，按 A/B/C 顺序采样")
    args = parser.parse_args()
    if args.client_jvm and args.action != "client":
        parser.error("--client-jvm 仅用于 client")
    if args.deployment and (args.action != "profile" or args.resume):
        parser.error("--deployment 只用于新 profile，续测沿用原始条件")
    if args.fresh and (args.action != "start" or not args.pack or lab.ROOT != lab.PREVIEW):
        parser.error("--fresh 需要 MCFX_PREVIEW=1 和 start 作品.zip")
    if args.jvm or args.jfr:
        if args.action != "start" or (args.pack and not args.fresh) or args.project:
            parser.error("--jvm 和 --jfr 只用于单独启动实验服")
        if args.jfr:
            if not args.timing:
                parser.error("--jfr 需要 --timing")
            os.environ["MCFX_JFR"] = "1"
            args.jvm = args.jvm or "default"
    if args.compact and args.action != "profile":
        parser.error("--compact 仅用于 profile")
    if args.stop_after is not None and (args.action != "profile" or args.stop_after < 1):
        parser.error("--stop-after 仅用于 profile，轮数必须大于零")
    if args.action == "profile-status":
        if len(sys.argv) != 3 or not args.pack:
            parser.error("profile-status 需要一个本地批次目录")
        args.resume = args.pack
        args.pack = None
    elif args.resume and args.action == "profile":
        if (args.compact or args.pack or args.after or args.project or args.middle or args.before_scene or args.scene or
                args.views or args.view or args.timing or args.avoid_save or args.quiet_builds or args.concurrent_builds or
                args.calibrate or args.ticks is not None or args.tail is not None or args.runs is not None or
                args.lighting or any(x.split("=", 1)[0] == "--aim" for x in sys.argv)):
            parser.error("profile --resume 读取原始数据包快照和采集参数，请勿重复指定")
    if args.resume and args.action not in ("profile", "profile-status", "optimize"):
        parser.error("--resume 仅用于 profile 或 optimize")
    if args.middle and (args.action!="profile" or not args.after or not args.pack or args.project):
        parser.error("--middle 仅用于 profile 两个独立 ZIP 的三组对照")
    if args.local_world and args.action != "terrain":
        parser.error("--local-world 仅用于 terrain")
    if (args.region is not None) != (args.action == "terrain"):
        parser.error("terrain 需要 --region X Y Z R DOWN UP")
    action = args.action
    if args.calibrate and action != "profile":
        parser.error("--calibrate 只适用于 profile")
    if action not in ("profile","optimize") and any(a is not None for a in (args.ticks, args.tail, args.runs)):
        parser.error("--ticks、--tail 和 --runs 仅用于 profile 或 optimize")
    if action != "optimize" and any(a is not None for a in (args.baseline, args.max_rounds, args.retention, args.frame_ms)):
        parser.error("--max-rounds、--retention 和 --frame-ms 仅用于 optimize")
    if action == "optimize":
        if args.resume and args.baseline:
            parser.error("--baseline 和 --resume 只需其一")
        if args.resume:
            args.baseline = args.resume / "baseline"
        if (args.times is not None or args.after or args.before_scene or
                not ((args.pack and not args.project and not args.scene) or
                     (args.project and args.scene and not args.pack))):
            parser.error("optimize 需要 .scene.json 或 --project 与 --scene")
        args.max_rounds = 3 if args.max_rounds is None else args.max_rounds
        args.retention = .78 if args.retention is None else args.retention
        args.frame_ms = 16.67 if args.frame_ms is None else args.frame_ms
        if not (1 <= args.max_rounds <= 6 and 0 < args.retention <= 1 and 1 <= args.frame_ms <= 1000):
            parser.error("轮数应为 1 至 6，画面保留比例应在 (0,1]，帧间隔应为 1 至 1000 ms")
    if args.delivery:
        if action != "profile" or args.runs == 0:
            parser.error("--delivery 需要带实时轮次的 profile")
        os.environ["MCFX_TRANSPORT"] = "1"
        os.environ["MCFX_DELIVERY"] = "1"
        args.timing = True
    if args.avoid_save:
        if action != "profile":
            parser.error("--avoid-save 仅用于 profile")
        os.environ["MCFX_AVOID_SAVE"]="1"
    if action == "profile" and (args.quiet_builds or args.avoid_save) and not lab.running():
        os.environ.setdefault("MCFX_TIMING", "1")
    if args.timing:
        if action not in ("start","profile"):
            parser.error("--timing 仅用于 start 和 profile")
        os.environ["MCFX_TIMING"]="1"
    if args.concurrent_builds and action != "profile":
        parser.error("--concurrent-builds 仅用于 profile")
    if action == "profile" and not args.resume and os.getenv("MCFX_TIMING") == "1" and not args.concurrent_builds:
        args.quiet_builds = True
    if args.quiet_builds and action != "profile":
        parser.error("--quiet-builds 仅用于 profile")
    if action == "build-mod":
        return client.build_mod()
    if action == "profile-report":
        if not args.pack or args.after or args.project:
            parser.error("profile-report 需要采样目录")
        from telemetry import build
        return build(args.pack.resolve())
    if action == "report":
        if not args.pack or args.after or args.project:
            parser.error("report 需要批次目录")
        from report import build
        return build(args.pack.resolve())
    if action == "profile":
        if args.times is not None or (args.after and (not args.pack or args.project)):
            parser.error("profile 需要独立 ZIP、两个 ZIP 或 --project，按 --ticks 采样")
        if args.before_scene and not (args.project or args.after):
            parser.error("--before-scene 需要 --project 或第二个 ZIP")
    elif action == "compare":
        if (args.project and not args.before_scene) or (not args.project and not args.after):
            parser.error("compare 需要两个 ZIP，或 --project、--before-scene 和 --scene")
    elif args.after or args.before_scene:
        parser.error("第二个包和 --before-scene 只用于 compare")
    if args.views is not None and (not args.views or args.view or action not in ("review", "compare", "profile", "optimize")):
        parser.error("--views 只用于 review、compare、profile 和 optimize，需给出机位且不可与 --view 同用")
    if action == "compare" and args.view:
        args.views = args.view
    args.view = args.view or "front"
    if args.lighting and action not in ("review", "compare", "shot", "join", "profile", "optimize"):
        parser.error("--lighting 仅用于 review、compare、shot、join、profile、optimize")
    if (args.pack or args.project) and action not in ("deploy", "review", "compare", "play", "start", "profile", "optimize"):
        parser.error("该操作不接受数据包")
    if args.project and (args.pack or not args.scene):
        parser.error("--project 需要 --scene，不可同时给 ZIP")
    if action == "deploy" and not (args.pack or args.project):
        parser.error("deploy 需要 MCFX ZIP 或 --project 与 --scene")
    if not -64 <= args.aim <= 128:
        parser.error("对焦高度必须在 -64~128 格")
    times = None
    multi = action == "compare" or args.views
    if action in ("review", "compare") and (args.times is not None or not multi):
        times = [float(t) for t in (args.times if args.times is not None else "0.5,1.5,3").split(",")]
        if not 1 <= len(times) <= 32 or times != sorted(set(times)) or not all(0 <= t <= 120 for t in times):
            parser.error("--times 需要 1 至 32 个递增的 0~120 秒采样时间")
    os.umask(0o077)
    if action == "profile-status":
        # Readers only consume atomically committed checkpoints. Do not
        # block an active experiment or change the server to inspect progress.
        import sampling
        status = sampling.run(args)
        status["labBusy"] = False
        if (lab.HOME_LAB / "lock").is_file():
            with (lab.HOME_LAB / "lock").open("rb") as lock:
                try:
                    fcntl.flock(lock, fcntl.LOCK_SH | fcntl.LOCK_NB)
                except BlockingIOError:
                    status["labBusy"] = True
        if status["labBusy"] and status["needsRollback"]:
            status["needsRollback"] = None  # Active rollback guard, not a crash diagnosis.
        return status
    lab.ROOT.mkdir(parents=True, exist_ok=True)
    lab.HOME_LAB.mkdir(parents=True, exist_ok=True)
    with (lab.HOME_LAB / "lock").open("a+b") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        lab.ensure_owner()
        if args.fresh:
            lab.fresh_world(args.pack, args.scene)
            args.pack = None
        if action in ("optimize", "profile"):
            def interrupted(signum, frame):
                signal.signal(signum, signal.SIG_DFL)
                raise SystemExit("收到终止信号，停止采样并恢复部署")
            signal.signal(signal.SIGTERM, interrupted)
        if action == "optimize":
            import optimize
            return optimize.run(args)
        if action == "profile":
            import sampling
            return sampling.run(args)
        if multi:
            return batch.run(args, times)
        if action == "terrain":
            import terrain
            return terrain.capture(args.region, args.local_world)
        if action == "client":
            if args.client_jvm:
                vm = client_jvm.launch(args.client_jvm, detailed=False, jfr=False, playback=True)
                return dict(client=client.Inspector().state(), jvm=vm)
            return client.ensure().state()
        if action == "stop":
            return lab.stop()
        if action == "clear":
            lab.command("scoreboard players set #record mcfx_lab 0")
            lab.command("scoreboard players set #busy mcfx_lab 0")
            return lab.clear()
        if action == "status" and not lab.running():
            return {"running": False}
        if args.project:
            info = lab.publish(args.project, args.scene)
        elif args.pack:
            info = lab.deploy(args.pack, args.scene)
        else:
            lab.start(jvm=args.jvm)
            info = lab.current(args.scene)
        if action != "status":
            lab.select(info)
        result = {"address": client.ADDRESS, "players": lab.command("list"), "pack": info}
        if action == "status":
            try:
                result["client"] = client.Inspector().state()
            except (OSError, RuntimeError) as exc:
                result["client_error"] = str(exc)
        if action == "play":
            result["play"] = lab.play(info)
        if action in ("join", "shot", "review"):
            inspector = review.connect(args.view, args.aim)
            result["lighting"] = lab.stage(args.lighting)
            result["players"] = lab.command("list")
            if action == "join":
                result["client"] = inspector.state()
            else:
                result.update(review.capture(inspector, info, args.view, times))
        return result


if __name__ == "__main__":
    try:
        print(json.dumps(main(), ensure_ascii=False, indent=2))
    except BlockingIOError:
        sys.exit("当前正在运行其他审阅任务，请稍后重试")
    except (OSError, RuntimeError, ValueError, KeyError, zipfile.BadZipFile, subprocess.CalledProcessError) as exc:
        sys.exit(f"粒子调试失败：{exc}")
