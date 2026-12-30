"""Reconstruct local Observer handoffs from timed live receipts, without running a game.

Subtraction is always between successive markers on the same clock. Comparing
intervals measures a change in delay, never an absolute one-way transit time.
"""
from __future__ import annotations

import argparse
from bisect import bisect_left, bisect_right
from collections import Counter
from html import escape
import json
import math
from pathlib import Path
import re
from zipfile import ZipFile

CLOCKS = ("serverMs", "enqueueMs", "writeMs", "completeMs", "networkMs", "elapsedMs")
STAGES = ("服务端推进", "服务端入队", "服务端写包", "服务端完成回调", "完成至客户端网络回调", "客户端排队")
WINDOW = 3
STALL = 100
FRAME = 50


def rounded(value):
    return None if value is None else round(value, 3)


def number(value):
    return type(value) in (int, float) and math.isfinite(value)


def maximum(values):
    return max((v for v in values if v is not None), default=None)


def read_clock(fences, key):
    values = [f.get(key) for f in fences]
    if all(v is None for v in values):
        return None
    if not all(number(v) for v in values):
        raise ValueError(f"不完整或无效计时 {key}")
    if any(b < a for a, b in zip(values, values[1:])):
        raise ValueError(f"计时倒退 {key}")
    return values


def validate(data):
    plan, fences = data["plan"], data["fences"]
    if (plan["mode"] != "live" or plan.get("treatment") == "local"
            or not re.fullmatch("[0-9a-f]{16}", plan["id"])
            or not 2 <= len(fences) <= 2400 or plan["length"] != len(fences)):
        raise ValueError("需要至少两刻、有唯一编号的实时网络收据")
    for i, f in enumerate(fences):
        if (type(f["tick"]) is not int or f["tick"] != i
                or any(type(f[k]) is not int or f[k] < 0 for k in ("packets", "requested"))
                or f.get("commands", f["packets"]) != f["packets"]):
            raise ValueError("刻序或单人近景命令与收包计数不一致")
    clocks = {k: read_clock(fences, k) for k in CLOCKS if k != "networkMs"}
    if not clocks["elapsedMs"] or clocks["elapsedMs"][0] < 0:
        raise ValueError("缺少客户端处理时钟")
    # -1 is a missing marker in old Observer builds. A genuine early
    # callback may be before the client's start epoch; queueMs disambiguates it.
    queue = [f.get("queueMs", -1) for f in fences]
    if any(not number(q) or q < -1 for q in queue):
        raise ValueError("无效排队计时")
    network = None
    if all(q >= 0 for q in queue):
        network = read_clock(fences, "networkMs")
        if network is None or any(abs(e - n - q) > .005 for e, n, q in
                                  zip(clocks["elapsedMs"], network, queue)):
            raise ValueError("客户端回调、处理与排队计时不连续")
    clocks["networkMs"] = network
    for k1, k2 in zip(CLOCKS[:3], CLOCKS[1:4]):
        if clocks[k1] and clocks[k2] and any(a > b for a, b in zip(clocks[k1], clocks[k2])):
            raise ValueError("服务端时钟因果顺序无效")
    return clocks


