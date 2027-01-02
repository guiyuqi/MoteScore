"""Exercise event authoring, trail optimization and local A/B/A feedback over stdio."""
import copy
import json
import os
import unittest

import mcp_ride as ride


@unittest.skipUnless(os.getenv("MCFX_TEST_CLI"), "set MCFX_TEST_CLI")
class Motion(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp

    def install(self, name):
        path = self.fx.with_name(name + ".mcfx.json")
        path.write_bytes((ride.ROOT / 'examples' / path.name).read_bytes())
        return path

    def test_motion_event_author_preview_plan_receipt_save_and_undo(self):
        path = self.install("yz93_b")
        initial = path.read_bytes()
        rule = json.loads((ride.ROOT / 'examples/yz93_c.mcfx.json').read_bytes())["components"][0]["wakes"][0]
        query = dict(id="yz93_b", wake="swift", ticks=[119, 120, 121, 127])
        with self.session() as c:
            old = c.call("ride_read", **query)
            self.assertEqual(old["wake"]["hits"], [])
            for invalid in ({}, {"id": "glaze"}, {"kind": "plane"}):
                with self.assertRaises(ValueError):
                    c.call("ride_edit", **query, edits=[dict(op="wake_rule", id="swift", rule=invalid)])
            draft = c.call("ride_edit", **query, edits=[dict(op="wake_rule", id="swift", rule=rule)])
            self.assertTrue(draft["eligible"], draft["blocked"])
            solved = draft["review"]["wake"]
            self.assertEqual([h["tick"] for h in solved["hits"]], [120])
            self.assertTrue(0 < solved["emitted"] <= solved["requested"])
            self.assertTrue(all(f["tick"] in query["ticks"] for f in solved["frames"]))
            spec = dict(proposal=draft["proposal"], wake="swift", views=["side", "front"], shot_budget=5)
            with self.assertRaises(ValueError):
                c.call("ride_retest", **spec)
            preview = c.call("ride_preview", proposal=spec["proposal"], tick=120, include_document=True)
            self.assertEqual(preview["ride_review"]["review"]["wake"], solved)
            plan = c.call("ride_retest", **spec)
            self.assertEqual(plan["format"], "mcfx-motion-plan-v1")
            self.assertEqual(plan["ticks"], sorted({r["tick"] for r in plan["ranked"]}))
            self.assertIn(120, plan["ticks"])
            self.assertLessEqual(len(plan["ticks"]), 5)
            self.assertNotIn("texts", plan)
            shader = c.call("ride_retest", **spec, renderer="complementary", include_inputs=True)
            self.assertEqual(shader["ticks"], plan["ticks"])
            self.assertEqual(json.loads(shader["texts"][1]), preview["document"])
            self.assertNotEqual(shader["plan_sha256"], plan["plan_sha256"])
            receipt = {k: plan[k] for k in ("renderer", "plan_sha256", "input_sha256")}
            receipt.update(format="mcfx-motion-observations-v1", rows=[
                dict(view=v, tick=t, shots=[dict(source=s, visible=70, ambiguous=10+j%2, image=str(j)*64)
                                          for j, s in enumerate(plan["schedule"])])
                for v in plan["views"] for t in plan["ticks"]])
            answer = c.call("ride_retest", **spec, measurements=receipt)
            self.assertEqual(answer["measured"]["regressions"], len(receipt["rows"]))
            # Synthetic A/B/A with a brighter halo in B. A fraction alone
            # would reward a higher absolute number of ambiguous pixels.
            mixed = copy.deepcopy(receipt)
            for shot, (visible, ambiguous) in zip(mixed["rows"][0]["shots"],
                                                  [(639, 416), (759, 443), (640, 418)], strict=True):
                shot.update(visible=visible, ambiguous=ambiguous)
            row = c.call("ride_retest", **spec, measurements=mixed)["measured"]["rows"][0]
            self.assertEqual(row["status"], "more_overlap_pixels")
            self.assertEqual(row["ambiguous"], [416, 443, 418])
            self.assertLess(row["delta"], 0)
            self.assertTrue(row["needs_review"])
            empty = copy.deepcopy(receipt)
            for j in range(3):
                empty["rows"][0]["shots"][j].update(visible=0, ambiguous=0)
            empty["rows"][1]["shots"][1].update(visible=0, ambiguous=0)
            result = c.call("ride_retest", **spec, measurements=empty)["measured"]
            self.assertEqual(result["rows"][0]["status"], "no_comparison")
            self.assertIsNone(result["rows"][0]["delta"])
            self.assertEqual(result["rows"][1]["status"], "candidate_missing")
            self.assertTrue(result["rows"][1]["regression"])
            for key, value in [("renderer", "complementary"), ("rows", receipt["rows"][:-1]),
                               ("input_sha256", ["wrong"]), ("plan_sha256", "outdated")]:
                with self.assertRaises(ValueError):
                    c.call("ride_retest", **spec, measurements=dict(receipt, **{key: value}))
            invalid = copy.deepcopy(receipt)
            invalid["rows"][0]["shots"][1]["source"] = "original"
            with self.assertRaises(ValueError):
                c.call("ride_retest", **spec, measurements=invalid)
            self.assertEqual(path.read_bytes(), initial)
            saved = c.call("ride_apply", proposal=spec["proposal"], revision=old["revision"], approve=True)
            self.assertEqual(json.loads(path.read_bytes()), preview["document"])
            cleared = c.call("ride_edit", **query, edits=[dict(op="remove_wake", id="swift", rule=rule["id"])])
            self.assertEqual(cleared["review"]["wake"]["hits"], [])
            c.call("ride_undo", undo=saved["undo"], revision=saved["revision"])
            self.assertEqual(path.read_bytes(), initial)

    def test_trail_solver_uses_full_history_and_plans_the_side_view(self):
        path = self.install("sy92_b")
        initial = path.read_bytes()
        q = dict(id="swift", member="wingmate", other="swift", view="side", tick=33, start=14, end=34, limit=0.5)
        with self.session() as c:
            old = c.call("ride_read", id="sy92_b", trail=q)
            self.assertNotIn("points", old["trail"]["focus"])
            self.assertEqual(old["trail"]["last"], 45)
            with self.assertRaises(ValueError):
                c.call("ride_optimize", id="sy92_b", trail=dict(q, limit=0), ticks=[320])
            solved = c.call("ride_optimize", id="sy92_b", trail=q)
            self.assertTrue(solved["eligible"], solved["blocked"])
            token = solved["proposal"]
            preview = c.call("ride_preview", proposal=token, tick=33, include_document=True)
            move = preview["document"]["components"][0]["nudges"][0]
            self.assertEqual(move["offset"], [0, 0, 0.5])
            spec = dict(proposal=token, trail=q, views=["side"], shot_budget=7)
            plan = c.call("ride_retest", **spec)
            self.assertIn(33, plan["ticks"])
            a, b = plan["diagnostics"]
            self.assertLess(b["trail"]["focus"]["total"], a["trail"]["focus"]["total"])
            self.assertTrue(1 <= len(plan["ticks"]) <= 7)
            for invalid in (dict(views=["top"]), dict(shot_budget=0), dict(wake="unknown")):
                with self.assertRaises(ValueError):
                    c.call("ride_retest", **dict(spec, **invalid))
            manual = c.call("ride_edit", id="sy92_b", trail=q, edits=[
                dict(op="nudge", id="swift", edit=move), dict(op="nudge", id="swift", edit=move),
                dict(op="remove_nudge", id="swift", slot=0)])
            self.assertEqual(manual["review"]["trail"]["focus"], b["trail"]["focus"])
            self.assertEqual(path.read_bytes(), initial)
