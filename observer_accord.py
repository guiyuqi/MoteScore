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