class Loop:
    """The optional client-side pulse is on the very same channel event loop."""
    def __init__(self, data):
        raw = data.get("transport")
        self.times, self.rows, self.power = [], [], []
        self.period = self.end = None
        self.warning = ""
        if raw is None:
            self.warning = "未开启客户端事件循环计时"
            return
        if raw["version"] != 1 or raw["periodMs"] != 25:
            raise ValueError("不支持的收包诊断版本")
        self.period, self.end = raw["periodMs"], raw["endMs"]
        if not number(self.end) or self.end + 1 < data["fences"][-1]["elapsedMs"]:
            raise ValueError("收包探针结束时间异常")
        if raw["dropped"] or raw["changed"]:
            self.warning = "事件循环换线程或采样溢出"
            return
        if not 2 <= len(raw["pulses"]) <= 8192:
            raise ValueError("网络线程心跳数量异常")
        prev_cpu = None
        for t, cpu, tasks in raw["pulses"]:
            if (any(type(n) is not int for n in (t, cpu, tasks)) or cpu < -1 or tasks < -1
                    or t < 0 or t / 1000 > self.end + 1
                    or self.times and t / 1000 <= self.times[-1]
                    or prev_cpu is not None and (cpu < prev_cpu or (cpu == -1) != (prev_cpu == -1))):
                raise ValueError("网络线程心跳顺序或计数异常")
            now = t / 1000
            if self.times:
                self.rows.append((now - self.times[-1], None if cpu < 0 else (cpu - prev_cpu) / 1000,
                                  tasks if tasks >= 0 else None))
            self.times.append(now)
            prev_cpu = cpu
        for t, ac in raw.get("power", []):
            if (type(t) is not int or type(ac) is not int or ac not in (0, 1, 255) or not -1200 <= t <= self.end
                    or self.power and self.power[-1][0] >= t):
                self.warning = "电源采样无效或墙钟跳变"
                self.power = []
                break
            self.power.append((t, ac))

    def supply(self, left, right):
        values = set(ac for t, ac in self.power if left - 1200 <= t <= right)
        if not values or 255 in values:
            return "unknown"
        return "mixed" if len(values) == 2 else "ac" if 1 in values else "battery"

    def window(self, left, right):
        # Pulse intervals are clipped by intersection, not by arrival alone.
        # A pulse delayed past the final frame can be missing. Never call
        # missing coverage evidence of smooth event-loop scheduling.
        if len(self.times) < 2:
            return None, None, None, False
        lo, hi = bisect_right(self.times, left), bisect_left(self.times, right)
        rows = self.rows[max(0, lo-1):hi]
        if not rows:
            return None, None, None, False
        gap, cpu, _ = max(rows, key=lambda row: row[0])
        return rounded(gap), rounded(cpu), maximum(row[2] for row in rows), lo > 0 and hi < len(self.times)


def phase(deltas, dropped):
    if dropped or any(d is None for d in deltas):
        return "证据不足"
    increments = [deltas[0] - 50] + [b - a for a, b in zip(deltas, deltas[1:])]
    return STAGES[increments.index(max(increments))]


def frame_index(data, length):
    frames = data["frames"]
    if not frames:
        raise ValueError("缺少客户端画帧记录")
    ticks, times = [], []
    for frame in frames:
        tick, t = frame["tick"], frame["elapsedMs"]
        if (type(tick) is not int or not -1 <= tick < length or ticks and tick < ticks[-1]
                or not number(t) or t < 0 or times and t < times[-1]
                or not number(frame["intervalMs"]) or frame["intervalMs"] < 0):
            raise ValueError("画帧时序或间隔异常")
        times.append(t)
        ticks.append(tick)
    return ticks, times


def delivery(fences):
    """Allow old archives. Never interpolate a missing packet length from a mean."""
    if not any("delivery" in f for f in fences):
        return None
    available = []
    for f in fences:
        sample = f.get("delivery")
        if not isinstance(sample,dict) or type(sample.get("handlers")) is not int:
            raise ValueError("逐刻投递收据缺失")
        packets = f["packets"]
        received = sample.get("bytes")
        time = sample.get("spawnMs")
        server = f.get("particleMs")
        if (received is not None and (type(received) is not int or received < packets
                or received > 2097155 * packets)
                or time is not None and (sample["handlers"] != packets or not number(time) or time < 0)
                or time is None and sample["handlers"] != 0
                or server is not None and (not number(server) or server < 0)):
            raise ValueError("投递字节或处理计时与收包不一致")
        available.append((received,time,server))
    def complete(values, fn):
        return fn(values) if all(v is not None for v in values) else None
    wire, spawn, emit = zip(*available)
    return dict(bytes=complete(wire,sum), peakBytes=complete(wire,max),
                missingTicks=wire.count(None), clientMs=rounded(complete(spawn,sum)),
                clientPeakMs=rounded(complete(spawn,max)), serverMs=rounded(complete(emit,sum)),
                serverPeakMs=rounded(complete(emit,max)))


