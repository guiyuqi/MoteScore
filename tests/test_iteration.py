"""Stop conditions for the local, read-only retouch / Observer feedback loop."""
import json
import sys
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import observer_iteration as it
import observer_optimize as bridge


def fixture(renderer="vanilla"):
    p = dict(input_sha256=["old", "new"], plan_sha256=renderer, views=["front", "side"], ticks=[4, 9],
             renderer=renderer, revision="v1", id="art", emitters=["line"], policy={"limit": 45},
             packets=[12] * 10, inspection={"holdout": 9},
             adjustment=dict(style="pool", guard="vanilla", background="ink", tolerance=0.02,
                             span=8, delta={"value": 0.02}, round=1))
    r = dict(renderer=renderer, revision="v1", input_sha256=p["input_sha256"],
             plan_sha256=renderer, evidence="observer_grade_exact", profile=renderer,
             unmeasured=0, summary={"contrast": 3}, frames=[dict(tick=t, view="front", pixels=32)
                                                         for t in (4, 9)],
             drops=[dict(tick=t, metric="density", view="front", delta=-0.05, spread=0.01)
                    for t in (4, 9)])
    return p, r


class Cycle(unittest.TestCase):
    def test_holdout_cannot_train_and_the_strictest_budget_survives(self):
        a, x = fixture()
        b, y = fixture("complementary")
        result, (query, cycle) = it.next_trial([a, b], [x, y], dict(max_rounds=2, seconds=90), 10)
        self.assertEqual(query["repair"]["ticks"], [4])
        self.assertEqual(len(result["holdout_losses"]), 2)
        self.assertAlmostEqual(result["training_loss"], .08)
        self.assertIsNone(result["recommended"])
        for p, r in ((a, x), (b, y)):
            p.update(cycle=cycle, adjustment=dict(p["adjustment"], round=2))
            r["input_sha256"] = p["input_sha256"] = ["old", "next"]
        for now, expected in [(10, "round_limit"), (9, "time_limit"), (100, "time_limit")]:
            status, follow = it.next_trial([a, b], [x, y], dict(max_rounds=4, seconds=120), now)
            self.assertEqual(status["stop"], expected)
            self.assertIsNone(follow)
        with self.assertRaisesRegex(ValueError, "渲染组合"):
            it.next_trial([a], [x], {}, 11)
        y["frames"][0]["pixels"] = 31
        status, _ = it.next_trial([a, b], [x, y], {}, 11)
        self.assertEqual(status["stop"], "coverage_lost")

    def test_obsolete_mismatch_and_wrong_receipts(self):
        a, x = fixture()
        b, y = fixture("complementary")
        for bad in [dict(y, obsolete=True), dict(y, evidence="observer_exact"),
                    dict(y, revision="other"), dict(y, input_sha256=["old", "altered"])]:
            with self.assertRaises(ValueError):
                it.next_trial([a, b], [x, bad], {}, 11)
        for bad in [dict(b, ticks=[3, 9]), dict(b, policy={}), a, dict(b, adjustment={})]:
            with self.assertRaises(ValueError):
                it.next_trial([a, bad], [x, y], {}, 11)
        for bad in [dict(max_rounds=True), dict(seconds=0), dict(max_rounds=5)]:
            with self.assertRaises(ValueError):
                it.next_trial([a], [x], bad, 10)

    def test_no_evidence_no_correction_and_no_improvement_are_terminal(self):
        a, x = fixture()
        for r, expected in [(dict(x, summary=None), "no_support"), (dict(x, drops=[]), "manual_review"),
                            (dict(x, drops=x["drops"][1:]), "holdout_loss")]:
            status, more = it.next_trial([a], [r], {}, 10)
            self.assertEqual(status["stop"], expected)
            self.assertIsNone(more)
        _, (_, cycle) = it.next_trial([a], [x], {}, 10)
        a.update(cycle=cycle, adjustment=dict(a["adjustment"], round=2))
        with self.assertRaisesRegex(ValueError, "候选重复"):
            it.next_trial([a], [x], {}, 11)
        x["input_sha256"] = a["input_sha256"] = ["old", "new2"]
        self.assertEqual(it.next_trial([a], [x], {}, 11)[0]["stop"], "no_progress")

    def test_rebuilds_consent_and_checks_deadline_at_enqueue(self):
        p, r = fixture()
        _, (_, cycle) = it.next_trial([p], [r], {}, 10)
        client = bridge.Bridge(None, SimpleNamespace(allow_capture=True, project="art", compiler="test"))
        with patch.object(time, "time", return_value=11):
            plan = it.attach(dict(p), cycle, bridge.encode)
            other = it.attach(dict(p), dict(cycle, seconds=33), bridge.encode)
        self.assertNotEqual(plan["plan_sha256"], other["plan_sha256"])
        request = dict(proposal="changed")
        client.last = plan["plan_sha256"], request, cycle
        consent = dict(approve=True, plan_sha256=client.last[0])
        with patch.object(client, "call", side_effect=lambda *_: json.loads(json.dumps(p))), \
                patch.object(bridge, "enqueue", return_value={}) as queue:
            with self.assertRaisesRegex(ValueError, "时间已到"):
                client.local("observer_enqueue", consent)
            queue.assert_not_called()
            with patch.object(time, "time", return_value=12):
                with self.assertRaises(ValueError):
                    client.local("observer_enqueue", dict(consent, plan_sha256=p["plan_sha256"]))
                client.local("observer_enqueue", consent)
            queue.assert_called_once_with("art", "test", plan)
            self.assertIsNone(client.last)


if __name__ == "__main__":
    unittest.main()
