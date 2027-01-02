"""Exercise the real, gated ride tools against temporary Studio projects."""
import json
import os
import unittest
import mcp_ride as ride
import test_mcp_timeline as clocks


@unittest.skipUnless(os.getenv("MCFX_TEST_CLI"), "set MCFX_TEST_CLI")
class Encounter(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp
    install = clocks.ComponentTime.install

    def test_screen_evidence_proposal_retest_and_undo(self):
        path = self.fx.with_name("gy91_a.mcfx.json")
        original = (ride.ROOT / "examples" / path.name).read_bytes()
        path.write_bytes(original)
        request = dict(id="goose", settings=dict(mode="auto", gap=0.45, limit=1.6, view="side"))
        ticks = [135, 147, 231]
        with self.session() as c:
            read = c.call("ride_read", id="gy91_a", ticks=ticks, encounter=request)["encounter"]
            self.assertEqual([r["tick"] for r in read["frames"]], ticks)
            self.assertEqual({v["view"] for v in read["views"]}, {"front","side","detail","top"})
            self.assertEqual(read["protected"], ["goose"])
            self.assertTrue(read["estimated"])
            self.assertGreater(read["frames"][0]["overlap"], 0.1)
            draft = c.call("ride_optimize", id="gy91_a", ticks=ticks, encounter=request)
            self.assertTrue(draft["eligible"], draft.get("blocked"))
            report = draft["visual"]
            self.assertEqual(report["before"]["frames"], read["frames"])
            self.assertLess(report["after"]["score"], read["score"])
            for key in ("before", "after"):
                self.assertEqual([report[key][m] for m in ("peak","total","upper")], [45,9138,369])
            self.assertEqual(path.read_bytes(), original)
            token = draft["proposal"]
            query = dict(proposal=token, encounter=request, views=["side","detail"],
                         renderer="complementary", include_inputs=True)
            with self.assertRaises(ValueError):
                c.call("ride_retest", **query)
            candidate = c.call("ride_preview", proposal=token, include_document=True)["document"]
            plan = c.call("ride_retest", **query)
            self.assertTrue(plan["estimated"])
            self.assertEqual(plan["schedule"], ["original","candidate","original"])
            self.assertEqual(plan["passes"], 6)
            self.assertEqual(plan["renderer"], "complementary")
            self.assertEqual(len(plan["texts"]), 2)
            self.assertEqual(json.loads(plan["texts"][0]), json.loads(original))
            self.assertEqual(json.loads(plan["texts"][1]), candidate)
            self.assertTrue(all(0 < t < 320 for t in plan["ticks"]))
            self.assertEqual(path.read_bytes(), original)
            receipt = c.call("ride_apply", proposal=token, revision=draft["revision"], approve=True)
            updated = c.call("ride_read", id="gy91_a", encounter=dict(id="goose"), ticks=ticks)["encounter"]
            self.assertEqual(updated["settings"]["view"], "side")
            self.assertEqual(updated["frames"], report["after"]["frames"])
            self.assertEqual(set(updated["tracks"]), {"west","east"})
            c.call("ride_undo", undo=receipt["undo"], revision=receipt["revision"])
            self.assertEqual(path.read_bytes(), original)

    def test_rule_only_saved_as_bake_adjust_keys_export_and_clear(self):
        path = self.install()
        original = path.read_bytes()
        goal = dict(kind="meet", member="mid", target="motif", start=18,end=70,offset=[0,1,0])
        spec = dict(id="motif", settings=dict(mode="rules", limit=4, rules=[goal], locked=["east"]))
        with self.session() as c:
            draft = c.call("ride_optimize", id="timing", ticks=[44], encounter=spec)
            self.assertTrue(draft["eligible"], draft.get("blocked"))
            token = draft["proposal"]
            c.call("ride_preview", proposal=token)
            edit = dict(op="correction_key",id="motif",copy="mid",tick=44,
                        key=dict(tick=44,offset=[0,0.8,0],bank=-5))
            with self.assertRaises(ValueError):
                c.call("ride_edit",proposal=token,edits=[dict(edit,copy="east")])
            stage = c.call("ride_edit", proposal=token, ticks=[44], encounter=dict(id="motif"),edits=[edit])
            self.assertEqual(stage["review"]["encounter"]["tracks"]["mid"]["keys"], [edit["key"]])
            read = c.call("ride_read", proposal=stage["proposal"], ensemble="motif", ticks=[44])
            self.assertIn("encounter",read["group_asset"]["ensemble"])
            clear = c.call("ride_edit",proposal=stage["proposal"],edits=[dict(op="clear_encounter",id="motif")])
            doc = c.call("ride_preview", proposal=clear["proposal"],include_document=True)["document"]
            self.assertEqual(doc,json.loads(original))
            self.assertEqual(path.read_bytes(),original)

    def test_invalid_constraints_mixed_goals_and_stale_retest(self):
        path = self.install()
        with self.session() as c:
            rule=dict(member="mid",target="motif",kind="follow",start=10,end=60)
            for bad in (dict(view="missing"),dict(gap=-1),dict(locked=["mid","mid"]),
                        dict(rules=[dict(rule,target="mid")]),dict(rules=[rule,rule]),
                        dict(rules=[dict(rule,end=320)]),dict(rules=[dict(member="mid",target="east")])):
                with self.assertRaises(ValueError):
                    c.call("ride_optimize",id="timing",encounter=dict(id="motif",settings=bad))
            spec = dict(id="motif",settings=dict(mode="rules",rules=[rule]))
            with self.assertRaises(ValueError):
                c.call("ride_optimize",id="timing",encounter=spec,stagger=dict(id="motif",window=4))
            draft=c.call("ride_optimize",id="timing",encounter=spec)
            c.call("ride_preview",proposal=draft["proposal"])
            path.write_bytes(path.read_bytes()+b"\n")
            with self.assertRaises(ValueError):
                c.call("ride_retest",proposal=draft["proposal"],encounter=spec)
