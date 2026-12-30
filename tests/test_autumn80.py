"""Studio-to-Observer contract for the 0.80 shared colour editions."""
from copy import deepcopy
import os
import numpy as np
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "examples"))
import autumn80_report as report
import autumn80_grade as grade
from test_snow78 import ScreenArchiveChecks, VIEWS

GROUPS = [("leap", ("maple80", "red80")),
          ("practice", ("link80", "vein80", "relay80")),
          ("rush", ("ju80_a", "ju80_b", "ju80_c"))]
BUDGETS = dict(maple80=(45, 9138, 488), red80=(12, 2022, 114),
               **dict.fromkeys(GROUPS[1][1], (12, 948, 54)),
               **dict.fromkeys(GROUPS[2][1], (45, 9138, 488)))


class Appearance(unittest.TestCase):
    def test_matching_camera_plan_and_shutter_for_all_eight_pure_vanilla_packs(self):
        self.assertEqual(report.CAPS, BUDGETS)
        self.assertEqual(report.AUTUMN, GROUPS)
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

    def test_only_serialized_rgb_may_change(self):
        a = b"particle minecraft:dust{color:[1,0.2,0],scale:1.2} ~0 ~1 ~2 0 0 0 0 1 force"
        b = a.replace(b"0.2",b"0.4")
        c = a.replace(b"~1",b"~2")
        stats = report.compare_color([[a,c],[],[a]], [[a,c],[],[b]])
        self.assertEqual((stats["compared"],stats["recolored"],stats["first"]), (3,1,2))
        for row in ([a], [b,b], [c,b], [a,c.replace(b"1.2",b"1")], [b,b"not dust"]):
            with self.assertRaises(ValueError):
                report.compare_color([[a,c]], [row])

    def test_no_swapping_omitted_stages_or_hidden_incidents(self):
        p = dict(raw="f"*64, id="maple80", view="side",trial=2,series="profile")
        r = dict(p, packets=9138, stalls=[dict(t=87)], longFrames=[])
        q = dict(events=1, stageTicks=400, receipts=1, runs=[dict(p, ticks=400,stageTicks=400,
                 packets=9138,incidents=[dict(kind="receive",t=87)])])
        report.audit(q,[r],[p])
        for key,value in (("view","front"),("id","red80"),("trial",1),("raw","e"*64),
                          ("stageTicks",0),("ticks",399),("packets",9137),
                          ("incidents",[dict(kind="frame",t=87)]),
                          ("incidents",[dict(kind="receive",t=88)])):
            bad = deepcopy(q)
            bad["runs"][0][key] = value
            with self.assertRaises(ValueError):
                report.audit(bad,[r],[p])
        for bad in (dict(q,events=0),dict(q,runs=[]),dict(q,stageTicks=399)):
            with self.assertRaises(ValueError):
                report.audit(bad,[r],[p])

    def test_colour_probe_is_local_counts_pixels_once_and_marks_missing(self):
        t=report.tones
        area=t.pixels([[113,212],[113,212],[4,4]])
        self.assertEqual(len(area[0]),len(t._DISC))
        frame=np.full((t.HEIGHT,t.WIDTH,3),32,dtype=np.uint8)
        self.assertEqual(t.sample(frame,area),dict(pixels=0))
        frame[210:216,110:116,:]=[255,225,30]
        frame[0,0]=[255,255,220]
        self.assertEqual(t.sample(frame,area)["warm"],36)
        self.assertEqual(t.sample(frame,area)["bright"],36)
        frame[210:216,110:116,:]=[32,65,255]
        self.assertEqual(t.sample(frame,area)["warm"],0)
        self.assertGreater(t.sample(frame,area)["contrast"],0.1)
        self.assertAlmostEqual(t.lab([[255,255,255]])[0,0],1.,places=6)

    def test_controls_do_not_credit_random_brightness_or_an_empty_region(self):
        def trial(a, b, c, pixels):
            return dict(pixels=pixels, **{k: dict(contrast=n, density=n)
                                         for k, n in zip("ABC", (a, b, c))})
        values = grade.summarize([trial(.1, .5, .2, 33), trial(.1, .32, .4, 32),
                                  trial(.6, .1, .6, 46), trial(.1, 1, .1, 31)])
        self.assertEqual(values["count"], 3)
        for key in ("contrast", "density"):
            self.assertEqual(values[key]["above"], 2)
            self.assertEqual(values[key]["aboveSpread"], 1)
            self.assertEqual(values[key]["belowSpread"], 1)
        with self.assertRaises(ValueError):
            grade.summarize([trial(.1, .8, .1, 0)])

    def test_standalone_controls(self):
        old = report.read(report.source("frost79"))
        a,b,c = [report.read(report.source(k)) for k in GROUPS[2][1]]
        for d in (a,b,c):
            self.assertEqual(d["minecraft_version"], "1.21.8")
            for field in ("id","label"):
                d[field] = old[field]
        self.assertEqual(old,a)
        self.assertEqual(b["emitters"], c["emitters"])
        for d in (b,c):
            for row in d["emitters"]:
                row.pop("refine")
            self.assertIn("petals",[x["id"] for x in d.pop("color_score")["assets"]])
        for row in old["emitters"]:
            row.pop("refine")
        self.assertEqual(old,b)
        self.assertEqual(old,c)


