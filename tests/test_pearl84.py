"""Motion sockets, repeated ripples, independent captures and packaging checks."""
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import pearl84_report as report
from test_snow78 import ScreenArchiveChecks, VIEWS, fixed_dust_interval
from test_autumn80 import ColourReceipts


GROUPS = [("leap", ("pearl84", "skip84")),
          ("practice", ("tip84", "three84", "heft84")),
          ("rush", ("win84_a", "win84_b", "win84_c"))]
BUDGETS = dict(pearl84=(45, 9138, 488), skip84=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.PEARL, GROUPS)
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
            for k in ("pearl84.mp4", "pearl84-shader.mp4", "waterResponse"):
                self.assertIn(k, page)

    def test_reorder_only_is_not_motion_or_recolor(self):
        a = [[], [b"green", b"blue", b"blue"]]
        b = [[], [b"blue", b"green", b"blue"]]
        self.assertIsNone(report.check_manual(a, b))
        _, rows = report.water_delta(a, b)
        self.assertEqual(rows[-1]["changed"], 0)
        b[-1].pop()
        with self.assertRaises(ValueError):
            report.check_manual(a, b)
        with self.assertRaises(ValueError):
            report.water_delta(a, b)
        prefix = [[]] * 123
        fixed, rows = report.water_delta(prefix+a, prefix+b)
        self.assertCountEqual(fixed[-1], b[-1])
        self.assertEqual(rows[-1], dict(added=0, removed=1, changed=1, total=3, candidate=2))

    def test_event_target_ordinals_remove_only_the_chosen_copy(self):
        import visibility831 as trial
        self.assertEqual(trial.background([[1,1,2]], [[1]]), [[1,2]])
        for ids in ([0,0], [-1], [3], [True]):
            with self.assertRaises(ValueError):
                trial.background([[1,1,2]], [ids])
        with self.assertRaises(ValueError):
            trial.background([[1,1,2]], [])

    def test_event_mask_preserves_counts_and_ignores_unchanged_neighbours(self):
        import visibility831 as trial
        left = b"particle minecraft:dust ~ ~1 ~ 0 0 0 0 1 normal"
        right = b"particle minecraft:dust ~2 ~1 ~ 0 0 0 0 1 normal"
        with self.assertRaises(ValueError):
            trial.partition([[left, left]], [[[left, right]]])
        layers, counts = trial.partition([[], [left]], [[[], [left, left]], [[], [left, right]]])
        self.assertEqual(counts, [1, 1])
        cam = dict(x=0, y=-55.4, z=8, yaw=-180, pitch=.501)
        areas = trial.regions(layers, {"front":cam}, [0, 1], contact=1)
        self.assertGreater(len(areas["front",1]), 0)
        self.assertLess(len(areas["front",1]), len(areas["front",0]))

    def test_lens_specific_regression_ignores_preimpact_control_and_missing_coverage(self):
        import visibility831 as trial
        def row(view, t, density, n=400):
            def sample(d):
                return dict(density=d, contrast=.5)
            return dict(view=view, tick=t, offset=t-207, pixels=n, A=sample(.25),
                        B=sample(density), C=sample(.26))
        result = trial.evaluate([row("front",201,0), row("side",207,.99), row("top",216,0,31),
                                 row("front",207,.2), row("detail",207,.25)])
        self.assertEqual(result["control"], 1)
        self.assertEqual(result["unmeasured"], 1)
        self.assertIsNone(result["by_view"]["top"])
        self.assertEqual(result["drops"], [dict(view="front", tick=207, metric="density", loss=.045)])
        self.assertEqual(result["summary"]["density"]["aboveSpread"], 1)


@unittest.skipUnless(os.environ.get("MCFX_PEARL_STUDY"), "需要 0.84 的 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_PEARL_STUDY"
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
        self.assertEqual(baseline["id"], "skiff83")
        self.assertEqual(baseline["equivalent"], ["win84_a", "win84_b"])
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


@unittest.skipUnless(os.environ.get("MCFX_VISIBILITY_STUDY"), "需要 0.83.1 的双环境档案")
class VisibilityCapture(unittest.TestCase):
    def test_recompute_with_identical_support_across_both_renderers(self):
        import visibility831 as trial
        data, _ = trial.analyze(root=Path(os.environ["MCFX_VISIBILITY_STUDY"]))
        self.assertEqual(data, report.read(trial.LEDGER))
        self.assertEqual(data["shots"], [201,207,210,216,225,237])
        self.assertIsNone(data["recommended"])
        self.assertEqual(data["vanilla"]["packs"], data["shader"]["packs"])
        self.assertEqual(data["vanilla"]["control"], 4)
        for a,b in zip(data["vanilla"]["frames"], data["shader"]["frames"], strict=True):
            self.assertEqual((a["view"],a["tick"],a["mask"]), (b["view"],b["tick"],b["mask"]))
            self.assertEqual(a["offset"],a["tick"]-207)
        self.assertEqual(data["water"][0], 490)


if __name__ == "__main__":
    unittest.main()
