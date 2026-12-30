"""Recompute isolated trials and publish a small local report without identifiers."""
from collections import defaultdict
import html
import json
from pathlib import Path
from statistics import median

import checkpoint
import client_report
import client_study
import io_report
import isolation as iso
import stalls
import transport_report

NAMES = {"full": "完整版", "warmup": "预热", "blank": "零粒子计时", "idle-record": "空场录制", "idle": "本地空场",
         "receive": "只收包", "play": "正常播放", "record": "作品录制", "local": "本地回放"}


def check_contract(data, mode, plan, ref):
    i, treatment = client_study.treatment_for(mode)
    settings = [data[k] for k in ("width", "height", "maxFps", "vsync", "particles")]
    if (settings != ref or not i and any(r["alive"] for r in data["samples"])
            or data["plan"].get("treatment") != treatment
            or (treatment != "local") != ("transport" in data)
            or len(data["fences"]) != plan["length"]):
        raise ValueError("渲染条件、空载、网络探针或采样长度不一致")
    return i


def detail(n, mode, data, stats, frames, clock, raw, *, display, plan, settings):
    i = check_contract(data, mode, plan, settings)
    pack = plan["packs"][i]
    diag = data["diagnostics"]
    start = diag["startEpochMs"]
    span = io_report.display_span(display, start, start + data["frames"][-1]["elapsedMs"]) if display else None
    remote = data["plan"].get("treatment") != "local"
    dig = transport_report.diagnose(data) if remote else None
    fs = data["fences"]
    if remote:
        if (not dig["probe"] or clock is None or dig["stalls"] != len(clock["stalls"])
                or dig["longFrames"] != len(frames) or
                len(stalls.intervals(fs, pack["duration"])["stalls"]) != len(clock["stalls"])):
            raise ValueError("网络采样缺失或复算结果不一致")
    elif clock is not None:
        raise ValueError("禁止对本地重放归因网络停顿")
    entries = []
    for row in (clock["stalls"] if remote else []):
        tick = row["tick"]
        left, right = start+fs[tick-1]["elapsedMs"], start+fs[tick]["elapsedMs"]
        packet = next(p for p in dig["incidents"] if p["tick"] == tick and p["stall"])
        entries.append(dict(kind="gap", tick=tick, ms=row["intervals"]["elapsedMs"],
                            stage=row["stage"], phase=row["phase"], commands=fs[tick]["commands"],
                            serverPauseMs=row["serverPauseMs"], intervals=row["intervals"],
                            evidence=row["evidence"] + packet["evidence"],
                            match=client_report.explain(left, right, diag, None)["match"]))
    for entry in frames:
        f = data["frames"][entry["index"]]
        end = start + f["elapsedMs"]
        top = client_report.explain(end-f["intervalMs"], end, diag, None)
        entries.append(dict(kind="frame", tick=f["tick"], ms=entry["ms"], phase=entry["phase"],
                            stage=entry["stage"], match=top["match"], parts=entry["parts"],
                            clientPauseMs=(top["safepoint"] or {}).get("overlapMs", 0),
                            sameTimeHostMs=entry["hostMs"], sameTimeWatchdogMs=entry["watchdogMs"]))
    return dict(index=n, mode=mode, label=NAMES[mode], rawSha256=raw, count=stats["count"],
                network=remote, power=dig["power"] if dig else None,
                duration=stats["seconds"], fps=stats["fps"], p99=stats["p99"],
                maxFrame=stats["worst"], maxGap=clock["longest"]["elapsedMs"] if remote else None,
                gaps=len(clock["stalls"]) if remote else None, longFrames=len(frames),
                packets=sum(f["packets"] for f in fs), alive=max(s["alive"] for s in data["samples"]),
                alerts=sorted(entries, key=lambda e:e["tick"]), display=span,
                warnings=dig["warnings"] if dig else [])