def diagnose(data, *, name=None, source="raw", view="unknown", trial=1):
    clocks = validate(data)
    fs, frames, diag = data["fences"], data["frames"], data.get("diagnostics", {})
    network, elapsed = clocks["networkMs"], clocks["elapsedMs"]
    ticks, times = frame_index(data, len(fs))
    loop = Loop(data)
    dropped = bool(data.get("serverProbe", {}).get("dropped"))
    warnings = [loop.warning] if loop.warning else []
    if dropped:
        warnings.append("服务端时钟丢记录")
    if any(clocks[k] is None for k in CLOCKS):
        warnings.append("分段计时不全，停止归因")
    # Total pending immediately after the marker enters the game-thread
    # queue. The marker being delivered is included; this is not a byte count.
    rows, alerts = [], set()
    for i, fence in enumerate(fs):
        delta = [None if not i or clocks[k] is None else clocks[k][i] - clocks[k][i-1] for k in CLOCKS]
        t = elapsed[i]
        lo = elapsed[i-1] if i else 0.
        index = bisect_left(ticks, i)
        count = ticks[index] - (ticks[index-1] if index else -1) if index < len(ticks) else 0
        pending = i + 1 - bisect_left(elapsed, network[i], 0, i) if network is not None else None
        if i and delta[-1] > STALL:
            alerts.add(i)
        start = min(lo, network[i-1]) if network is not None and i else lo
        gap, cpu, tasks, covered = loop.window(start, t)
        rows.append(dict(tick=i, packets=fence["packets"], handleMs=rounded(delta[-1]) if i else 0.,
                         serverMs=rounded(delta[0]), enqueueMs=rounded(delta[1]), writeMs=rounded(delta[2]),
                         completeMs=rounded(delta[3]), callbackMs=rounded(delta[4]),
                         queueMs=rounded(fence["queueMs"]) if network is not None else None,
                         pendingMarkers=pending, ticksInFrame=count, loopMs=gap, nettyTasks=tasks,
                         loopCpuMs=cpu, loopCovered=covered, stage=phase(delta, dropped)))
    long_frames = [i for i, f in enumerate(frames) if f["intervalMs"] > FRAME]
    by_tick = {}
    for index in long_frames:
        by_tick.setdefault(max(0, ticks[index]), []).append(index)
    incidents = []
    for i in sorted(alerts | by_tick.keys()):
        incident = rows[i].copy()
        left, right = elapsed[i-1] if i else 0., elapsed[i]
        left_idx = bisect_right(times, left)
        right_idx = bisect_left(times, right) + 1
        near = frames[left_idx:right_idx] + [frames[j] for j in by_tick.get(i, ())]
        if i not in alerts:
            incident["stage"] = "客户端呈现"
        for j in by_tick.get(i, ()):
            left = min(left, times[j] - frames[j]["intervalMs"])
            right = max(right, times[j])
        if network is not None and i:
            left = min(left, network[i-1])
        loop_ms, cpu, tasks, covered = loop.window(left, right)
        gc = None
        if i and fs[i].get("gcMs", -1) >= 0 and fs[i-1].get("gcMs", -1) >= 0:
            gc = fs[i]["gcMs"] - fs[i-1]["gcMs"]
            if not number(gc) or gc < 0:
                raise ValueError("客户端 GC 累计计数倒退")
        host = maximum(gap for t, gap in diag.get("host", []) if t > left and t - gap < right)
        watchdog = maximum(f.get("watchdogMs") for f in near)
        long = maximum(f["intervalMs"] for f in near)
        evidence = []
        if loop_ms is not None and loop_ms > 2 * loop.period:
            evidence.append("客户端事件循环心跳同窗延后")
        elif covered:
            evidence.append("客户端事件循环心跳覆盖且未超过 50 ms")
        else:
            evidence.append("无完整事件循环覆盖")
        if gc:
            evidence.append("同标记区间客户端 GC 累计值增加")
        if host and host > 30:
            evidence.append("Windows 心跳同窗延后")
        if watchdog and watchdog > 30:
            evidence.append("客户端 JVM 心跳同窗延后")
        if incident["ticksInFrame"] > 1:
            evidence.append("一帧内处理多个刻标记")
        incident.update(frameMs=rounded(long), clientGcMs=gc, loopMs=loop_ms, loopCpuMs=cpu,
                        nettyTasks=tasks, loopCovered=covered, power=loop.supply(left, right),
                        watchdogMs=rounded(watchdog), hostMs=rounded(host), evidence=evidence,
                        stall=i in alerts, longFrames=len(by_tick.get(i, ())),
                        window=rows[max(0, i-WINDOW):i+WINDOW+1])
        incidents.append(incident)
    # Preserve one peak per category even when no alarm fires.
    receipt = delivery(fs)
    if receipt and receipt["missingTicks"]:
        warnings.append("协议帧字节计数不全，未计算总量")
    return dict(id=name or data.get("deployment", {}).get("id", "effect"), source=source, view=view,
                delivery=receipt,
                trial=trial, runId=data["plan"]["id"], probe=bool(loop.times), ticks=len(fs),
                packets=sum(f["packets"] for f in fs), maxHandleMs=maximum(r["handleMs"] for r in rows),
                maxCallbackMs=maximum(r["callbackMs"] for r in rows),
                maxPendingMarkers=maximum(r["pendingMarkers"] for r in rows),
                maxTicksPerFrame=maximum(r["ticksInFrame"] for r in rows),
                maxLoopMs=rounded(maximum(g[0] for g in loop.rows)),
                maxNettyTasks=maximum(g[2] for g in loop.rows),
                power=loop.supply(0, elapsed[-1]), warnings=warnings,
                stalls=len(alerts), longFrames=len(long_frames), incidents=incidents)


