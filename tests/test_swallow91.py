"""Check release schedules without launching Minecraft, then bind real recordings on request."""
from copy import deepcopy
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import swallow91_report as report
import bell86_report as prior
import choreo_recheck
import wings_film
from test_snow78 import ScreenArchiveChecks, VIEWS
from test_autumn80 import ColourReceipts


class Plans(unittest.TestCase):
    def test_equal_duration_groups_and_blank_shot(self):
        self.assertEqual(choreo_recheck.ARCHIVED["swallow91"], report.SWALLOW)
        self.assertEqual(wings_film.DUAL_FILMS["swallow91"], "swal91")
        self.assertEqual(len(set(report.SERIES.names)), 8)
        for renderer, total in (("vanilla", 924), ("complementary", 192)):
            plan = report.profile_plan(renderer)
            self.assertEqual(sum(row["images"] for row in plan["jobs"]), total)
            for flag in ("MCFX_MEMORY_GUARD", "MCFX_CLIENT_CLOCK", "MCFX_ISOLATED"):
                self.assertEqual(plan["environment"][flag], "1")
            for job, (group, ids) in zip(plan["jobs"], report.SWALLOW, strict=True):
                self.assertEqual((job["group"], job["ids"]), (group, ids))
                self.assertEqual(report.SERIES.length(group), 320)
                argv = job["argv"]
                self.assertEqual(tuple(argv[argv.index("--views")+1].split(",")), VIEWS)
                self.assertEqual(argv[argv.index("--tail")+1], "80")
                self.assertEqual(argv[argv.index("--runs")+1], str(int(renderer == "vanilla")))
                ticks = list(map(int, argv[argv.index("--ticks")+1].split(",")))
                self.assertEqual(ticks, sorted(set(ticks)))
                self.assertTrue(set(report.MOMENTS[group]) <= set(ticks) <= set(report.TICKS[group]))
            self.assertTrue({1, 105, 118, 135, 147, 231} <= set(report.MOMENTS["rush"]))

    def test_only_wingmen_receive_steering(self):
        old = dict(id="flock90", label="归雁", components=[dict(layers=["neck"])])
        a = deepcopy(old)
        b = deepcopy(a)
        b["components"][0]["encounter"] = dict(settings=dict(mode="space"), tracks=dict(west=[{}]))
        c = deepcopy(b)
        c["components"][0]["encounter"]["settings"]["mode"] = "auto"
        self.assertEqual(report.compare_sources(old, [a, b, c]), [{"mode":"space"},{"mode":"auto"}])
        c["components"][0]["encounter"]["tracks"]["leader"] = [{}]
        with self.assertRaisesRegex(ValueError, "随雁"):
            report.compare_sources(old, [a, b, c])
        c = deepcopy(b)
        c["components"][0]["layers"].append("wing")
        with self.assertRaisesRegex(ValueError, "随雁"):
            report.compare_sources(old, [a, b, c])

    def test_triple_overlap_counts_each_bright_pixel_once(self):
        import occlusion901 as masks
        import numpy as np
        parts = {key: np.array(row) for key, row in zip(masks.MEMBERS, ((1,2,3),(2,3,4),(3,5)), strict=True)}
        visible = np.array([1,0,0,1,1,1], dtype=bool)
        result = masks.measure(parts, visible)
        self.assertEqual(result["area"], 5)
        self.assertEqual(result["shared"], 2)
        self.assertEqual(result["visible"], 3)
        self.assertEqual(result["ambiguous"], 1)
        self.assertEqual(result["ratio"], .333333)
        self.assertEqual(result["unique"], dict(leader=0, west=1, east=1))
        self.assertEqual(result["pairs"]["leader/west"], [2, 1])
        with self.assertRaisesRegex(ValueError, "未观察到"):
            masks.measure(parts, np.zeros_like(visible))

    def test_old_ledger_identifies_pair_ambiguity_and_opposing_local_alerts(self):
        table = report.read(report.LEDGER)
        self.assertEqual(table["previousSha256"], report.digest(report.LEDGER.with_name("playback-0900.json")))
        rows = table["goose"]["rows"]
        self.assertEqual(len(rows), 36)
        self.assertEqual([r["mode"] for r in rows if r["tick"]==135], ["vanilla"]*4)
        seen = {r["view"]:r["windows"]["3"]["ambiguous"] for r in rows if r["tick"]==135}
        self.assertEqual(seen, dict(front=0, detail=0, top=0, side=546))
        alerts = table["flowerAlerts"]
        self.assertEqual(sum(a["opposite"] for a in alerts), 4)
        self.assertEqual({(a["view"],a["tick"]) for a in alerts if not a["opposite"]},
                         {("detail",183),("detail",249)})

    def test_preserve_multiplicity_counts_and_actual_change(self):
        point = b"particle minecraft:dust{color:[1,1,1],scale:1} ~ ~ ~ 0 0 0 0 1 normal"
        a = [[point] * (45 if i < 203 else 3 if i == 203 else 0) for i in range(320)]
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
        c[211].append(c[203].pop())
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c)


