"""Check release schedules without launching Minecraft, then bind real recordings on request."""
from copy import deepcopy
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import wing92_report as report
import bell86_report as prior
import choreo_recheck
import wings_film
from test_snow78 import ScreenArchiveChecks, VIEWS
from test_autumn80 import ColourReceipts


class Plans(unittest.TestCase):
    def test_equal_duration_groups_and_blank_shot(self):
        self.assertEqual(choreo_recheck.ARCHIVED["wing92"], report.WING)
        self.assertEqual(wings_film.DUAL_FILMS["wing92"], "wing92")
        self.assertEqual(len(set(report.SERIES.names)), 8)
        for renderer, total in (("vanilla", 924), ("complementary", 192)):
            plan = report.profile_plan(renderer)
            self.assertEqual(sum(row["images"] for row in plan["jobs"]), total)
            for flag in ("MCFX_MEMORY_GUARD", "MCFX_CLIENT_CLOCK", "MCFX_ISOLATED"):
                self.assertEqual(plan["environment"][flag], "1")
            for job, (group, ids) in zip(plan["jobs"], report.WING, strict=True):
                self.assertEqual((job["group"], job["ids"]), (group, ids))
                self.assertEqual(report.SERIES.length(group), 320)
                argv = job["argv"]
                self.assertEqual(tuple(argv[argv.index("--views")+1].split(",")), VIEWS)
                self.assertEqual(argv[argv.index("--tail")+1], "80")
                self.assertEqual(argv[argv.index("--runs")+1], str(int(renderer == "vanilla")))
                ticks = list(map(int, argv[argv.index("--ticks")+1].split(",")))
                self.assertEqual(ticks, sorted(set(ticks)))
                self.assertTrue(set(report.MOMENTS[group]) <= set(ticks) <= set(report.TICKS[group]))
            self.assertTrue(set(report.RATING["vanilla"]) <= set(report.TICKS["rush"]))
            self.assertTrue(set(report.RATING["shader"]) <= set(report.MOMENTS["rush"]))
            self.assertEqual(len(report.RATING["vanilla"]), 9)
            targets = set().union(*report.TARGETS.values())
            self.assertTrue(targets <= set(report.TICKS["rush"]))
            self.assertTrue(targets.isdisjoint(report.RATING["vanilla"]))
            for group, ids in report.WING:
                self.assertEqual(report.MOMENTS[group][0], 1)
                for key in ids:
                    for component in report.read(report.source(key))["components"]:
                        for clip in component.get("formation", {}).get("clips", []):
                            t = clip["start"]
                            if t:
                                self.assertTrue({t-1,t} <= set(report.TICKS[group]), (key, t))

    def test_only_formation_and_encounter_are_editable(self):
        old = report.read(report.source("swal91"))
        a,b,c = [report.read(report.source(k)) for k in report.WING[2][1]]
        self.assertEqual([len(s) for s in report.compare_sources(old, [a,b,c])], [2,3])
        for doc in (a,b,c):
            altered = deepcopy(doc)
            altered["components"][0]["layers"].append("new")
            candidates = [altered if k is doc else k for k in (a,b,c)]
            with self.assertRaises(ValueError):
                report.compare_sources(old, candidates)

    def test_full_image_margins_include_glow_outside_the_core(self):
        import framing911 as frame
        import numpy as np
        img = np.zeros((frame.p.HEIGHT,frame.p.WIDTH), dtype=bool)
        with self.assertRaisesRegex(ValueError, "空场"):
            frame.margins(img)
        img[3,5] = img[-1,-8] = True
        self.assertEqual(frame.margins(img), dict(top=3,bottom=0,left=5,right=7))

    def test_old_ledger_retains_local_trail_and_edge_alerts(self):
        data = report.read(report.LEDGER)
        self.assertEqual(data["previousSha256"], report.digest(report.LEDGER.with_name("playback-0910.json")))
        self.assertEqual(len(data["swallow"]["rows"]), 56)
        self.assertEqual([(r["mode"],r["view"],r["tick"]) for r in data["trailAlerts"]],
                         [("vanilla","top",161),("shader","top",118)])
        self.assertTrue(all(r["original"] < r["measured"] for r in data["trailAlerts"]))
        self.assertEqual([min(t["pixels"] for t in r.values()) for r in data["lowerEdge"].values()],
                         [146,4,27])

    def test_preserve_multiplicity_counts_and_actual_change(self):
        point = b"particle minecraft:dust{color:[1,1,1],scale:1} ~ ~ ~ 0 0 0 0 1 normal"
        a = [[point] * (32 if i < 269 else 16 if i == 269 else 0) for i in range(320)]
        c = deepcopy(a)
        c[20][-1] = point.replace(b"~ ~ ~", b"~ ~ ~1")
        b = deepcopy(a)
        b[20][-1] = point.replace(b"~ ~ ~", b"~ ~2 ~")
        changes = report.verify_editions(a, a, b, c)
        self.assertEqual(set(changes), {"ab","ac","bc"})
        for delta in changes.values():
            self.assertEqual((delta["changed"], delta["moved"], delta["timeline"][20]), (1, 1, 1))
        resized = deepcopy(c)
        resized[20][0] = point.replace(b"scale:1", b"scale:2")
        with self.assertRaisesRegex(ValueError, "外观"):
            report.verify_editions(a, a, b, resized)
        for versions in [(a, a, c, c), (a, a, a, c), (c, a, b, c)]:
            with self.assertRaises(ValueError):
                report.verify_editions(*versions)
        c[280].append(c[269].pop())
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c)