def verify(root, plan, num):
    if not iso.sealed(root):
        raise ValueError("请先续测未封存的组")
    session = iso.session_dir(root)
    marker = iso.read(root/"ok-00.json")
    witness = iso.read(root/f'witness-{session.name[-3:]}.json')
    archive = iso.read(session/"archive.json")
    if (witness["before"] != witness["after"] or iso.fingerprint(session) != iso.read(session/"isolation.json")
            or checkpoint.sha(session/"host.jsonl") != archive["hostSha256"]):
        raise ValueError("场地或采样目录发生变化，不能合并结果")
    folder = session/"client-00"
    vm = iso.read(folder/"startup.json")
    stamp = iso.read(folder/"renderer.json")
    if (stamp["render"] != plan["render"] or stamp["failed"] or not stamp["backend"]
            or any(stamp[k] != (plan["render"] == "complementary") for k in ("iris","sodium","pack","pipeline"))):
        raise ValueError("渲染器不符合计划")
    display, message = io_report.read_display(folder/"presentation.tsv", marker.get("presentation"), vm)
    exact = iso.read(folder/"exact-0/raw.json")
    settings = [exact[k] for k in
                ("width", "height", "maxFps", "vsync", "particles")]
    if "pacing" in plan:
        import pacing
        for i in range(len(plan["packs"])):
            pacing.check_settings(iso.read(folder/f"exact-{i}/raw.json"), plan, settings)
    elif settings != [1280, 720, 120, False, "ALL"]:
        raise ValueError(f"隔离模式需要 1280×720、120 FPS 上限、关闭垂直同步并显示全部粒子，当前 {settings}")
    rows = []
    def inspect(*args):
        row = detail(*args, display=display, plan=plan, settings=settings)
        if "pacing" in plan:
            pacing.check_settings(args[2], plan, settings)
            row["pacing"] = pacing.analyze(args[2], plan["render"] == "complementary")
            row["watch"] = pacing.at_tick(args[2], shader=plan["render"] == "complementary")
            if row["pacing"] != iso.read(folder/f"live-{args[0]:03}"/"pacing.json"):
                raise ValueError("帧同步分段读数复算不一致")
        rows.append(row)
    summary = client_report.summarize(root, plan, 0, {}, inspect=inspect)
    if (summary["stats"]["over"][0] != sum(r["longFrames"] for r in rows[1:])
            or len(summary["gaps"]) != sum(r["gaps"] or 0 for r in rows[1:])):
        raise ValueError("告警与 JVM 逐轮复算结果不一致")
    warnings = witness["host"]["warnings"].copy()
    if message:
        warnings.append(message)
    if stamp["warnings"]:
        warnings.append(f'光影加载出现 {stamp["warnings"]} 条 uniform 警告')
    return dict(index=num, profile=plan["profile"], repetition=plan["repetition"], settings=settings,
                server=plan["jvm"], client=vm["preset"], renderer=stamp,
                camera=summary["camera"], jdk=summary["jdk"], warnings=warnings,
                preflight={k: witness["host"][k] for k in ("cpu","availableMiB","guestAvailableMiB","power")},
                attempt=int(session.name[-3:]), exposure=summary["stats"]["seconds"],
                sceneSha256=witness["before"], sealSha256=checkpoint.sha(session/"isolation.json"),
                referenceSha256=checkpoint.sha(folder/"reference.json"), jfrSha256=archive["sha256"],
                runs=rows[1:], warmup=rows[0])


