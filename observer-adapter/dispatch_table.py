"""Read the baked time table without guessing tick numbers from file names.

A short animation can be inline. A long one has a tree of ranges. Frame
indices are local deduplication keys and may recur in any number of leaves.
"""
import re


def calls(read, namespace, length, *, scope="", distance=False):
    """Yield (tick, position clause, function key) in execution order.

    read receives a path relative to the scoped function directory and
    returns bytes. Supports ZipFile.read and directory-backed verification.
    """
    head = re.escape(namespace + ":" + scope)
    rule = re.compile(r"\bmatches (\d+)(?:\.\.(\d+))?( positioned [^\n]+?)? run function "
                      + head + r"(routes/\d+_\d+|frames/\d+|distance/\d+)$")
    visited = set()
    last = -1

    def expand(name, low, high, depth):
        nonlocal last
        if name in visited or depth > 8 or len(visited) >= 8192:
            raise ValueError(f"帧调度重复、循环或超过限制 · {name}")
        visited.add(name)
        try:
            lines = read(name+".mcfunction").decode("utf8").splitlines()
        except (KeyError, OSError) as exc:
            raise ValueError(f"帧调度缺少函数 · {name}") from exc
        end = low-1
        first = None
        for line in lines:
            if line.startswith("#") or not line.strip():
                continue
            match = rule.search(line)
            if not match:
                if depth or any("/"+key in line or ":"+key in line for key in ("routes/", "frames/", "distance/")):
                    raise ValueError(f"无法识别帧调度 · {name}")
                continue  # clock advance and cleanup
            a, b, shift, key = match.groups()
            a, b = int(a), int(b or a)
            if not (end < a <= b <= high and a > last):
                raise ValueError(f"帧调度重叠、逆序或越界 · {key}")
            if first is None:
                first = a
            end = b
            if key.startswith("routes/"):
                if shift or key != f"routes/{a}_{b}":
                    raise ValueError(f"帧调度范围不匹配 · {key}")
                yield from expand(key, a, b, depth + 1)
            else:
                if key.startswith("distance/") and not distance:
                    raise ValueError("需明确指定距离档位才能展开分档指令")
                for tick in range(a, b + 1):
                    last = tick
                    yield tick, shift or "", key
        if depth and (first != low or end != high):
            raise ValueError(f"帧调度分支缺失端点 · {name}")

    if not 0 < length <= 1_000_000:
        raise ValueError("无效帧调度长度")
    yield from expand("tick", 0, length - 1, 0)


def frame_lines(read, namespace, key):
    """Preserve compact calls, repeated points and particle order."""
    helper = re.compile(rb"function "+re.escape(namespace.encode())+rb":(static/\d+)")
    for line in read(key + ".mcfunction").splitlines():
        if line.startswith(b"particle "):
            yield line
        elif ref := helper.fullmatch(line):
            for row in read(ref[1].decode() + ".mcfunction").splitlines():
                if row.startswith(b"particle "):
                    yield row
                elif row and not row.startswith(b"#"):
                    raise ValueError("静态粒子块包含未知命令")


def schedule(pack, ns, length):
    """Return rows of particle commands for a stationary, single-tier study."""
    def read(name):
        return pack.read(f"data/{ns}/function/{name}")
    rows = [[] for _ in range(length)]
    for tick, shift, key in calls(read, ns, length):
        if shift:
            raise ValueError("逐行对照需要固定原点，请先展开位置变换")
        rows[tick].extend(frame_lines(read, ns, key))
    return rows
