"""Correlate JFR page events with *whole ticks*, separately from marker gaps."""
from bisect import bisect_left, bisect_right
from collections import defaultdict
from dataclasses import dataclass, field
import json
import re

import checkpoint
import memory_phases
import memory_report


def ns(ms):
    return round(ms * 1_000_000)


def ms(n):
    return round(n / 1_000_000, 6)


def overlap(a, b, x, y):
    return max(0, min(b, y) - max(a, x))


def peak(spans, a, b):
    return ms(max((overlap(a, b, *s) for s in spans), default=0))


@dataclass
class Recording:
    """Shared by several client configurations, never share their tick counts."""
    pages: list = field(default_factory=list)
    moves: list = field(default_factory=list)
    hosts: list = field(default_factory=list)
    labels: dict = field(default_factory=lambda: defaultdict(list))
    hashes: dict = field(default_factory=dict)
    zgc: bool = False

    def read(self, kind, fields):
        start, end, *args = fields
        a, b = int(start), int(end)
        if b < a:
            raise ValueError("JFR 内存页区间倒退")
        if kind == "relocate":
            self.moves.append((a, b, int(args[0])))
            return
        group, tid, typ, size, committed, flag, stack = args
        if flag not in ("true", "false") or int(size) <= 0 or int(committed) < 0:
            raise ValueError("JFR 页分配参数异常")
        self.pages.append((a, b, dict(eventThread=group, osThreadId=int(tid), type=typ,
                                     size=int(size), committed=int(committed), nonBlocking=flag == "true",
                                     durationMs=ms(b-a), stack=stack.split("|") if stack else [])))

    def attach(self, folder, vm):
        self.zgc = "-XX:+UseZGC" in vm["args"]
        self.pages.sort(key=lambda p: p[0])
        self.moves.sort()
        hosts = folder/"host.jsonl"
        if hosts.is_file():
            self.hashes["host"] = checkpoint.sha(hosts)
            self.hosts = [json.loads(line) for line in hosts.read_text().splitlines()]
            if (any(r["start"] != vm["start"] for r in self.hosts)
                    or any(x["monotonicNs"] >= y["monotonicNs"] for x, y in zip(self.hosts, self.hosts[1:]))):
                raise ValueError("主机采样混入其他进程或时钟倒退")
        if self.moves and (folder/"mcfx-memory.log").is_file():
            text = memory_phases.read_details(folder)
            for x, y, ident, name in memory_report.concurrent_gc(text):
                if re.fullmatch(r"(?:[YOyo]: )?Concurrent Relocate", name):
                    self.labels[ident].append((x, y, name))
            for path in sorted(folder.glob("mcfx-memory.log*")):
                if path.is_file() and re.fullmatch(r"mcfx-memory\.log(?:\.\d+)?", path.name):
                    self.hashes[path.name] = checkpoint.sha(path)

    def relocation(self, a, b, ident, origin, uptime):
        # The same GC id can contain young and old relocations. JFR defines
        # the window; the log only adds a generation label when both agree.
        end = b - origin + uptime
        names = [label for x, y, label in self.labels.get(ident, [])
                 if abs(y-end) < ns(3) and abs((y-x)-(b-a)) < ns(.005)]
        return dict(gcId=ident, name=names[0] if len(names) == 1 else "Concurrent Relocate",
                    startMs=ms(a-origin), durationMs=ms(b-a))


@dataclass
class TickStats:
    ticks: int = 0
    slow: int = 0
    longest: int = 0

    def add(self, duration):
        self.ticks += 1
        self.slow += duration > ns(50)
        self.longest = max(self.longest, duration)

    def summary(self):
        return dict(ticks=self.ticks, slow=self.slow,
                    slowRate=round(self.slow/self.ticks, 7) if self.ticks else None,
                    maxMs=ms(self.longest) if self.ticks else None)


