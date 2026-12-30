"""Optional loopback test. Receive one complete 1.21.8 Abyss cycle with
the workspace's existing headless client. Use --budget for five distance cycles
or --multi for two four-instance peak ticks. --scene [--auto] tests Skyfall.
--twins [--auto|--smart] tests the three Twins editions, --observer 0..3
selects a saved view for the original or smart scene. --twins --demo DIR
loads a full extracted demo-project instead, --bundle ZIP checks a published
selection. Run separately from mc.py verify."""
from pathlib import Path
from queue import Empty, Queue
from threading import Thread
from time import monotonic, sleep
import hashlib
import json
import re
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT.parent / "servers"))
import server_test as server


CLIENT = r"""
const bot = require("mineflayer").createBot({
    version: "1.21.8", host: "127.0.0.1", port: 25599,
    username: "MCFXObserver", auth: "offline", physicsEnabled: false, hideErrors: false
});
const digest = require('node:crypto').createHash('sha256');
let received = {dust:0, end_rod:0}, first = {}, last = {};
bot.once("spawn", () => console.log("READY"));
bot.on("kicked", reason => console.error("Disconnected", reason));
bot.on("error", e => console.error("Observer error", e.message));
bot._client.on("world_particles", packet => {
    const type = packet.particle.type;
    if (type !== "dust" && type !== "end_rod") return;
    const sample = [packet.x,packet.y,packet.z,packet.amount];
    first[type] ??= sample;
    last[type] = sample;
    received[type]++;
    digest.update([type,...sample.slice(0,3).map(x=>Math.round(x*1e6)),packet.amount].join(",")+"\n");
});
process.stdin.on("data", () => {
    console.log("RESULT " + JSON.stringify({received,first,last,sha:digest.copy().digest('hex')}));
});
"""


def lines(process):
    queue = Queue()

    def collect():
        for line in process.stdout:
            queue.put(line.rstrip())
        queue.put(None)

    Thread(target=collect, daemon=True).start()

    def until(marker, timeout=35):
        end = monotonic() + timeout
        tail = []
        while monotonic() < end:
            try:
                line = queue.get(timeout=max(0.01, end - monotonic()))
            except Empty:
                break
            if line is None:
                break
            tail = tail[-10:] + [line]
            if (marker in line if isinstance(marker, str) else marker.search(line)):
                return line
        raise RuntimeError(f"Did not see {marker}: {tail}")

    return until


def reference(pack, bands=None):
    digest = hashlib.sha256()
    result = {"dust": [], "end_rod": []}
    with zipfile.ZipFile(pack) as z:
        prefix = "data/fxabyssq/function/" if bands else "data/fxabyss/function/"
        tick = z.read(prefix + "tick.mcfunction").decode()
        if bands:
            paths = sorted((p for p in z.namelist() if "/distance/" in p), key=lambda p:int(Path(p).stem))
            variants = [re.findall(r"fxabyssq:(frames/\d+)", z.read(p).decode()) for p in paths]
            assert len(paths) == 133 and all(len(v) == 3 for v in variants)
            order = [row[b] for b in bands if b is not None for row in variants]
        else:
            from observer import dispatch_table
            order = [key for _, _, key in dispatch_table.calls(lambda p: z.read(prefix + p), "fxabyss", 160)]
        for frame in order:
            for line in z.read(prefix + frame + ".mcfunction").decode().splitlines():
                if not line.startswith("particle "):
                    continue
                words = line.split()
                kind = words[1].split("{")[0].split(":")[1]
                pos = [float(x[1:] or "0") for x in words[2:5]]
                pos[1] -= 57
                result[kind].append([*pos, int(words[9])])
                row = [kind, *(str(round(x*1e6)) for x in pos), words[9]]
                digest.update((",".join(row) + "\n").encode())
    return result, digest.hexdigest()


