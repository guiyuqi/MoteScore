"""Offline audit of Observer live intervals and matched exact captures."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
from zipfile import ZipFile

import clocktrace


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def ms(value):
    return round(value, 3)


def server_phases(root):
    """Only match GC phases from the very same process, GC ID and pause end."""
    runs, log = root/"runs.json", root/"mcfx-memory.log"
    if not runs.is_file() or not log.is_file():
        return {}
    pids = {k: str(r["pid"]) for k, r in json.loads(runs.read_bytes())["records"].items()}
    if len(set(pids.values())) != 1:
        return {}
    partial, phases = defaultdict(dict), {}
    pattern = re.compile(r"^(\[\d+ns\])\[gc,?([a-z]*) *\] GC\((\d+)\)\s+(.+?) *([\d.]+)ms$")
    with log.open(encoding="utf-8") as stream:
        for line in stream:
            m = pattern.match(line)
            if not m:
                continue
            end, kind, gc_id, name, duration = m.groups()
            if kind == "phases" and name.strip().rstrip(":") in {
                    "Evacuate Collection Set", "Class Unloading", "Reference Processing",
                    "Post Evacuate Collection Set", "Pre Evacuate Collection Set"}:
                partial[gc_id][name.strip().rstrip(":")] = float(duration)
            if not kind and name.startswith("Pause "):
                phases[gc_id, end] = partial.pop(gc_id, {})
    return dict(pids=pids, phases=phases)


def intersections(events, start, end, key):
    for row in events:
        stop = row[key]
        common = min(end, stop) - max(start, stop - row["ms"])
        if common > 0:
            yield dict(row, overlapMs=ms(common))


def receive_event(data, gap, phases):
    tick = gap["tick"]
    fences = data["fences"]
    left, right = fences[tick-1:tick+1]
    # Only server-side completion timestamps touch the server JVM clock.
    probe = data.get("serverProbe")
    server_gc = None
    if probe:
        server_gc = list(intersections(probe["gc"], left["completeMs"], right["completeMs"], "endMs"))
        if phases and phases["pids"].get(data["plan"]["id"]) == str(probe["processId"]):
            for event in server_gc:
                end = event.get("source", "").split(" ", 1)[0]
                event["phasesMs"] = phases["phases"].get((str(event["id"]), end), {})
    # The observed catch-up count is separate from measured queue recovery.
    after = fences[tick+1:]
    restored = next((f for f in after if f["queueMs"] <= 20), None) if right["queueMs"] > 20 else None
    before, now = left["queueMs"], right["queueMs"]
    return dict(gap, kind="receive", startMs=left["elapsedMs"], endMs=right["elapsedMs"],
                packets=right["packets"], queueBeforeMs=ms(before), queueMs=ms(now),
                queueDeltaMs=ms(now-before), serverGc=server_gc,
                recoveryTick=restored["tick"] if restored else None,
                recoveryMs=ms(restored["elapsedMs"]-right["elapsedMs"]) if restored else None)


def frame_event(data, incident):
    frame = data["frames"][incident["index"]]
    end = frame["elapsedMs"]
    start = end-frame["intervalMs"]
    pauses = data["diagnostics"].get("pauses")
    return dict(incident, kind="frame", startMs=start, endMs=end, tag=frame["tick"],
                swapMs=ms(frame["swapMs"]),
                clientPauses=None if pauses is None else list(intersections(pauses, start, end, "end")))


def summarize(events):
    receives = [e for e in events if e["kind"] == "receive"]
    frames = [e for e in events if e["kind"] == "frame"]

    def peak(rows, key):
        return max((r[key] for r in rows if r.get(key) is not None), default=None)

    # Frames and gaps are disjoint within each stream. Keep every individual edge.
    links = []
    for r in receives:
        for f in frames:
            overlap = min(r["endMs"], f["endMs"]) - max(r["startMs"], f["startMs"])
            if overlap > 0:
                links.append(dict(receive=r["tick"], frame=f["index"], tag=f["tag"], ms=ms(overlap)))
    labels = []
    if any(r["serverGc"] for r in receives):
        labels.append("服务端 GC")
    elif peak(receives, "serverPauseMs"):
        labels.append("服务端安全点")
    if any(f["clientPauses"] for f in frames):
        labels.append("客户端安全点")
    if any(r["queueDeltaMs"] > 20 for r in receives):
        labels.append("客户端积压")
    if any(f["swapMs"] >= f["ms"] * .5 for f in frames):
        labels.append("窗口交换")
    elif frames and not any(f["clientPauses"] for f in frames):
        labels.append("客户端长帧")
    return dict(label=" · ".join(labels) or receives[0]["stage"],
                ticks=sorted({e["tick"] for e in events}), events=events, links=links,
                startMs=ms(min(e["startMs"] for e in events)), endMs=ms(max(e["endMs"] for e in events)),
                receiveMs=max((r["intervals"]["elapsedMs"] for r in receives), default=None),
                queueMs=peak(receives, "queueMs"), frameMs=peak(frames, "ms"),
                swapMs=peak(frames, "swapMs"), serverPauseMs=peak(receives, "serverPauseMs"),
                overlapMs=ms(sum(l["ms"] for l in links)) if links else None)


def windows(events):
    """One run only. Intervals sharing just an endpoint are independent."""
    component, end = [], None
    for event in sorted(events, key=lambda e: e["startMs"]):
        if component and event["startMs"] >= end:
            yield summarize(component)
            component = []
        end = max(end, event["endMs"]) if component else event["endMs"]
        component.append(event)
    if component:
        yield summarize(component)


def receipt(archive, slot, stage, plan, pack, packets):
    from stalls import trace
    raw = json.loads(archive.read(f"{slot}/{stage}/raw.json"))
    mode = stage.split("-")[0]
    counts = trace(raw, mode, plan)
    deployment = raw["deployment"]
    if (deployment["sourceSha256"] != pack["sha256"] or deployment["id"] != pack["id"]
            or [p for p, _ in counts] != packets):
        raise ValueError(f"{slot}/{stage} 部署版本或逐刻收包不同")
    return raw, counts


def read_runs(root, gallery, phases):
    """Audit all live rows, including normal trials. Count each exact capture once."""
    groups = {g["name"]: {i["id"]: i for i in g["ids"]} for g in gallery["groups"]}
    runs = {(r["group"], r["series"], r["id"], r["view"], r["trial"]): r for r in gallery["runs"]}
    if len(runs) != len(gallery["runs"]):
        raise ValueError("重复实时轮次")
    ids = set()
    captures, merged, trials, sources = {}, [], [], {}
    for group, test in sorted({key[:2] for key in runs}):
        if not all(re.fullmatch("[a-zA-Z0-9_-]+", s) for s in (group, test)):
            raise ValueError("批次名无效")
        name = f"{group}/{test}.zip"
        sources[name] = sha(root/name)
        with ZipFile(root/name) as archive:
            plan = json.loads(archive.read("plan.json"))
            for k, pack in zip("ABC", plan["packs"]):
                item = groups[group][pack["id"]]
                if pack["sha256"] != item["sha"] or sum(item["packets"]) != item["particle_commands"]:
                    raise ValueError(f"{name} 数据包与画廊不同")
                for view in plan["views"]:
                    slot = f"{k}/{view}"
                    exact, oracle = receipt(archive, slot, "exact", plan, pack, item["packets"])
                    if test == "profile":
                        from pulse_baseline import capture
                        captures[group, item["id"], view] = capture(archive, slot, plan, pack, exact)
                    for trial in range(1, plan["runs"]+1):
                        row = runs.pop((group, test, item["id"], view, trial))
                        raw, counts = receipt(archive, slot, f"live-{trial}", plan, pack, item["packets"])
                        uuid = raw["plan"]["id"]
                        if (uuid in ids or counts != oracle or row["packets"] != item["particle_commands"]
                                or any(f["commands"] != f["packets"] for f in raw["fences"])):
                            raise ValueError(f"{name}/{slot} 重复实测或实时负载不一致")
                        ids.add(uuid)
                        clock = clocktrace.analyze(raw, pack["duration"])
                        if not (clock and clock["server"] and clock["network"] and clock["clientFrames"]):
                            raise ValueError("缺少双端标记或客户端帧证据")
                        gaps, frames = clock["stalls"], clock["clientFrames"]["incidents"]
                        if ([g["tick"] for g in gaps] != [g["t"] for g in row["stalls"]] or
                            [(f["tick"], f["ms"]) for f in frames] != [(f["t"], f["ms"]) for f in row["longFrames"]]):
                            raise ValueError(f"{name}/{slot} 画廊与原始告警不符")
                        events = [receive_event(raw, gap, phases) for gap in gaps]
                        events += [frame_event(raw, frame) for frame in frames]
                        desc = dict(group=group, test=test, id=item["id"], view=view, trial=trial, run=uuid)
                        merged.extend(dict(desc, **w) for w in windows(events))
                        trials.append(dict(desc, alerts=len(events), packets=row["packets"],
                                           maxReceiveMs=clock["longest"]["elapsedMs"],
                                           maxFrameMs=clock["clientFrames"]["worst"]))
    if runs:
        raise ValueError("实时轮次没有对应原始记录")
    return captures, merged, trials, sources


def verify_playback(root):
    """Rebuild the sealed JSON from the ZIPs without writing in the study folder."""
    import timing_report
    saved = json.loads((root/"gaps.json").read_bytes())
    order = dict.fromkeys((r["group"], r["test"]) for r in saved["runs"])
    rows = []
    for group, stage in order:
        if not all(re.fullmatch("[a-zA-Z0-9_-]+", s) for s in (group, stage)):
            raise ValueError("非法播放批次名")
        for row in timing_report.audit(root/group/(stage+".zip"), stage):
            rows.append(dict(row, group=group))
    issues = Counter((r["id"], phase) for r in rows for phase in {s["phase"] for s in r["stalls"]})
    repeated = [dict(id=name, phase=phase, runs=n) for (name, phase), n in sorted(issues.items()) if n >= 2]
    data = dict(blocked=bool(repeated), repeated=repeated, runs=rows)
    for name, value in [("gaps.json", data), ("diagnosis.json", [r for r in rows if r["test"] == "profile"])]:
        rebuilt = (json.dumps(value, ensure_ascii=False, indent=2, allow_nan=False)+"\n").encode()
        if (root/name).read_bytes() != rebuilt:
            raise ValueError(f"{name} 依据原始回执复算的字节不同")
    return dict(blocked=data["blocked"], repeated=repeated, runs=len(rows))


def study(root, gallery=None):
    from pulse_baseline import baseline, controls
    # Gallery rebuilds run before JVM sealing. Never import a previous pass's
    # optional JVM log, or the report hash would depend on the rebuild order.
    inline = gallery is not None
    if not inline:
        gallery = json.loads((root/"gallery/report.json").read_bytes())
    captures, issues, trials, sources = read_runs(root, gallery, {} if inline else server_phases(root/"server-clock"))
    for name in ("gallery/report.json", "server-clock/runs.json", "server-clock/mcfx-memory.log",
                 "gaps.json", "diagnosis.json", "incidents.json"):
        if not inline and (root/name).is_file():
            sources[name] = sha(root/name)
    rows, excluded = baseline(gallery["pixels"], captures)
    comparison, plan = controls(root, gallery, captures)
    events = [e for w in issues for e in w["events"]]
    counts = dict(runs=len(trials), captures=len(captures), alerts=len(events), windows=len(issues),
                  receives=sum(e["kind"]=="receive" for e in events), frames=sum(e["kind"]=="frame" for e in events),
                  serverPauses=sum(bool(e.get("serverPauseMs")) for e in events),
                  overlappingFrames=sum(len({p["frame"] for p in w["links"]}) for w in issues))
    playback = verify_playback(root)
    if playback["runs"] != counts["runs"]:
        raise ValueError("原始告警与画廊实时轮数不一致")
    return dict(playback=playback, schema=1, version="0.75.1", study=root.name, counts=counts, windows=issues,
                baseline=rows, excluded=excluded, control=comparison, plan=plan, trials=trials,
                sources=sources, conditions=[dict(group=g, id=i, view=v, **cap)
                                            for (g, i, v), cap in captures.items() if i in comparison["packs"]])


def write_json(report, target):
    data = json.dumps(report, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
    target.write_text(data+"\n", encoding="utf-8")
    return data


def write_report(report, dest):
    template = Path(__file__).with_suffix(".html").read_text(encoding="utf-8")
    dest.mkdir(exist_ok=True, parents=True)
    data = write_json(report, dest/"pulse.json")
    (dest/"index.html").write_text(template.replace("__PULSE__", data.replace("<", "\\u003c")), encoding="utf-8")


def main(argv=None):
    parser = argparse.ArgumentParser(description="复算实机异常窗口和同命令重复测量，无需启动实验服")
    parser.add_argument("study", type=Path, help="包含 gallery/report.json 和实测 ZIP 的画廊目录")
    parser.add_argument("dest", type=Path, help="独立报告目录")
    parser.add_argument("--ledger", type=Path, help="可选的版本告警摘要文件")
    args = parser.parse_args(argv)
    if args.dest.resolve() in (args.study.resolve(), (args.study/"gallery").resolve()):
        parser.error("请选择单独的报告目录")
    report = study(args.study)
    write_report(report, args.dest)
    if args.ledger:
        if args.ledger.resolve().is_relative_to(args.study.resolve()):
            parser.error("请勿覆盖原始实测档")
        ledger = {k: report[k] for k in ("schema", "version", "study", "counts", "windows", "sources", "control", "playback")}
        ledger["baseline"] = [r for r in report["baseline"] if r["view"] == "all"]
        ledger["pulseSha256"] = sha(args.dest/"pulse.json")
        args.ledger.write_text(json.dumps(ledger, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    print(args.dest/"index.html", report["counts"])


if __name__ == "__main__":
    main()
