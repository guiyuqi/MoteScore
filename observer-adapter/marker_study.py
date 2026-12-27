"""Isolate marker work. Compare interior server ticks with common bookends.

There is no inferred client clock for a tick without a packet. The dedicated
observer joins as usual but does not capture frames during the measured runs.
"""
import argparse
from contextlib import contextmanager
import datetime
import json
import os
from pathlib import Path
import secrets
import shutil
import statistics
import time

import checkpoint
import client
import client_jvm as cj
import client_study
import clocktrace
import lab
import memory_lab
import review

MODES = ("silent", "light", "full")


@contextmanager
def controls(root):
    base = lab.CONTROLS
    target = root / "controls"
    shutil.copytree(base, target)
    fn = target / "data/mcfx_lab/function"
    tick = fn / "tick.mcfunction"
    sample = fn / "sample.mcfunction"
    lines = sample.read_text().splitlines()
    marker, = [s for s in lines if s.startswith("$title ")]
    old = "execute if score #record mcfx_lab matches 1 run function mcfx_lab:sample with storage mcfx_lab:state probe"
    if tick.read_text().count(old) != 1:
        raise ValueError("控制包与标记对照不兼容")
    # First and last ticks identify the slice independently of wall clocks.
    # The interior uses zero packets, a constant action bar, or the complete
    # per-tick nonce with scoreboard expansion and channel completion probe.
    header = "$execute if score #seq mcfx_lab matches "
    edges = [header + k + " run " + marker[1:] for k in ("0", "$(final)")]
    inner = header + "1..$(inner) run "
    body = [[], [inner + 'title MCFXObserver actionbar {text:"."}'], [inner + marker[1:]]]
    select = []
    for i, mode in enumerate(MODES):
        text = sample.read_text().replace(marker, "\n".join(edges + body[i]))
        (fn / (mode + ".mcfunction")).write_text(text)
        select.append(old.replace(" run function", f" if score #mode mcfx_lab matches {i} run function")
                      .replace(":sample ", ":" + mode + " "))
    tick.write_text(tick.read_text().replace(old, "\n".join(select)))
    previous = os.environ.get("MCFX_MARKER_CONTROL")
    try:
        os.environ["MCFX_MARKER_CONTROL"] = "1"
        lab.CONTROLS = target
        yield
    finally:
        lab.CONTROLS = base
        if previous is None:
            os.environ.pop("MCFX_MARKER_CONTROL", None)
        else:
            os.environ["MCFX_MARKER_CONTROL"] = previous


def analyze(text, nonce, length, mode, reference):
    if mode not in MODES or length < 3 or len(reference) != length:
        raise ValueError("无效的播放计划")
    rows, starts, complete = [], {}, set()
    prefix = nonce + "|"
    for line in text.splitlines():
        if line.startswith("control "):
            start, end, count, save = map(int, line.split()[1:])
            rows.append((start, end, count, save))
        elif line.startswith(prefix):
            tick, kind, *args = line[len(prefix):].split()
            i = int(tick)
            if kind == "write":
                if i in starts:
                    raise ValueError("重复标记")
                starts[i] = int(args[0])
            if kind == "complete":
                if i in complete or args[-1] != "1":
                    raise ValueError("写入回执无效")
                complete.add(i)
    expect = set(range(length)) if mode == "full" else {0, length-1}
    if starts.keys() != expect or complete != expect:
        raise ValueError("起止或中间标记不匹配")
    rows = [r for r in rows if starts[0] <= r[0] <= starts[length-1]]
    if (len(rows) != length or [r[2] for r in rows] != reference
            or any(a > b or save for a, b, _, save in rows)
            or any(x[1] > y[0] for x, y in zip(rows, rows[1:]))
            or any(rows[i][0] != start for i, start in starts.items())):
        raise ValueError("时钟不连续、自动保存或逐刻粒子命令数有变化")
    costs = [(b-a)/1e6 for a, b, _, _ in rows[1:-1]]
    return dict(nonce=nonce, mode=mode, startNs=starts[0], endNs=rows[-1][1],
                commands=sum(reference), measuredTicks=len(costs), tickMs=costs,
                medianMs=statistics.median(costs), p95Ms=sorted(costs)[int((len(costs)-1)*.95)],
                peakMs=max(costs), over50=sum(x > 50 for x in costs))


