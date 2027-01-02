"""Test the production Observer plan separately from the captured images."""
from collections import Counter
import json
import os
from pathlib import Path
import sys
import unittest
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import puff88_report as report
import bell86_report as prior
import choreo_recheck
import wings_film
import workspace
from test_snow78 import ScreenArchiveChecks, VIEWS, fixed_dust_interval
from test_autumn80 import ColourReceipts


class Plan(unittest.TestCase):
    def test_matching_clocks_and_order(self):
        self.assertEqual(tuple(k for _, ids in report.PUFF for k in ids), workspace.PUFF88)
        self.assertEqual(choreo_recheck.ARCHIVED["puff88"], report.PUFF)
        self.assertEqual(wings_film.DUAL_FILMS["puff88"], "puff88")
        for renderer, count, times in [("vanilla", 924, report.TICKS), ("complementary", 192, report.MOMENTS)]:
            plan = report.profile_plan(renderer)
            self.assertEqual(plan["environment"]["MCFX_MEMORY_GUARD"], "1")
            self.assertEqual(plan["environment"]["MCFX_CLIENT_CLOCK"], "1")
            self.assertEqual(sum(r["images"] for r in plan["jobs"]), count)
            for job, (group, ids) in zip(plan["jobs"], report.PUFF, strict=True):
                self.assertEqual((job["group"], job["ids"]), (group, ids))
                args = job["argv"]
                self.assertEqual(list(map(int, args[args.index("--ticks")+1].split(","))), times[group])
                self.assertEqual(tuple(args[args.index("--views")+1].split(",")), VIEWS)
                self.assertTrue(set(report.MOMENTS[group]) <= set(report.TICKS[group]))
                self.assertEqual(args[args.index("--tail")+1], "80")
                self.assertEqual(args[args.index("--runs")+1], "1" if renderer == "vanilla" else "0")

    def test_controls_compare_multiplicities_and_allow_eastern_retiming(self):
        from copy import deepcopy
        a = [["fixed"] * (45 if i < 203 else 2 if i == 203 else 1 if i == 225 else 0) for i in range(320)]
        a[22][0] = "east"
        b, c = deepcopy(a), deepcopy(a)
        b[22].reverse()
        c[22][0] = "east-shifted"
        c[231].append(c[225].pop())
        rows = report.verify_editions(a, a, b, c)
        self.assertEqual((rows[22]["changed"], rows[225]["removed"], rows[231]["added"]), (1, 1, 1))
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, b)
        with self.assertRaises(ValueError):
            report.verify_editions(a, b, b, c)
        b[22][0] = "east"
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c)

    def test_generated_cadence_and_adopted_layers_are_counted_once(self):
        doc = dict(emitters=[dict(id="root", cadence="shared"), dict(id="own", cadence="local")],
                   components=[dict(layers=["root"], instances=[dict(id="copy"),
                                dict(id="off", enabled=False), dict(id="own", adopt="own")])])
        self.assertEqual(report.SERIES.cadence_layers(doc),
                         {"root": "shared", "copy_root": "shared", "own": "local"})

    def test_wind_controls_reject_unrelated_edits(self):
        from copy import deepcopy
        ref = report.read(report.source("hall87"))
        ref["components"] = [{"instances": [dict(id="east", adopt="east", offset=[0, 0, 0])]}]
        moved = deepcopy(ref)
        moved["components"][0]["instances"][0]["offset"][0] = 0.36
        self.assertEqual(report.wind_contacts(ref, moved),
                         dict(linked=[123, 183, 225], moved=[123, 183, 231], shift=6))
        moved["emitters"].pop()
        with self.assertRaises(ValueError):
            report.wind_contacts(ref, moved)