class ColourReceipts:
    def test_color_and_eight_stage_ledger(self):
        evidence = self.report.SERIES.live_evidence(self.root, self.data)
        ledger = self.report.read(HERE.parent / self.report.SERIES.ledger)
        for k, v in evidence.items():
            self.assertEqual(v,self.data[k])
            self.assertEqual(v,ledger[k])
        pairs=evidence["stillColor"]["samples"]
        self.assertEqual(sum(len(times) for views in pairs.values() for times in views.values()),192)
        for work in pairs.values():
            self.assertEqual(set(work),set(VIEWS))
            for view in work.values():
                self.assertEqual(len(view),6)
                for shot in view.values():
                    for mode in ("vanilla","shader"):
                        measurement=shot[mode]
                        self.assertLessEqual(measurement["pixels"],shot["area"])
                        for key in ("warm","bright"):
                            self.assertLessEqual(measurement.get(key,0),measurement["pixels"])
        events=evidence["anomaly"]
        self.assertEqual(events["events"],len(evidence["alertContext"]))
        self.assertEqual(events["stageTicks"],sum(
            ledger["liveTicksPerRun"][r["group"]] for r in ledger["runs"]))
        for r in events["runs"]:
            excluded={t["t"] for e in r["incidents"] for t in e["ticks"]}
            self.assertEqual(sum(v["count"] for v in r["stageReference"].values())+len(excluded),r["ticks"])
            for n,e in enumerate(r["incidents"]):
                for link in e.get("related",[]):
                    peer=r["incidents"][link["index"]-1]
                    self.assertTrue(any(other["index"]==n+1 for other in peer["related"]))
                    self.assertEqual(link["kind"],peer["kind"])
                    self.assertEqual(link["t"],peer["t"])
                    self.assertLessEqual(link["overlapMs"],min(e["ms"],peer["ms"])+.001)
                    if "swapMinMs" in link:
                        self.assertLessEqual(0,link["swapMinMs"])
                        self.assertLessEqual(link["swapMinMs"],link["swapMaxMs"])
                        self.assertLessEqual(link["swapMaxMs"],link["queueInFrameMs"]+.002)
            self.assertEqual(set(r["stagePeakMs"]),
                {"setup","functions","worlds","connections","players","gui","chunks","finish"})


@unittest.skipUnless(os.environ.get("MCFX_AUTUMN_STUDY"), "需要 0.80 的 Observer 原始存档")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_AUTUMN_STUDY"
    report = report
    groups_plan = GROUPS
    budgets = BUDGETS

    def test_shared_bark_rehearsal_contains_two_distinct_original_passes(self):
        study = grade.analyze(self.root / "grade")
        self.assertEqual(study, report.read(grade.LEDGER))
        self.assertEqual((study["recolored"], study["first"]), (2140, 75))
        self.assertEqual(study["packs"][::2], [self.data["groups"][0]["ids"][0]["sha"]] * 2)
        self.assertNotEqual(study["packs"][0], study["packs"][1])
        page = self.root / "gallery/grade/index.html"
        self.assertEqual(page.read_text(encoding="utf-8"), grade.page(study))
        for mode in ("vanilla", "shader"):
            self.assertEqual(len(study[mode]["frames"]), 24)
            for frame in study[mode]["frames"]:
                if frame["tick"] < study["first"]:
                    self.assertEqual(frame["pixels"], 0)
                for slot in "ABC":
                    file = f"{mode}-{frame['view']}-{frame['tick']}-{slot}.png"
                    self.assertEqual(grade.digest(page.parent / file), frame[f"{slot}Sha"])

    def test_shared_grade_changes_only_colours(self):
        data=self.data["baseline"]
        self.assertEqual(data["layout"],list(GROUPS[2][1]))
        self.assertEqual(data["equivalent"],list(GROUPS[2][1][:2]))
        self.assertEqual(data["first"],120)
        self.assertEqual((data["compared"],data["recolored"]),(9138,3830))
        self.assertEqual(sum(t["recolored"] for t in data["timeline"]),3830)
        self.assertEqual([t["total"] for t in data["timeline"]]+[0]*80,self.groups[2]["ids"][2]["packets"])
        for key,(_,_,limit) in BUDGETS.items():
            self.assertLessEqual(self.data["schedules"][key]["lifetime"]["upper"],limit)


if __name__=="__main__":
    unittest.main()
