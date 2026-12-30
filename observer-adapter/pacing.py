"""Frame pacing experiment. Only compare spans from the client's monotonic clock."""
import math
from collections import Counter, defaultdict
from statistics import median

import incidents

STAGES = ("blit", "pollBefore", "swap", "pollAfter", "limit", "tasks")
ALL = ("render", *STAGES, "other")
OPTIONS = {
    "window": (120, False, False), "cap60": (60, False, False),
    "vsync": (120, True, False), "fullscreen": (120, False, True),
}
PROFILES = {prefix + key: val for prefix in ("", "shader-") for key, val in OPTIONS.items()}


def display(name):
    if name not in PROFILES:
        raise ValueError("未知的帧同步模式")
    fps, sync, fullscreen = PROFILES[name]
    return dict(fps=fps, sync=sync, fullscreen=fullscreen)


def plans(sources, config):
    import isolation
    import memory_lab
    import client_study
    import lab
    import residency
    order = isolation.order(config["profiles"], config["rounds"], PROFILES)
    plan = memory_lab.plan_for(sources, "default", "clean", 1, config["view"], config["aim"], config["tail"])
    counts = [x["costs"]["particle_commands"] for x in plan["packs"]]
    if (len(counts) != 3 or not 0 == counts[0] < counts[1] < counts[2] or
            len({x["duration"] for x in plan["packs"]}) != 1 or any(x["loop"] for x in plan["packs"])):
        raise ValueError("帧同步需要等长、不循环的空场、简约版和完整版，命令数严格递增")
    sha = residency.digest(list(zip(sources, plan["packs"])))
    seq = ["blank", "play", "full"]
    return [dict(plan, protocol=isolation.PROTOCOL, pacing=display(name), profile=name,
                 render="complementary" if name.startswith("shader-") else "vanilla",
                 repetition=i, jvm="default", args=list(lab.JVM_PRESETS["default"]),
                 resident=sha, clients=client_study.specs("default-light"), transport=True,
                 sequence=seq[::-1] if i % 2 else seq.copy()) for i, name in order]


def check_settings(data, plan, expected=None):
    req = display(plan["profile"])
    cfg = data.get("pacing", {})
    settings = [data[k] for k in ("width", "height", "maxFps", "vsync", "particles")]
    if (plan["pacing"] != req or cfg.get("version") != 1 or
            cfg.get("fullscreen") is not req["fullscreen"] or data["vsync"] is not req["sync"]
            or data["maxFps"] != req["fps"] or data["particles"] != "ALL"
            or not req["fullscreen"] and settings[:2] != [1280, 720]
            or min(settings[:2]) <= 0 or expected is not None and settings != expected):
        raise ValueError(f"帧同步设置与计划不一致，实际 {settings} {cfg}")


def number(x):
    return type(x) in (float, int) and math.isfinite(x)


def measured_keys(data, shader):
    # Some shader stacks expose exactly one poll, after the swap. Require
    # the same signature for the full pass, never invent a zero-duration
    # call, and keep the uncovered interval in the unclassified residual.
    if shader and data["frames"] and all(
            r.get("sync", {}).get("ns", [])[2:4] == [-1, -1] for r in data["frames"]):
        return tuple(k for k in ALL if k != "pollBefore")
    return ALL


def spans(frame, keys=ALL):
    """Times in ms from the session marker. Do not add Window.swapBuffers to children."""
    start = frame["elapsedMs"] - frame["intervalMs"]
    marks = frame.get("sync", {})
    ns = marks.get("ns", [])
    if not ns:
        return None
    if (len(ns) != 12 or any(type(x) is not int or x < -1 for x in ns)
            or type(marks.get("duplicate")) is not bool or type(marks.get("focused")) is not bool
            or type(marks.get("limit")) is not int or marks["limit"] < 0):
        raise ValueError("帧同步时间戳格式错误")
    if marks["duplicate"]:
        return None
    render = frame["renderMs"]
    if not number(render) or render < 0 or render > frame["intervalMs"]:
        raise ValueError("渲染计时无效")
    last = render
    result = {"render": (start, start+render)}
    missing = False
    for k, key in enumerate(STAGES):
        a, b = ns[2*k:2*k+2]
        if key not in keys and a == b == -1:
            continue
        if a == -1 or b == -1:
            missing = True
            continue
        if a/1e6 < last or a > b or b/1e6 > frame["intervalMs"] + 1e-6:
            raise ValueError("帧内时间段重叠、倒退或越界")
        last = b/1e6
        result[key] = (start+a/1e6, start+last)
    if missing:
        return None
    if result["pollAfter"][1]-result.get("pollBefore", result["swap"])[0] > frame["swapMs"]+.001:
        raise ValueError("呈现子区间超出窗口交换计时")
    return result


