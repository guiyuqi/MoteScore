"""Mixed emitter light, paired colour support and independent vanilla / shader captures."""
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import ferry82_report as report
from test_snow78 import ScreenArchiveChecks, VIEWS
from test_autumn80 import ColourReceipts


GROUPS = [("leap", ("ferry82", "mote82")),
          ("practice", ("glow82", "warm82", "touch82")),
          ("rush", ("den82_a", "den82_b", "den82_c"))]
BUDGETS = dict(ferry82=(45, 9138, 488), mote82=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.FERRY, GROUPS)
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


    def test_loupe_cannot_land_between_distant_branches(self):
        import numpy as np
        from temporal_pixels import WIDTH, HEIGHT
        area = np.array([j * WIDTH + i for j in range(60,64) for i in range(20,28)] +
                        [j * WIDTH + i for j in range(60,64) for i in range(900,904)])
        self.assertIsNone(report.focus_pixel(area[:31]))
        x, y = report.focus_pixel(area)
        self.assertIn(int(x*WIDTH), range(20,28))
        self.assertIn(int(y*HEIGHT)*WIDTH + int(x*WIDTH), area)

    def test_normalized_frame_report_with_or_without_optional_grades(self):
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as temp:
            gallery = Path(temp) / "gallery"
            gallery.mkdir()
            (gallery / "report.json").write_text('{"title":"</script>"}')
            for enabled in (False, True):
                if enabled:
                    (gallery / "grade").mkdir()
                    (gallery / "grade/index.html").write_text("grade")
                report.common.page(gallery.parent, report.SERIES)
                html = (gallery / "index.html").read_text(encoding="utf-8")
                self.assertNotIn('{"title":"</script>"}', html)
                self.assertEqual('href="grade/index.html"' in html, enabled)

    def test_shared_drawing_and_mixed_targets(self):
        original = report.read(report.source("lamp81"))
        a, b, c = [report.read(report.source(k)) for k in GROUPS[2][1]]
        for item in (a,b,c):
            self.assertEqual(item["emitters"], original["emitters"])
            self.assertEqual(item["timeline"], original["timeline"])
        self.assertEqual(a["color_score"], original["color_score"])
        self.assertNotEqual(a["color_score"], b["color_score"])
        self.assertNotEqual(b["color_score"], c["color_score"])
        for name in GROUPS[0][1] + GROUPS[1][1]:
            doc = report.read(report.source(name))
            rows = {row["id"]: row for row in doc["emitters"]}
            self.assertIn("ink_stroke", {e["source"].get("kind") for e in rows.values()})
            self.assertNotEqual("ink_stroke", rows["fly"]["source"].get("kind"))
            self.assertTrue(doc["color_score"]["lighting"]["unified"])


@unittest.skipUnless(os.environ.get("MCFX_FERRY_STUDY"), "需要 0.82 的 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_FERRY_STUDY"
    report = report
    groups_plan = GROUPS
    budgets = BUDGETS

    def test_three_editions_use_one_projected_support_in_both_renderers(self):
        samples = report.common_branch(self.root, self.groups[2])
        self.assertEqual(self.data["branchColors"], samples)
        self.assertEqual(report.read(HERE.parent / report.SERIES.ledger)["branchColors"], samples)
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

    def test_sealed_original_and_two_actual_colour_diffs(self):
        baseline=self.data["baseline"]
        self.assertEqual(baseline["id"], "lamp81")
        self.assertEqual(baseline["equivalent"], ["den82_a"])
        self.assertEqual(baseline["layout"], list(GROUPS[2][1]))
        self.assertGreater(baseline["broad"]["recolored"], 0)
        self.assertEqual(baseline["compared"],9138)
        self.assertGreater(baseline["recolored"],0)
        self.assertLessEqual(baseline["recolored"], baseline["compared"])
        for change in (baseline, baseline["broad"]):
            rows=change["timeline"]
            self.assertEqual(sum(t["recolored"] for t in rows),change["recolored"])
            for item in self.groups[2]["ids"]:
                self.assertEqual([t["total"] for t in rows]+[0]*80,item["packets"])
        for key,(_,_,limit) in BUDGETS.items():
            self.assertLessEqual(self.data["schedules"][key]["lifetime"]["upper"],limit)


if __name__ == "__main__":
    unittest.main()