def capture(info, length, mode, baseline=None):
    path = lab.ROOT / "mcfx-clock.tsv"
    window = clocktrace.wait_window(path, length)
    code = secrets.token_hex(8)
    probe = dict(nonce=code, score=info["score"], last=info["duration"]-1,
                 duration=info["duration"], length=length, final=length-1, inner=length-2)
    lab.clear()
    lab.command("scoreboard players set #mode mcfx_lab " + str(MODES.index(mode)))
    lab.command("data modify storage mcfx_lab:state probe set value " + json.dumps(probe))
    if "returned 1" not in lab.command("function mcfx_lab:record with storage mcfx_lab:state probe"):
        raise RuntimeError("标记对照未能启动")
    deadline = time.monotonic() + length/5 + 15
    time.sleep(length/20)
    while time.monotonic() < deadline:
        time.sleep(.2)
        text = path.read_text()
        if f"{code}|{length-1} complete " in text:
            if baseline is None:
                emitted = {int(s.split("|")[1].split()[0]): int(s.split()[5])
                           for s in text.splitlines() if s.startswith(code+"|") and " write " in s}
                if len(emitted) != length:
                    raise RuntimeError("预热逐刻标记缺失")
                baseline = [emitted[i] for i in range(length)]
                if (sum(baseline) != info["costs"]["particle_commands"]
                        or max(baseline) != info["costs"]["peak_sites"] or any(baseline[info["duration"]:])):
                    raise ValueError("预热帧与编译预算不符")
            return analyze(text, code, length, mode, baseline) | dict(saveWindow=window), baseline
    raise RuntimeError("标记时钟未完成")


def main(argv):
    cli = argparse.ArgumentParser(description="Observer 标记成本对照。只比较服务端内部刻。")
    cli.add_argument("--pack", type=Path, required=True)
    cli.add_argument("--server-jvm", choices=lab.JVM_PRESETS, default="default")
    cli.add_argument("--tail", type=int, default=80)
    cli.add_argument("--aim", type=float, default=3.15)
    cli.add_argument("--cycles", type=int, choices=range(1, 11), default=1)
    args = cli.parse_args(argv)
    if lab.ROOT != lab.HOME_LAB:
        raise ValueError("只支持隔离实验室")
    with memory_lab.exclusive(), client_study.settings(), client_study.graceful_stop() as stop:
        if cj.status() is not None:
            raise RuntimeError("已有专用客户端在运行")
        plan = memory_lab.plan_for([args.pack], args.server_jvm, "clean", 1, "front", args.aim, args.tail)
        info, = plan["packs"]
        order = list(MODES + MODES[::-1]) * args.cycles
        plan.update(protocol="marker-1", sequence=order)
        root = lab.HOME_LAB / "marker-studies" / datetime.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
        root.mkdir(parents=True)
        memory_lab.progress("批次 " + root.name)
        checkpoint.save(root/"plan.json", plan)
        src = root/"source.zip"
        checkpoint.snapshot(args.pack, src, info["sha256"])
        results = []
        with controls(root), memory_lab.sandbox(root, plan, src):
            vm = cj.launch(preset="default", detailed=True, jfr=True)
            try:
                with client.visible_observer():
                    review.connect(plan["view"], args.aim)
                    if not lab.command("list").strip().endswith("There are 1 of a max of 6 players online: " + client.PLAYER):
                        raise RuntimeError("需要唯一的观察端")
                    lab.stage(plan["lighting"])
                    lab.select(info)
                    stop()
                    warm, reference = capture(info, plan["length"], "full")
                    checkpoint.save(root/"warm.json", warm | dict(reference=reference))
                    for i, mode in enumerate(order):
                        stop()
                        row, _ = capture(info, plan["length"], mode, reference)
                        results.append(row)
                        checkpoint.save(root/f"server-{i}.json", row)
                        memory_lab.progress(f"{mode} {row['measuredTicks']} 刻，峰值 {row['peakMs']:.3f} ms")
            finally:
                cj.archive(vm, root)
        summary = dict(batch=root.name, source=info["sha256"], jvm=plan["jvm"],
                       clock=checkpoint.sha(root/"mcfx-clock.tsv"), jfr=checkpoint.sha(root/"lab.jfr"),
                       rounds=[{k:v for k,v in r.items() if k != "tickMs"} for r in results])
        checkpoint.save(root/"summary.json", summary)
        return summary