def parts(ranges, a, b):
    if ranges is None:
        return None
    out = {k: max(0, min(b, y)-max(a, x)) for k, (x, y) in ranges.items()}
    out["other"] = max(0, b-a-sum(out.values()))
    return out


def stats(xs):
    if not xs:
        return None
    xs = sorted(xs)
    return dict(median=round(median(xs), 5), p95=round(xs[math.ceil(.95*len(xs))-1], 5),
                max=round(xs[-1], 5))


def rounded(row):
    return None if row is None else {k: round(v, 5) for k, v in row.items()}


def analyze(data, shader=False):
    keys = measured_keys(data, shader)
    rows = []
    phase = defaultdict(list)
    alerts = []
    actual = Counter()
    focused = 0
    previous = None
    for i, frame in enumerate(data["frames"]):
        b, length = frame["elapsedMs"], frame["intervalMs"]
        if not number(b) or not number(length) or length <= 0 or b < length:
            raise ValueError("无效的客户端帧时钟")
        a = b-length
        if previous is not None and abs(a-previous) > .00001:
            raise ValueError("客户端相邻帧时钟不连续")
        previous = b
        seg = spans(frame, keys)
        rows.append((a, b, seg))
        timing = parts(seg, a, b)
        if timing:
            for key, value in timing.items():
                phase[key].append(value)
            actual[str(frame["sync"]["limit"])] += 1
            focused += int(frame["sync"]["focused"])
        if length > incidents.FRAME:
            alerts.append(dict(kind="frame", index=i, tick=frame["tick"], ms=round(length, 5),
                               stageMs=rounded(timing), elapsedMs=round(b, 5), cpuMs=frame.get("cpuMs"),
                               watchdogMs=frame.get("watchdogMs"), windowMs=frame["swapMs"]))
    if not rows:
        raise ValueError("没有客户端帧")
    # A fence may be dequeued several ticks after its arrival. A different
    # frame tick label must not affect the intersection. Never sum two queues.
    waits, peaks, high = [], [], -1.
    prev = None
    j = 0
    for n, fence in enumerate(data["fences"]):
        end, start, wait = (fence[k] for k in ("elapsedMs", "networkMs", "queueMs"))
        # A network callback can precede processing the start fence. Negative
        # arrival is valid only with a measured, consistent nonnegative queue.
        if (not all(map(number, (end, start, wait))) or end < 0 or wait < 0 or
                abs(end-start-wait) > .00001 or fence["tick"] != n or
                prev and (prev["elapsedMs"] > end or prev["networkMs"] > start)):
            raise ValueError("客户端标记时钟或排队时间不一致")
        waits.append(wait)
        while j < len(rows) and rows[j][1] <= start:
            j += 1
        gap = end-prev["elapsedMs"] if prev else 0
        if gap > incidents.GAP or wait > incidents.FRAME or wait > high:
            k, measured, links = j, 0., []
            overlap = {key: 0. for key in keys}
            while k < len(rows) and rows[k][0] < end:
                a, b, seg = rows[k]
                left, right = max(start, a), min(end, b)
                if seg and right > left:
                    measured += right-left
                    for key, v in parts(seg, left, right).items():
                        overlap[key] += v
                    if b-a > incidents.FRAME:
                        links.append(k)
                k += 1
            event = dict(tick=n, ms=round(gap, 5) if prev else None, queueMs=round(wait, 5),
                         stageMs=rounded(overlap), missingMs=round(max(0., wait-measured), 5),
                         elapsedMs=round(end, 5), frames=links, packets=fence["packets"])
            if prev:
                event["intervals"] = {key: round(fence[key]-prev[key], 5) for key in incidents.CLOCKS
                                      if number(fence.get(key)) and number(prev.get(key))
                                      and fence[key] >= prev[key]}
            if gap > incidents.GAP:
                alerts.append(dict(event, kind="gap"))
            if wait > incidents.FRAME:
                peaks.append(event)
            if wait > high:
                worst, high = event, wait
        prev = fence
    if not waits or not phase:
        raise ValueError("缺少有效的帧同步或标记证据")
    return dict(refreshHz=data["pacing"].get("refreshHz"), frames=len(rows),
                missing=len(rows)-sum(actual.values()), limits=dict(actual), focused=focused,
                stages={k: stats(v) for k, v in phase.items()}, queue=stats(waits), worst=worst,
                longQueues=peaks, alerts=sorted(alerts, key=lambda r: r["elapsedMs"]))


