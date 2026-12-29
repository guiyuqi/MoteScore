"""Local Observer jobs. Only the detached worker owns the sampling lock and JVMs."""
import argparse
import datetime
import fcntl
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import traceback

import checkpoint
import incidents
import client_study as study
import lab
import memory_lab as server

ROOT = lab.HOME_LAB / "jobs"
ACTIVE = ("starting", "running")
PLANS = {"client-study": "plan.json", "memory": "matrix.json"}


def now():
    return datetime.datetime.now().astimezone().isoformat(timespec="seconds")


def folder(base, name):
    if not re.fullmatch(r"[0-9]{8}-[0-9]{6}-[0-9]{6}", name):
        raise ValueError("需要本机 Observer 批次编号")
    path = base/name
    if path.resolve() != path:
        raise ValueError("工作目录不能包含符号链接")
    return path


def read(job):
    path = job/"state.json"
    if path.is_symlink():
        raise ValueError("任务记录不能是链接")
    row = json.loads(path.read_bytes())
    if (row["job"] != job.name or row["batch"] != job.name or row["kind"] not in PLANS
            or not re.fullmatch("[0-9a-f]{32}", row["generation"])):
        raise ValueError("任务身份不符")
    return row


def log_path(job, row):
    return job/(row["generation"] + ".log")


def pause_path(job, row):
    return job/(row["generation"] + ".pause")


def snapshot(job, row):
    value = dict(row, log=str(log_path(job, row)), page=str(job/"index.html"))
    if row["state"] in ACTIVE and pause_path(job, row).exists():
        value["state"] = "pausing"
    return value


def save(job, row):
    row["updated"] = now()
    checkpoint.save(job/"state.json", row)
    render(job, snapshot(job, row))


def render(job, value):
    template = Path(__file__).with_name("jobs.html").read_text()
    data = json.dumps(value, ensure_ascii=False).replace("<", r"\u003c")
    with checkpoint.staged(job/"index.html") as out:
        out.write(template.replace("__DATA__", data).encode())


def finish(job, row, state, error=None):
    row.update(state=state, error=error, ended=now(), etaSeconds=None)
    row["history"].append(dict(started=row["started"], ended=row["ended"], state=state,
                               log=str(log_path(job, row)), error=error))
    save(job, row)


def lock(job):
    return open(job/"worker.lock", "a+b", opener=lambda p, flags: os.open(p, flags | os.O_NOFOLLOW, 0o600))


def recover(job):
    """Called only with the job lock. A lost worker cannot own this descriptor."""
    row = read(job)
    if row["state"] in ACTIVE:
        for group in row["groups"]:
            group["current"] = None
        progress(row, row["groups"])
        finish(job, row, "interrupted", "后台进程退出，检查日志及专用服状态后再续测")
    return row


def status(job):
    with lock(job) as guard:
        try:
            fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            row = read(job)
        else:
            row = recover(job)
    return snapshot(job, row)


def batch(row):
    root = folder(study.ROOT if row["kind"] == "client-study" else lab.HOME_LAB/"memory", row["batch"])
    path = root/PLANS[row["kind"]]
    if path.is_symlink() or checkpoint.sha(path) != row["plan"]:
        raise ValueError("长测计划已变化，拒绝续测")
    return root


def progress(row, groups):
    """Count contiguous receipts in the current JVM only, plus sealed groups."""
    done = total = sealed = 0
    seconds = 0
    for g in groups:
        current = next((a for a in g["attempts"] if a["session"] == g["current"]), None)
        if g["sealed"] and not any(a["phase"] == "已封存" and a["completed"] == g["total"]
                                   for a in g["attempts"]):
            raise ValueError(f"第 {g['index']+1} 组封存标记与逐轮回执不一致")
        count = g["total"] if g["sealed"] else (current["completed"] if current else 0)
        g["completed"] = count
        total += g["total"]
        done += count
        sealed += g["sealed"]
        rate = current.get("observedSeconds") if current else None
        seconds += (g["total"] - count) * (rate or g["roundSeconds"])
    row.update(groups=groups, progress=dict(completed=done, total=total, sealed=sealed, groups=len(groups)),
               etaSeconds=round(seconds))


def pace(item, path, first):
    # Exclude startup, exact calibration and warmup. Never cross JVM sessions.
    n = item["completed"]
    if n > 1:
        a = (path/f"live-{first:03}/checked.json").stat().st_mtime
        b = (path/f"live-{first+n-1:03}/checked.json").stat().st_mtime
        if b > a:
            item["observedSeconds"] = round((b-a)/(n-1), 3)


