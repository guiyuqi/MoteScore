"""Parameterized clip edits and bounded joint search through the real stdio server."""
import json
import os
import unittest

from test_observer_event import ROOT, event
import mcp_ride as ride


def parameter():
    return dict(id="size", source="manual", min=.5, max=1.5, value=1.,
                bindings=[dict(channel="scale",curve=[[.5,.5],[1.5,1.5]])])


@unittest.skipUnless(os.environ.get("MCFX_TEST_CLI"), "set MCFX_TEST_CLI to the current compiler")
class Parameter(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp
    sequence = dict(event="splash",preset="balanced",offsets=[-6,0,9,30])
    search = dict(clip="pool",param="size")

    def work(self, name):
        doc = json.loads((ROOT / "examples" / (name + ".mcfx.json")).read_bytes())
        doc["id"] = "drifting"
        if name == "win84_c":
            doc["response_clips"] = [dict(id="pool",events=["splash"],params=[parameter()])]
        if name == "pearl84":
            doc["emitters"] = [e for e in doc["emitters"] if e["id"] in ("dew","light","water","spray")]
            doc["response_clips"] = [dict(id="pool",events=["splash","foam"])]
        self.original = (json.dumps(doc, indent=2)+"\n").encode()
        self.fx.write_bytes(self.original)
        return doc

    def test_dynamic_driver_override_reset_and_time_map(self):
        source = self.work("bell86")
        value = dict(op="set_parameter",id="chime",param="impact",key="k123",value=.8)
        warp = dict(op="time_map",id="chime",duration=1.,warp=[[0,0],[.5,.6],[1,1]])
        with self.session(False) as c:
            original = c.call("ride_read",id="drifting")
            trial = c.call("ride_edit",id="drifting",edits=[value,warp])
            self.assertNotIn("ride_apply",c.tools)
            clip, = trial["review"]["response_clips"]
            self.assertEqual(clip["warp"],warp["warp"])
            self.assertEqual(clip["params"][0]["overrides"],{"k123":.8})
            for parent, current in zip(source["response_clips"][0]["params"],clip["params"],strict=True):
                for key in ("source","bindings","curve","id"):
                    self.assertEqual(current[key],parent[key])
            observed = [i["motion"]["values"]["impact"] for i in trial["review"]["instances"] if i["key"]=="k123"]
            self.assertEqual(observed,[.8]*3)
            reset = c.call("ride_edit",proposal=trial["proposal"],edits=[dict(value,value=None)])
            for a,b in zip(original["instances"],reset["review"]["instances"],strict=True):
                self.assertEqual(a["motion"]["values"],b["motion"]["values"])
            for op in [dict(warp,warp=[[0,0],[.8,.2],[1,0]]),dict(value,value=3),dict(value,key=None)]:
                with self.assertRaises(ValueError):
                    c.call("ride_edit",id="drifting",edits=[op])
            self.assertEqual(self.fx.read_bytes(),self.original)

    def test_sibling_lock_and_local_override_take_precedence(self):
        self.work("pearl84")
        with self.session(False) as c:
            trial = c.call("ride_edit",id="drifting",edits=[
                dict(op="parameter",id="pool",parameter=parameter()),
                dict(op="set_parameter",id="pool",param="size",value=1.05),
                dict(op="set_parameter",id="pool",param="size",value=1.12,key="k123"),
                dict(op="instance",id="foam",edit=dict(key="k183",locked=True)),
                dict(op="instance",id="splash",edit=dict(key="k225",locked=True))])
            token = trial["proposal"]
            result = c.call("ride_optimize",proposal=token,sequence=self.sequence,parameter=self.search)
            self.assertIsNone(result["proposal"])
            self.assertEqual(result["visual"]["selected"],"original")
            plan = result["visual"]["parameter"]
            self.assertEqual(plan["protected"],dict(k123="override", k183="locked", k225="locked"))
            self.assertEqual(plan["inputs"],dict(k123=1.12, k183=1.05, k225=1.05))
            self.assertEqual(plan["trials"],[])
            for shape in [dict(parameter=self.search),dict(sequence=self.sequence,parameter=dict(self.search,min=.2)),
                          dict(sequence=self.sequence,parameter=dict(self.search,param="absent")),
                          dict(sequence=self.sequence,parameter=dict(self.search,unknown=True))]:
                with self.assertRaises(ValueError):
                    c.call("ride_optimize",proposal=token,**shape)
            changed = c.call("ride_optimize",proposal=token,sequence=self.sequence,
                             parameter=dict(self.search,replace_overrides=True))
            self.assertGreater(len(changed["visual"]["parameter"]["trials"]),0)
            for attempt in changed["visual"]["parameter"]["trials"]:
                self.assertEqual(set(attempt["values"]),{"k123"})
            removed = c.call("ride_edit",proposal=token,edits=[dict(op="remove_parameter",id="pool",param="size")])
            self.assertFalse(removed["review"]["response_clips"][0].get("params"))
            self.assertEqual(self.fx.read_bytes(),self.original)

    def test_search_preview_retest_approve_and_byte_undo(self):
        self.work("win84_c")
        with self.session() as c:
            result = c.call("ride_optimize",id="drifting",sequence=self.sequence,parameter=self.search)
            visual = result["visual"]
            search = visual["parameter"]
            self.assertTrue(result["eligible"],search)
            self.assertEqual(visual["selected"],"parameter")
            self.assertEqual(search["protected"],dict(k183="locked"))
            self.assertTrue(0 < len(search["trials"]) <= 6)
            winner, = [t for t in search["trials"] if t["name"]==search["winner"]]
            self.assertTrue(winner["eligible"])
            self.assertEqual(winner["values"],search["overrides"])
            self.assertTrue(set(winner["values"]) <= {"k123","k225"})
            token = result["proposal"]
            rev = result["revision"]
            with self.assertRaises(ValueError):
                c.call("ride_apply",proposal=token,revision=rev,approve=True)
            c.call("ride_preview",proposal=token)
            plan = c.call("ride_retest",proposal=token,sequence=self.sequence)
            event.verify(plan)
            self.assertEqual(plan["packets"][0],plan["packets"][1])
            self.assertEqual(self.fx.read_bytes(),self.original)
            saved = c.call("ride_apply",proposal=token,revision=rev,approve=True)
            doc = json.loads(self.fx.read_bytes())
            param, = doc["response_clips"][0]["params"]
            self.assertEqual(param["overrides"],winner["values"])
            self.assertEqual(param["bindings"],parameter()["bindings"])
            self.assertEqual(doc["responses"],json.loads(self.original)["responses"])
            c.call("ride_undo",undo=saved["undo"],revision=saved["revision"])
            self.assertEqual(self.fx.read_bytes(),self.original)


if __name__ == "__main__":
    unittest.main()
