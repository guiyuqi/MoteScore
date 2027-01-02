"""Exercise actual MCP session state. No edits to shipped examples."""
from pathlib import Path
import os
import json
import unittest
import mcp_ride as ride

@unittest.skipUnless(os.environ.get("MCFX_TEST_CLI"), "set MCFX_TEST_CLI")
class ComponentTime(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp

    def install(self):
        path = self.fx.with_name("timing.mcfx.json")
        raw = json.loads((Path(__file__).resolve().parents[1] / "examples/light89.mcfx.json").read_bytes())
        raw["id"] = "timing"
        for c in raw["components"][0]["instances"]:
            c.pop("timing", None)
        path.write_text(json.dumps(raw,ensure_ascii=False))
        return path

    def test_group_clock_and_exact_undo(self):
        file = self.install()
        initial = file.read_bytes()
        with self.session() as c:
            info = c.call("ride_read",id="timing",ticks=[0,8,12])
            self.assertEqual(len(info["component_timeline"]["rows"]),3)
            plan = dict(kind="order",step=6)
            staged = c.call("ride_edit",id="timing",edits=[
                dict(op="sequence_component",id="motif",plan=plan),
                dict(op="component_timing",id="motif",copy="mid",timing=dict(start=3,phase=0))])
            self.assertTrue(staged["eligible"])
            self.assertEqual([r["timing"]["start"] for r in staged["review"]["component_timeline"]["rows"]],[0,3,12])
            self.assertEqual(initial,file.read_bytes())
            token = staged["proposal"]
            preview = c.call("ride_preview",proposal=token,include_document=True)
            self.assertEqual(len(preview["document"]["emitters"]),1)
            receipt = c.call("ride_apply",proposal=token,approve=True,revision=staged["revision"])
            self.assertNotEqual(initial,file.read_bytes())
            applied = c.call("ride_read",id="timing",ticks=[0,8,12])
            self.assertEqual(applied["component_timeline"]["rows"][1]["samples"],[None,5,9])
            c.call("ride_undo",undo=receipt["undo"],revision=receipt["revision"])
            self.assertEqual(initial,file.read_bytes())

    def test_stagger_protects_cost_and_requires_review(self):
        file = self.install()
        initial = file.read_bytes()
        with self.session() as c:
            trial = c.call("ride_optimize",id="timing",stagger=dict(id="motif",window=6))
            self.assertTrue(trial["visual"]["requires_visual_retest"])
            self.assertEqual(trial["visual"]["metric"],"component_stagger")
            b = trial["visual"]["before"]
            a = trial["visual"]["after"]
            self.assertEqual(b["total"],a["total"])
            self.assertLessEqual(a["peak"],b["peak"])
            self.assertLessEqual(a["upper"],b["upper"])
            with self.assertRaises(ValueError):
                c.call("ride_edit",id="timing",edits=[dict(op="component_timing",id="motif",timing=dict(speed=0))])
            with self.assertRaises(ValueError):
                c.call("ride_optimize",id="timing",stagger=dict(id="motif",window=33))
            self.assertEqual(initial,file.read_bytes())

    def test_phase_uses_two_clocks_and_requires_the_matching_source(self):
        ledger = json.loads((ride.ROOT / "docs/grading-0881.json").read_bytes())
        for name in ("hl88_c", "puff88"):
            path = self.fx.with_name(name + ".mcfx.json")
            path.write_bytes((ride.ROOT / "examples" / path.name).read_bytes())
        with self.session() as c:
            q = dict(reference=225, event="east_pulse")
            shot = c.call("ride_read", id="hl88_c", phase=q, phase_ledger=ledger)
            plan = shot["phase"]
            self.assertEqual(plan["evidence"], "unmeasured")
            for field in ("ticks", "clock", "phase"):
                self.assertEqual(plan[field], ledger["retest"][field])
            self.assertEqual(shot["phase_review"]["type"], "event")
            self.assertEqual(sum(x["mode"] == "phase" for x in shot["phase_review"]["attention"]), 5)
            puff = c.call("ride_read", id="puff88", phase_ledger=ledger)
            self.assertEqual(puff["phase_review"]["type"], "contour")
            self.assertEqual(len(puff["phase_review"]["attention"]), 2)
            ledger["summary"]["phase"]["opposed"] = 0
            with self.assertRaises(ValueError):
                c.call("ride_read", id="hl88_c", phase_ledger=ledger)
            ledger["summary"]["phase"]["opposed"] = 5
            ledger["inputs"]["hl88_c"]["source"] = "0" * 64
            with self.assertRaises(ValueError):
                c.call("ride_read", id="hl88_c", phase_ledger=ledger)
            with self.assertRaises(ValueError):
                c.call("ride_read", id="hl88_c", phase=dict(q, offsets=[0, 3, 3]))

    def test_instance_proposal_does_not_edit_the_shared_stem(self):
        path = self.fx.with_name("puff88.mcfx.json")
        initial = (ride.ROOT / "examples" / path.name).read_bytes()
        path.write_bytes(initial)
        with self.session() as c:
            p = dict(op="set_copy", id="flower", copy="mid",
                     values=dict(pins=dict(stem=[0.101961,0.47451])))
            trial = c.call("ride_edit", id="puff88", edits=[p])
            draft = c.call("ride_preview", proposal=trial["proposal"], include_document=True)["document"]
            self.assertEqual(draft["emitters"], json.loads(initial)["emitters"])
            mid, east = draft["components"][0]["instances"]
            self.assertEqual(mid["pins"], p["values"]["pins"])
            self.assertNotIn("pins", east)
            self.assertEqual(initial, path.read_bytes())
