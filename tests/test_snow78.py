"""0.78 brush study. Offline contracts always run, original captures are opt-in."""
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
import struct
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples"))
import snow78_report as report
import snow78_render as render

CONTROL = ("zhu78_a", "zhu78_b", "zhu78_c")
GROUPS = [("leap", ("snow78", "ear78")),
          ("practice", ("sync78", "wave78", "shed78")), ("rush", CONTROL)]
BUDGETS = dict(snow78=(45, 9138, 488), ear78=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(CONTROL, (45, 9138, 488)))
VIEWS = ("front", "side", "detail", "top")


def fixed_dust_interval(commands, length, factor=1.0):
    """Reconstruct the lifetime envelope from exported single-dust requests.

    Vary only size in memory, leaving every scheduled position and tick fixed.
    Using the published SNBT here also catches drift in the compiler's rounding.
    """
    single = struct.Struct("f")

    def f32(x):
        return single.unpack(single.pack(x))[0]

    births = Counter()
    for (tick, line), count in commands.items():
        m = re.fullmatch(rb"particle minecraft:dust\{[^}]*,scale:([0-9.]+)\} "
                         rb"\S+ \S+ \S+ 0 0 0 0 1 (normal|force)", line)
        if not m:
            raise ValueError(f"Expected a single dust request at {tick}: {line!r}")
        size = f32(max(0.01, round(float(m[1]) * factor, 6)))
        births[tick, size] += count
    mean, variance, maximum = [0.] * length, [0.] * length, [0] * length
    for (tick, size), count in births.items():
        # Vanilla draws k=floor(8/(0.2+0.8U)). Integrate its survival function
        # over the distinct ages after the game's float multiply and truncation.
        start = tick
        for k in range(8, 41):
            stop = min(length, tick + max(1, int(f32(k * size))) + 1)
            probability = (8 / k - 0.2) / 0.8
            for t in range(start, stop):
                mean[t] += count * probability
                variance[t] += count * probability * (1 - probability)
                maximum[t] += count
            start = stop

    def margin(t, trials):
        x = math.log(20 * trials)
        return x / 3 + math.sqrt(x*x / 9 + 2*x*variance[t]) if variance[t] else 0

    peak = mean.index(max(mean))
    active = sum(n > 0 for n in maximum)
    upper = [min(n, math.ceil(mean[t] + margin(t, active))) for t, n in enumerate(maximum)]
    return (math.floor(mean[peak] - margin(peak, 1)), math.floor(mean[peak] + 0.5),
            max(upper), upper.index(max(upper)))