def main():
    multi = "--multi" in sys.argv
    optimized = multi or "--budget" in sys.argv
    ns = "fxabyssq" if optimized else "fxabyss"
    pack = ROOT / ("dist/abyss-budget-1.21.8.zip" if optimized else "dist/abyss-1.21.8.zip")
    twins = "--twins" in sys.argv
    scene = "--scene" in sys.argv or twins
    if scene:
        ns = "fxskyauto" if "--auto" in sys.argv else "fxsky"
        pack = ROOT / ("dist/skyfall-auto-1.21.8.zip" if "--auto" in sys.argv else "dist/skyfall-1.21.8.zip")
    if twins:
        idx = 2 if "--smart" in sys.argv else 1 if "--auto" in sys.argv else 0
        name, ns = [("twins", "fxtwins"), ("twins_shift", "fxshift"), ("twins_smart","fxsmart")][idx]
        pack = ROOT / f"dist/{name}-1.21.8.zip"
    spawn = f"{ns}:spawn"
    heap = "-Xmx1500M"
    if "--bundle" in sys.argv:
        if not twins:
            raise SystemExit("--bundle requires --twins")
        pack = Path(sys.argv[sys.argv.index("--bundle") + 1]).resolve()
        with zipfile.ZipFile(pack) as z:
            manifest = json.loads(z.read("mcfx-manifest.json"))
        entry = next(row for row in manifest["scenes"] if row["id"] == name)
        ns = entry["scoreboard"]
        spawn = entry["spawn"].removeprefix("/function ")
    elif "--demo" in sys.argv:
        if not twins:
            raise SystemExit("--demo requires --twins")
        pack = Path(sys.argv[sys.argv.index("--demo") + 1]).resolve() / "src/constellation"
        manifest = json.loads((pack / "data/constellation/function/mcfx/mcfx-manifest.json").read_text(encoding="utf-8"))
        ns = manifest["scenes"][name]["scoreboard"]
        spawn = f"constellation:mcfx/scenes/{name}/spawn"
        heap = "-Xmx3072M"
    else:
        with zipfile.ZipFile(pack) as z:
            frames = json.loads(z.read("mcfx-manifest.json"))["stats"]["events"]
    bot_dir = ROOT.parents[1] / "pixel/tools/bot"
    if not (bot_dir / "node_modules/mineflayer").is_dir():
        raise SystemExit("Optional Mineflayer dependency unavailable")
    server.configure("1.21.8")
    server.ensure_server_jar()
    server.prepare(str(pack))
    pipes = dict(stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                 encoding="utf-8", errors="replace", bufsize=1)
    proc = subprocess.Popen([server.JAVA, heap, "-Xms512M", "-jar", server.SERVER_JAR, "--nogui"],
                            cwd=server.TESTDIR, **pipes)
    watch = lines(proc)
    bot = None

    def command(text):
        print(text, file=proc.stdin, flush=True)

    try:
        watch("Done (", 180)
        command("defaultgamemode spectator")
        command("forceload add 0 0")
        bot = subprocess.Popen(["node", "-e", CLIENT], cwd=bot_dir, **pipes)
        observe = lines(bot)
        observe("READY")
        command("gamemode spectator MCFXObserver")
        command("tick freeze")
        command(f"execute positioned 0.0 -57.0 0.0 run function {spawn}")
        if scene:
            # Measure the predicted peak separately, then check total packets and cleanup.
            report = json.loads((ROOT / "dist/skyfall-load.json").read_text())
            plan = report["after" if "--auto" in sys.argv else "before"]
            pos = [0.0,0.0,8.0]
            if twins:
                report = json.loads((ROOT / "dist/twins-load.json").read_text())["plan"]
                plan = report[["before","staggered","after"][idx]]
                if "--observer" in sys.argv:
                    assert idx != 1
                    obs=report["observers"][int(sys.argv[sys.argv.index("--observer")+1])]
                    pos,plan=obs["position"],obs["after" if idx else "before"]
            peak = plan["peak_tick"] or 80
            command(f"tp MCFXObserver {pos[0]} {pos[1]-57.0} {pos[2]} 180 0")
            sleep(0.6)
            counts = []
            for n, at in [(peak, peak), (1, peak+1), (219-peak, 220)]:
                command(f"tick step {n}")
                watch(f"Stepping {n} tick")
                for _ in range(120):
                    sleep(0.25)
                    cond = (f"if entity @e[tag={ns}.instance,scores={{{ns}.t={at}}}]"
                            if at < 220 else f"unless entity @e[tag={ns}.instance]")
                    command(f"execute {cond} run say REACHED{at}")
                    command(f"say PROBE{at}")
                    if "REACHED" in watch(re.compile(f"REACHED{at}|PROBE{at}"), 5):
                        watch(f"PROBE{at}", 5)
                        break
                else:
                    raise RuntimeError(f"Scene clock failed at {at}")
                sleep(0.6)
                print("snapshot", file=bot.stdin, flush=True)
                payload = json.loads(observe("RESULT ").split("RESULT ", 1)[1])
                counts.append(sum(payload["received"].values()))
                print(ns, at, payload["received"])
            assert counts[1]-counts[0] == plan["peak_sites"]
            assert counts[-1] == plan["particle_commands"]
            print(ns,"peak", counts[1]-counts[0], "total", counts[-1], "cleanup passed")
            return
        if multi:
            report = json.loads((ROOT / "dist/abyss-budget-0.13.json").read_text())
            for _ in range(3):
                command(f"execute positioned 0.0 -57.0 0.0 run function {ns}:spawn")
            command("tp MCFXObserver 0.0 -57.0 8.0 180 0")
            sleep(0.6)
            last = 0
            for scenario in ["0", "auto"]:
                case = report["four_instances"][scenario]
                phase = [(case["after"]["peak_tick"] - i * case["spacing"]) % 160 for i in range(4)]
                selectors = [f"@e[tag={ns}.instance,scores={{{ns}.id={idx}}},limit=1]" for idx in range(1, 5)]
                for who, tick in zip(selectors, phase):
                    command(f"scoreboard players set {who} {ns}.t {tick}")
                command("tick step 1")
                watch("Stepping 1 tick")
                sleep(0.6)
                for who, tick in zip(selectors, phase):
                    command(f"scoreboard players get {who} {ns}.t")
                    assert f"has {(tick+1)%160} " in watch(f"[{ns}.t]", 5)
                print("snapshot", file=bot.stdin, flush=True)
                payload = json.loads(observe("RESULT ").split("RESULT ", 1)[1])
                total = sum(payload["received"].values())
                print("4 instances", phase, "measured", total - last, "predicted", case["after"]["peak_sites"])
                assert total - last == case["after"]["peak_sites"]
                last = total
            return
        # Reuse the same instance. The culled cycle must advance its clock
        # without depositing particles or replaying them when the observer returns.
        sequence = [(12, 0), (20, 1), (24, 2), (29, None), (8, 0)] if optimized else [(8, 0)]
        bands = []
        previous = 0
        for distance, band in sequence:
            bands.append(band)
            expected, sha = reference(pack, bands if optimized else None)
            command(f"tp MCFXObserver 0.0 -57.0 {distance}.0 180 0")
            sleep(0.4)
            command("data get entity MCFXObserver Pos")
            print(watch("entity data", 5))
            command("tick step 160")
            watch("Stepping 160 tick")
            who = f"@e[tag={ns}.instance,limit=1]"

            def matches(key, value):
                command(f"scoreboard players get {who} {ns}.{key}")
                return f"has {value} " in watch(f"{ns}.{key}", 5)

            for _ in range(60):
                sleep(0.5)
                if matches("frames", frames * (len(bands) - bands.count(None))) and (
                        not optimized or matches("out", frames * bands.count(None))) and matches("t", 0):
                    break
            else:
                raise RuntimeError(f"Clock or counters failed at {distance} blocks")
            if optimized:
                assert matches("lod", 0 if band is None else 3 - band)
            sleep(0.6)
            print("snapshot", file=bot.stdin, flush=True)
            payload = json.loads(observe("RESULT ").split("RESULT ", 1)[1])
            total = sum(payload["received"].values())
            print("distance", distance, "packets", total - previous, "cumulative", payload)
            previous = total
            for kind, samples in expected.items():
                assert payload["received"][kind] == len(samples), kind
                for key, sample in (("first", samples[0]), ("last", samples[-1])):
                    actual = payload[key][kind]
                    assert all(abs(x - y) < 1e-6 for x, y in zip(sample, actual)), (sample, actual)
            assert payload["sha"] == sha, sha
            print("Abyss one-cycle packet types, order, positions and count arguments match")
    finally:
        if bot and bot.poll() is None:
            bot.terminate()
            bot.wait(timeout=10)
        if proc.poll() is None:
            command("stop")
            proc.wait(timeout=60)


if __name__ == "__main__":
    main()
