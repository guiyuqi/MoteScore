"""Studio-to-Observer contract for the 0.79 appearance editions."""
from copy import deepcopy
import json
import os
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "examples"))
import frost79_report as report
from test_snow78 import ScreenArchiveChecks, VIEWS

GROUPS = [("leap", ("frost79", "petal79")),
          ("practice", ("pin79", "touch79", "tint79")),
          ("rush", ("lu79_a", "lu79_b", "lu79_c"))]
BUDGETS = dict(frost79=(45, 9138, 488), petal79=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_an_empty_tick_inside_playback_is_not_the_same_as_an_empty_tail(self):
        raw = dict(fences=[dict(tick=i, packets=p) for i, p in enumerate((0, 2, 0, 1, 0, 0, 0))],
                   samples=[dict(tick=i, alive=n, pending=0) for i, n in enumerate((0, 0, 0, 1, 0, 0, 0))])
        self.assertEqual([report.delivery_context(raw, t)["phase"] for t in range(6)],
                         ["首发前", "发射期", "发射期", "发射期", "余辉或排队", "消散后"])
        raw["samples"][5]["pending"] = 1
        self.assertEqual(report.delivery_context(raw, 6)["phase"], "余辉或排队")
        raw["samples"][4]["tick"] = 2
        with self.assertRaises(ValueError):
            report.delivery_context(raw, 1)

    def test_live_samples_follow_fences_not_list_positions(self):
        raw = dict(fences=[dict(tick=i, packets=int(i == 3)) for i in range(7)],
                   samples=[dict(tick=t, alive=n, pending=0) for t, n in
                            [(-1, 0), (0, 0), (0, 0), (2, 0), (3, 4), (3, 1), (5, 0)]])
        self.assertEqual(report.delivery_context(raw, 1)["sample_tick"], 2)
        current = report.delivery_context(raw, 3)
        self.assertEqual((current["previous_tick"], current["alive"], current["samples"]), (2, 4, 2))
        self.assertEqual(report.delivery_context(raw, 4)["phase"], "余辉或排队")
        self.assertEqual(report.delivery_context(raw, 6), dict(phase="缺少前后采样"))
        raw["fences"][2]["tick"] = 1
        with self.assertRaises(ValueError):
            report.delivery_context(raw, 1)

    def test_same_cost_does_not_hide_missing_reordered_or_recolored_points(self):
        x = b"particle minecraft:dust{color:[1,1,1],scale:1.25} ~ ~ ~ 0 0 0 0 1 normal"
        y = x.replace(b"~ ~ ~", b"~1 ~ ~")
        a = [[x, y, x], [], [x]]
        b = deepcopy(a)
        b[0][1] = b[0][1].replace(b"1.25", b"0.94")
        self.assertEqual(report.compare_layout(a, b),
                         dict(compared=4, unpaired=0, resized=1, first=None, different=0))
        for change in ([[y,x,x],[],[x]], [[x,y],[x],[x]], [[x,y,x],[],[x.replace(b"1,1",b"0,1")]]):
            self.assertIsNotNone(report.compare_layout(a, change)["first"])
        with self.assertRaises(ValueError):
            report.compare_layout(a, a[:-1])
        with self.assertRaises(ValueError):
            report.compare_layout([[x]], [[b"particle minecraft:flame"]])

    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.FROST, GROUPS)
        for mode, total in (("vanilla",924),("complementary",192)):
            jobs = report.profile_plan(mode)["jobs"]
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

    def test_three_controls_differ_only_in_appearance(self):
        old=report.read(report.source("snow78"))
        for idx,key in enumerate(GROUPS[2][1]):
            doc=report.read(report.source(key))
            for k in ("label","id"):
                self.assertNotEqual(doc[k],old[k])
                doc[k]=old[k]
            for l in doc["emitters"]:
                if idx:
                    ink=l.pop("refine")
                    self.assertEqual(ink["locked"],idx==2)
                    self.assertAlmostEqual(ink["base"]["size"],0.74/0.78)
            self.assertEqual(doc,old)


@unittest.skipUnless(os.environ.get("MCFX_FROST_STUDY"), "需要 0.79 的 Observer 原始存档")
class Captures(ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_FROST_STUDY"
    report = report
    groups_plan = GROUPS
    budgets = BUDGETS

    def test_serialized_layout_and_upper_reserve(self):
        context = report.SERIES.alert_context(self.root)
        evidence = report.SERIES.live_evidence(self.root, self.data)
        self.assertEqual(self.data["livePeaks"], evidence["livePeaks"])
        self.assertEqual(report.read(HERE.parent / report.SERIES.ledger)["livePeaks"], evidence["livePeaks"])
        for row, live in zip(self.data["runs"], evidence["livePeaks"], strict=True):
            for key in ("id", "series", "trial", "view"):
                self.assertEqual(row[key], live[key])
            self.assertEqual(live["limit"], BUDGETS[row["id"]][2])
            self.assertGreater(live["peak"], 0)
        self.assertEqual(self.data["alertContext"], context)
        self.assertEqual(len(context), sum(len(r["stalls"]) + len(r["longFrames"]) for r in self.data["runs"]))
        self.assertEqual(report.read(HERE.parent / report.SERIES.ledger)["alertContext"], context)
        data=self.data["baseline"]
        self.assertEqual(data["layout"],["lu79_a","lu79_c"])
        self.assertEqual(data["free"]["first"],38)
        self.assertEqual(data["free"]["unpaired"],126)
        self.assertEqual(data["locked"]["compared"],9138)
        self.assertEqual(data["locked"]["resized"],9136)
        self.assertIsNone(data["locked"]["first"])
        frames = data["timeline"]
        self.assertEqual(len(frames), 320)
        self.assertEqual(sum(row["total"] for row in frames), 9138)
        self.assertEqual(sum(row["resized"] for row in frames), 9136)
        self.assertEqual(sum(row["retained"] for row in frames), 9138 - 4710)
        self.assertEqual(sum(row["inserted"] for row in frames), 4710)
        self.assertEqual(sum(row["total"] != row["retained"] or row["inserted"] > 0
                             for row in frames), 241)
        self.assertTrue(all(0 <= row["retained"] <= row["total"] <= 45 and
                            row["retained"] + row["inserted"] <= 45 for row in frames))
        for key, cost in BUDGETS.items():
            upper=self.data["schedules"][key]["lifetime"]["upper"]
            self.assertEqual(upper > cost[2],key=="lu79_a")
            d=json.loads(report.source(key).read_bytes())
            self.assertEqual(d["minecraft_version"],"1.21.8")


if __name__=="__main__":
    unittest.main()
