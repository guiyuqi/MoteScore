"""Check release schedules without launching Minecraft, then bind real recordings on request."""
from copy import deepcopy
from pathlib import Path
import os
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import bloom89_report as report
import bell86_report as prior
import choreo_recheck
from rig_report import store_frame
import wings_film
from test_snow78 import ScreenArchiveChecks, VIEWS
from test_autumn80 import ColourReceipts


class Plans(unittest.TestCase):
    def test_identical_shots_keep_paths_and_split_safely_on_rebuild(self):
        with TemporaryDirectory() as folder:
            a, b, c = [Path(folder) / f"{tick:04}.png" for tick in (1, 6, 96)]
            b.write_bytes(b"empty")
            try:
                c.hardlink_to(b)
            except OSError:
                self.skipTest("此卷不支持硬链接")
            frames = {}
            for path in (a, b, c):
                store_frame(path, b"empty", frames)
            self.assertTrue(a.samefile(b) and b.samefile(c))
            store_frame(a, b"bloom", {})
            self.assertFalse(a.samefile(b))
            self.assertEqual((a.read_bytes(), b.read_bytes(), c.read_bytes()), (b"bloom", b"empty", b"empty"))
            self.assertCountEqual(Path(folder).iterdir(), [a, b, c])

    def test_gallery_without_hardlinks_keeps_every_frame(self):
        with TemporaryDirectory() as folder, patch.object(Path, "hardlink_to", side_effect=OSError):
            frames = {}
            for tick in (1, 2):
                path = Path(folder) / f"{tick:04}.png"
                store_frame(path, b"empty", frames)
                self.assertEqual(path.read_bytes(), b"empty")

    def test_editions_are_single_variable(self):
        original = report.read(report.source("puff88"))
        candidates = [report.read(report.source(key)) for key in report.BLOOM[2][1]]
        starts = report.start_offsets(original, candidates)
        self.assertEqual(starts, dict(pf89_a=[0, 0, 0], pf89_b=[0, 9, 18], pf89_c=[0, 12, 24]))
        candidates[1]["components"][0]["instances"][0]["timing"]["speed"] = 0.5
        with self.assertRaises(ValueError):
            report.start_offsets(original, candidates)
        candidates[1]["components"][0]["instances"][0]["timing"]["speed"] = 1
        candidates[2]["components"][0]["instances"][1]["yaw"] = 20
        with self.assertRaises(ValueError):
            report.start_offsets(original, candidates)

    def test_equal_duration_groups_and_blank_shot(self):
        self.assertEqual(choreo_recheck.ARCHIVED["bloom89"], report.BLOOM)
        self.assertEqual(wings_film.DUAL_FILMS["bloom89"], "bloom89")
        self.assertEqual(len(set(report.SERIES.names)), 8)
        for renderer, total in (("vanilla", 924), ("complementary", 192)):
            plan = report.profile_plan(renderer)
            self.assertEqual(sum(row["images"] for row in plan["jobs"]), total)
            for flag in ("MCFX_MEMORY_GUARD", "MCFX_CLIENT_CLOCK", "MCFX_ISOLATED"):
                self.assertEqual(plan["environment"][flag], "1")
            for job, (group, ids) in zip(plan["jobs"], report.BLOOM, strict=True):
                self.assertEqual((job["group"], job["ids"]), (group, ids))
                self.assertEqual(report.SERIES.length(group), 320)
                argv = job["argv"]
                self.assertEqual(tuple(argv[argv.index("--views")+1].split(",")), VIEWS)
                self.assertEqual(argv[argv.index("--tail")+1], "80")
                self.assertEqual(argv[argv.index("--runs")+1], str(int(renderer == "vanilla")))
                ticks = list(map(int, argv[argv.index("--ticks")+1].split(",")))
                self.assertEqual(ticks, sorted(set(ticks)))
                self.assertTrue(set(report.MOMENTS[group]) <= set(ticks) <= set(report.TICKS[group]))
            self.assertTrue({1, 93, 135, 183, 225} <= set(report.MOMENTS["rush"]))

    def test_keep_budget_while_retiming_multiplicities(self):
        a = [["point"] * (45 if i < 203 else 3 if i == 203 else 0) for i in range(320)]
        b, c = deepcopy(a), deepcopy(a)
        b[212].append(b[203].pop())
        c[215].append(c[203].pop())
        data = report.verify_editions(a, a, b, c)
        self.assertEqual(data["ab"]["moved"], 1)
        self.assertEqual(data["ac"]["retimed"], 2)
        self.assertEqual(data["bc"]["first"], 212)
        with self.assertRaises(ValueError):
            report.verify_editions(a, b, b, c)
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, c, c)
        c[219].append("point")
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c)
        c[0].append(c[219].pop())
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c)


@unittest.skipUnless(os.getenv("MCFX_BLOOM89_STUDY"), "需要 0.89 Observer 实机采集")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_BLOOM89_STUDY"
    report = report
    groups_plan = report.BLOOM
    budgets = report.CAPS

    def test_staggered_replay_keeps_source_and_endpoint_counts(self):
        baseline = self.data["baseline"]
        self.assertEqual(baseline["equivalent"], ["pf89_a"])
        self.assertEqual(baseline["compared"], 9138)
        self.assertEqual(self.data["waterResponse"], prior.water_regions(
            self.root, self.groups[2], report.BLOOM, report.MOMENTS["rush"]))
        for item in baseline["comparisons"].values():
            self.assertGreater(item["retimed"], 0)
            for column in ("removed", "added"):
                self.assertEqual(item["moved"], sum(r[column] for r in item["timeline"]))

    def test_reviews_preserve_all_trials(self):
        prior.budget_reviews(self.data["livePeaks"], report.BLOOM)
        self.assertEqual(prior.overrun_details(self.root, self.data["livePeaks"], report.BLOOM),
                         self.data["overruns"])
        self.assertEqual(prior.clock_coverage(self.data["anomaly"]), self.data["clientCoverage"])
        for name, _ in report.BLOOM:
            cameras = report.review_views(self.root/name, "recheck", report.BLOOM, report.CAPS)
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                            if r["group"] == name and r["series"] == "recheck"})