def client_groups(root, plan, session):
    groups = study.status(root)["groups"]
    for g, spec in zip(groups, plan["clients"], strict=True):
        g.update(current=session, roundSeconds=plan["length"]/20, server=plan["jvm"], detailed=spec["detailed"])
        for item in g["attempts"]:
            if item["session"] == session:
                out = root/session/f"client-{g['index']:02}"
                if item["phase"] == "启动或逐刻基准":
                    calibrated = len(list(out.glob("exact-*/raw.json")))
                    item["phase"] = "预热中" if (out/"reference.json").exists() else f"逐刻基准 {calibrated}/2"
                pace(item, out, 1)
    return groups


def memory_groups(root, plans, current):
    groups = []
    for i, plan in enumerate(plans):
        out, sealed = server.attempt(root, i, plan)
        total = len(plan["sequence"])
        attempts = []
        for run in sorted(out.parent.glob("attempt-*")):
            if not run.is_dir() or run.is_symlink():
                continue
            n = 0
            while n < total and (run/f"live-{n:03}/checked.json").is_file():
                n += 1
            if sealed and run == out:
                phase = "已封存"
            elif not current or current[i] != run.name:
                phase = "中断留档"
            else:
                phase = "等待归档" if n == total else "已采样" if n else "启动或逐刻基准"
            item = dict(session=run.name, phase=phase, completed=n)
            if current and current[i] == run.name:
                pace(item, run, 0)
            if n:
                last = run/f"live-{n-1:03}/checked.json"
                result = json.loads(last.read_bytes())
                stats = result["clientFrames"]
                item.update(lastFrameMaxMs=stats["worst"], lastOver50=stats["over"][0],
                            lastIntervalMaxMs=result["longest"]["elapsedMs"], lastStalls=len(result["stalls"]))
            attempts.append(item)
        groups.append(dict(index=i, preset=plan["mode"], server=plan["jvm"], total=total,
                           roundSeconds=plan["length"]/20, sealed=sealed,
                           current=current[i] if current else None, attempts=attempts))
    return groups


def run(job, row):
    with server.exclusive(), study.graceful_stop() as interrupted:
        root = batch(row)
        if row["kind"] == "client-study":
            plan = study.resume(root)
            session = f"session-{len(list(root.glob('session-*'))):03}"

            def groups(active):
                return client_groups(root, plan, session if active else None)

            def measure():
                with study.settings():
                    study.session(root, plan, check_stop)
        else:
            plans, paths = server.matrix_load(root)
            attempts = [server.attempt(root, i, p)[0].name for i, p in enumerate(plans)]

            def groups(active):
                return memory_groups(root, plans, attempts if active else None)

            def measure():
                server.measure(root, plans, paths, check_stop)

        def check_stop():
            progress(row, groups(True))
            save(job, row)
            interrupted()
            if pause_path(job, row).exists():
                raise study.StopRequested

        row.update(state="running")
        row["incidents"] = incidents.catalog(job)
        try:
            with incidents.collecting(job, row, root):
                measure()
        finally:
            # Unsealed fragments are retained in attempts but cannot be reused.
            progress(row, groups(False))
        if not all(g["sealed"] for g in row["groups"]):
            raise RuntimeError("有未封存的进程组，请查阅采集日志")


def worker(name, generation, fd):
    job = folder(ROOT, name)
    if not os.path.samestat(os.fstat(fd), (job/"worker.lock").lstat()):
        raise RuntimeError("后台任务锁不符")
    os.set_inheritable(fd, False)
    fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    row = read(job)
    if row["generation"] != generation or row["state"] != "starting":
        raise RuntimeError("后台任务代次不符")
    server.progress(f"开始 {row['kind']} 批次 {name}")
    try:
        run(job, row)
    except study.StopRequested:
        server.progress("已按轮次边界暂停，下次续测将重跑未封存组")
        finish(job, row, "paused")
    except BaseException as exc:
        traceback.print_exc()
        finish(job, row, "failed", f"{type(exc).__name__} {exc}")
        return 1
    else:
        server.progress("全部组已封存")
        finish(job, row, "completed")
    return 0


