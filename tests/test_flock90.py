"""Check release schedules without launching Minecraft, then bind real recordings on request."""
from copy import deepcopy
from pathlib import Path
import os
import sys
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import flock90_report as report
import bell86_report as prior
import choreo_recheck
import wings_film
from test_snow78 import ScreenArchiveChecks, VIEWS
from test_autumn80 import ColourReceipts


class Plans(unittest.TestCase):
    def test_equal_duration_groups_and_blank_shot(self):
        self.assertEqual(choreo_recheck.ARCHIVED["flock90"], report.FLOCK)
        self.assertEqual(wings_film.DUAL_FILMS["flock90"], "flock90")
        self.assertEqual(len(set(report.SERIES.names)), 8)
        for renderer, total in (("vanilla", 924), ("complementary", 192)):
            plan = report.profile_plan(renderer)
            self.assertEqual(sum(row["images"] for row in plan["jobs"]), total)
            for flag in ("MCFX_MEMORY_GUARD", "MCFX_CLIENT_CLOCK", "MCFX_ISOLATED"):
                self.assertEqual(plan["environment"][flag], "1")
            for job, (group, ids) in zip(plan["jobs"], report.FLOCK, strict=True):
                self.assertEqual((job["group"], job["ids"]), (group, ids))
                self.assertEqual(report.SERIES.length(group), 320)
                argv = job["argv"]
                self.assertEqual(tuple(argv[argv.index("--views")+1].split(",")), VIEWS)
                self.assertEqual(argv[argv.index("--tail")+1], "80")
                self.assertEqual(argv[argv.index("--runs")+1], str(int(renderer == "vanilla")))
                ticks = list(map(int, argv[argv.index("--ticks")+1].split(",")))
                self.assertEqual(ticks, sorted(set(ticks)))
                self.assertTrue(set(report.MOMENTS[group]) <= set(ticks) <= set(report.TICKS[group]))
            self.assertTrue({1, 96, 147, 183, 228, 249} <= set(report.MOMENTS["rush"]))

    def test_targeted_pairing_reuses_the_reference_packs(self):
        a, b = [report.phase_profile_plan(mode) for mode in ("vanilla", "complementary")]
        self.assertEqual(a["jobs"], b["jobs"])
        job, = a["jobs"]
        self.assertEqual(job["images"], 264)
        argv = job["argv"]
        self.assertEqual(argv[argv.index("--runs")+1], "0")
        self.assertEqual([Path(argv[i]).name for i in (6, 9, 7)],
                         [f"pf89_{k}-1.21.8.zip" for k in "abc"])
        target = set(map(int, argv[argv.index("--ticks")+1].split(",")))
        self.assertEqual(target, {1, 225} | {t+d for t in (93, 135, 183, 222) for d in (0, 9, 12, 18, 24)})

    def test_a_solo_motion_component_needs_no_copies(self):
        doc = report.read(report.source("boat90"))
        source, = doc["components"]
        source.pop("instances", None)
        self.assertTrue(report.SERIES.cadence_layers(doc))
        source["instances"] = []
        expected = report.SERIES.cadence_layers(doc)
        source.pop("instances")
        self.assertEqual(report.SERIES.cadence_layers(doc), expected)

    def test_every_angle_needs_complete_local_evidence(self):
        path = report.DIST.parent / "docs/isolation-0891.json"
        table = report.phase_summary(path)
        self.assertEqual(len(table["rows"]), 2 * 2 * 3 * 4)
        self.assertEqual({r["shift"] for r in table["rows"]}, {0, 9, 12, 18, 24})
        doc = report.read(path)
        doc["modes"]["shader"]["views"].popitem()
        with patch.object(report, "read", return_value=doc), self.assertRaisesRegex(ValueError, "不完整"):
            report.phase_summary(path)

    def test_only_one_change_at_a_time(self):
        old = dict(id="bloom89", label="花潮", components=[dict(layers=["stem"])])
        a = deepcopy(old)
        b = deepcopy(a)
        b["components"][0]["sequence"] = dict(kind="wave")
        c = deepcopy(b)
        c["components"][0]["motion"] = dict(path=[[1, 0, 0]])
        self.assertEqual(report.compare_sources(old, [a, b, c])["sequence"]["kind"], "wave")
        c["components"][0]["layers"].append("petal")
        with self.assertRaises(ValueError):
            report.compare_sources(old, [a, b, c])
        with self.assertRaises(ValueError):
            report.compare_sources(old, [a, b, b])

    def test_contrast_is_paired_and_ignores_the_blank_control(self):
        def shots(a, b, c):
            return {key: {"contrast": value} for key, value in zip(report.FLOCK[2][1], (a, b, c))}

        data = {view: {str(t): dict(pixels=0) if t == 1 else
                       dict(pixels=32, vanilla=shots(.3, .2, .1), shader=shots(.1, .2, .3))
                       for t in report.MOMENTS["rush"]} for view in VIEWS}
        data["front"]["96"]["shader"] = shots(.2, .1, .2)
        rows = report.compare_regions(data)
        self.assertEqual(len(rows), 20)
        self.assertEqual(sum(r["opposite"] for r in rows), 19)
        self.assertEqual(rows[0]["shader"], "within")
        data["top"]["96"]["pixels"] = 31
        with self.assertRaisesRegex(ValueError, "区域不足"):
            report.compare_regions(data)

    def test_preserve_multiplicity_counts_and_actual_change(self):
        point = b"particle minecraft:dust{color:[1,1,1],scale:1} ~ ~ ~ 0 0 0 0 1 normal"
        a = [[point] * (45 if i < 203 else 3 if i == 203 else 0) for i in range(320)]
        c = deepcopy(a)
        c[20][-1] = point.replace(b"~ ~ ~", b"~ ~ ~1")
        delta = report.verify_editions(a, a, a, c)
        self.assertEqual((delta["changed"], delta["moved"], delta["timeline"][20]), (1, 1, 1))
        resized = deepcopy(c)
        resized[20][0] = point.replace(b"scale:1", b"scale:2")
        with self.assertRaisesRegex(ValueError, "外观"):
            report.verify_editions(a, a, a, resized)
        for versions in [(a, a, c, c), (a, a, a, a), (c, a, a, c)]:
            with self.assertRaises(ValueError):
                report.verify_editions(*versions)
        c[211].append(c[203].pop())
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, a, c)


