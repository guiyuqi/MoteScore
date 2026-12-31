"""Offline 0.82.1 regressions. Never edit an archive or launch a game."""
import copy
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import observer_iteration as it


def pair():
    plans, results = [], []
    for renderer in ("vanilla","complementary"):
        plan = dict(id="pond", views=["front","top","side"], ticks=[3,5,7,9], renderer=renderer,
                    revision="old", plan_sha256=renderer, input_sha256=["old","new"],
                    inspection=dict(holdout=7, holdout_ticks=[7,9], holdout_views=["side"]),
                    adjustment=dict(style="pool", guard="vanilla", background="ink", tolerance=.01,
                                    span=8, delta={"lightness":.08}, round=1))
        frames = [dict(tick=t, view=view, pixels=80) for t in plan["ticks"] for view in plan["views"]]
        drops = [dict(tick=t, view=v, metric="density", delta=-d, spread=.01)
                 for t,v,d in [(7,"front",.8),(9,"top",.7),(5,"side",.6),
                               (3,"top",.04 if renderer=="vanilla" else .05)]]
        report = dict(evidence="observer_grade_exact", renderer=renderer, revision="old",
                      input_sha256=["old","new"], plan_sha256=renderer, frames=frames, drops=drops,
                      unmeasured=0, profile=renderer, summary={"count":len(frames)})
        plans.append(plan)
        results.append(report)
    return plans, results


class Adaptive(unittest.TestCase):
    def test_held_cameras_and_ticks_cannot_train(self):
        plans, results = pair()
        prior = copy.deepcopy((plans,results))
        status, (req, cycle) = it.next_trial(plans, results, {"strategy":"balanced"}, 10)
        self.assertEqual(req["repair"]["ticks"], [3])
        self.assertEqual(len(status["holdout_losses"]), 6)
        self.assertAlmostEqual(status["training_loss"], .01)
        self.assertEqual(status["holdout_ticks"], [7,9])
        self.assertEqual(cycle["holdout_views"], ["side"])
        self.assertEqual(status["by_renderer"]["vanilla"]["training"]["supported"], 4)
        self.assertAlmostEqual(status["by_renderer"]["vanilla"]["training"]["loss"], .03)
        self.assertEqual((plans,results), prior)
        self.assertFalse(status["project_written"])
        self.assertIsNone(status["recommended"])

    def test_conflict_holdout_stop_and_strategy_carry(self):
        plans, results = pair()
        _, (_,cycle) = it.next_trial(plans, results, {"strategy":"balanced"}, 10)
        for p,r in zip(plans,results,strict=True):
            p.update(cycle=cycle, grading_strategy="balanced", adjustment=dict(p["adjustment"],round=2))
            p["input_sha256"] = r["input_sha256"] = ["old","next"]
        with self.assertRaisesRegex(ValueError,"策略"):
            it.next_trial(plans,results,dict(strategy="vanilla"),12)
        results[0]["drops"][-1]["delta"]=-.045
        results[1]["drops"][-1]["delta"]=-.025
        self.assertEqual(it.next_trial(plans,results,{},12)[0]["stop"],"renderer_regression")
        results[0]["drops"][0]["delta"]=-.9
        self.assertEqual(it.next_trial(plans,results,{},12)[0]["stop"],"holdout_regression")

    def test_absence_is_not_zero_and_invalid_reservations_fail(self):
        plans, results = pair()
        status, follow = it.next_trial(plans[:1],results[:1],dict(strategy="balanced"),1)
        self.assertEqual(status["stop"],"renderer_missing")
        self.assertNotIn("complementary",status["by_renderer"])
        self.assertIsNone(follow)
        for row in results[1]["frames"]:
            if row["tick"] in [7,9] or row["view"]=="side":
                row["pixels"]=0
        results[1]["drops"] = [results[1]["drops"][-1]]
        status, follow = it.next_trial(plans,results,dict(strategy="balanced"),1)
        self.assertEqual(status["stop"],"no_holdout_support")
        self.assertIsNone(status["by_renderer"]["complementary"]["holdout"]["loss"])
        self.assertIsNone(follow)
        for field, v in (("holdout_ticks",[3,5,7,9]),("holdout_ticks",[7,7]),
                         ("holdout_views",["left"]),("holdout_ticks",[7,81])):
            p = dict(plans[0], inspection=dict(plans[0]["inspection"], **{field:v}))
            with self.assertRaisesRegex(ValueError,"抽检"):
                it.next_trial([p],results[:1],dict(strategy="vanilla"),1)

    def test_policies_have_distinct_decisions_and_reject_unknown_values(self):
        p,r = pair()
        r[1]["drops"][-1].update(metric="contrast", tick=5, delta=-.06)
        choices = {}
        for s in it.STRATEGIES:
            status,(request,_) = it.next_trial(p,r,{"strategy":s},2)
            self.assertEqual(request["strategy"],s)
            self.assertEqual(request["repair"]["ticks"],[3] if s=="vanilla" else [3,5])
            choices[s] = status["training_loss"]
        self.assertGreater(choices["atmosphere"],choices["contour"])
        with self.assertRaisesRegex(ValueError,"策略"):
            it.next_trial(p,r,dict(strategy="fake"),2)

    @unittest.skipUnless((ROOT/"dist/studies/ferry82/grade/vanilla-result.json").is_file(),
                         "需 0.82 两份本地复测数据")
    def test_replay_matched_ferry82_receipts(self):
        base = ROOT/"dist/studies/ferry82/grade"
        plans,rows = ([it.read(base / f"{env}-{field}.json") for env in ("vanilla","complementary")]
                      for field in ("plan","result"))
        ledger = it.read(ROOT/"docs/grading-0820.json")
        for key,row in zip(("vanilla","shader"),rows,strict=True):
            record = ledger[key]
            self.assertTrue(all(row[k]==record[k] for k in ("frames","drops","plan_sha256","profile")))
        status,(request,cycle) = it.next_trial(plans,rows,dict(strategy="balanced"),20)
        self.assertEqual(request["repair"]["ticks"],[163,169,187,275])
        self.assertEqual(cycle["holdout_ticks"],[141])
        self.assertAlmostEqual(status["by_renderer"]["vanilla"]["training"]["loss"],.006147565)
        self.assertAlmostEqual(status["by_renderer"]["complementary"]["training"]["loss"],.03323519)
        self.assertIsNone(status["recommended"])


if __name__ == "__main__":
    unittest.main()