@unittest.skipUnless(os.getenv("MCFX_SWALLOW91_STUDY"), "需要 0.91 Observer 实机采集")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_SWALLOW91_STUDY"
    report = report
    groups_plan = report.SWALLOW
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
        group, = report.read(report.source("swal91"))["components"]
        self.assertEqual(group["motion"]["keys"], self.data["motionKeys"])
        baseline = self.data["baseline"]
        self.assertEqual(baseline["equivalent"], ["gy91_a"])
        self.assertEqual(baseline["compared"], 9138)
        self.assertEqual(self.data["waterResponse"], prior.water_regions(
            self.root, self.groups[2], report.SWALLOW, report.MOMENTS["rush"]))
        self.assertEqual(baseline, report.baseline(self.root, self.groups[2], None))
        for change in baseline["changes"].values():
            self.assertEqual(sum(change["timeline"]), change["moved"])
            self.assertEqual(sum(n > 0 for n in change["timeline"]), change["changed"])
            self.assertEqual(len(change["timeline"]), 320)
            self.assertGreater(change["changed"], 0)

    def test_mask_probes_reproduce_each_view_from_archives(self):
        import occlusion901 as masks
        tracks = {k: report.ordered(report.pack_path(self.root/"rush", k)) for k in report.SWALLOW[2][1]}
        expected = masks.multi(self.root, self.groups[2], tracks, report.RATING, edge_ticks=report.EDGE)
        self.assertEqual(expected, self.data["occlusion"])
        self.assertEqual(len(expected["rows"]), 156)
        border = expected["borders"]["gy91_b"]["detail"]
        self.assertEqual((border["edge"], border["tick"], border["member"]), ("bottom", 159, "west"))
        self.assertGreater(border["distance"], masks.RADIUS)
        self.assertIn(border["tick"], report.TICKS["rush"])
        observed = expected["lowerEdge"]["gy91_b"]["159"]["pixels"]
        self.assertLess(observed, border["distance"])
        self.assertGreaterEqual(observed, 0)
        self.assertEqual(self.data["calibration"]["sha256"], report.digest(report.LEDGER))
        self.assertEqual(self.data["calibration"]["flowerAlerts"], report.read(report.LEDGER)["flowerAlerts"])
        for r in expected["rows"]:
            self.assertNotEqual(r["image"], r["blank"])
            for w in r["windows"].values():
                self.assertEqual(w["ambiguous"] + sum(w["unique"].values()), w["visible"])

    def test_reviews_preserve_all_trials(self):
        prior.budget_reviews(self.data["livePeaks"], report.SWALLOW)
        self.assertEqual(prior.overrun_details(self.root, self.data["livePeaks"], report.SWALLOW),
                         self.data["overruns"])
        self.assertEqual(prior.clock_coverage(self.data["anomaly"]), self.data["clientCoverage"])
        for name, _ in report.SWALLOW:
            cameras = report.review_views(self.root/name, "recheck", report.SWALLOW, report.CAPS)
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                            if r["group"] == name and r["series"] == "recheck"})