@unittest.skipUnless(os.getenv("MCFX_FLOCK90_STUDY"), "需要 0.90 Observer 实机采集")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_FLOCK90_STUDY"
    report = report
    groups_plan = report.FLOCK
    budgets = report.CAPS

    def test_separate_clock_origins_survive_a_client_handoff(self):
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
        group, = report.read(report.source("flock90"))["components"]
        self.assertEqual(group["motion"]["keys"], self.data["formationKeys"])
        baseline = self.data["baseline"]
        self.assertEqual(baseline["equivalent"], ["hc90_a", "hc90_b"])
        self.assertEqual(baseline["compared"], 9138)
        self.assertEqual(self.data["waterResponse"], prior.water_regions(
            self.root, self.groups[2], report.FLOCK, report.MOMENTS["rush"]))
        self.assertEqual(sum(baseline["timeline"]), baseline["moved"])
        self.assertEqual(sum(n > 0 for n in baseline["timeline"]), baseline["changed"])
        self.assertEqual(len(baseline["timeline"]), 320)
        self.assertGreater(baseline["changed"], 0)

    def test_reviews_preserve_all_trials(self):
        prior.budget_reviews(self.data["livePeaks"], report.FLOCK)
        self.assertEqual(prior.overrun_details(self.root, self.data["livePeaks"], report.FLOCK),
                         self.data["overruns"])
        self.assertEqual(prior.clock_coverage(self.data["anomaly"]), self.data["clientCoverage"])
        for name, _ in report.FLOCK:
            cameras = report.review_views(self.root/name, "recheck", report.FLOCK, report.CAPS)
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                            if r["group"] == name and r["series"] == "recheck"})