def excluded_attempt(dest, plan, index):
    """Retain warnings with raw receipts, without assigning a cause or pooling lost JVMs."""
    attempt = dest/"client-00"
    rows, unreadable = [], []
    for j, mode in enumerate(["warmup", *plan["sequence"]]):
        path = attempt/f"live-{j:03}"
        if not path.is_dir():
            continue
        try:
            check = iso.read(path/"checked.json")
            data = iso.read(path/"raw.json")
            raw = checkpoint.sha(path/"raw.json")
            i, treatment = client_study.treatment_for(mode)
            pack = plan["packs"][i]
            stats = client_study.check(data, treatment or mode, iso.read(attempt/"reference.json")[i])
            if check != dict(source=pack["sha256"], mode=mode, stats=stats, raw=raw):
                raise ValueError("原始收据不符")
            network = treatment != "local"
            gaps = stalls.intervals(data["fences"], pack["duration"])["stalls"] if network else []
            alerts = [dict(kind="gap", tick=g["end"], ms=g["ms"]) for g in gaps]
            alerts.extend(dict(kind="frame", tick=f["tick"], ms=round(f["intervalMs"], 4))
                          for f in data["frames"] if f["intervalMs"] > 50)
            rows.append(dict(index=j, mode=mode, rawSha256=raw, network=network, alerts=alerts))
        except (OSError, ValueError, TypeError, IndexError, KeyError):
            unreadable.append(j)
    return dict(index=index, attempt=int(dest.name[-3:]), profile=plan["profile"],
                recovered=(dest/"recovered.json").exists(), verifiedRuns=rows, incomplete=unreadable)


def aggregate(groups):
    if not groups or any(not g["runs"] for g in groups):
        raise ValueError("缺少完整隔离组")
    if len({(g["jdk"],tuple(g["settings"]),tuple(g["camera"]),g["referenceSha256"]) for g in groups}) != 1:
        raise ValueError("机位、渲染或逐刻基准变化，不可横向比较")
    table = defaultdict(list)
    seen = set()
    for g in groups:
        for r in [g["warmup"],*g["runs"]]:
            if (r["rawSha256"] in seen or (r["gaps"] is not None) != r["network"]
                    or r["longFrames"] != sum(a["kind"]=="frame" for a in r["alerts"])
                    or (r["gaps"] or 0) != sum(a["kind"]=="gap" for a in r["alerts"])):
                raise ValueError("轮次重复、告警总数或本地网络口径不一致")
            seen.add(r["rawSha256"])
            table[g["profile"],r["mode"]].append((g["index"], r))
    rows = []
    for (profile,mode), entries in table.items():
        runs = [r for _, r in entries]
        remote = runs[0]["network"]
        if any(r["network"] != remote for r in runs):
            raise ValueError("不可合并网络与本地回放")
        affected = [i for i, r in entries if r["alerts"]]
        rows.append(dict(profile=profile, mode=mode, label=NAMES[mode], count=len(runs),
                         affected=len(affected), affectedJvms=len(set(affected)),
                         jvms=len({i for i,_ in entries}), gaps=sum(r["gaps"] for r in runs) if remote else None,
                         maxGap=max(r["maxGap"] for r in runs) if remote else None,
                         longFrames=sum(r["longFrames"] for r in runs), maxFrame=max(r["maxFrame"] for r in runs),
                         p99Median=round(median(r["p99"] for r in runs), 3)))
    return sorted(rows, key=lambda r:(r["profile"],list(NAMES).index(r["mode"])))


def counts(table, warmup):
    rows = [r for r in table if (r["mode"]=="warmup") == warmup]
    return dict(runs=sum(r["count"] for r in rows), affected=sum(r["affected"] for r in rows),
                network=sum(r["count"] for r in rows if r["gaps"] is not None),
                gaps=sum(r["gaps"] or 0 for r in rows), longFrames=sum(r["longFrames"] for r in rows))


