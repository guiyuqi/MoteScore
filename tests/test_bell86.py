"""Shared parameters and retiming, preserved originals and independent dual-renderer captures."""
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import bell86_report as report
from test_snow78 import ScreenArchiveChecks, VIEWS, fixed_dust_interval
from test_autumn80 import ColourReceipts


GROUPS = [("leap", ("bell86", "tone86")),
          ("practice", ("drive86", "tempo86", "share86")),
          ("rush", ("shw86_a", "shw86_b", "shw86_c"))]
BUDGETS = dict(bell86=(45, 9138, 488), tone86=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.BELL, GROUPS)
        for contact in (123, 183, 225):
            self.assertTrue({contact, contact + 1, contact + 2} <= set(report.TICKS["leap"]))
        self.assertTrue({135, 137, 141, 143, 171, 182} <= set(report.TICKS["practice"]))
        self.assertTrue({135, 138, 144} <= set(report.MOMENTS["practice"]))
        for mode, total in (("vanilla",924),("complementary",192)):
            plan = report.profile_plan(mode)
            self.assertEqual(plan["environment"]["MCFX_PHASES"],"1")
            jobs = plan["jobs"]
            self.assertEqual(sum(r["images"] for r in jobs), total)
            for job,(group,ids) in zip(jobs,GROUPS,strict=True):
                self.assertEqual((job["group"],job["ids"]), (group,ids))
                argv=job["argv"]
                read=lambda option:argv[argv.index(option)+1]
                shots=list(map(int,read("--ticks").split(",")))
                self.assertEqual(shots, sorted(set(shots)))
                self.assertEqual(tuple(read("--views").split(",")),VIEWS)
                self.assertTrue(set(report.MOMENTS[group]) <= set(report.TICKS[group]))
                self.assertEqual(shots, (report.TICKS if mode=="vanilla" else report.MOMENTS)[group])
                self.assertEqual(read("--runs"),"1" if mode=="vanilla" else "0")
                self.assertEqual(read("--tail"),"80")
                if len(ids)==3:
                    self.assertEqual(read("--middle"),f"dist/{ids[1]}-1.21.8.zip")

    def test_choreography_rechecks_use_the_same_archives_and_edition(self):
        from contextlib import redirect_stderr
        import io
        import choreo_recheck as recheck
        import wings_film

        self.assertEqual(wings_film.DUAL_FILMS["bell86"], "bell86")
        for edition in wings_film.DUAL_FILMS:
            self.assertIn(edition, recheck.ARCHIVED)
            for group, names in recheck.ARCHIVED[edition]:
                args = recheck.parse_args(["--" + edition, group, "front", "detail", "--quiet"])
                self.assertEqual((args.study, args.group, args.views), (edition, group, ["front", "detail"]))
                self.assertEqual(dict(recheck.ORDERED[edition])[group], names)
                self.assertIn(edition, recheck.TIMED)
        for bad in (["carp"], ["--rain85", "rush"], ["--pressure", "practice"]):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                recheck.parse_args(["--bell86", *bad, "front"])

    def test_gallery_matches_the_two_shutters_and_the_current_edition(self):
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as temp:
            folder = Path(temp) / "gallery"
            folder.mkdir()
            (folder / "report.json").write_text('{"title":"</script>"}')
            report.common.page(folder.parent, report.SERIES)
            page = (folder / "index.html").read_text(encoding="utf-8")
            self.assertNotIn('{"title":"</script>"}', page)
            self.assertIn('href="previous/index.html"', page)
            self.assertNotIn('href="grade/index.html"', page)
            for k in ("bell86.mp4", "bell86-shader.mp4", "waterResponse"):
                self.assertIn(k, page)

    def test_peak_overrun_alone_triggers_two_complete_camera_rechecks(self):
        original = dict(id="share86", series="profile", view="detail", trial=1, peak=55, limit=54)
        report.budget_reviews([dict(original, peak=54)])
        repeats = [dict(original, id=key, series="recheck", trial=t, peak=44)
                   for key in GROUPS[1][1] for t in (1, 2)]
        with self.assertRaisesRegex(ValueError, "recheck"):
            report.budget_reviews([original] + repeats[1:])
        report.budget_reviews([original] + repeats)
        repeats[0]["peak"] = 55
        with self.assertRaisesRegex(ValueError, "quiet"):
            report.budget_reviews([original] + repeats)
        report.budget_reviews([original] + repeats + [dict(r, series="quiet") for r in repeats])

    def test_missing_clock_coverage_is_not_a_zero(self):
        proof = dict(runs=[dict(incidents=[dict(clientGcMs=None, hostGapMs=None)])])
        result = report.clock_coverage(proof)
        self.assertEqual((result["windows"],result["measuredGc"],result["measuredHost"]), (1, 0, 0))
        issue = proof["runs"][0]["incidents"][0]
        issue["clientGcMs"] = 0
        with self.assertRaisesRegex(ValueError, "缺少时间对齐"):
            report.clock_coverage(proof)
        issue["clockCoverage"] = dict(clientGcMs=0, hostGapMs=None, bracketGcCount=0, bracketGcMs=0)
        self.assertEqual(report.clock_coverage(proof)["measuredGc"], 1)
        issue["clockCoverage"]["bracketGcCount"] = 1
        with self.assertRaisesRegex(ValueError, "不匹配"):
            report.clock_coverage(proof)

    def test_offline_recheck_counters_never_imply_log_coverage(self):
        run = dict(incidents=[], counterEvidence=dict(hostIntervals=4, counterSamples=3))
        result = report.clock_coverage(dict(runs=[run]))
        self.assertEqual((result["pulses"], result["counterSamples"], result["gcLogs"]), (4, 3, 0))
        with self.assertRaisesRegex(ValueError, "主测缺少"):
            report.attach_counter_evidence(None, dict(runs=[dict(raw="receipt")]),
                                           [dict(raw="receipt", series="profile")])

    def test_motion_changes_commands_then_retimes_a_subset(self):
        base = [[bytes([k]) for k in range(45)] for _ in range(203)] + [[b"k"] * 3] + [[]] * 116
        motion = [list(row) for row in base]
        motion[183][0] = b"other"
        tempo = [list(row) for row in motion]
        tempo[203].append(tempo[183].pop())
        timeline = report.verify_editions(base, base, motion, tempo)
        self.assertEqual(timeline[183]["motion"]["changed"], 1)
        self.assertEqual(timeline[183]["tempo"]["removed"], 1)
        self.assertEqual(timeline[203]["tempo"]["added"], 1)
        for tracks in ((motion, motion, tempo), (base, base, tempo), (base, motion, motion),
                       (base, tempo, motion), (base, motion[1:], tempo)):
            with self.assertRaises(ValueError):
                report.verify_editions(base, *tracks)
        motion[183].reverse()
        with self.assertRaises(ValueError):
            report.verify_editions(base, base, motion, tempo)
        motion[183].reverse()
        tempo[17][2] = b"early"
        with self.assertRaises(ValueError):
            report.verify_editions(base, base, motion, tempo)