def at_tick(data, tick=313, shader=False):
    """Recheck the historical red80 marker with its actual surrounding frame, not frame.tick."""
    fs = data["fences"]
    if not 0 < tick < len(fs):
        return None
    f, prev = fs[tick], fs[tick-1]
    a, b = f["networkMs"], f["elapsedMs"]
    frames = [r for r in data["frames"] if r["elapsedMs"] > a and r["elapsedMs"]-r["intervalMs"] < b]
    keys = measured_keys(data, shader)
    delays = {k: 0. for k in keys}
    for r in frames:
        row = parts(spans(r, keys), max(a,r["elapsedMs"]-r["intervalMs"]), min(b,r["elapsedMs"]))
        if row:
            for key,value in row.items():
                delays[key] += value
    return dict(tick=tick, packets=f["packets"], ms=round(b-prev["elapsedMs"], 5),
                queueMs=f["queueMs"], stageMs=rounded(delays), tickMs=f.get("tickCostMs"),
                missingMs=round(max(0., b-a-sum(delays.values())), 5),
                networkIntervalMs=round(a-prev["networkMs"],5),
                writeIntervalMs=round(f["writeMs"]-prev["writeMs"],5),
                alive=[s["alive"] for s in data["samples"] if s["tick"] == tick])


def summary(groups):
    import isolation_report as ledger
    if (not groups or len({(g["jdk"], tuple(g["camera"]), g["referenceSha256"]) for g in groups}) != 1
            or len({(g["profile"], g["repetition"]) for g in groups}) != len(groups)):
        raise ValueError("机位、渲染基准、配置或启动次序不可比")
    sets = defaultdict(list)
    seen, result = set(), []
    for g in groups:
        if [r["mode"] for r in [g["warmup"], *g["runs"]]] != [
                "warmup", *(["full","play","blank"] if g["repetition"] % 2 else ["blank","play","full"])]:
            raise ValueError("未按帧同步实验计划执行")
        for r in [g["warmup"], *g["runs"]]:
            p = r["pacing"]
            if (r["rawSha256"] in seen or p["frames"] != r["count"]
                    or sum(p["limits"].values()) + p["missing"] != r["count"]
                    or Counter(e["kind"] for e in p["alerts"]) != Counter(gap=r["gaps"], frame=r["longFrames"])
                    or Counter((e["kind"], max(0, e["tick"])) for e in p["alerts"]) !=
                    Counter((e["kind"], max(0, e["tick"])) for e in r["alerts"])):
                raise ValueError("重复收据、采样或时窗统计不符")
            seen.add(r["rawSha256"])
            if "pollBefore" not in p["stages"]:
                if not g["profile"].startswith("shader-"):
                    raise ValueError("原版缺少交换前事件记录")
                g["warnings"].append("仅测到交换后事件处理，事件①缺测，未分段耗时保留在其他")
            if p["missing"]:
                g["warnings"].append(f'#{r["index"]} 缺少完整分段的帧数 {p["missing"]}')
            if set(p["limits"]) != {str(g["settings"][2])}:
                g["warnings"].append(f'#{r["index"]} 实际限帧与配置不符')
            if r["mode"] == "play":
                r["label"] = "简约版"
        g["warnings"] = list(dict.fromkeys(g["warnings"]))
        sets[g["profile"]].append(g)
    for selected in sets.values():
        for agg in ledger.aggregate(selected):
            runs = [r for g in selected for r in [g["warmup"], *g["runs"]] if r["mode"] == agg["mode"]]
            agg.update(label=runs[0]["label"], frames=sum(r["count"] for r in runs),
                       maxQueue=max(r["pacing"]["queue"]["max"] for r in runs),
                       longQueues=sum(len(r["pacing"]["longQueues"]) for r in runs),
                       medianP95={k: round(median(r["pacing"]["stages"][k]["p95"] for r in runs), 5)
                                  if all(k in r["pacing"]["stages"] for r in runs) else None for k in ALL})
            result.append(agg)
    return result


def report(groups, trials, excluded):
    import isolation_report
    matrix = summary(groups)
    return dict(version="0.80.1", protocol="mcfx-pacing-1", minecraft=trials[0]["version"],
                thresholdsMs=dict(gap=incidents.GAP, frame=incidents.FRAME), groups=groups,
                view=trials[0]["view"], length=trials[0]["length"], tail=trials[0]["tail"],
                sources=trials[0]["packs"], resident=trials[0]["resident"], matrix=matrix,
                counts=isolation_report.counts(matrix, False), warmup=isolation_report.counts(matrix, True),
                excluded=excluded)