def marker_parts(f, a, b, x, y):
    """Clip to each measured part of marker execution, leaving setup/exit separate."""
    queued = a + ns(f["enqueueMs"]) - ns(f["serverMs"])
    marker = queued - ns(f["main"]["markerMs"])
    funcs = marker - ns(f["main"]["beforeMarkerMs"])
    return {key: ms(overlap(start, end, x, y)) for key, start, end in (
        ("setup", a, funcs), ("beforeMarker", funcs, marker), ("marker", marker, queued),
        ("afterMarker", queued, b))}


def detail(data, tick, origin, rec, pages, moves, pauses, stalls, gap):
    f = data["fences"][tick]
    probe = data["serverProbe"]
    a = origin + ns(f["serverMs"])
    b = a + ns(f["tickCostMs"])
    if gap:
        left = origin + ns(data["fences"][tick-1]["completeMs"])
        right = origin + ns(f["completeMs"])
    refs = []
    for key, (x, y, event) in pages.items():
        whole = overlap(a, b, x, y)
        completion = overlap(left, right, x, y) if gap else None
        if whole or completion:
            refs.append(dict(id=key, eventThread=event["eventThread"], tickMs=ms(whole),
                             markerParts=marker_parts(f, a, b, x, y) if whole else None,
                             completionMs=ms(completion) if gap else None))
    moves_here = [dict(gcId=row["gcId"], name=row["name"], overlapMs=ms(overlap(a, b, x, y)), atStart=x <= a < y)
                  for x, y, row in moves if overlap(a, b, x, y)]
    safepoints, spans = [], []
    for p in probe.get("safepoints", []):
        stop = origin + ns(p["endMs"])
        spans.append((stop-ns(p["ms"]), stop))
        duration = overlap(a, b, *spans[-1])
        if duration:
            safepoints.append(dict(name=p["name"], overlapMs=ms(duration)))
    def main_page(key):
        return max((p[key] for p in refs if p["eventThread"] == "main" and p[key]), default=None)
    completion = None
    if gap:
        completion = dict(startMs=ms(left-origin), durationMs=ms(right-left),
                          gcMs=peak(pauses, left, right), stallMs=peak(stalls, left, right),
                          safepointMs=peak(spans, left, right) if "safepoints" in probe else None,
                          mainPageMs=main_page("completionMs"))
    context = memory_phases.tick_context(data, tick, rec.hosts)
    if "linux" in context:
        linux = context["linux"]
        if min(linux["minorFaults"], linux["majorFaults"], *linux["systemPressureMs"].values()) < 0:
            raise ValueError("主机采样计数倒退")
        # Same bracketing samples as tick_context, including intermediate values.
        lo = bisect_right(rec.hosts, probe["originNs"] + a-origin, key=lambda r: r["monotonicNs"]) - 1
        hi = bisect_left(rec.hosts, probe["originNs"] + b-origin, key=lambda r: r["monotonicNs"])
        for name, source, combine in (("peakSwapMiB", "VmSwap", max), ("minAvailableMiB", "MemAvailable", min)):
            values = [r.get("memoryKiB", {}).get(source) for r in rec.hosts[lo:hi+1]]
            if values and None not in values:
                linux[name] = round(combine(values)/1024, 3)
    return dict(tick=tick, startMs=f["serverMs"], tickMs=f["tickCostMs"], commands=f["commands"],
                packets=f["packets"], autoSaveMs=f.get("autoSaveMs"), main=f["main"],
                gapMs=gap["intervals"]["elapsedMs"] if gap else None, stage=gap["stage"] if gap else None,
                gcMs=peak(pauses, a, b), stallMs=peak(stalls, a, b),
                safepointMs=max((s["overlapMs"] for s in safepoints), default=0)
                            if "safepoints" in probe else None, safepoints=safepoints,
                mainPageMs=main_page("tickMs"), completion=completion,
                pages=refs, relocations=moves_here, **context)


