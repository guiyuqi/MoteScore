"""Test the production Observer plan separately from the captured images."""
import os
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import hall87_report as report
import bell86_report as prior
import choreo_recheck
import wings_film
import workspace
from test_snow78 import ScreenArchiveChecks, VIEWS, fixed_dust_interval
from test_autumn80 import ColourReceipts


class Plan(unittest.TestCase):
    def test_matching_clocks_and_order(self):
        self.assertEqual(tuple(k for _, ids in report.HALL for k in ids), workspace.HALL87)
        self.assertEqual(choreo_recheck.ARCHIVED["hall87"], report.HALL)
        self.assertEqual(wings_film.DUAL_FILMS["hall87"], "hall87")
        for renderer, count, times in [("vanilla", 924, report.TICKS), ("complementary", 192, report.MOMENTS)]:
            plan = report.profile_plan(renderer)
            self.assertEqual(plan["environment"]["MCFX_MEMORY_GUARD"], "1")
            self.assertEqual(plan["environment"]["MCFX_CLIENT_CLOCK"], "1")
            self.assertEqual(sum(r["images"] for r in plan["jobs"]), count)
            for job, (group, ids) in zip(plan["jobs"], report.HALL, strict=True):
                self.assertEqual((job["group"], job["ids"]), (group, ids))
                args = job["argv"]
                self.assertEqual(list(map(int, args[args.index("--ticks")+1].split(","))), times[group])
                self.assertEqual(tuple(args[args.index("--views")+1].split(",")), VIEWS)
                self.assertTrue(set(report.MOMENTS[group]) <= set(report.TICKS[group]))
                self.assertEqual(args[args.index("--tail")+1], "80")
                self.assertEqual(args[args.index("--runs")+1], "1" if renderer == "vanilla" else "0")

    def test_controls_reject_moves_in_the_introduction_and_wrong_cadence(self):
        a = [["fixed"] * (45 if i < 203 else 3 if i == 203 else 0) for i in range(320)]
        from copy import deepcopy
        b, c = deepcopy(a), deepcopy(a)
        b[123][0], c[123][0] = "local", "shared"
        self.assertEqual(report.verify_editions(a, a, b, c)[123]["added"], 1)
        c[122][0] = "intrusion"
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c)
        c[122][0] = "fixed"
        b[124].append(b[123].pop())
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c)


@unittest.skipUnless(os.getenv("MCFX_HALL87_STUDY"), "需要 0.87 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_HALL87_STUDY"
    report = report
    groups_plan = report.HALL
    budgets = report.CAPS

    def test_frozen_commands_relative_to_bell86(self):
        baseline = self.data["baseline"]
        self.assertEqual(baseline["id"], "bell86")
        self.assertEqual(baseline["equivalent"], ["chm87_a"])
        self.assertEqual((baseline["first"], baseline["compared"]), (123, 9138))
        rows = baseline["timeline"]
        self.assertEqual(len(rows), 320)
        for key in ("motion", "tempo"):
            self.assertEqual(baseline[key], sum(r[key]["added"] for r in rows))
            self.assertTrue(0 < baseline[key] <= 1230)
        self.assertEqual(baseline["changed"], sum(r["added"] for r in rows))
        self.assertTrue(all(r["candidate"] == r["total"] for r in rows))
        self.assertEqual(self.data["waterResponse"], prior.water_regions(self.root, self.groups[2], report.HALL))

    def test_lifetime_and_overrun_review_order(self):
        peaks = self.data["livePeaks"]
        prior.budget_reviews(peaks, report.HALL)
        self.assertEqual(prior.overrun_details(self.root, peaks, report.HALL), self.data["overruns"])
        self.assertEqual(prior.clock_coverage(self.data["anomaly"]), self.data["clientCoverage"])
        for group in self.groups:
            tag = group["name"]
            for item in group["ids"]:
                key = item["id"]
                self.assertEqual(item["packets"][report.SERIES.length(tag):], [0] * 80)
                tail = fixed_dust_interval(report.scheduled_particles(self.root / tag, item), len(item["packets"]))
                self.assertLessEqual(tail[2], report.CAPS[key][2])
            cameras = report.review_views(self.root/tag, "recheck", report.HALL, report.CAPS)
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                            if r["group"] == tag and r["series"] == "recheck"})
