"""Proposals must be replayable by Studio and must never mutate their inputs."""
import json
import os
import unittest
import mcp_ride as ride
import test_mcp_timeline as clocks


@unittest.skipUnless(os.getenv("MCFX_TEST_CLI"), "set MCFX_TEST_CLI")
class GroupFlight(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp
    install = clocks.ComponentTime.install

    def test_target_of_a_copy_stays_in_project_space_during_bank(self):
        self.install()
        target = [1, 2, 7]
        with self.session() as c:
            draft = c.call("ride_edit", id="timing", flight="motif", ticks=[0, 24, 48], edits=[
                dict(op="component_motion", id="motif", motion=dict(keys=[
                    dict(tick=0, rotation=[0, 90, 0]),
                    dict(tick=48, rotation=[15, -30, 20], scale=1.3)])),
                dict(op="component_motion", id="motif", copy="mid",
                     motion=dict(orient="target", target=target, keys=[dict(tick=0)]))])
            self.assertTrue(draft["eligible"], draft.get("blocked"))
            samples = draft["review"]["flight"]["positions"][1]["samples"]
            self.assertEqual(len(samples), 3)
            for sample in samples:
                x, _, z = sample["position"]
                fx, _, fz = sample["forward"]
                dx, dz = target[0] - x, target[2] - z
                self.assertAlmostEqual(fx * dz, fz * dx)
                self.assertGreater(fx * dx + fz * dz, 0)

    def test_program_a_flight_and_reuse_the_edited_group(self):
        file = self.install()
        original = file.read_bytes()
        keys = [dict(tick=0, offset=[-2,0,0], form="vee"), dict(tick=96, form="line", spacing=1.5)]
        with self.session() as c:
            draft = c.call("ride_edit", id="timing", flight="motif", ticks=[0,48,96], edits=[
                dict(op="component_motion", id="motif", motion=dict(keys=keys, curve="linear")),
                dict(op="component_key", id="motif", key=dict(tick=128, form="fan")),
                dict(op="component_key", id="motif", copy="mid", key=dict(tick=96, offset=[0,1,0])),
                dict(op="remove_component_key", id="motif", tick=128)])
            self.assertTrue(draft["eligible"], draft.get("blocked"))
            self.assertEqual(draft["review"]["flight"]["id"],"motif")
            token = draft["proposal"]
            with self.assertRaises(ValueError):
                c.call("ride_apply",proposal=token,approve=True,revision=draft["revision"])
            view = c.call("ride_preview", proposal=token, include_document=True)
            self.assertEqual(file.read_bytes(), original)
            self.assertEqual(len(view["document"]["components"][0]["motion"]["keys"]),2)
            receipt = c.call("ride_apply",proposal=token,approve=True,revision=draft["revision"])
            result = c.call("ride_read", id="timing", ticks=[0,48,96], flight="motif", ensemble="motif")
            a,b,_ = result["flight"]["positions"]
            self.assertAlmostEqual(a["samples"][2]["position"][0]-a["samples"][0]["position"][0],2.)
            self.assertAlmostEqual(b["samples"][2]["position"][1]-a["samples"][2]["position"][1],1.)
            asset=result["group_asset"]
            self.assertEqual(len(asset["ensemble"]["instances"]),2)
            self.assertEqual(result["flight"]["stride"],1)
            c.call("ride_undo", undo=receipt["undo"], revision=receipt["revision"])
            self.assertEqual(original,file.read_bytes())
            clone=c.call("ride_edit",id="timing",component_budget=dict(peak=120,total=5000),
                         edits=[dict(op="install_component",id="again",asset=asset)])
            self.assertEqual(len(clone["review"]["component_timeline"]["rows"]),6)
            self.assertEqual(original,file.read_bytes())

    def test_link_changes_with_the_field_and_can_be_frozen(self):
        self.install()
        with self.session() as c:
            draft=c.call("ride_edit",id="timing",edits=[
                dict(op="link_sequence",id="motif",plan=dict(kind="wave",step=3,direction=[1,0,0])),
                dict(op="set_copy",id="motif",copy="mid",values=dict(offset=[3,0,0])),
                dict(op="link_sequence",id="motif",plan=None)])
            rows=draft["review"]["component_timeline"]["rows"]
            self.assertEqual(rows[1]["timing"]["start"],9)
            self.assertIsNone(draft["review"]["components"][0]["sequence"])

    def test_local_protection_and_invalid_geometry(self):
        f=self.install()
        initial=f.read_bytes()
        with self.session() as c:
            src=json.loads(initial)
            name=src["emitters"][0]["id"]
            draft=c.call("ride_edit",id="timing",ticks=[9,1],edits=[
                dict(op="sampling_budget",peak=12,base=0,reserve=0),
                dict(op="lock_samples",layers=[name])])
            summary=draft["review"]["sampling"]
            self.assertEqual(summary["tick_indices"],[9,1])
            self.assertEqual(len(summary["ticks"]),2)
            layers=summary["layers"]
            self.assertEqual([v["id"] for v in layers if v["locked"]],[name])
            for edit in [dict(op="component_motion",id="motif",motion=dict(keys=[dict(tick=320)])),
                         dict(op="sampling_budget",peak=1,base=0.8,reserve=0.6),
                         dict(op="lock_samples",layers=["missing"])]:
                with self.assertRaises(ValueError):
                    c.call("ride_edit",id="timing",edits=[edit])
            self.assertEqual(initial,f.read_bytes())

    def test_phase_review_is_bound_to_the_exact_source(self):
        path = self.fx.with_name("pf89_b.mcfx.json")
        path.write_bytes((ride.ROOT / "examples" / path.name).read_bytes())
        ledger = json.loads((ride.ROOT / "docs/isolation-0891.json").read_bytes())
        with self.session(write=False) as c:
            result = c.call("ride_read", id="pf89_b", phase_ledger=ledger)
            review = result["phase_review"]
            self.assertEqual(review["type"], "isolation")
            self.assertAlmostEqual(review["summary"]["vanilla"]["east_stem"]["gapRate"], 0.114216)
            worst = next(r for r in review["attention"] if
                         (r["layer"], r["view"], r["mode"]) == ("east_stem", "detail", "vanilla"))
            self.assertEqual((worst["tick"], worst["phase"]), (201, 183))
            ledger["inputs"]["pf89_b"]["source"] = "0" * 64
            with self.assertRaises(ValueError):
                c.call("ride_read", id="pf89_b", phase_ledger=ledger)
