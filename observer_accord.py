"""MoteScore 0.28 adapter for the workspace's Observer. No shell commands."""
import re


def configure(info, members):
    duration = info["duration"]
    if (type(duration) is not int or not 1 <= duration <= 2200
            or len(info["score"]) > 8 or not isinstance(members, list)
            or not 1 <= len(members) <= 16):
        raise ValueError("无效联合排练")
    seen = set()
    count = 0
    for i, m in enumerate(members):
        if (not isinstance(m, dict) or not isinstance(m.get("id"), str)
                or not re.fullmatch("[a-z0-9_]{1,64}", m["id"]) or m["id"] in seen
                or m.get("score") != f"{info['score']}{i:x}"
                or any(type(m.get(k)) is not int for k in ("start","end","casts"))
                or not 0 <= m["start"] < m["end"] <= duration or not 1 <= m["casts"] <= 2560
                or not isinstance(m.get("decisions"), list)
                or any(type(v) is not int or not 0 <= v < 2300*49152 for v in m["decisions"])):
            raise ValueError("无效联合片段")
        count += len(m["decisions"])
        seen.add(m["id"])
    if count > 4096:
        raise ValueError("联合判定过多")
    info["accord"] = members


def measure(info, result, command, area_trace):
    def fields(score, keys):
        values = {}
        for key in keys.split():
            reply = command(f"scoreboard players get #{key} {score}.b")
            value = re.search(r" has ([0-9]+) ", reply)
            if not value:
                raise RuntimeError(f"联合片段 {score} #{key} 读取失败 {reply}")
            values[key] = int(value[1])
        return values

    result.update(fields(info["score"], "max peak maxreq total work peakops scans"))
    rows = []
    for m in info["accord"]:
        score = m["score"]
        row = fields(score, "begin starts done shots hits walls lost cut zones hooks dropped "
                            "short trim total work ztests zhit zout zheight zrepeat ztrim zcall")
        if not row["starts"] == row["done"] == m["casts"]:
            raise RuntimeError(f"联合片段 {score} 未完成")
        area_trace(score, dict(predicted=m["decisions"]), row)
        ticks = []
        for start in range(0, info["duration"], 96):
            reply = command(f"data get storage {score}:joint p{start//96}")
            match = re.search(r"\[([0-9, ]+)\]\s*$", reply)
            if not match:
                raise RuntimeError(f"联合片段 {score} 缺少采集页 {start} {reply[:80]}")
            page = [int(x) for x in match[1].split(",")]
            if len(page) != min(96,info["duration"]-start) or any(x > 2147483647 for x in page):
                raise RuntimeError("联合逐刻记录被截断")
            ticks.extend(page)
        row.update(id=m["id"], ticks=ticks)
        rows.append(row)
    for k in ("starts","done","ztests","zhit","zout","zheight","zrepeat","zcall",
              "ztrim","missing","extra","dropped"):
        result[k] = sum(r[k] for r in rows)
    result.update(members=rows, consistent=all(r["consistent"] for r in rows),
                  events=0, q0=0, q1=0, q2=0, q3=0, q4=0)
    return result


def measure_melee(info, result, command):
    """Get server decisions, including zero-spend active slots, in full."""
    ns = info["score"]
    if not re.fullmatch(r"[a-z0-9_]{1,9}", ns) or not 1 <= info["duration"] <= 1085:
        raise ValueError("战斗包的命名空间或时长无效")
    for key in ("starts done events rejected hits combos marks walls lost cut max peak maxreq "
                "total work peakops missing records").split():
        reply = command(f"scoreboard players get #{key} {ns}.b")
        m = re.search(r" has ([0-9]+) ", reply)
        if not m:
            raise RuntimeError(f"读取战斗计数 {key} 失败 {reply}")
        result["contacts" if key == "hits" else key] = int(m[1])
    if info.get("guides"):
        for key in ("wedge", "wsent", "wclip", "wprobes", "wspill"):
            match = re.search(r" has ([0-9]+) ", command(f"scoreboard players get #{key} {ns}.b"))
            if not match:
                raise RuntimeError(f"缺少预警实测项 {key}")
            result[key] = int(match[1])
    if result["starts"] != result["done"] or result["max"] > 12:
        raise RuntimeError(f"战斗实例未完成或越界 {result}")
    if result["records"] + result["events"] > 20000:
        raise RuntimeError("战斗明细溢出")
    for key, page, count in (("slotTrace","s",result["records"]),("eventTrace","e",result["events"])):
        values = []
        for start in range(0, count, 96):
            reply = command(f"data get storage {ns}:trace pages.{page}{start//96}")
            m = re.search(r"\[([0-9, ]+)\]\s*$", reply)
            if not m:
                raise RuntimeError(f"缺少战斗明细 {key} {start} {reply[:95]}")
            chunk = [int(n) for n in m[1].split(",")]
            if len(chunk) != min(96,count-start) or any(v//1000000 >= info["duration"] for v in chunk):
                raise RuntimeError("战斗明细被截断或时刻越界")
            values.extend(chunk)
        result[key] = sorted(values)
    result.update(q0=0,q1=0,q2=0,q3=0,q4=0)
    return result


def measure_trial(info, result, command):
    """Read each server-side occurrence, preserving repeats on the same tick."""
    lanes = []
    for member in info.get("accord", [info]):
        score = member["score"]
        if not re.fullmatch("[a-z0-9_]{1,9}", score):
            raise ValueError("非法事件计分板")
        m = re.search(r" has (\d+) ", command(f"scoreboard players get #ev {score}.b"))
        if not m or int(m[1]) > 4096:
            raise RuntimeError(f"{score} 事件表溢出或缺失")
        count = int(m[1])
        events = []
        for start in range(0, count, 96):
            reply = command(f"data get storage {score}:trail pages.p{start//96}")
            m = re.search(r"\[([0-9, ]+)\]\s*$", reply)
            if not m:
                raise RuntimeError(f"{score} 事件明细缺失 {reply[:100]}")
            values = [int(x) for x in m[1].split(",")]
            if len(values) != min(96, count-start) or any(v//512 >= info["duration"] for v in values):
                raise RuntimeError("事件明细截断或超时")
            events.extend(values)
        lanes.append(sorted(events))
    result["signalsByLane"] = lanes
