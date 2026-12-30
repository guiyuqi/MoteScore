"""Archive delayed receive markers and long frames at completed job boundaries.

The raw per-pass record remains authoritative. Only whitelisted numeric clock
samples leave it. A generation or attempt never overwrites an earlier alert.
"""
import bisect
from contextlib import contextmanager
from contextvars import ContextVar
import hashlib
import json
import math
import re

import checkpoint

ACTIVE = ContextVar("observer_incidents", default=None)
RADIUS = 40
GAP = 100
FRAME = 50
CLOCKS = ("serverMs", "enqueueMs", "writeMs", "completeMs", "networkMs", "elapsedMs")
FIELDS = {
    "fences": ("tick", "packets", "requested", *CLOCKS, "queueMs", "gcMs", "gcCount",
               "tickCostMs", "autoSaveMs", "particleMs", "heartbeatMs", "pendingTasks"),
    "frames": ("tick", "intervalMs", "elapsedMs", "watchdogMs", "renderMs", "swapMs",
               "cpuMs", "updateMs", "spawnMs", "created"),
    "samples": ("tick", "alive", "evicted", "pending", "updateMs"),
}


def extract(data, mode=None):
    """Use the same strict >100 ms and >50 ms thresholds as the release ledger."""
    fences = data["fences"]
    events = []
    prior = None
    for i, marker in enumerate(fences):
        if marker["tick"] != i or not math.isfinite(marker["elapsedMs"]):
            raise ValueError("收包序列不连续或时钟无效")
        if prior is not None:
            ms = marker["elapsedMs"] - prior["elapsedMs"]
            if ms < 0:
                raise ValueError("收包时钟倒退")
            # Locally replayed markers run on the render thread, without
            # a socket. A late frame is still meaningful in that control.
            if ms > GAP and mode != "local":
                delta = {k: round(marker[k]-prior[k], 4) for k in CLOCKS
                         if k in marker and k in prior and marker[k] >= prior[k] >= 0}
                events.append(dict(kind="receive", tick=i, ms=round(ms, 4), intervals=delta))
        prior = marker
    for frame in data.get("frames", []):
        if not math.isfinite(frame["intervalMs"]) or frame["intervalMs"] < 0:
            raise ValueError("帧耗时无效")
        if frame["intervalMs"] > FRAME:
            events.append(dict(kind="frame", tick=frame["tick"], ms=round(frame["intervalMs"], 4)))
    if not events:
        return None
    events.sort(key=lambda e: e["tick"])
    ranges = []
    for event in events:
        tick = event["tick"]
        start, end = max(-1, tick-RADIUS), min(len(fences), tick+RADIUS+1)
        if ranges and ranges[-1][1] >= start:
            ranges[-1][1] = max(ranges[-1][1], end)
        else:
            ranges.append([start, end])
    starts = [a for a, b in ranges]
    samples = {}
    for group, keys in FIELDS.items():
        out = []
        for row in data.get(group, []):
            tick = row["tick"]
            i = bisect.bisect_right(starts, tick)-1
            if i >= 0 and tick < ranges[i][1]:
                out.append({k: row[k] for k in keys if isinstance(row.get(k), (int, float))
                            and math.isfinite(row[k])})
        samples[group] = out
    # All these timestamps are relative to the same client pass. Server
    # monotonic stamps are kept separate and only their deltas are reported.
    windows = [(fences[max(a, 0)]["elapsedMs"] if a > 0 else 0, fences[b-1]["elapsedMs"])
               for a, b in ranges if fences]
    diag = data.get("diagnostics") or {}
    host = [[t, d] for t, d in diag.get("host", []) if math.isfinite(t) and math.isfinite(d)
            and any(t >= lo and t-d <= hi for lo, hi in windows)]
    load = [{k: item[k] for k in ("elapsedMs", "heapBytes", "processCpuNs")
             if isinstance(item.get(k), (int, float)) and math.isfinite(item[k])}
            for item in diag.get("load", []) if any(lo <= item["elapsedMs"] <= hi for lo, hi in windows)]
    return dict(schema=1, radius=RADIUS, ranges=ranges, events=events, host=host, load=load, **samples)


@contextmanager
def collecting(job, row, base):
    binding = ACTIVE.set((job, row, base))
    try:
        yield
    finally:
        ACTIVE.reset(binding)


def record(dest, data, mode, source):
    """Called after the capture and validation, before the next JVM round."""
    context = ACTIVE.get()
    if context is None:
        return
    job, row, base = context
    receipt = extract(data, mode)
    if receipt is None:
        return
    # Non-network controls can still have long frames. When a full live
    # timing receipt is available, attach the per-trigger stage windows too.
    plan = data.get("plan", {})
    if (plan.get("mode") == "live" and plan.get("treatment") != "local"
            and data.get("frames") and len(data.get("fences", ())) >= 2):
        import anomaly
        receipt["timeline"] = anomaly.analyze(data)
    if dest.resolve() != dest or (dest/"raw.json").is_symlink():
        raise ValueError("异常窗口不能通过链接读取")
    name = dest.relative_to(base).as_posix()
    receipt.update(generation=row["generation"], kind=row["kind"], attempt=name, mode=mode,
                   source=source, raw=checkpoint.sha(dest/"raw.json"))
    digest = hashlib.sha256(json.dumps(receipt, sort_keys=True, allow_nan=False).encode()).hexdigest()
    folder = job/"incidents"
    folder.mkdir(mode=0o700, exist_ok=True)
    if folder.resolve() != folder:
        raise ValueError("异常目录不能包含链接")
    path = folder/(digest+".json")
    if path.is_symlink():
        raise ValueError("异常记录不能包含链接")
    if not path.exists():
        checkpoint.save(path, receipt)
    elif json.loads(path.read_bytes()) != receipt:
        raise ValueError("同名异常记录与原始采集不同")
    receipts = row.setdefault("incidents", [])
    if not any(x["file"] == path.relative_to(job).as_posix() for x in receipts):
        receipts.append(summary(path, job, receipt))


def summary(path, job, data):
    events = data["events"]
    return dict(file=path.relative_to(job).as_posix(), attempt=data["attempt"],
                mode=data["mode"], source=data["source"], generation=data["generation"],
                receive=sum(x["kind"] == "receive" for x in events),
                frames=sum(x["kind"] == "frame" for x in events),
                worst=max(events, key=lambda e: e["ms"]))


def catalog(job):
    result = []
    folder = job/"incidents"
    if folder.is_symlink():
        raise ValueError("异常目录不能包含链接")
    for path in sorted(folder.glob("*.json")):
        if not re.fullmatch("[0-9a-f]{64}", path.stem) or path.is_symlink():
            raise ValueError("异常记录路径无效")
        data = json.loads(path.read_bytes())
        if hashlib.sha256(json.dumps(data, sort_keys=True, allow_nan=False).encode()).hexdigest() != path.stem:
            raise ValueError("异常窗口校验失败")
        result.append(summary(path, job, data))
    return result