@unittest.skipUnless(os.getenv("MCFX_WING92_STUDY"), "需要 0.92 Observer 实机采集")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_WING92_STUDY"
    report = report
    groups_plan = report.WING
    budgets = report.CAPS

    def test_clocks_keep_five_markers_per_observer_tick(self):
        from collections import Counter
        clocks = self.root / "server-clock"
        records = report.read(clocks / "runs.json")["records"]
        ledger = report.read(report.DIST.parent / report.SERIES.ledger)
        measured = Counter()
        for source in clocks.rglob("mcfx-clock.tsv"):
            owner = report.read(source.with_name("jvm.json"))["pid"]
            with source.open() as stream:
                self.assertEqual(next(stream).strip(), "clock 2")
                self.assertEqual(next(stream).strip(), f"proc {owner} main1")
                for line in stream:
                    if "|" in line:
                        trial, tail = line.split("|", 1)
                        measured[(owner, trial, tail.split()[1])] += 1
        expected = Counter({(row["pid"], trial, marker): row["ticks"]
                            for trial, row in records.items()
                            for marker in ("main", "stages", "write", "end", "complete")})
        self.assertEqual(measured, expected)
        if "interruption" in ledger:
            self.assertEqual(ledger["interruption"], report.read(clocks / "interruption.json"))
            self.assertEqual(ledger["interruption"]["sameServer"],
                             len({r["pid"] for r in records.values()}) == 1)

    def test_three_controls_bind_to_the_archived_study(self):
        group, = report.read(report.source("wing92"))["components"]
        self.assertEqual(group["formation"]["clips"], self.data["formationClips"])
        baseline = self.data["baseline"]
        self.assertEqual(baseline["equivalent"], ["sy92_a"])
        self.assertEqual(baseline["compared"], 8624)
        self.assertEqual(self.data["waterResponse"], prior.water_regions(
            self.root, self.groups[2], report.WING, report.MOMENTS["rush"]))
        self.assertEqual(baseline, report.baseline(self.root, self.groups[2], None))
        for change in baseline["changes"].values():
            self.assertEqual(sum(change["timeline"]), change["moved"])
            self.assertEqual(sum(n > 0 for n in change["timeline"]), change["changed"])
            self.assertEqual(len(change["timeline"]), 320)
            self.assertGreater(change["changed"], 0)

    def test_mask_probes_reproduce_each_view_from_archives(self):
        tracks = {k: report.ordered(report.pack_path(self.root/"rush", k)) for k in report.WING[2][1]}
        expected = report.measure_pair(self.root, self.groups[2], tracks)
        self.assertEqual(expected["minecraft"], "1.21.8")
        self.assertEqual(expected["component"], "swift")
        self.assertEqual(expected["sourceSha256"],
                         {k: report.digest(report.source(k)) for k in report.WING[2][1]})
        self.assertEqual(len(expected["targeted"]), 24)
        self.assertEqual({(r["view"],r["tick"],r["id"]) for r in expected["targeted"]},
                         {(v,t,key) for v, ticks in report.TARGETS.items() for t in ticks for key in tracks})
        self.assertEqual(expected, self.data["framing"])
        self.assertEqual(len(expected["rows"]), 156)
        self.assertEqual(self.data["calibration"]["sha256"], report.digest(report.LEDGER))
        self.assertEqual(self.data["calibration"]["trailAlerts"], report.read(report.LEDGER)["trailAlerts"])
        for r in expected["rows"] + expected["targeted"]:
            self.assertNotEqual(r["image"], r["blank"])
            self.assertEqual(set(r["margin"]), {"left","right","top","bottom"})
            self.assertGreaterEqual(min(r["margin"].values()), 0)
            self.assertEqual(set(r["windows"]), {"1","3","12"})
            for w in r["windows"].values():
                self.assertEqual(w["ambiguous"] + sum(w["unique"].values()), w["visible"])

    def test_reviews_preserve_all_trials(self):
        prior.budget_reviews(self.data["livePeaks"], report.WING)
        self.assertEqual(prior.overrun_details(self.root, self.data["livePeaks"], report.WING),
                         self.data["overruns"])
        self.assertEqual(prior.clock_coverage(self.data["anomaly"]), self.data["clientCoverage"])
        for name, _ in report.WING:
            cameras = report.review_views(self.root/name, "recheck", report.WING, report.CAPS)
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                            if r["group"] == name and r["series"] == "recheck"})