def archive(path):
    """Read original receipts in place. Verify active counts against the exact run."""
    with ZipFile(path) as z:
        ids = Counter(z.namelist())

        def read(name):
            if ids[name] != 1 or z.getinfo(name).file_size > 96 << 20:
                raise ValueError("收据缺失、重复或过大 " + name)
            return json.loads(z.read(name))

        plan = read("plan.json")
        if (not 1 <= len(plan["packs"]) <= 3 or not 1 <= plan["runs"] <= 10
                or not 1 <= len(plan["views"]) <= 4 or len(set(plan["views"])) != len(plan["views"])):
            raise ValueError("无效的机位、作品或轮次计划")
        source = path.parent.name + "/" + path.stem
        for slot, pack in zip("ABC", plan["packs"]):
            for view in plan["views"]:
                base = f"{slot}/{view}/"
                exact = read(base + "exact/raw.json")
                oracle = [(f["packets"], f["requested"]) for f in exact["fences"]]
                if (exact["plan"]["mode"] != "exact" or len(oracle) != plan["length"]
                        or [f["tick"] for f in exact["fences"]] != list(range(plan["length"]))
                        or sum(row[0] for row in oracle) != pack["costs"]["particle_commands"]):
                    raise ValueError("逐刻基准与作品计划不符")
                for n in range(1, plan["runs"]+1):
                    raw = read(base + f"live-{n}/raw.json")
                    if ([(f["packets"], f["requested"]) for f in raw["fences"]] != oracle
                            or raw.get("deployment", {}).get("sourceSha256") != pack["sha256"]
                            or plan.get("transport") and "transport" not in raw):
                        raise ValueError("实时负载、部署哈希或计时收据与计划不符")
                    run = diagnose(raw, name=pack["id"], source=source, view=view, trial=n)
                    if plan.get("delivery"):
                        metric = run["delivery"]
                        if (not metric or metric != raw.get("delivery") or metric["missingTicks"]
                                or metric["clientMs"] is None or metric["serverMs"] is None):
                            raise ValueError("逐刻投递与汇总不一致")
                        run["source"] += "/" + slot
                    yield run


