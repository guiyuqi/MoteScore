"""No game launch, external archives or writes to a project."""
from pathlib import Path
import sys
import unittest

import numpy as np
from scipy.spatial import cKDTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from examples import phase881 as p
from examples import stems89


class EventPhase(unittest.TestCase):
    def test_shots_are_a_union_and_each_slot_has_its_own_tick(self):
        _, plan = p.preflight()
        self.assertEqual(plan["ticks"], [1,225,228,231,234,240])
        self.assertEqual([(w["reference"],w["candidate"]) for w in plan["phase"]],
                         [(225,231), (228,234), (234,240)])
        self.assertEqual(plan["images"], 144)
        self.assertEqual(p.plan_retest(75, 75)["ticks"], [1,75,78,84])
        with self.assertRaises(ValueError):
            p.plan_retest(1,3)
        with self.assertRaises(ValueError):
            p.plan_retest(3,4,order=("A","B","A"))
        cut = p.plan_retest(50,52,(-51, 0, 1, 25),duration=70,cap=3)
        self.assertEqual(cut["ticks"], [1,50,52])
        self.assertEqual([r["reason"] for r in cut["omitted"]],["duration","cap","duration"])

    def test_delay_is_not_a_visual_regression(self):
        plan = dict(p.plan_retest(17, 24, (0,)), views=["front"])
        samples = {}
        for mode in p.MODES:
            for slot, vals in zip("ABC", ((.4,.9), (.39,.9), (0.,.4))):
                for tick,val in zip((17,24),vals):
                    samples[mode,"front",slot,tick] = dict(contrast=val,density=val)
        rows = p.paired_rows(plan, samples, dict(front=99))
        self.assertEqual(rows["clock"][-1]["vanilla"]["status"],"loss")
        self.assertEqual(rows["phase"][0]["vanilla"]["status"],"uncertain")
        del samples["shader","front","B",17]
        missing = p.paired_rows(plan,samples,dict(front=99))["phase"]
        self.assertEqual(p.summarize(missing)["missing"],1)
        self.assertEqual(p.summarize(missing)["loss"],0)
        self.assertEqual(p.summarize(missing)["measured"],0)

    def test_screen_gap_can_reach_either_endpoint(self):
        line = np.column_stack((np.arange(256)+45, np.full(256,100)))
        empty = p.gaps(line,cKDTree(np.empty((0,2))))
        self.assertEqual(empty["arc"], [0,255])
        self.assertEqual(empty["longestPx"],255)
        tail = p.gaps(line,cKDTree(line[:110]))
        self.assertEqual(tail["arc"][1],255)
        self.assertIsNone(p.gaps(line,cKDTree(line))["arc"])
        hidden = line + [1800,0]
        self.assertEqual(p.gaps(hidden,cKDTree(line))["sites"],0)
        self.assertIsNone(p.stem_summary([dict(p.gaps(hidden,cKDTree(line)), tick=0)])["gapRate"])

    def test_reference_shape_and_projection_are_independent_of_dot_count(self):
        doc=p.read(p.ROOT / "examples/puff88.mcfx.json")
        expected=p.stems(doc)
        self.assertEqual(list(expected),["stem","mid_stem","east_stem"])
        for key,offset in (("mid_stem",[2.85,.39,1.12]),("east_stem",[5.7,-.42,1.8])):
            np.testing.assert_allclose(expected[key][-1]-expected["stem"][-1],offset)
        doc["emitters"][0]["source"]["settings"]["count"]=6
        np.testing.assert_array_equal(p.stems(doc)["mid_stem"],expected["mid_stem"])
        with self.assertRaises(ValueError):
            p.centerline(dict(points=[[0,0,0],[0,0,0]]))

    def test_hotspot_requires_independent_support_and_respects_fade(self):
        rows=[dict(tick=93,view="detail",mode="vanilla",sites=255,arc=[100,130],longestPx=60)]
        self.assertEqual(p.hotspots(rows),[])
        rows.append(dict(rows[0],mode="shader",view="front",tick=282))
        self.assertEqual(p.hotspots(rows),[])
        rows[1]["tick"]=135
        peaks=p.hotspots(rows)
        self.assertEqual(peaks[0]["arc"],round(115/255,6))
        choices=p.choices(dict(count=4,protect=[.77]),peaks)
        self.assertTrue(choices and all(.77 in pins and len(pins)==2 for pins in choices))

    def test_no_visual_gain_can_spend_extra_particles_or_cross_lifetime(self):
        before=dict(peak=45,total=9138,upper=300,stress=363,mean=.3,longestPx=50.,steady=.24)
        life=dict(actual=316,limit=488)
        improved=dict(before,longestPx=47.)
        self.assertEqual(p.reject(before,improved,life),[])
        self.assertEqual(p.reject(before,before,life),["no_gain"])
        for value in (dict(peak=46), dict(total=9139), dict(stress=489), dict(upper=489),
                      dict(mean=.31), dict(steady=.25)):
            self.assertTrue(p.reject(before,dict(improved,**value),life))

    def test_do_not_average_away_a_single_instance_regression(self):
        layer = dict(mean=.3,longestPx=40.,steady=.3)
        ref = dict(peak=45,total=9138,upper=330,stress=368,byLayer=dict(a=layer,b=layer),**layer)
        candidate = dict(ref, mean=.27, protect=[.41], byLayer=dict(a=dict(layer, mean=.31), b=dict(layer, mean=.23)))
        self.assertEqual(p.reject(ref,candidate,dict(actual=316,limit=488)),["a.mean"])
        hints = p.instance_hints(ref,[candidate],488)
        self.assertEqual(hints["a"]["passing"],0)
        self.assertEqual(hints["b"]["best"]["mean"],[.41])
        self.assertEqual(p.instance_hints(ref,[candidate],340)["b"]["passing"],0)

    def test_repair_is_source_bound_and_does_not_change_count(self):
        raw=(p.ROOT/"examples/puff88.mcfx.json").read_bytes()
        change=dict(layer="stem",protect=[.456],sourceSha256=p.digest(raw))
        draft=p.apply_proposal(raw,change)
        self.assertTrue(draft["emitters"][0]["cadence"]["component_projection"])
        self.assertEqual(draft["emitters"][0]["source"]["settings"]["count"],10)
        for value in (dict(layer="mid_stem"),dict(sourceSha256=""),dict(protect=[1.001]),dict(protect=[.3,.3])):
            with self.assertRaises(ValueError):
                p.apply_proposal(raw,dict(change,**value))

    def test_checked_in_retest_is_paired_and_shared_drafts_preserve_budget(self):
        report = p.read(p.LEDGER)
        self.assertEqual(report["history"]["phase"]["missing"], 8)
        for kind, count in (("clock", 16), ("phase", 12)):
            self.assertEqual(p.summarize(report["rows"][kind]), report["summary"][kind])
            self.assertEqual(report["summary"][kind]["measured"], count)
        self.assertEqual(sum(v["targeted"]["frames"] for v in report["receipts"].values()), 144)
        self.assertEqual(report["serverClock"]["ticks"], 24*400)
        self.assertEqual(report["serverClock"]["packets"], 24*9138)
        self.assertEqual(report["serverClock"]["interruption"]["vanillaCompleted"], 0)
        shared = report["repair"]
        self.assertIsNone(shared["proposal"])
        self.assertEqual(shared["hotspots"], p.hotspots(report["contours"]))
        self.assertEqual(shared["instanceHints"], p.instance_hints(
            shared["reference"], shared["trials"], report["lifetime"]["limit"]))
        self.assertEqual(len(shared["trials"]), 29)
        for row in shared["trials"]:
            self.assertEqual((row["peak"],row["total"]), (45,9138))
            self.assertTrue(row["issues"])
            self.assertCountEqual(row["issues"], p.reject(shared["reference"], row, report["lifetime"]))
        local = report["local"]
        self.assertEqual(local["reference"], shared["reference"])
        self.assertEqual(len(local["trials"]), 3)
        self.assertIsNone(local["proposal"])
        for row in local["trials"]:
            self.assertEqual((row["peak"],row["total"]), (45,9138))
            self.assertLess(row["mean"], shared["reference"]["mean"])
            self.assertGreater(row["byLayer"]["stem"]["mean"], shared["reference"]["byLayer"]["stem"]["mean"])
            issues = p.reject(shared["reference"], row, report["lifetime"])
            self.assertCountEqual(row["issues"], issues+["source_changed"])

    def test_three_joint_candidates_edit_only_instance_pins(self):
        path = p.ROOT / "examples/puff88.mcfx.json"
        raw = path.read_bytes()
        original = p.read(path)
        group, = original["components"]
        repair = p.read(p.LEDGER)["repair"]
        patches = p.combinations(group, repair)
        self.assertEqual(len(patches), 3)
        self.assertEqual(patches[0]["pins"], dict(mid=[.101961,.47451], east=[.431372]))
        for patch in patches:
            diff = dict(patch, layer="stem", sourceSha256=p.digest(raw), component="flower")
            draft = p.apply_proposal(raw, diff)
            for instance in draft["components"][0]["instances"]:
                self.assertEqual(instance.pop("pins"), {"stem":patch["pins"][instance["id"]]})
            self.assertEqual(draft, original)
        for change in (dict(pins={}), dict(pins={"other":[.5]}), dict(protect=[.1]),
                       dict(pins={"mid":[.8,.5]}),
                       dict(pins={"east":[.4,.4]}), dict(component="other")):
            with self.assertRaises(ValueError):
                p.apply_proposal(raw, dict(diff, **change))

    def test_retimed_captures_require_an_exact_stage_partner(self):
        starts = dict(pf89_a=[0,0,0], pf89_b=[0,9,18], pf89_c=[0,12,24])
        self.assertEqual(stems89.matches(stems89.TICKS["rush"], 24), [(93,117)])
        self.assertEqual(stems89.matches([24,33,93,103,240,249], 9), [])
        for ticks, measured in ((stems89.TICKS["rush"],True), (stems89.MOMENTS["rush"],False)):
            frames = {(key,layer,view,t):dict(missing=100, sites=255, longestPx=30., arc=[5,10])
                      for key in starts for layer in stems89.LAYERS for view in p.VIEWS for t in ticks}
            data = stems89.summarize(frames, starts, ticks)
            self.assertEqual(data["clock"]["pf89_c"]["sites"], 12240)
            for item in data["phase"].values():
                self.assertEqual(item["measured"], measured)
                self.assertEqual("candidate" in item, measured)
                self.assertEqual("reference" in item, measured)
                for a,b in item["pairs"]:
                    self.assertEqual(b-a, item["shift"])

    def test_stem_ledger_uses_two_independent_measures_and_no_interpolation(self):
        data = p.read(stems89.LEDGER)
        self.assertEqual(data["steady"], list(p.STEADY))
        self.assertEqual(set(data["modes"]), set(p.MODES))
        for mode, evidence in data["modes"].items():
            self.assertEqual(evidence["receipt"]["runs"], 12)
            self.assertEqual(evidence["receipt"]["frames"], 12*len(evidence["shots"]))
            self.assertFalse(evidence["receipt"]["missing"])
            for kind in ("local","empty"):
                result = evidence[kind]
                for key, metrics in result["clock"].items():
                    layers = result["instances"][key]
                    self.assertEqual(metrics["sites"], 12240)
                    self.assertEqual(metrics["missing"], sum(r["missing"] for r in layers.values()))
                    self.assertEqual(metrics["longestPx"], max(r["longestPx"] for r in layers.values()))
                    self.assertEqual(metrics["gapRate"], round(metrics["missing"]/metrics["sites"],6))
                for pair in result["phase"].values():
                    self.assertEqual(pair["measured"], mode == "vanilla")
                    for a,b in pair["pairs"]:
                        self.assertEqual(b-a, pair["shift"])
                        self.assertTrue({a,b} <= set(evidence["shots"]))


if __name__ == "__main__":
    unittest.main()