def launch(job, row=None):
    if lab.ROOT != lab.HOME_LAB:
        raise ValueError("后台实验不能使用预览服")
    with lock(job) as guard:
        fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if row is None:
            row = recover(job)
            if row["state"] == "completed":
                raise ValueError("该任务已经完成")
        root = batch(row)
        if row["kind"] == "client-study":
            progress(row, client_groups(root, study.resume(root), None))
        else:
            progress(row, memory_groups(root, server.matrix_load(root)[0], None))
        row.update(generation=secrets.token_hex(16), started=now(), state="starting", ended=None, error=None)
        with log_path(job, row).open("xb") as log:
            save(job, row)
            try:
                fd = guard.fileno()
                subprocess.Popen([sys.executable, "-u", str(Path(__file__).resolve()),
                                  job.name, row["generation"], str(fd)],
                                 stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                 start_new_session=True, pass_fds=(fd,))
            except OSError as exc:
                finish(job, row, "failed", str(exc))
                raise
    return snapshot(job, row)


def start(kind, argv):
    if lab.ROOT != lab.HOME_LAB:
        raise ValueError("后台实验不能使用预览服")
    args = study.arguments(argv) if kind == "client-study" else server.arguments(argv)
    if kind == "memory":
        if args.resume and re.fullmatch(r"[0-9]{8}-[0-9]{6}-[0-9]{6}", str(args.resume)):
            args.resume = folder(lab.HOME_LAB/"memory", str(args.resume))
        root = server.prepare(args)
        if args.resume:
            server.matrix_load(root)
    elif args.status is not None:
        raise ValueError("请用 client-study --status 或 jobs status 查看进度")
    elif args.resume is not None:
        if len(argv) != 2 or argv[0] != "--resume":
            raise ValueError("续测仅接受 --resume 批次编号")
        root = folder(study.ROOT, args.resume)
        study.resume(root)
    else:
        root, _ = study.create(args)
    job = folder(ROOT, root.name)
    if job.exists():
        raise ValueError(f"批次已登记，请使用 jobs resume {job.name}")
    job.mkdir(parents=True, mode=0o700)
    row = dict(job=root.name, batch=root.name, kind=kind, history=[], plan=checkpoint.sha(root/PLANS[kind]))
    return launch(job, row)


def main(argv):
    os.umask(0o077)
    p = argparse.ArgumentParser(description="Observer 后台长测，按完整 JVM 组续测", allow_abbrev=False)
    commands = p.add_subparsers(dest="action", required=True)
    create = commands.add_parser("start", help="新建或纳入既有批次，后续参数沿用原命令")
    create.add_argument("kind", choices=PLANS)
    create.add_argument("options", nargs=argparse.REMAINDER)
    commands.add_parser("list", help="显示本机后台任务和历史")
    for action, help_text in [("status", "查看进度和历史"), ("pause", "在轮次边界暂停"),
                              ("resume", "重启所有未封存组"), ("log", "最近输出"), ("incidents", "核验并列出全部异常窗口")]:
        sub = commands.add_parser(action, help=help_text)
        sub.add_argument("job")
        if action == "log":
            sub.add_argument("--lines", type=int, default=30)
    a = p.parse_args(argv)
    if a.action == "start":
        return start(a.kind, a.options)
    if a.action == "list":
        rows = []
        for path in sorted(ROOT.glob("*/state.json"), reverse=True):
            try:
                value = status(folder(ROOT, path.parent.name))
                rows.append({k: v for k, v in value.items() if k not in ("groups", "history")})
            except (OSError, ValueError, KeyError, TypeError) as exc:
                rows.append(dict(job=path.parent.name, state="unreadable", error=str(exc)))
        return rows
    job = folder(ROOT, a.job)
    if a.action == "incidents":
        read(job)
        return incidents.catalog(job)
    if a.action == "resume":
        return launch(job)
    value = status(job)
    if a.action == "pause":
        if value["state"] in ACTIVE:
            checkpoint.save(pause_path(job, value), dict(requested=now()))
        return status(job)
    if a.action == "log":
        if not 1 <= a.lines <= 1000:
            p.error("日志行数应在 1 到 1000 之间")
        with open(log_path(job, value), "rb", opener=lambda p, flags: os.open(p, flags | os.O_NOFOLLOW)) as f:
            f.seek(max(0, os.fstat(f.fileno()).st_size - 256*1024))
            return dict(job=a.job, lines=f.read().decode(errors="replace").splitlines()[-a.lines:])
    return value


if __name__ == "__main__":
    sys.exit(worker(sys.argv[1], sys.argv[2], int(sys.argv[3])))