def receipts(path):
    if path.suffix == ".zip":
        yield from archive(path)
    elif path.name == "raw.json":
        raw = json.loads(path.read_bytes())
        trial = re.fullmatch(r"live-([1-9][0-9]*)", path.parent.name)
        label = path.parent.parent.name if trial else path.parent.name
        declared = raw.get("transportHost")
        if declared is not None:
            if declared not in ("wsl", "windows") or label in ("wsl", "windows") and label != declared:
                raise ValueError("同机对照环境与采集路径不符")
            label = declared
        yield diagnose(raw, name=raw.get("effect"), source=label, view=raw.get("view", "unknown"),
                       trial=int(trial[1]) if trial else 1)
    else:
        raise ValueError("需要实测 profile.zip、recheck.zip 或 live 目录的 raw.json")


def report(paths):
    runs = [run for path in paths for run in receipts(path)]
    if not runs or len(set(r["runId"] for r in runs)) != len(runs):
        raise ValueError("缺少收据或重复使用同一轮次")
    summary = dict(runs=len(runs), probed=sum(r["probe"] for r in runs),
                   stalls=sum(r["stalls"] for r in runs), longFrames=sum(r["longFrames"] for r in runs),
                   maxHandleMs=maximum(r["maxHandleMs"] for r in runs),
                   maxCallbackMs=maximum(r["maxCallbackMs"] for r in runs))
    return dict(format="mcfx-transport-v1", summary=summary, runs=runs)


