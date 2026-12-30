"""Directional light, palette fidelity and sealed vanilla / shader captures."""
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import lamp81_report as report
import lamp81_grade as grade
from test_snow78 import ScreenArchiveChecks, VIEWS
from test_autumn80 import ColourReceipts


GROUPS = [("leap", ("lamp81", "wick81")),
          ("practice", ("pool81", "hues81", "gaze81")),
          ("rush", ("qiu81_a", "qiu81_b", "qiu81_c"))]
BUDGETS = dict(lamp81=(45, 9138, 488), wick81=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.LAMP, GROUPS)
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


    def test_same_emissions_spatial_grade_does_not_rewrite_strokes(self):
        old = report.read(report.source("maple80"))
        a, b, c = [report.read(report.source(k)) for k in GROUPS[2][1]]
        for doc in [a,b,c]:
            for k in ("id","label"):
                doc[k] = old[k]
            self.assertEqual(doc["emitters"],old["emitters"])
        self.assertEqual(a,old)
        self.assertNotEqual(a,b)
        pool=c["color_score"].pop("lighting")["layers"][0]
        self.assertEqual(pool["follow"]["layer"],"wood")
        self.assertEqual(c,old)
        self.assertTrue({134,167,195}.issubset(report.MOMENTS["rush"]))


@unittest.skipUnless(os.environ.get("MCFX_LAMP_STUDY"), "需要 0.81 的 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_LAMP_STUDY"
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
            # No shared edits yet. B first recolours a particle at tick 75.
            self.assertEqual(shots["57"], {"pixels": 0})
            for area in shots.values():
                if area["pixels"] < 32:
                    self.assertEqual(set(area), {"pixels"})
                    continue
                usable += 1
                for mode in ("vanilla", "shader"):
                    self.assertEqual(set(area[mode]), set(GROUPS[2][1]))
                    for probe in area[mode].values():
                        self.assertTrue(0 <= probe["visible"] <= area["pixels"])
                        self.assertGreaterEqual(probe["contrast"], 0)
        self.assertGreater(usable, 0)

    def test_guarded_local_light_measurements_are_bound_to_both_sources(self):
        study = grade.analyze(self.root / "grade")
        self.assertEqual(study, report.read(grade.LEDGER))
        self.assertEqual(study["evaluation"]["query"], grade.QUERY)
        self.assertEqual((study["compared"], study["recolored"], study["first"]), (9138, 1328, 54))
        self.assertEqual(study["automatic"]["ticks"], [169, 171, 173])
        self.assertEqual(len(study["evaluation"]["conditions"]), 64)
        self.assertEqual(study["evaluation"]["tolerance"], .01)
        self.assertNotEqual(study["original"], study["candidate"])
        self.assertNotEqual(study["vanilla"]["plan_sha256"], study["shader"]["plan_sha256"])
        self.assertEqual((self.root / "gallery/grade/index.html").read_text(encoding="utf-8"),
                         grade.page(study))
        for key in ("vanilla", "shader"):
            record = study[key]
            self.assertEqual(record["count"] + record["unmeasured"], 24)
            self.assertEqual({(x["view"], x["tick"]) for x in record["frames"]},
                             {(v, t) for v in VIEWS for t in grade.SHOTS})
            self.assertEqual(record["guidance"], "review_loss" if record["drops"] else "review_local")

    def test_sealed_original_and_two_actual_colour_diffs(self):
        baseline=self.data["baseline"]
        self.assertEqual(baseline["id"], "maple80")
        self.assertEqual(baseline["equivalent"], ["qiu81_a"])
        self.assertEqual(baseline["layout"], list(GROUPS[2][1]))
        self.assertEqual((baseline["broad"]["recolored"],baseline["broad"]["first"]),(2140,75))
        self.assertEqual(baseline["compared"],9138)
        self.assertGreater(baseline["recolored"],0)
        self.assertLess(baseline["recolored"],2140)
        for change in (baseline, baseline["broad"]):
            rows=change["timeline"]
            self.assertEqual(sum(t["recolored"] for t in rows),change["recolored"])
            for item in self.groups[2]["ids"]:
                self.assertEqual([t["total"] for t in rows]+[0]*80,item["packets"])
        for key,(_,_,limit) in BUDGETS.items():
            self.assertLessEqual(self.data["schedules"][key]["lifetime"]["upper"],limit)


if __name__ == "__main__":
    unittest.main()