def page(data):
    from html import escape
    from pathlib import Path
    def cells(items):
        return "<tr>" + "".join("<td>" + escape(str(x) if x is not None else "—") + "</td>"
                                for x in items) + "</tr>"
    body, detail = [], []
    for r in data["matrix"]:
        m = r["medianP95"]
        body.append(cells([r["profile"], r["label"], str(r["affected"])+"/"+str(r["count"]),
                           r["gaps"], r["longFrames"], r["maxGap"], r["maxFrame"],
                           r["p99Median"], r["maxQueue"], *(m[key] for key in ALL)]))
    for g in data["groups"]:
        detail.append('<details><summary>' + escape(
            f'第 {g["index"]+1} 组 · {g["profile"]} · {g["settings"][0]} × {g["settings"][1]}') +
            '</summary><p>' + escape("，".join(g["warnings"]) or "预检无提醒") + '</p>')
        for r in [g["warmup"], *g["runs"]]:
            p = r["pacing"]
            text = (f'#{r["index"]} {r["label"]}　{r["packets"]} 条 · {r["fps"]} FPS · '
                    f'最长帧 {r["maxFrame"]} ms · 最大标记间隔 {r["maxGap"]} ms · '
                    f'可用分段 {p["frames"]-p["missing"]}/{p["frames"]} · 有焦点 {p["focused"]} 帧')
            detail.append("<h3>"+escape(text)+"</h3>")
            if r["warnings"]:
                detail.append("<p>"+escape("，".join(r["warnings"]))+"</p>")
            detail.append("<div><table><thead><tr><th>类别<th>刻<th>耗时<th>排队<th>缺测{{stages}}</thead><tbody>")
            watch = [dict(r["watch"], kind="watch")] if r.get("watch") else []
            for x in [*watch, dict(p["worst"], kind="peak"), *p["alerts"]]:
                label = {"frame":"整帧","gap":"标记 · 排队分段","peak":"最长排队","watch":"历史刻复核"}[x["kind"]]
                detail.append(cells([label, x["tick"], x["ms"], x.get("queueMs"), x.get("missingMs"),
                                     *((x["stageMs"] or {}).get(k) for k in ALL)]))
            detail.append("</tbody></table></div>")
        detail.append("</details>")
    for item in data["excluded"]:
        detail.append("<p>"+escape(f'未计入 · {item["profile"]} 第 {item["attempt"]+1} 次启动，'
               f'保留 {len(item["verifiedRuns"])} 轮，未完整 {len(item["incomplete"])} 轮')+"</p>")
        for r in item.get("unsealed", []):
            detail.append("<p>" + escape(f'仅原始记录 #{r["index"]} · {r.get("frames", "未知")} 帧 · '
                    f'{"无法复算" if r.get("invalid") else str(len(r["alerts"]))+" 条告警"} · {r["rawSha256"]}') + "</p>")
    counts = data["counts"]
    return (Path(__file__).with_name("pacing.html").read_text().replace("{{rows}}", "".join(body))
            .replace("{{groups}}", "".join(detail)).replace("{{stages}}",
              "<th>渲染<th>送显前复制<th>事件①<th>交换调用<th>事件②<th>限帧<th>主线程任务<th>其他")
            .replace("{{totals}}", f'{counts["runs"]} 轮 · {counts["gaps"]} 次标记超限 · {counts["longFrames"]} 个长帧'))


def write(root, trials):
    import checkpoint
    import isolation
    import isolation_report
    groups = [isolation_report.verify(isolation.group(root, i), plan, i) for i, plan in enumerate(trials)]
    excluded = [isolation_report.excluded_attempt(folder, plan, i) for i, plan in enumerate(trials)
                for folder in sorted(isolation.group(root, i).glob("session-[0-9][0-9][0-9]"))
                if folder != isolation.session_dir(isolation.group(root, i))]
    # A pre-check failure can still leave a complete raw trace. Preserve
    # its digest and any measurable alerts outside the official denominator.
    for entry in excluded:
        entry["unsealed"] = []
        i, attempt = entry["index"], entry["attempt"]
        folder = isolation.group(root, i)/f"session-{attempt:03}"/"client-00"
        for n in entry["incomplete"]:
            raw = folder/f"live-{n:03}"/"raw.json"
            if not raw.is_file():
                continue
            row = dict(index=n, rawSha256=checkpoint.sha(raw))
            try:
                trace = analyze(isolation.read(raw), trials[i]["render"] == "complementary")
                row.update(frames=trace["frames"], alerts=trace["alerts"])
            except (OSError, ValueError, TypeError, IndexError, KeyError):
                row["invalid"] = True
            entry["unsealed"].append(row)
    data = report(groups, trials, excluded)
    checkpoint.save(root/"pacing.json", data)
    with checkpoint.staged(root/"index.html") as out:
        out.write(page(data).encode())
    return dict(batch=root.name, counts=data["counts"], warmup=data["warmup"],
                sha256=checkpoint.sha(root/"pacing.json"), path=str(root/"index.html"))