def ledger(report, hashes):
    """The compact, versioned receipt retains every warning and all run digests."""
    matrix = aggregate(report["groups"])
    if (report["matrix"] != matrix or report["counts"] != counts(matrix, False)
            or report["warmup"] != counts(matrix, True)):
        raise ValueError("封存结果与逐次告警不符")
    out = {k: report[k] for k in ("minecraft","view","length","tail","sources","resident",
                                   "counts","warmup","matrix","excluded")}
    out.update(schema=1, version="0.77.1", protocol=report["schema"], sourceSha256=hashes,
               thresholdsMs=dict(gap=100, frame=50), groups=[])
    seen = set()
    for i,g in enumerate(report["groups"]):
        modes = [run["mode"] for run in g["runs"]]
        key = g["profile"], g["repetition"]
        if (i != g["index"] or key in seen or modes != iso.sequence(g["repetition"] % 2)
                or g["warmup"]["mode"] != "warmup"):
            raise ValueError("隔离组顺序、预热或复测次序不符")
        seen.add(key)
        group = {k:g[k] for k in ("index","profile","repetition","server","client","preflight",
                                   "warnings","attempt","referenceSha256","sealSha256","jfrSha256")}
        group["renderer"] = g["renderer"]["render"]
        group["runs"] = []
        for j,r in enumerate([g["warmup"],*g["runs"]]):
            if j != r["index"] or r["network"] != (r["mode"] not in ("idle","local")):
                raise ValueError("批次轮号或时钟口径不符")
            entry = {k:r[k] for k in ("index","mode","rawSha256","network","maxFrame","maxGap","p99","packets","alive","warnings","alerts")}
            if j == 0:
                group["warmup"] = entry
            else:
                group["runs"].append(entry)
        out["groups"].append(group)
    return out


def strip(group):
    # Keep the paired tapes adjacent in actual playback order. Use a text
    # symbol as well as colour, and keep a literal dash for a local clock.
    short = {"warmup":"预热", "blank":"零粒子", "play":"播放", "receive":"收包",
             "record":"录作品", "local":"回放", "idle-record":"录空场", "idle":"空场"}
    i = group["index"]+1
    profile = html.escape(group["profile"])
    cells = []
    for run in (group["warmup"],*group["runs"]):
        flags = ("间" if run["gaps"] else "") + ("帧" if run["longFrames"] else "")
        badge = f'<b>{flags}</b>' if flags else ""
        state = ' class="over"' if flags else ''
        gap = f'{run["maxGap"]:.1f}' if run["maxGap"] is not None else "—"
        cells.append(f'<td{state}>{short[run["mode"]]}{badge}<br>{run["maxFrame"]:.1f}<br>{gap}</td>')
    return (f'<tr data-profile="{profile}"><th scope="row"><a href="#trial-{i}">{i} · {profile}</a>'
            f'<br>帧<br>间隔</th>{"".join(cells)}</tr>')