@unittest.skipUnless(os.getenv("MCFX_PUFF88_STUDY"), "需要 0.88 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_PUFF88_STUDY"
    report = report
    groups_plan = report.PUFF
    budgets = report.CAPS

    def test_frozen_commands_relative_to_hall87(self):
        baseline = self.data["baseline"]
        self.assertEqual(baseline["id"], "hall87")
        self.assertEqual(baseline["equivalent"], ["hl88_a", "hl88_b"])
        self.assertLess(baseline["first"], 123)
        self.assertEqual(baseline["compared"], 9138)
        self.assertEqual(baseline["contacts"], dict(linked=[123, 183, 225], moved=[123, 183, 231], shift=6))
        rows = baseline["timeline"]
        self.assertEqual(len(rows), 320)
        self.assertEqual(baseline["changed"], sum(r["added"] for r in rows))
        self.assertEqual(baseline["changed"], sum(r["removed"] for r in rows))
        self.assertTrue(any(r["total"] != r["candidate"] for r in rows[225:]))
        self.assertEqual(self.data["waterResponse"], prior.water_regions(
            self.root, self.groups[2], report.PUFF, report.MOMENTS["rush"]))

    def test_resumed_camera_passes_belong_to_the_recording_server(self):
        clock = self.root / "server-clock"
        ledger = report.read(HERE.parent / report.SERIES.ledger)
        interruption = report.read(clock / "interruption.json")
        self.assertEqual(interruption, ledger["interruption"])
        self.assertTrue(interruption["resumed"] and interruption["restored"])
        first, = interruption["segments"]
        self.assertEqual(first["reason"], "memory_pressure")
        self.assertEqual(first["nextMonitorMs"] - first["lastMonitorMs"], first["unobservedMs"])
        self.assertGreater(first["unobservedMs"], 0)
        old, new = first["serverPid"], interruption["activeServerPid"]
        self.assertNotEqual(old, new)
        receipts = report.read(clock / "runs.json")
        self.assertFalse(receipts["unpaired"])
        records = receipts["records"]
        self.assertEqual(Counter(r["mode"] for r in records.values() if r["pid"] == old),
                         {"film": 10, "shader": 23})
        self.assertEqual(Counter(r["mode"] for r in records.values() if r["pid"] == new),
                         {"film": 10, "shader": 9, "exact": 32, "live": ledger["liveRuns"]})
        for pid, folder, digest in ((old, clock / first["directory"], first["priorClockSha256"]),
                                    (new, clock, interruption["activeClockSha256"])):
            self.assertEqual(report.digest(folder / "mcfx-clock.tsv"), digest)
            self.assertEqual(report.read(folder / "jvm.json")["pid"], pid)
        with ZipFile(self.root / "shader/rush/profile.zip") as archive:
            rest = set()
            for name in archive.namelist():
                if name.endswith("/raw.json"):
                    raw = json.loads(archive.read(name))
                    pid = str(raw["serverProbe"]["processId"])
                    self.assertEqual(records[raw["plan"]["id"]]["pid"], pid)
                    if pid == new:
                        rest.add(name.removesuffix("/raw.json"))
            self.assertEqual(rest, set(first["pending"]))
            self.assertEqual((first["verified"], len(rest)), (3, 9))

    def test_lifetime_and_overrun_review_order(self):
        peaks = self.data["livePeaks"]
        prior.budget_reviews(peaks, report.PUFF)
        self.assertEqual(prior.overrun_details(self.root, peaks, report.PUFF), self.data["overruns"])
        self.assertEqual(prior.clock_coverage(self.data["anomaly"]), self.data["clientCoverage"])
        for group in self.groups:
            tag = group["name"]
            for item in group["ids"]:
                key = item["id"]
                self.assertEqual(item["packets"][report.SERIES.length(tag):], [0] * 80)
                tail = fixed_dust_interval(report.scheduled_particles(self.root / tag, item), len(item["packets"]))
                self.assertLessEqual(tail[2], report.CAPS[key][2])
            cameras = report.review_views(self.root/tag, "recheck", report.PUFF, report.CAPS)
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                            if r["group"] == tag and r["series"] == "recheck"})