class Analysis:
    def __init__(self, recording):
        self.source = recording
        self.events = {}
        self.windows = []
        self.stats = defaultdict(TickStats)
        self.relocations = []
        self.last = 0
        self.near = 0

    def add(self, n, mode, data, duration, pair, meta, pauses, stalls, gaps):
        fs = data["fences"]
        rec = self.source
        origin = pair["startNs"]
        finish = max(pair["endNs"], origin + ns(fs[-1]["serverMs"]) + ns(fs[-1]["tickCostMs"]))
        if origin < self.last or finish > meta["endNs"]:
            raise ValueError("服务端整刻区间重叠或录制不全")
        self.last = finish
        probe = data["serverProbe"]
        uptime = probe["originNs"] - probe["offsetNs"]
        pages = {}
        for key, (x, y, event) in enumerate(rec.pages):
            if x >= finish:
                break
            if x >= origin or y > origin:
                pages[key] = (x, y, event)
                if key not in self.events:
                    self.events[key] = dict(event, id=key, run=n, mode=mode, startMs=ms(x-origin),
                                            runOverlapMs=ms(overlap(origin, finish, x, y)))
        moves = [(x, y, rec.relocation(x, y, ident, origin, uptime)) for x, y, ident in rec.moves
                 if overlap(origin, finish, x, y)]
        for _, _, row in moves:
            row.update(run=n, ticks=0, slow=0)
            self.relocations.append(row)
        alerts = {g["tick"]: g for g in gaps}
        previous = origin
        for i, f in enumerate(fs):
            at, cost = origin + ns(f["serverMs"]), ns(f["tickCostMs"])
            if cost < 0 or at < previous or at+cost > finish:
                raise ValueError("无效的服务端整刻区间")
            previous = at + cost
            phase = "play" if i < duration else "tail"
            inside = False
            for x, y, row in moves:
                if x <= at < y:
                    inside = True
                    row["ticks"] += 1
                    row["slow"] += cost > ns(50)
            if any(min(abs(at-x), abs(at-y)) <= ns(3) for x, y, _ in moves):
                self.near += 1
            for label in ("all", "inside" if inside else "outside", phase, "mode/"+mode):
                self.stats[label].add(cost)
            if cost > ns(50) or i in alerts:
                row = detail(data, i, origin, rec, pages, moves, pauses, stalls, alerts.get(i))
                row.update(run=n, mode=mode, phase=phase, wallSpreadMs=pair["wallSpreadMs"],
                           raw=data.get("_rawSha256"))
                self.windows.append(row)

    def summary(self):
        rec = self.source
        main = [row for row in self.events.values() if row["eventThread"] == "main"]
        # Keep every referenced page even if many unrelated allocations
        # precede it. Only the separate ranking is bounded on long runs.
        ranking = sorted(self.events.values(), key=lambda r: -r["durationMs"])
        keep = {ref["id"] for w in self.windows for ref in w["pages"]}
        keep.update(row["id"] for row in ranking[:48])
        counts = defaultdict(list)
        for row in ranking:
            counts[row["eventThread"], row["type"]].append(row)
        by_thread = [dict(eventThread=t, type=p, count=len(rows), peakMs=rows[0]["durationMs"])
                     for (t, p), rows in counts.items()]
        return dict(zgc=rec.zgc, count=len(ranking), mainEvents=len(main), byThread=by_thread,
                    peakMainMs=max((e["durationMs"] for e in main), default=None),
                    events=[r for r in ranking if r["id"] in keep], windows=self.windows,
                    relocations=self.relocations, nearBoundary=self.near, sources=rec.hashes,
                    all=self.stats["all"].summary(),
                    inside=self.stats["inside"].summary() if rec.moves else None,
                    outside=self.stats["outside"].summary() if rec.moves else None,
                    phases={k:self.stats[k].summary() for k in ("play", "tail")},
                    modes={k[5:]:v.summary() for k,v in self.stats.items() if k.startswith("mode/")})
