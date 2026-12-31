"""Shared paths, water motion, independent captures and packaging checks."""
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import skiff83_report as report
from test_snow78 import ScreenArchiveChecks, VIEWS, fixed_dust_interval
from test_autumn80 import ColourReceipts


GROUPS = [("leap", ("skiff83", "dip83")),
          ("practice", ("join83", "flap83", "pond83")),
          ("rush", ("fly83_a", "fly83_b", "fly83_c"))]
BUDGETS = dict(skiff83=(45, 9138, 488), dip83=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.SKIFF, GROUPS)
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
            for k in ("skiff83.mp4", "skiff83-shader.mp4", "waterResponse"):
                self.assertIn(k, page)
        for group, ids in GROUPS:
            for name in ids:
                doc = report.read(report.source(name))
                self.assertEqual(doc["timeline"]["duration_ticks"], report.SERIES.length(group))
                if name != "fly83_a":
                    self.assertGreaterEqual(len(doc["rides"][0]["members"]), 2)

    def test_measures_coordinate_and_colour_changes_without_counting_command_reordering(self):
        def dust(x, red, size=1):
            return f"particle minecraft:dust{{color:[{red},0,0],scale:{size}}} ~{x} ~ ~ 0 0 0 0 1 normal".encode()
        a, b = dust(1, .7), dust(2, 1)
        left = [[]] * 207 + [[a, a, b]]
        right = [[]] * 207 + [[b, dust(4, .4), a]]
        old, new, rows = report.water_delta(left, right)
        self.assertEqual(rows[-1], dict(total=3, changed=1, moved=1, recolored=1, shift=3.))
        self.assertEqual(old[-1][:2], new[-1][:2])
        self.assertEqual(report.water_delta([[a, b]], [[b, a]])[2][0]["changed"], 0)
        for variant in ([a, b], [a, b, dust(2, 1, 2)], [b, a, b"x"]):
            with self.assertRaises(ValueError):
                report.water_delta(left, [[]] * 207 + [variant])
        for tick in (0, 161, 163, 310):
            with self.assertRaises(ValueError):
                report.water_delta([[]] * tick + [[a]], [[]] * tick + [[b]])

    def test_source_keeps_the_old_drawing_and_shared_flight(self):
        original = report.read(report.source("ferry82"))
        a, b, c = [report.read(report.source(k)) for k in GROUPS[2][1]]
        self.assertEqual(original["emitters"], a["emitters"])
        self.assertEqual(original["timeline"], a["timeline"])
        self.assertFalse(a.get("rides"))
        self.assertEqual(b["rides"][0], c["rides"][0])
        self.assertEqual({m["layer"] for m in b["rides"][0]["members"]}, {"fly", "wing_a", "wing_b"})
        for name, start in (("skiff83",183), ("dip83",184), ("pond83",171), ("fly83_c",207)):
            sample = report.read(report.source(name))
            water, = [x for x in sample["emitters"] if x["id"] == "water"]
            self.assertEqual(water["schedule"]["start_tick"], start)
            self.assertEqual(water["schedule"]["interval_ticks"], 3)


@unittest.skipUnless(os.environ.get("MCFX_SKIFF_STUDY"), "需要 0.83 的 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_SKIFF_STUDY"
    report = report
    groups_plan = GROUPS
    budgets = BUDGETS

    def test_residual_window_has_no_new_commands_and_stays_in_budget(self):
        for group in self.groups:
            duration = report.SERIES.length(group["name"])
            for item in group["ids"]:
                key = item["id"]
                self.assertEqual(item["packets"][duration:], [0] * 80, key)
                commands = report.scheduled_particles(self.root / group["name"], item)
                tail = fixed_dust_interval(commands, duration + 80)
                self.assertLessEqual(tail[2], BUDGETS[key][2], key)
                if key == "flap83":
                    self.assertEqual(fixed_dust_interval(commands, duration), (26, 33, 47, 33))
                    self.assertEqual(tail, (26, 33, 48, 78))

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

    def test_sealed_original_exact_shared_path_and_water_only_variation(self):
        baseline = self.data["baseline"]
        self.assertEqual(baseline, report.read(HERE.parent / report.SERIES.ledger)["baseline"])
        self.assertEqual(baseline["id"], "ferry82")
        self.assertEqual(baseline["equivalent"], ["fly83_a", "fly83_b"])
        self.assertEqual(baseline["layout"], list(GROUPS[2][1]))
        self.assertEqual(baseline["compared"], 9138)
        self.assertGreater(baseline["moved"], 0)
        self.assertGreater(baseline["recolored"], 0)
        rows = baseline["timeline"]
        self.assertEqual(len(rows), 320)
        for i, item in enumerate(rows):
            self.assertLessEqual(item["changed"], 14 if i in range(162,310,3) else 0)
        for k in ("moved","changed","recolored"):
            self.assertEqual(sum(row[k] for row in rows), baseline[k])
        for item in self.groups[2]["ids"]:
            self.assertEqual([r["total"] for r in rows] + [0]*80, item["packets"])
        for key, (_,_,limit) in BUDGETS.items():
            self.assertLessEqual(self.data["schedules"][key]["lifetime"]["upper"], limit)


@unittest.skipUnless(os.environ.get("MCFX_ADAPTIVE_STUDY"), "需要 0.82.1 的双环境档案")
class AdaptiveCapture(unittest.TestCase):
    def test_original_retained_and_holdout_kept_independent(self):
        import adaptive821 as adaptive
        folder = Path(os.environ["MCFX_ADAPTIVE_STUDY"])
        data, panels = adaptive.analyze(after=folder)
        self.assertEqual(data, report.read(adaptive.LEDGER))
        self.assertEqual(len(panels),48)
        self.assertEqual(data["holdout"],141)
        self.assertNotIn(141,data["corrected"])
        self.assertEqual(data["strategy"],"balanced")
        self.assertEqual(data["vanilla"]["packs"],data["shader"]["packs"])
        self.assertIsNone(data["recommended"])
        self.assertEqual(data["next_available"], data["stop"] is None)


if __name__ == "__main__":
    unittest.main()