@unittest.skipUnless(os.environ.get("MCFX_BELL86_STUDY"), "需要 0.86 的 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_BELL86_STUDY"
    report = report
    groups_plan = GROUPS
    budgets = BUDGETS

    def test_particle_budget_rechecks_keep_first_receipts(self):
        evidence = self.data["livePeaks"]
        report.budget_reviews(evidence)
        over = report.overrun_details(self.root, evidence)
        self.assertEqual(self.data["overruns"], over)
        self.assertEqual(report.read(HERE.parent / report.SERIES.ledger)["overruns"], over)
        for o in over:
            self.assertIn(o["t"], o["ticks"])
            self.assertGreater(o["peak"], o["limit"])
        for group, _ in GROUPS:
            cameras = report.review_views(self.root / group, "recheck")
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                           if r["group"] == group and r["series"] == "recheck"})

    def test_all_live_runs_keep_clock_receipts(self):
        events = self.data["anomaly"]
        self.assertGreaterEqual(len(events["runs"]), 32)
        self.assertEqual(self.data["clientCoverage"], report.clock_coverage(events))
        for run in events["runs"]:
            if "clientClock" in run:
                aligned = run["clientClock"]
                self.assertEqual(aligned["version"], 1)
            else:
                peak, = (p for p in self.data["livePeaks"] if p["raw"] == run["raw"])
                self.assertIn(peak["series"], ("recheck", "quiet"))
                aligned = run["counterEvidence"]
                self.assertNotIn("logRead", aligned)
            self.assertEqual(aligned["counterSamples"], run["ticks"])
            self.assertGreater(aligned["hostIntervals"], 0)
            for issue in run["incidents"]:
                proof = issue["clockCoverage"]
                for field in ("clientGcMs", "hostGapMs"):
                    self.assertEqual(issue[field], proof[field])
                if issue["clientGcMs"] == 0:
                    self.assertEqual((proof["bracketGcCount"], proof["bracketGcMs"]), (0, 0))
                if issue["hostGapMs"] is not None:
                    self.assertGreater(proof["hostIntervals"], 0)

    def test_residual_window_has_no_new_commands_and_stays_in_budget(self):
        for group in self.groups:
            duration = report.SERIES.length(group["name"])
            for item in group["ids"]:
                key = item["id"]
                self.assertEqual(item["packets"][duration:], [0] * 80, key)
                commands = report.scheduled_particles(self.root / group["name"], item)
                tail = fixed_dust_interval(commands, duration + 80)
                self.assertLessEqual(tail[2], BUDGETS[key][2], key)

    def test_three_editions_use_one_projected_support_in_both_renderers(self):
        samples = report.water_regions(self.root, self.groups[2])
        self.assertEqual(self.data["waterResponse"], samples)
        self.assertEqual(report.read(HERE.parent / report.SERIES.ledger)["waterResponse"], samples)
        self.assertEqual(set(samples), set(VIEWS))
        usable = 0
        for shots in samples.values():
            self.assertEqual(sorted(map(int, shots)), report.MOMENTS["rush"])
            for area in shots.values():
                if area["pixels"] < 32:
                    self.assertEqual(set(area), {"pixels"})
                    continue
                self.assertTrue(all(0 < u < 1 for u in area["focus"]))
                usable += 1
                for mode in ("vanilla", "shader"):
                    self.assertEqual(set(area[mode]), set(GROUPS[2][1]))
                    for probe in area[mode].values():
                        self.assertTrue(0 <= probe["visible"] <= area["pixels"])
                        self.assertGreaterEqual(probe["contrast"], 0)
        self.assertGreater(usable, 0)

    def test_sealed_archive_budget_and_three_contacts(self):
        baseline = self.data["baseline"]
        self.assertEqual(baseline, report.read(HERE.parent / report.SERIES.ledger)["baseline"])
        self.assertEqual(baseline["id"], "rain85")
        self.assertEqual(baseline["equivalent"], ["shw86_a"])
        self.assertEqual(baseline["layout"], list(GROUPS[2][1]))
        self.assertEqual(baseline["compared"], 9138)
        self.assertGreater(baseline["changed"], 0)
        self.assertTrue(0 < baseline["motion"] <= 1230 and 0 < baseline["tempo"] <= 105)
        rows = baseline["timeline"]
        self.assertEqual(len(rows), 320)
        self.assertTrue(all(not row["changed"] for row in rows[:123]))
        self.assertEqual(sum(row["added"] for row in rows), baseline["changed"])
        self.assertEqual(sum(row["removed"] for row in rows), baseline["changed"])
        self.assertEqual(sum(r["tempo"]["added"] for r in rows), baseline["tempo"])
        self.assertEqual(sum(r["motion"]["added"] for r in rows), baseline["motion"])
        for i, item in enumerate(self.groups[2]["ids"]):
            field = "candidate" if i == 2 else "total"
            self.assertEqual([r[field] for r in rows] + [0]*80, item["packets"])
        for key, (_,_,limit) in BUDGETS.items():
            self.assertLessEqual(self.data["schedules"][key]["lifetime"]["upper"], limit)


if __name__ == "__main__":
    unittest.main()
