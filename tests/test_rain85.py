"""Multilayer event clips, preserved originals and independent dual-renderer captures."""
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import rain85_report as report
from test_snow78 import ScreenArchiveChecks, VIEWS, fixed_dust_interval
from test_autumn80 import ColourReceipts


GROUPS = [("leap", ("rain85", "drop85")),
          ("practice", ("chime85", "trio85", "pace85")),
          ("rush", ("dew85_a", "dew85_b", "dew85_c"))]
BUDGETS = dict(rain85=(45, 9138, 488), drop85=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.RAIN, GROUPS)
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

        self.assertEqual(wings_film.DUAL_FILMS["rain85"], "rain85")
        for edition in wings_film.DUAL_FILMS:
            self.assertIn(edition, recheck.ARCHIVED)
            for group, names in recheck.ARCHIVED[edition]:
                args = recheck.parse_args(["--" + edition, group, "front", "detail", "--quiet"])
                self.assertEqual((args.study, args.group, args.views), (edition, group, ["front", "detail"]))
                self.assertEqual(dict(recheck.ORDERED[edition])[group], names)
                self.assertIn(edition, recheck.TIMED)
        for bad in (["carp"], ["--pearl84", "rush"], ["--pressure", "practice"]):
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                recheck.parse_args(["--rain85", *bad, "front"])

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
            for k in ("rain85.mp4", "rain85-shader.mp4", "waterResponse"):
                self.assertIn(k, page)

    def test_repeated_clip_checks_are_sensitive_to_particle_order_and_unrelated_changes(self):
        base = [[b"a", b"b"] * 19 + [b"c"] * 7] * 203 + [[b"k"] * 3] + [[]] * 116
        changed = [list(row) for row in base]
        changed[183][0] = b"other"
        self.assertEqual(report.verify_editions(base, base, base, changed)[183]["changed"], 1)
        reordered = [row[::-1] for row in base]
        for candidate in (reordered, changed, base[1:]):
            with self.assertRaises(ValueError):
                report.verify_editions(base, base, candidate, changed)
        moved = [row.copy() for row in changed]
        moved[203].append(moved[182].pop())
        with self.assertRaisesRegex(ValueError, "每刻"):
            report.verify_editions(base, base, base, moved)
        reordered = [row.copy() for row in changed]
        reordered[180].reverse()
        with self.assertRaises(ValueError):
            report.verify_editions(base, base, base, reordered)
        changed[183][0] = b"a"
        with self.assertRaises(ValueError):
            report.verify_editions(base, base, base, changed)
        changed[40][0] = b"other"
        with self.assertRaises(ValueError):
            report.verify_editions(base, base, base, changed)


@unittest.skipUnless(os.environ.get("MCFX_RAIN85_STUDY"), "需要 0.85 的 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_RAIN85_STUDY"
    report = report
    groups_plan = GROUPS
    budgets = BUDGETS

    def test_restart_replays_only_the_interrupted_side_camera(self):
        from hashlib import sha256
        from zipfile import ZipFile
        import json
        report.check_restart(self.root)
        proof = report.read(HERE.parent / report.SERIES.ledger)
        clock = self.root / "server-clock"
        pause = report.read(clock / "interruption.json")
        self.assertEqual(proof["interruption"], pause)
        self.assertEqual(proof["sourceSha256"]["server-clock/interruption.json"],
                         report.digest(clock / "interruption.json"))
        initial, resumed = pause["sessionPids"]
        timeline = report.read(clock / "runs.json")
        self.assertEqual(timeline["unpaired"], proof["excludedAttempts"])
        with ZipFile(self.root / "rush" / "quiet.zip") as archive:
            for path in archive.namelist():
                if not path.endswith("/raw.json"):
                    continue
                raw = archive.read(path)
                data = json.loads(raw)
                owner = initial if data["plan"]["mode"] == "exact" else resumed
                self.assertEqual(str(data["serverProbe"]["processId"]), owner)
                recorded = timeline["records"][data["plan"]["id"]]
                self.assertEqual(recorded["pid"], owner)
                self.assertEqual(recorded["rawSha256"], sha256(raw).hexdigest())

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
        from pearl84_report import water_regions
        samples = water_regions(self.root, self.groups[2], GROUPS[2][1], report.MOMENTS["rush"])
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
        self.assertEqual(baseline["id"], "pearl84")
        self.assertEqual(baseline["equivalent"], ["dew85_a", "dew85_b"])
        self.assertEqual(baseline["layout"], list(GROUPS[2][1]))
        self.assertEqual(baseline["compared"], 9138)
        self.assertGreater(baseline["changed"], 0)
        rows = baseline["timeline"]
        self.assertEqual(len(rows), 320)
        self.assertTrue(all(not row["changed"] for row in rows[:123]))
        self.assertEqual(sum(row["added"] for row in rows), baseline["changed"])
        self.assertEqual(sum(row["removed"] for row in rows), baseline["changed"])
        for i, item in enumerate(self.groups[2]["ids"]):
            field = "candidate" if i == 2 else "total"
            self.assertEqual([r[field] for r in rows] + [0]*80, item["packets"])
        for key, (_,_,limit) in BUDGETS.items():
            self.assertLessEqual(self.data["schedules"][key]["lifetime"]["upper"], limit)


if __name__ == "__main__":
    unittest.main()