def page(data):
    """Entirely offline and script free. All file-derived strings are escaped."""
    def txt(x):
        return "—" if x is None else escape(str(x))

    def row(items, heading=False):
        tag = "th" if heading else "td"
        return "<tr>"+"".join(f"<{tag}>{txt(x)}</{tag}>" for x in items)+"</tr>"

    def table(headers, content):
        return '<div><table><thead>'+row(headers, True)+"</thead><tbody>"+content+"</tbody></table></div>"

    def identity(r):
        return f"{r['source']} · {r['id']} · {r['view']} · {r['trial']}"

    s = data["summary"]
    result = ["""<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Observer · 收包诊断</title><style>
body{background:#0d151e;color:#d2deee;font:16px/1.6 system-ui,sans-serif;max-width:1300px;margin:auto;padding:3vw}
div{overflow:auto}h1,h2,summary,b{color:#71e2cb}p{max-width:75ch}summary{cursor:pointer;padding:12px 2px}details{border-top:1px solid #31405a}
table{border-collapse:collapse;white-space:nowrap;font-variant-numeric:tabular-nums;width:100%}
td,th{text-align:right;padding:7px;border-bottom:1px solid #324155}th:first-child,td:first-child{text-align:left}th{color:#90c5f8}
tr:hover{background:#1f3449}strong{color:#ffd080}
</style><body><header>星尘谱 · Observer 0.73.1</header><h1>从写入到画帧</h1>""",
              f"<b>{s['runs']} 轮实时 · {s['probed']} 轮启用事件循环探针</b>"
              f"<p>记录 <strong>{s['stalls']}</strong> 次游戏线程标记间隔超过 100 ms，"
              f"<strong>{s['longFrames']}</strong> 个客户端帧超过 50 ms。重复出现的告警按原样保留。</p>",
              "<p>数值单位为毫秒。各阶段取同一时钟的相邻标记间隔，延迟增加最多的一段用于定位。"
              "完成到回调之间还包括系统调度和客户端处理。无法据此计算单向网络延迟、TCP 队列字节数或丢包率。"
              "排队列单独显示本刻从客户端回调到游戏线程的耗时。待处理标记包含新到的标记。"
              "事件循环列给出与该窗口重叠的心跳间隔峰值。电源反映采样时的供电状态。横线表示无数据。</p>",
              ]
    if any(r.get("delivery") for r in data["runs"]):
        result += ["<h2>原版粒子投递</h2><p>字节含 Minecraft 帧头，不含其他游戏消息和 TCP/IP 开销。生成计时覆盖游戏线程处理粒子包，含被游戏设置过滤的请求。</p>",
                   table(("作品","字节","单刻字节峰值","漏测刻","服务端发射 ms","单刻峰值","客户端处理 ms","单刻峰值"),
                         "".join(row([identity(r)]+[r["delivery"][k] for k in ("bytes","peakBytes","missingTicks","serverMs","serverPeakMs","clientMs","clientPeakMs")])
                                 for r in data["runs"] if r.get("delivery")))]
    result.append("<h2>异常窗口</h2>")
    for r in data["runs"]:
        for inc in r["incidents"]:
            result.append(f"<details open><summary>{txt(identity(r))} · 第 {inc['tick']} 刻 · {txt(inc['stage'])}</summary>")
            result.append("<p>"+txt(" · ".join(inc["evidence"]))+
                          f"。帧间隔峰值 {txt(inc['frameMs'])}，Windows 心跳间隔 {txt(inc['hostMs'])}，"
                          f"JVM 心跳间隔 {txt(inc['watchdogMs'])}，事件循环 CPU 增量 {txt(inc['loopCpuMs'])}。"
                          "同窗出现只提供关联证据。</p>")
            result.append(table(("刻", "包量", "推进", "入队", "写入", "完成", "网络回调", "游戏线程", "排队", "待处理标记", "同帧刻数", "事件循环", "待执行任务"),
                                "".join(row(w[k] for k in ("tick", "packets", "serverMs", "enqueueMs", "writeMs",
                                                            "completeMs", "callbackMs", "handleMs", "queueMs",
                                                            "pendingMarkers", "ticksInFrame", "loopMs", "nettyTasks"))
                                        for w in inc["window"])))
            result.append("</details>")
    result.append("<h2>逐轮峰值</h2>")
    result.append(table(("来源 · 作品 · 机位 · 轮次", "包数", "回调", "游戏线程", "待处理标记", "同帧刻数", "事件循环", "任务", "供电", "收包告警", "长帧", "缺测"),
                        "".join(row([identity(r), r["packets"], r["maxCallbackMs"], r["maxHandleMs"],
                                     r["maxPendingMarkers"], r["maxTicksPerFrame"], r["maxLoopMs"], r["maxNettyTasks"],
                                     {"ac":"交流","battery":"电池","mixed":"切换","unknown":"—"}[r["power"]],
                                     r["stalls"], r["longFrames"], "、".join(r["warnings"])]) for r in data["runs"])))
    result.append("</body></html>\n")
    return "".join(result)


def main(argv=None):
    parser = argparse.ArgumentParser(description="离线核对 Observer 逐刻传输和客户端线程证据")
    parser.add_argument("output", type=Path, help="输出目录，写入 transport.json 和 index.html")
    parser.add_argument("receipts", type=Path, nargs="+", help="profile.zip、recheck.zip 或 live-N/raw.json")
    args = parser.parse_args(argv)
    try:
        data = report(args.receipts)
        args.output.mkdir(exist_ok=True, parents=True)
        encoded = json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False)
        for name, content in (("transport.json", encoded+"\n"), ("index.html", page(data))):
            (args.output/name).write_text(content, encoding="utf-8")
        return data["summary"]
    except (ValueError, KeyError, TypeError, OSError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    print(json.dumps(main()))