def page(report):
    def cells(values):
        return "".join("<td>"+html.escape("—" if v is None else str(v))+"</td>" for v in values)
    body = []
    for row in report["matrix"]:
        body.append('<tr data-profile="'+html.escape(row["profile"])+'">'+cells(
            [row["profile"],row["label"],f'{row["affected"]}/{row["count"]}',
             f'{row["affectedJvms"]}/{row["jvms"]}',row["gaps"],row["maxGap"],
             row["longFrames"],row["maxFrame"],row["p99Median"]])+'</tr>')
    notes = []
    for g in report["groups"]:
        rows = []
        for run in [g["warmup"],*g["runs"]]:
            for a in run["alerts"]:
                rows.append("<tr>"+cells([run["label"]+" #"+str(run["index"]), a["phase"],
                    a["tick"],"收包" if a["kind"]=="gap" else "长帧",a["ms"],a["stage"],
                    a.get("serverPauseMs"),a["match"]])+"</tr>")
        heading = f'第 {g["index"]+1} 组 · {g["profile"]} · 服务端 {g["server"]} / 客户端 {g["client"]} · {g["renderer"]["render"]}'
        messages = g["warnings"].copy()
        for run in [g["warmup"],*g["runs"]]:
            messages.extend(f'#{run["index"]} {warning}' for warning in run.get("warnings", []))
        message = "，".join(messages) or "预检无提醒"
        if pre := g.get("preflight"):
            message += f'。启动前可用内存 Windows {pre["availableMiB"]} MiB，WSL {pre["guestAvailableMiB"]} MiB。'
        clues = []
        for run in [g["warmup"],*g["runs"]]:
            for alert in run["alerts"]:
                if alert["kind"] != "gap":
                    continue
                values = alert["intervals"]
                at = " → ".join(f'{label} {values[key]:.2f}' for label,key in (
                    ("推进","serverMs"),("入队","enqueueMs"),("写出","writeMs"),
                    ("回调","networkMs"),("处理","elapsedMs")))
                clues.append(f'<p>#{run["index"]} 第 {alert["tick"]} 刻相邻标记的间隔（ms）<br>'
                             + at + "<br>" + html.escape("，".join(alert["evidence"])) + "</p>")
        notes.append(f'<details id="trial-{g["index"]+1}" data-profile="{html.escape(g["profile"])}"><summary>{html.escape(heading)} · {len(rows)} 条</summary><p>{html.escape(message)}</p>'
                     + ('<div><table><tr><th>轮次<th>阶段<th>刻<th>告警<th>毫秒<th>计时区间<th>服务端安全点重合 ms<th>客户端暂停证据</tr>'
                        + "".join(rows) + '</table></div>' if rows else '<p>本次未越过阈值。</p>') + ''.join(clues) + '</details>')
    for g in report.get("excluded", []):
        rows = [cells([r["index"], NAMES[r["mode"]], a["tick"], "收包" if a["kind"]=="gap" else "长帧", a["ms"]])
                for r in g["verifiedRuns"] for a in r["alerts"]]
        notes.append(f'<details data-profile="{html.escape(g["profile"])}"><summary>未计入 · 第 {g["index"]+1} 组'
                     f' · 尝试 {g["attempt"]+1} · {len(rows)} 条</summary>'
                     f'<p>该次启动中断或未完成封存。留存 {len(g["verifiedRuns"])} 轮可复算记录，'
                     f'{len(g["incomplete"])} 轮不完整。以下只列超限，不参与正式或预热统计。</p>'
                     + ('<div><table><tr><th>序号<th>阶段<th>刻<th>告警<th>毫秒</tr>'
                        + "".join("<tr>"+r+"</tr>" for r in rows) + "</table></div>" if rows else "")
                     + '</details>')
    c = report["counts"]
    template = Path(__file__).with_name("isolation.html").read_text()
    return (template.replace("{{counts}}",f'{c["runs"]} 轮 · {c["network"]} 轮计收包 · {c["gaps"]} 次收包告警 · {c["longFrames"]} 个长帧')
            .replace("{{profiles}}","".join(f"<option>{html.escape(n)}</option>" for n in dict.fromkeys(g["profile"] for g in report["groups"])))
            .replace("{{strip}}","".join(map(strip,report["groups"])))
            .replace("{{body}}","".join(body)).replace("{{notes}}","".join(notes)))


def write(root, trials):
    groups = [verify(iso.group(root, i), p, i) for i,p in enumerate(trials)]
    table = aggregate(groups)
    excluded = [excluded_attempt(session, plan, i) for i,plan in enumerate(trials)
                for session in sorted(iso.group(root,i).glob("session-[0-9][0-9][0-9]"))
                if session != iso.session_dir(iso.group(root,i))]
    report = dict(excluded=excluded, schema="isolation-1", minecraft=trials[0]["version"], view=trials[0]["view"],
                  length=trials[0]["length"], tail=trials[0]["tail"], sources=trials[0]["packs"],
                  resident=trials[0]["resident"], counts=counts(table, False), warmup=counts(table, True),
                  groups=groups, matrix=table)
    checkpoint.save(root/"isolation.json", report)
    with checkpoint.staged(root/"index.html") as dest:
        dest.write(page(report).encode())
    checkpoint.save(root/"ledger.json", ledger(report, {name:checkpoint.sha(root/name)
                    for name in ("index.html","isolation.json")}))
    return dict(batch=root.name, counts=report["counts"], warmup=report["warmup"],
                isolationSha256=checkpoint.sha(root/"isolation.json"), path=str(root/"index.html"))
