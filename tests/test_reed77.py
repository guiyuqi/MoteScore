"""0.77 brush study. Offline contracts always run, original captures are opt-in."""
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "examples"))
import reed77_report as report

CONTROL = ("liu77_a", "liu77_b", "liu77_c")
GROUPS = [("leap", ("reed77", "sprig77")),
          ("practice", ("bend77", "trio77", "drift77")), ("rush", CONTROL)]
BUDGETS = dict(reed77=(45, 9138, 488), sprig77=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(CONTROL, (45, 9138, 488)))
VIEWS = ("front", "side", "detail", "top")


class BrushStudy(unittest.TestCase):
    def test_budgets_duration_and_critical_release_windows(self):
        series = report.SERIES
        self.assertEqual(series.groups, GROUPS)
        self.assertEqual(series.caps, BUDGETS)
        self.assertEqual(series.fish, ())
        self.assertEqual(series.ledger, "docs/playback-0770.json")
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
        for release in (143, 152):
            self.assertTrue({release-1, release, release+1} <= set(series.captures("rush")))
        self.assertTrue({95, 96, 97} <= set(series.captures("practice")))
        self.assertTrue({132, 143, 154, 164, 206} <= set(series.captures("leap")))
        # The older fish study has a different duration and inspection grid.
        self.assertEqual(report.common.LEAP_SERIES.length("rush"), 300)
        self.assertNotEqual(report.common.LEAP_SERIES.captures("rush"), series.captures("rush"))

    def test_only_bending_then_attachment_change_in_the_three_controls(self):
        expected = report.read(report.source("willow"))
        for name in CONTROL:
            actual = report.read(report.source(name))
            expected.update(id=name, label=actual["label"])
            if name == "liu77_b":
                for i in range(2, 6):
                    layer = actual["emitters"][i]["source"]["settings"]
                    self.assertTrue(layer["flex"]["keys"])
                    expected["emitters"][i]["source"]["settings"]["flex"] = layer["flex"]
            if name == "liu77_c":
                for i, parent, release in [(6, "deep", 143), (7, "pale", 152)]:
                    bind = actual["emitters"][i]["source"]["settings"]["bind"]
                    self.assertEqual((bind["parent"], bind["release"]), (parent, release))
                    expected["emitters"][i]["source"]["settings"]["bind"] = bind
                    expected["emitters"][i]["transform"] = {}
            self.assertEqual(actual, expected)

    def test_original_pack_commands_and_budget_are_independent_checks(self):
        # A minimal schedule with a repeated frame exercises the real pack reader.
        with TemporaryDirectory() as tmp:
            home = Path(tmp) / "reed77"
            old = home.parent / "willow76/leap"
            (old / "legacy").mkdir(parents=True)
            pack = old / "legacy/willow-1.21.8.zip"
            line = b"particle minecraft:dust ~ ~ ~ 0 0 0 0 1\n"
            with ZipFile(pack, "w") as z:
                z.writestr("mcfx-manifest.json", json.dumps(dict(
                    namespace="fxwillow", id="willow", minecraft_version="1.21.8",
                    input_sha256=report.digest(report.source("willow")))))
                z.writestr("data/fxwillow/function/tick.mcfunction",
                           "matches 1..203 run function fxwillow:frames/1\n"
                           "matches 204 run function fxwillow:frames/2\n")
                z.writestr("data/fxwillow/function/frames/1.mcfunction", line*45)
                z.writestr("data/fxwillow/function/frames/2.mcfunction", line*3)
            entry = dict(id="willow", sha256=report.digest(pack), costs={})
            report.write(old / "plan.json", dict(packs=[entry]))
            packets = [0] + [45]*203 + [3] + [0]*195
            group = dict(ids=[dict(id=k, peak_sites=45, particle_commands=9138,
                                   packets=packets.copy()) for k in CONTROL])
            rows = Counter({(t, line.rstrip()): n for t, n in enumerate(packets) if n})
            commands = dict(liu77_a=rows)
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
            with self.assertRaisesRegex(ValueError, "0.76"):
                report.baseline(home, group, dict(liu77_a=changed))
            report.write(old / "plan.json", dict(packs=[dict(entry, sha256="0"*64)]))
            with self.assertRaisesRegex(ValueError, "0.76"):
                report.baseline(home, group, commands)

    def test_do_not_publish_changed_budget_or_mismatched_film_traces(self):
        forecasts = {k: dict(after=dict(peak=p, total=n), limit=m) for k, (p,n,m) in BUDGETS.items()}

        def capture(folder, name, ids, schedules, cameras, commands, series):
            cameras["detail"] = {}
            return dict(name=name, ids=[dict(id=i) for i in ids])

        mismatch = dict(vanilla=dict(traceSha256="a"), shader=dict(traceSha256="b"))
        with TemporaryDirectory() as tmp, patch.object(report.common, "schedules", return_value=forecasts), \
                patch.object(report.common, "load_group", side_effect=capture) as load, \
                patch.object(report, "baseline"), patch.object(report.common, "films", return_value=mismatch), \
                patch.object(report, "playback") as playback:
            home = Path(tmp)
            (home / "schedules.json.gz").write_bytes(gzip.compress(b"{}"))
            forecasts["sprig77"]["after"]["total"] -= 1
            with self.assertRaisesRegex(ValueError, "sprig77.*预算"):
                report.report(home)
            load.assert_not_called()
            forecasts["sprig77"]["after"]["total"] += 1
            with self.assertRaisesRegex(ValueError, "光影"):
                report.report(home)
            self.assertEqual(len(load.call_args_list), len(GROUPS))
            playback.assert_not_called()
            self.assertFalse((home / "gallery/report.json").exists())

    def test_repeat_must_cover_every_control_and_keep_original_alert(self):
        first = dict(group="rush", id="liu77_b", view="side", test="profile", trial=1,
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


@unittest.skipUnless(os.environ.get("MCFX_REED_STUDY"), "需要 0.77 的 Observer 原始存档")
class Captures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = Path(os.environ["MCFX_REED_STUDY"])
        cls.gallery = cls.root / "gallery"
        cls.data = report.read(cls.gallery / "report.json")
        cls.groups = cls.data["groups"]

    def test_archives_match_captures_packets_and_original_willow(self):
        path = self.root / "schedules.json.gz"
        self.assertEqual(self.data["schedulesSha256"], report.digest(path))
        versions = json.loads(gzip.decompress(path.read_bytes()))
        self.assertEqual(report.common.schedules(versions, report.SERIES), self.data["schedules"])
        self.assertEqual(self.groups, report.read(self.root / "art.json"))
        self.assertEqual(report.read(self.root / "repeats.json"), [])
        commands, shots = {}, set()
        for group, (tag, ids) in zip(self.groups, GROUPS, strict=True):
            self.assertEqual(group["name"], tag)
            self.assertEqual(group["shots"], report.SERIES.captures(tag))
            self.assertEqual(tuple(item["id"] for item in group["ids"]), ids)
            with ZipFile(self.root / tag / "profile.zip") as z:
                plan = json.loads(z.read("plan.json"))
                self.assertEqual(plan["shots"], group["shots"])
                self.assertEqual(plan["length"], report.SERIES.length(tag) + 80)
                self.assertEqual(tuple(p["id"] for p in plan["packs"]), ids)
                for slot, item, pack in zip("ABC", group["ids"], plan["packs"]):
                    key = item["id"]
                    self.assertEqual(report.digest(report.pack_path(self.root / tag, key)), pack["sha256"])
                    counts = item["packets"]
                    self.assertEqual((max(counts), sum(counts), self.data["schedules"][key]["limit"]),
                                     BUDGETS[key])
                    self.assertFalse(any(counts[-80:]))
                    commands[key] = report.scheduled_particles(self.root / tag, item)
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
        self.assertEqual(self.data["baseline"], report.baseline(self.root, self.groups[2], commands))

    def test_vanilla_shader_and_embedded_payload(self):
        html = (self.gallery / "index.html").read_text(encoding="utf-8")
        self.assertEqual(json.loads(html.split('id="payload">',1)[1].split("</script>",1)[0]), self.data)
        with ZipFile(self.root / "leap/profile.zip") as archive:
            camera = json.loads(archive.read("A/detail/exact/camera.json"))
        seen = set()
        for mode, folder in (("vanilla", self.root), ("shader", self.root / "shader")):
            film = self.data["films"][mode]
            meta = report.read(folder / "film.json")
            self.assertEqual(film["traceSha256"], report.common.check_film(
                meta, self.groups[0]["ids"][0], camera, seen))
            self.assertEqual(film["mp4Sha256"], meta["mp4Sha256"])
            self.assertEqual(report.digest(self.gallery / film["file"]), film["mp4Sha256"])
        self.assertEqual(len(seen), 20)
        self.assertEqual(len({f["traceSha256"] for f in self.data["films"].values()}), 1)
        self.assertEqual(len({f["mp4Sha256"] for f in self.data["films"].values()}), 2)

    def test_all_realtime_alerts_have_their_original_window(self):
        clock = report.read(self.root / "gaps.json")
        runs = report.common.compact_runs(clock["runs"], report.SERIES)
        self.assertEqual(self.data["runs"], runs)
        self.assertEqual(self.data["blocked"], clock["blocked"])
        self.assertEqual(self.data["repeated"], clock["repeated"])
        primary = [r for r in clock["runs"] if r["test"] == "profile"]
        self.assertEqual(len(primary), 32)
        self.assertEqual(primary, report.read(self.root / "diagnosis.json"))
        def identity(r):
            return (r["group"], r.get("series", r.get("test")), r["id"], r["view"], r["trial"])
        incidents = report.read(self.root / "incidents.json")
        self.assertEqual(incidents["liveRuns"], len(runs))
        expected = {identity(r): Counter([("receive", s["t"]) for s in r["stalls"]] +
                                         [("frame", f["t"]) for f in r["longFrames"]])
                    for r in runs if r["stalls"] or r["longFrames"]}
        self.assertEqual(Counter(identity(w) for w in incidents["windows"]), Counter(expected.keys()))
        for w in incidents["windows"]:
            self.assertEqual(Counter((e["kind"],e["tick"]) for e in w["events"]), expected[identity(w)])
            with ZipFile(self.root / w["group"] / (w["test"]+".zip")) as z:
                self.assertEqual(w["raw"], sha256(z.read(w["path"])).hexdigest())


if __name__ == "__main__":
    unittest.main()