class WindStudy(unittest.TestCase):
    def test_gallery_rejects_unplanned_missing_or_changed_stills_in_either_renderer(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            gallery = root/"gallery"
            groups = [dict(name="leap", folder="frames", ids=[dict(id="snow78")], shots=[49])]
            paths = []
            hashes = []
            for base, folder in ((root, "frames"), (root/"shader", "shaded")):
                passes = {}
                lines = []
                for view in VIEWS:
                    rel = f"{folder}/snow78/{view}/0049.png"
                    p = gallery/rel
                    p.parent.mkdir(parents=True)
                    p.write_bytes(rel.encode())
                    paths.append(p)
                    digest = sha256(p.read_bytes()).hexdigest()
                    passes[f"A/{view}/exact"] = {"files": {p.name: digest}}
                    lines.append(f"{rel}/{digest}\n")
                hashes.append(sha256("".join(sorted(lines)).encode()).hexdigest())
                (base/"leap").mkdir(parents=True)
                (base/"leap/checkpoint.json").write_text(json.dumps(dict(passes=passes)))
            shader = dict(shots=dict(leap=[49]), images=4, sha256=hashes[1])
            self.assertEqual(report.gallery_sha256(gallery, groups, shader), hashes[0])
            with self.assertRaises(ValueError):
                report.gallery_sha256(gallery, groups)
            with self.assertRaises(ValueError):
                report.gallery_sha256(gallery, groups, dict(shader, sha256=hashes[0]))
            for p in (paths[0], paths[-1]):
                original = p.read_bytes()
                extra = p.with_name("0099.png")
                extra.write_bytes(original)
                with self.assertRaises(ValueError):
                    report.gallery_sha256(gallery, groups, shader)
                extra.unlink()
                p.unlink()
                with self.assertRaises(ValueError):
                    report.gallery_sha256(gallery, groups, shader)
                p.write_bytes(b"mismatch")
                with self.assertRaises(ValueError):
                    report.gallery_sha256(gallery, groups, shader)
                p.write_bytes(original)

    def test_profile_recipe_keeps_the_middle_pack_and_uses_shared_shots(self):
        for renderer, count in (("vanilla", 924), ("complementary", 192)):
            plan = report.profile_plan(renderer)
            shaded = renderer == "complementary"
            self.assertEqual(plan["environment"]["MCFX_SHADER"], renderer if shaded else "")
            self.assertEqual(sum(j["images"] for j in plan["jobs"]), count)
            for (group, ids), job in zip(GROUPS, plan["jobs"], strict=True):
                args = job["argv"]
                self.assertEqual(job["group"], group)
                self.assertEqual(args[6:8], [f"dist/{i}-1.21.8.zip" for i in (ids[0], ids[-1])])
                if len(ids) == 3:
                    self.assertEqual(args[8:10], ["--middle", f"dist/{ids[1]}-1.21.8.zip"])
                self.assertEqual(args[args.index("--runs")+1], "0" if shaded else "1")
                ticks = list(map(int, args[args.index("--ticks")+1].split(",")))
                self.assertEqual(ticks, (render.MOMENTS if shaded else report.TICKS)[group])
                self.assertIn("--quiet-builds", args)
        with self.assertRaises(ValueError):
            report.profile_plan("unknown")

    def test_shaded_poses_require_matching_geometry_camera_and_per_tick_requests(self):
        for name, ids in GROUPS:
            shots = render.MOMENTS[name]
            self.assertEqual(len(set(shots)), 6)
            self.assertLessEqual(set(shots), set(report.TICKS[name]))
            vanilla = dict(version="1.21.8", views=list(VIEWS), lighting="studio", aim=3.15,
                           shots=report.TICKS[name], packs=ids, length=400, runs=1, deployment="auto")
            shader = dict(vanilla, shots=shots, runs=0, renderer="complementary")
            render.plan_check(shader, vanilla, name)
            for change in (dict(aim=2), dict(views=["top"]), dict(shots=shots[1:]),
                           dict(packs=ids[::-1]), dict(renderer=""), dict(runs=1)):
                with self.assertRaises(ValueError):
                    render.plan_check(dict(shader, **change), vanilla, name)
        sample = dict(tick=0,alive=0,pending=0,evicted=0)
        raw = dict(plan=dict(mode="exact", length=2, shots=[0], id="rend"),
                   deployment=dict(sourceSha256="original"), width=1280,height=720,maxFps=120,
                   particles="ALL",vsync=False,serverProbe=dict(dropped=0),
                   fences=[dict(tick=i,packets=1-i,requested=1-i) for i in range(2)],
                   samples=[dict(sample,alive=1),dict(sample,tick=1)])
        item = dict(sha="original", packets=[1,0])
        self.assertEqual(render.trace(raw,item,[0])["alive"],[1,0])
        for key, field in (("samples","evicted"),("samples","alive"),("fences","requested"),("fences","tick")):
            bad = deepcopy(raw)
            bad[key][-1][field] += 1
            with self.assertRaises(ValueError):
                render.trace(bad,item,[0])

    def test_budgets_duration_and_critical_release_windows(self):
        series = report.SERIES
        self.assertEqual(series.groups, GROUPS)
        self.assertEqual(series.caps, BUDGETS)
        self.assertEqual(series.fish, ())
        self.assertEqual(series.ledger, "docs/playback-0780.json")
        for group, names in GROUPS:
            length = 240 if group == "practice" else 320
            self.assertEqual(series.length(group), length)
            for name in names:
                source = report.read(report.source(name))
                self.assertEqual(source["id"], name)
                self.assertEqual(source["timeline"]["duration_ticks"], length)
                self.assertEqual({p["cadence"]["alive_limit"] for p in source["emitters"]},
                                 {BUDGETS[name][2]})
            shots = series.captures(group)
            self.assertEqual(sorted(set(shots)), shots)
            self.assertEqual(len(shots), 32 if group == "rush" else 27)
            self.assertTrue(shots[0] == 1 and shots[-1] < length)
        for release in (135, 142, 164, 177):
            self.assertTrue({release-1, release, release+1} <= set(series.captures("rush")))
        self.assertTrue({91, 92, 93, 95, 96, 97} <= set(series.captures("practice")))
        self.assertTrue({59, 66, 79, 132, 133, 134, 135, 142, 164, 199} <= set(series.captures("leap")))
        # The older fish study has a different duration and inspection grid.
        self.assertEqual(report.common.LEAP_SERIES.length("rush"), 300)
        self.assertNotEqual(report.common.LEAP_SERIES.captures("rush"), series.captures("rush"))

    def test_exact_extraction_then_only_the_field_changes(self):
        old = report.read(report.source("reed77"))
        a,b,c = (report.read(report.source(key)) for key in CONTROL)
        old.update(id=CONTROL[0], label=a["label"])
        self.assertEqual(a,old)
        self.assertEqual(len(b["stroke_motions"]),1)
        m, = b["stroke_motions"]
        self.assertEqual(m["markers"],{"crest":146})
        for base, layer in zip(a["emitters"], b["emitters"], strict=True):
            s = layer["source"]["settings"]
            original = base["source"]["settings"]
            drive, = s["drives"]
            self.assertEqual(drive["motion"],m["id"])
            self.assertEqual(s["flex"]["keys"],[])
            keys = [dict(tick=k["tick"],delta=[x * drive["gain"] for x in k["delta"]]) for k in m["keys"]]
            self.assertEqual(keys, original["flex"]["keys"])
            if "release" in original.get("bind",{}):
                self.assertEqual(146+s["bind"]["cue"]["offset"],original["bind"]["release"])
        b.update(id=CONTROL[2],label=c["label"])
        zone=c["stroke_motions"][0].pop("field")
        self.assertEqual(zone["kind"], "front")
        self.assertEqual(b,c)

    def test_original_pack_commands_and_budget_are_independent_checks(self):
        # A minimal schedule with a repeated frame exercises the real pack reader.
        with TemporaryDirectory() as tmp:
            home = Path(tmp) / "snow78"
            old = home.parent / "reed77/leap"
            (old / "legacy").mkdir(parents=True)
            pack = old / "legacy/reed77-1.21.8.zip"
            line = b"particle minecraft:dust ~ ~ ~ 0 0 0 0 1\n"
            with ZipFile(pack, "w") as z:
                z.writestr("mcfx-manifest.json", json.dumps(dict(
                    namespace="fxreed77", id="reed77", minecraft_version="1.21.8",
                    input_sha256=report.digest(report.source("reed77")))))
                z.writestr("data/fxreed77/function/tick.mcfunction",
                           "matches 1..203 run function fxreed77:frames/1\n"
                           "matches 204 run function fxreed77:frames/2\n")
                z.writestr("data/fxreed77/function/frames/1.mcfunction", line*45)
                z.writestr("data/fxreed77/function/frames/2.mcfunction", line*3)
            entry = dict(id="reed77", sha256=report.digest(pack), costs={})
            report.write(old / "plan.json", dict(packs=[entry]))
            packets = [0] + [45]*203 + [3] + [0]*195
            group = dict(ids=[dict(id=k, peak_sites=45, particle_commands=9138,
                                   packets=packets.copy()) for k in CONTROL])
            rows = Counter({(t, line.rstrip()): n for t, n in enumerate(packets) if n})
            commands = dict(zhu78_a=rows, zhu78_b=rows, zhu78_c=Counter())
            with self.assertRaisesRegex(ValueError, "风竹 B"):
                report.baseline(home, group, dict(commands, zhu78_b=Counter()))
            with self.assertRaisesRegex(ValueError, "风竹 C"):
                report.baseline(home, group, dict(commands, zhu78_c=rows))
            self.assertTrue(report.baseline(home, group, commands)["uniformTicks"])
            group["ids"][1]["packets"][204:206] = [2, 1]
            self.assertFalse(report.baseline(home, group, commands)["uniformTicks"])
            for i, key in [(1, "peak_sites"), (2, "particle_commands")]:
                bad = deepcopy(group)
                bad["ids"][i][key] += 1
                with self.assertRaisesRegex(ValueError, "预算"):
                    report.baseline(home, bad, commands)
            changed = rows.copy()
            changed[(2, line.rstrip())] -= 1
            changed[(2, b"particle minecraft:flame ~ ~ ~ 0 0 0 0 1")] = 1
            with self.assertRaisesRegex(ValueError, "0.77"):
                report.baseline(home, group, dict(zhu78_a=changed))
            report.write(old / "plan.json", dict(packs=[dict(entry, sha256="0"*64)]))
            with self.assertRaisesRegex(ValueError, "0.77"):
                report.baseline(home, group, commands)

    def test_do_not_publish_changed_budget_or_mismatched_film_traces(self):
        forecasts = {k: dict(after=dict(peak=p, total=n), limit=m) for k, (p,n,m) in BUDGETS.items()}

        def capture(folder, name, ids, schedules, cameras, commands, series, *, frames):
            self.assertIsInstance(frames, dict)
            cameras["detail"] = {}
            return dict(name=name, ids=[dict(id=i) for i in ids])

        mismatch = dict(vanilla=dict(traceSha256="a"), shader=dict(traceSha256="b"))
        with TemporaryDirectory() as tmp, patch.object(report.common, "schedules", return_value=forecasts), \
                patch.object(report.common, "load_group", side_effect=capture) as load, \
                patch.object(report, "baseline"), patch.object(report.common, "films", return_value=mismatch), \
                patch.object(report, "playback") as playback:
            home = Path(tmp)
            (home / "schedules.json.gz").write_bytes(gzip.compress(b"{}"))
            forecasts["ear78"]["after"]["total"] -= 1
            with self.assertRaisesRegex(ValueError, "ear78.*预算"):
                report.report(home)
            load.assert_not_called()
            forecasts["ear78"]["after"]["total"] += 1
            with self.assertRaisesRegex(ValueError, "光影"):
                report.report(home)
            self.assertEqual(len(load.call_args_list), len(GROUPS))
            self.assertEqual(len({id(call.kwargs["frames"]) for call in load.call_args_list}), 1)
            playback.assert_not_called()
            self.assertFalse((home / "gallery/report.json").exists())

    def test_repeat_must_cover_every_control_and_keep_original_alert(self):
        first = dict(group="rush", id="zhu78_b", view="side", test="profile", trial=1,
                     packets=9138, stalls=[dict(tick=143, stage="client")],
                     longest=dict(elapsedMs=124), maxFrame=31, maxTickMs=22,
                     clientFrames=dict(over=[0], incidents=[]))
        repeats = [dict(first, id=k, test="recheck", trial=i, stalls=[], longest=dict(elapsedMs=55))
                   for k in CONTROL for i in (1, 2)]
        with self.assertRaisesRegex(ValueError, "recheck"):
            report.common.compact_runs([first, *repeats[:-1]], report.SERIES)
        rows = report.common.compact_runs([first, *repeats], report.SERIES)
        self.assertEqual(len(rows), 7)
        self.assertEqual(rows[0]["stalls"], [dict(t=143, stage="client")])


class ScreenArchiveChecks:
    """Shared contracts for distinct, versioned captures of both renderers."""
    @classmethod
    def setUpClass(cls):
        cls.root = Path(os.environ[cls.study])
        cls.gallery = cls.root / "gallery"
        cls.data = cls.report.read(cls.gallery / "report.json")
        cls.groups = cls.data["groups"]

    def test_lifetime_forecast_and_fixed_sample_size_experiment(self):
        for group in self.groups:
            for item in group["ids"]:
                key = item["id"]
                commands = self.report.scheduled_particles(self.root / group["name"], item)
                life = self.data["schedules"][key]["lifetime"]
                # Match the compiler's authored window. Including the observer's
                # tail here would change the number of nonempty ticks in the union bound.
                duration = self.report.SERIES.length(group["name"])
                self.assertEqual(fixed_dust_interval(commands, duration),
                                 (life["lower"], life["expected"], life["upper"], life["risk_tick"]), key)
                if key == "snow78":
                    self.assertEqual(fixed_dust_interval(commands, duration, .95), (412, 439, 486, 117))
                elif key == "ear78":
                    self.assertEqual(fixed_dust_interval(commands, duration, .92), (78, 91, 114, 82))

    def test_archives_match_captures_packets_and_original(self):
        path = self.root / "schedules.json.gz"
        self.assertEqual(self.data["schedulesSha256"], self.report.digest(path))
        versions = json.loads(gzip.decompress(path.read_bytes()))
        self.assertEqual(self.report.common.schedules(versions, self.report.SERIES), self.data["schedules"])
        self.assertEqual(self.groups, self.report.read(self.root / "art.json"))
        self.assertEqual(self.report.read(self.root / "repeats.json"), [])
        commands, shots = {}, set()
        for group, (tag, ids) in zip(self.groups, self.groups_plan, strict=True):
            self.assertEqual(group["name"], tag)
            self.assertEqual(group["shots"], self.report.SERIES.captures(tag))
            self.assertEqual(tuple(item["id"] for item in group["ids"]), ids)
            with ZipFile(self.root / tag / "profile.zip") as z:
                plan = json.loads(z.read("plan.json"))
                self.assertEqual(plan["shots"], group["shots"])
                self.assertEqual(plan["length"], self.report.SERIES.length(tag) + 80)
                self.assertEqual(tuple(p["id"] for p in plan["packs"]), ids)
                for slot, item, pack in zip("ABC", group["ids"], plan["packs"]):
                    key = item["id"]
                    self.assertEqual(self.report.digest(self.report.pack_path(self.root / tag, key)), pack["sha256"])
                    counts = item["packets"]
                    self.assertEqual((max(counts), sum(counts), self.data["schedules"][key]["limit"]),
                                     self.budgets[key])
                    self.assertFalse(any(counts[-80:]))
                    commands[key] = self.report.scheduled_particles(self.root / tag, item)
                    for view in VIEWS:
                        for mode in ("exact", "live-1"):
                            raw = json.loads(z.read(f"{slot}/{view}/{mode}/raw.json"))
                            self.assertEqual(raw["deployment"]["sourceSha256"], pack["sha256"])
                            self.assertEqual([p["packets"] for p in raw["fences"]], counts)
                            self.assertEqual([p["requested"] for p in raw["fences"]], counts)
                            self.assertFalse(any(s["evicted"] for s in raw["samples"]))
                            self.assertFalse(raw["samples"][-1]["alive"] or raw["samples"][-1]["pending"])
                            if mode == "exact":
                                self.assertEqual(item["views"][view]["alive"],
                                                 [s["alive"] for s in raw["samples"]])
                        for tick in group["shots"]:
                            image = self.gallery / group["folder"] / key / view / f"{tick:04}.png"
                            self.assertEqual(image.read_bytes(), z.read(f"{slot}/{view}/exact/{tick:04}.png"))
                            shots.add(image)
        self.assertEqual(len(shots), 924)
        self.assertEqual(self.data["baseline"], self.report.baseline(self.root, self.groups[2], commands))

    def test_vanilla_shader_and_embedded_payload(self):
        html = (self.gallery / "index.html").read_text(encoding="utf-8")
        self.assertEqual(json.loads(html.split('id="payload">',1)[1].split("</script>",1)[0]), self.data)
        with ZipFile(self.root / "leap/profile.zip") as archive:
            camera = json.loads(archive.read("A/detail/exact/camera.json"))
        seen = set()
        for mode, folder in (("vanilla", self.root), ("shader", self.root / "shader")):
            film = self.data["films"][mode]
            meta = self.report.read(folder / "film.json")
            self.assertEqual(film["traceSha256"], self.report.common.check_film(
                meta, self.groups[0]["ids"][0], camera, seen))
            self.assertEqual(film["mp4Sha256"], meta["mp4Sha256"])
            self.assertEqual(self.report.digest(self.gallery / film["file"]), film["mp4Sha256"])
        self.assertEqual(len(seen), 20)
        self.assertEqual(len({f["traceSha256"] for f in self.data["films"].values()}), 1)
        self.assertEqual(len({f["mp4Sha256"] for f in self.data["films"].values()}), 2)

    def test_host_warnings_survive_the_playback_ledger(self):
        path = self.root / "server-clock/host.json"
        ledger = self.report.read(Path(__file__).resolve().parents[1]/self.report.SERIES.ledger)
        self.assertEqual(ledger["sourceSha256"]["server-clock/host.json"], sha256(path.read_bytes()).hexdigest())
        samples = self.report.read(path)
        self.assertEqual(ledger["environmentSamples"], samples)
        self.assertEqual({s["stage"] for s in samples},
                         {"beforeShader", "beforeStills", "beforeVanilla", "beforeLive", "closed"})
        self.assertEqual(samples, sorted(samples, key=lambda s:s["epochMs"]))
        for s in samples:
            self.assertEqual(min(s["availableMiB"], s["guestAvailableMiB"]) < 3072,
                             "可用内存较低" in s["warnings"])

    def test_shaded_stills_are_independent_server_clock_runs(self):
        stills = self.data["shaderStills"]
        self.assertEqual(stills["shots"],self.report.MOMENTS)
        self.assertEqual((stills["exactRuns"],stills["images"]),(32,192))
        records = self.report.read(self.root/"server-clock/runs.json")["records"]
        paths = []
        for group in self.groups:
            name = group["name"]
            with ZipFile(self.root/"shader"/name/"profile.zip") as z, ZipFile(self.root/name/"profile.zip") as a:
                for slot, item in zip("ABC",group["ids"]):
                    for view in VIEWS:
                        p = f"{slot}/{view}/exact"
                        plain = json.loads(a.read(p+"/camera.json"))
                        render.pen_camera(json.loads(z.read(p+"/camera.json")),plain,p)
                        raw = z.read(p+"/raw.json")
                        r = render.trace(json.loads(raw),item,self.report.MOMENTS[name])
                        row = stills["samples"][item["id"]][view]
                        self.assertEqual(row,dict(r,rawSha256=sha256(raw).hexdigest()))
                        self.assertEqual(records[r["run"]]["mode"],"shader")
                        self.assertEqual(records[r["run"]]["rawSha256"],row["rawSha256"])
                        for t in self.report.MOMENTS[name]:
                            rel = f"shaded/{item['id']}/{view}/{t:04}.png"
                            data = (self.gallery/rel).read_bytes()
                            self.assertEqual(data,z.read(f"{p}/{t:04}.png"))
                            self.assertNotEqual(data,a.read(f"{p}/{t:04}.png"))
                            paths.append(f"{rel}/{sha256(data).hexdigest()}\n")
        self.assertEqual(sha256("".join(sorted(paths)).encode()).hexdigest(),stills["sha256"])

    def test_all_realtime_alerts_have_their_original_window(self):
        clock = self.report.read(self.root / "gaps.json")
        runs = self.report.common.compact_runs(clock["runs"], self.report.SERIES)
        self.assertEqual(self.data["runs"], runs)
        self.assertEqual(self.data["blocked"], clock["blocked"])
        self.assertEqual(self.data["repeated"], clock["repeated"])
        primary = [r for r in clock["runs"] if r["test"] == "profile"]
        self.assertEqual(len(primary), 32)
        self.assertEqual(primary, self.report.read(self.root / "diagnosis.json"))
        def identity(r):
            return (r["group"], r.get("series", r.get("test")), r["id"], r["view"], r["trial"])
        incidents = self.report.read(self.root / "incidents.json")
        self.assertEqual(incidents["liveRuns"], len(runs))
        expected = {identity(r): Counter([("receive", s["t"]) for s in r["stalls"]] +
                                         [("frame", f["t"]) for f in r["longFrames"]])
                    for r in runs if r["stalls"] or r["longFrames"]}
        self.assertEqual(Counter(identity(w) for w in incidents["windows"]), Counter(expected.keys()))
        for w in incidents["windows"]:
            self.assertEqual(Counter((e["kind"],e["tick"]) for e in w["events"]), expected[identity(w)])
            with ZipFile(self.root / w["group"] / (w["test"]+".zip")) as z:
                self.assertEqual(w["raw"], sha256(z.read(w["path"])).hexdigest())


@unittest.skipUnless(os.environ.get("MCFX_SNOW_STUDY"), "需要 0.78 的 Observer 原始存档")
class Captures(ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_SNOW_STUDY"
    report = report
    groups_plan = GROUPS
    budgets = BUDGETS


if __name__ == "__main__":
    unittest.main()
