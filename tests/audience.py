"""Reproducible 1.21.8 four-viewer A/B/C test for the vanilla exporter.

Run with --exe path/to/mcfx --out NEW_DIRECTORY [--rounds 2]. All eight
reference packs are pinned to their original 0.78 exports. Uses the local
official server, the Observer clock probe and four independent protocol
receivers from pixel/tools/bot. Never touches an active world.
"""
import argparse
from contextlib import suppress
from hashlib import sha256
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

from receiver import ROOT, server, lines
sys.path.insert(0, str(ROOT.parent/"servers/observer"))
import clocktrace
import dispatch_table

DISTANCES = dict(MCFXNear=12, MCFXMid=20, MCFXFar=24, MCFXOut=25)
POLICY = dict(mode="enforce", quality="high", commands=420, requested=640, per_viewer=True,
              culling=dict(enabled=True, near=12, middle=20, max_distance=24))
BASE = ("snow78", "ear78")
MODES = ("linear", "routed", "split")


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def output(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
    tmp.replace(path)


def read_pack(path, split=False):
    with ZipFile(path) as z:
        m = json.loads(z.read("mcfx-manifest.json"))
        ns = m["namespace"]
        n = m["duration_ticks"]
        require(m["pack_format"] == 81 and not m["loop"] and n == (320 if m["id"] in BASE or m["id"].startswith("zhu78_") else 240), "基线长度或版本改变")
        def read(name):
            return z.read(f"data/{ns}/function/{name}")
        rows = [[] for _ in range(n)]
        for t, shift, key in dispatch_table.calls(read, ns, n, distance=split):
            require(not shift, "需要固定原点")
            if split:
                # Resolve the nearest tier. Selectors on each particle line
                # decide which of the four observers should see it.
                call = next(s for s in read(key+".mcfunction").decode().splitlines()
                            if "return run function" in s)
                key = call.split(":", 1)[1]
            rows[t] = list(dispatch_table.frame_lines(read, ns, key))
        stats = m["stats"]
        require(sum(map(len, rows)) == stats["particle_commands"], "粒子帧未展开完全")
        record = dict(namespace=ns, sha256=sha(path), source=m["input_sha256"],
                      compiler=m["compiler_version"], functions=sum(p.endswith(".mcfunction") for p in z.namelist()),
                      commands=stats["particle_commands"], peak=stats["peak_sites"],
                      dispatch=stats.get("dispatch", {"strategy":"linear", "peak":stats["events"],
                                         "checks_per_cycle":stats["events"] * n}))
        return record, rows


def build(args):
    packs = args.out/"packs"
    packs.mkdir()
    output(packs/"split.budget.json", POLICY)
    sources = {}
    ticks = {}
    for key in ("snow78", "ear78", "sync78", "wave78", "shed78", "zhu78_a", "zhu78_b", "zhu78_c"):
        baseline, = args.legacy.glob(f"*/legacy/{key}-1.21.8.zip")
        original = ROOT/"examples"/f"{key}.mcfx.json"
        sources[key] = {}
        previous = None
        for j, mode in enumerate(MODES if key in BASE else MODES[:2]):
            dst = packs/f"{key}-{mode}.zip"
            if j == 0:
                shutil.copyfile(baseline, dst)
            else:
                command = [args.exe, "build", original, "--namespace", ("rs" if j == 1 else "ps")+key]
                if j == 2:
                    command.extend(["--budget", packs/"split.budget.json"])
                with TemporaryDirectory(dir=packs) as work:
                    home = Path(work)/"data_pack"
                    subprocess.run([*command, "--out", home], stdout=subprocess.DEVNULL, check=True)
                    with ZipFile(dst,"w") as archive:
                        for p in sorted(home.rglob("*")):
                            if p.is_file():
                                info = ZipInfo(p.relative_to(home).as_posix())
                                info.create_system = 3
                                archive.writestr(info, p.read_bytes(), compress_type=ZIP_DEFLATED)
            record, rows = read_pack(dst, j == 2)
            require(record["source"] == sha(original), f"{key} 参考工程发生改变")
            if j == 0:
                require(record["compiler"] == "0.78.0", "线性基线必须用原始导出")
                previous = rows
            elif j == 1:
                require(previous == rows, f"{key} 存在改点、改色或重排")
            else:
                require(previous == [[line.rsplit(b" @a", 1)[0] for line in row] for row in rows],
                        "逐人投递改写了近景内容")
            sources[key][mode] = record
            ticks[key, mode] = [[sum(j != 2 or distance <= int(p.split(b"..")[-1][:-1]) for p in frame)
                                 for frame in rows] for distance in DISTANCES.values()]
        print("对照一致", key, sources[key]["routed"]["dispatch"], flush=True)
    return sources, ticks


def put(folder, leaf, text):
    path = folder/leaf
    path.parent.mkdir(exist_ok=True, parents=True)
    path.write_text(text+"\n")


def setup(out, folder, port):
    server.configure("1.21.8")
    server.ensure_server_jar()
    server.TESTDIR = str(folder)
    server.WORLD = str(folder/"world")
    paths = [out/f"packs/{key}-{mode}.zip" for mode in MODES for key in BASE]
    server.prepare(str(paths[0]))
    props = folder/"server.properties"
    props.write_text(props.read_text().replace("max-players=1\n", "max-players=4\n")
        .replace("server-port=25599", f"server-port={port}")+
        "network-compression-threshold=256\nenforce-secure-profile=false\n")
    data = folder/"world/datapacks"
    for pack in paths[1:]:
        shutil.copyfile(pack, data/pack.name)
    # Only this disposable controller sends markers. It is enabled last.
    lab = data/"zz-audience"
    put(lab, "pack.mcmeta", json.dumps({"pack":{"pack_format":81,"description":"MCFX audience timing"}}))
    put(lab, "data/minecraft/tags/function/tick.json", '{"values":["audience:tick"]}')
    put(lab, "data/audience/function/tick.mcfunction",
        "execute if score #left mcfx_base matches 1.. run function audience:stamp with storage audience:state test")
    put(lab, "data/audience/function/stamp.mcfunction", """
$title MCFXNear actionbar {text:"MCFX|$(id)|",extra:[{score:{name:"#seq",objective:"mcfx_base"}}]}
title @a[name=!MCFXNear] actionbar {text:"fence"}
scoreboard players add #seq mcfx_base 1
scoreboard players remove #left mcfx_base 1""")
    return clocktrace.jvm_options(folder, server.SERVER_JAR)


def send(proc, text):
    print(text, file=proc.stdin, flush=True)


def close(proc, command, timeout):
    if proc is None or proc.poll() is not None:
        return
    with suppress(BrokenPipeError):
        send(proc, command)
    try:
        proc.wait(timeout)
    except subprocess.TimeoutExpired:
        proc.terminate()
        try:
            proc.wait(20)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
        raise


def start(proc, watch):
    watch("Done (", 200)
    send(proc, "defaultgamemode spectator")
    send(proc, "tick freeze")
    send(proc, "forceload add 0 0")
    send(proc, "scoreboard objectives add mcfx_base dummy")
    send(proc, "gamerule doMobSpawning false")
    send(proc, "datapack disable \"file/zz-audience\"")
    send(proc, "datapack enable \"file/zz-audience\" last")
    send(proc, "say SERVER_READY")
    watch("SERVER_READY", 80)


def position(proc, watch, observe):
    observe("READY", 70)
    send(proc, "gamemode spectator @a")
    for viewer, distance in DISTANCES.items():
        send(proc, f"tp {viewer} 0.0 -57.0 {distance}.0 180 0")
        watch(f"Teleported {viewer}", 10)
    time.sleep(1.0)


def measure(folder, sources, ticks, proc, watch, bot, observe, key, mode, copies, short):
    tag = sources[key][mode]["namespace"]
    nonce = secrets.token_hex(8)
    first, length = (120, 32) if short else (0, 320)
    expected = [[t*copies for t in v[first:first+length]] for v in ticks[key, mode]]
    send(bot, str(length))
    observe("ARMED")
    for _ in range(copies):
        send(proc, f"execute positioned 0.0 -57.0 0.0 run function {tag}:spawn")
    if first:
        send(proc, f"scoreboard players set @e[tag={tag}.instance] {tag}.t {first}")
    send(proc, f'data modify storage audience:state test set value {{id:"{nonce}"}}')
    send(proc, f"scoreboard players set #left mcfx_base {length}")
    send(proc, "scoreboard players set #seq mcfx_base 0")
    send(proc, f"tick step {length}")
    watch(f"Stepping {length} tick", 30)
    result = json.loads(observe("RESULT ", 55).split("RESULT ", 1)[1])
    if short:
        send(proc, f"kill @e[tag={tag}.instance]")
    send(proc, f"execute unless entity @e[tag={tag}.instance] run say END_{nonce}")
    watch("END_"+nonce, 10)
    fences = [{} for _ in range(length)]
    require(clocktrace.join(folder/"mcfx-clock.tsv", {"id":nonce}, fences), "缺少服务端实测时钟")
    require([s["commands"] for s in fences] == expected[0], f"{key} 服务端逐刻发射不一致")
    for i, row in enumerate(result):
        require(row["ticks"] == expected[i] and row["requests"] == sum(expected[i]),
                f"{key} {mode} {i} 逐刻实收不一致，实际 {sum(row['ticks'])}，预计 {sum(expected[i])}")
    return dict(id=nonce, name=key, mode=mode, copies=copies, viewers=result, fences=fences)


def run(args, sources, ticks, folder):
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    opts = setup(args.out, folder, port)
    pipes = dict(stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                 encoding="utf-8",errors="replace",bufsize=1)
    bot_lib = ROOT.parents[1]/"pixel/tools/bot/node_modules"
    require((bot_lib/"mineflayer").is_dir(), "缺少工作区已安装的协议客户端")
    bot = None
    proc = subprocess.Popen([server.JAVA, "-Xms512m", "-Xmx1536m", "-XX:ActiveProcessorCount=4",
                             *opts, "-jar", server.SERVER_JAR, "--nogui"], cwd=folder, **pipes)
    watch = lines(proc)
    try:
        start(proc, watch)
        bot = subprocess.Popen(["node", Path(__file__).with_name("audience_clients.cjs"), str(port)],
                               env={**os.environ,"NODE_PATH":str(bot_lib)}, **pipes)
        observe = lines(bot)
        position(proc, watch, observe)
        count = 0
        for key in BASE:
            for mode in MODES:
                measure(folder, sources, ticks, proc, watch, bot, observe, key, mode, 2, True)
                print("预热通过", key, mode, flush=True)
        if args.quick:
            return
        for cycle in range(args.rounds):
            for copies in ((1,4,8,16) if cycle%2 == 0 else (16,8,4,1)):
                for key in (BASE if cycle%2 == 0 else BASE[::-1]):
                    for mode in (MODES if cycle%2 == 0 else MODES[::-1]):
                        trial = measure(folder, sources, ticks, proc, watch, bot, observe,
                                        key, mode, copies, False)
                        trial["round"] = cycle
                        count += 1
                        print(count, key, mode, copies, [v["frames"] for v in trial["viewers"]], flush=True)
                        output(args.out/f"trial-{count:03}.json", trial)
    finally:
        try:
            close(bot, "STOP", 10)
        finally:
            close(proc, "stop", 90)
        for log in ("mcfx-clock.tsv", "mcfx-gc.log", "logs/latest.log"):
            if (folder/log).is_file():
                shutil.copyfile(folder/log, args.out/Path(log).name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--legacy", type=Path, default=ROOT/"dist/studies/snow78")
    parser.add_argument("--rounds", type=int, choices=range(1,6), default=2)
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--build-only", action="store_true")
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    sources, ticks = build(args)
    output(args.out/"sources.json", sources)
    if not args.build_only:
        with TemporaryDirectory(dir=args.out) as folder:
            run(args, sources, ticks, Path(folder))


if __name__ == "__main__":
    main()
