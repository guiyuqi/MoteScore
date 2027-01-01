"""Shared modulation editing and automatic tuning through the real stdio server."""
import json
import os
import unittest
import mcp_ride as ride

TRACK = dict(id="wind", curve=[[0, 0], [6, 1], [11, 0]], bindings=[
    dict(layer="lamp", delay=0, channel="light", curve=[[0, 0.5], [1, 1]]),
    dict(layer="wick", delay=0, channel="y", curve=[[0, 0], [1, 0.12]])])


@unittest.skipUnless(os.environ.get("MCFX_TEST_CLI"), "set MCFX_TEST_CLI to a current binary")
class Modulation(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp

    def test_automatic_shared_edit_preview_apply_undo(self):
        with self.session() as c:
            first = c.call("ride_edit", id="drifting", ticks=[0, 6],
                           edits=[dict(op="modulator", modulator=TRACK)])
            self.assertEqual(first["affected"], ["lamp", "wick"])
            samples = first["review"]["signals"][0]["samples"]
            self.assertEqual([s["outputs"] for s in samples], [[0.5, 0.0], [1, 0.12]])
            tune = c.call("ride_optimize", proposal=first["proposal"],
                          modulation=dict(id="wind", goals=[dict(tick=6, value=0.9)]))
            score = tune["visual"]["modulation"]
            self.assertLess(score["selected"]["error"], score["original_error"])
            self.assertTrue(tune["eligible"])
            self.assertEqual(self.original, self.fx.read_bytes())
            args = dict(approve=True, proposal=tune["proposal"], revision=tune["revision"])
            with self.assertRaises(ValueError):
                c.call("ride_apply", **args)
            preview = c.call("ride_preview", proposal=tune["proposal"], include_document=True)
            self.assertEqual(preview["document"]["modulators"][0]["bindings"], TRACK["bindings"])
            result = c.call("ride_apply", **args)
            self.assertNotEqual(self.original, self.fx.read_bytes())
            c.call("ride_undo", undo=result["undo"], revision=result["revision"])
            self.assertEqual(self.original, self.fx.read_bytes())

    def test_three_bell_trial_keeps_contact_windows_and_exact_undo(self):
        key = "chm87_c"
        source = self.fx.with_name(key + ".mcfx.json")
        original = (ride.ROOT / "examples" / source.name).read_bytes()
        source.write_bytes(original)
        with self.session() as c:
            trial = c.call("ride_optimize", id=key, modulation=dict(
                id="chorus", goals=[dict(tick=183, value=0.92)]))
            search = trial["visual"]["modulation"]
            self.assertTrue(trial["eligible"])
            self.assertLess(search["selected"]["error"], search["original_error"])
            self.assertEqual(search["proof"]["checked"], 9 * 4 * 5)
            self.assertFalse(any(r["regression"] for r in search["proof"]["before_after"]))
            request = dict(proposal=trial["proposal"])
            c.call("ride_preview", **request, include_document=True, tick=183)
            signatures = set()
            for renderer in ("vanilla", "complementary"):
                plan = c.call("ride_retest", **request, renderer=renderer,
                              sequence=dict(event="pulse", offsets=[0, 1, 9]))
                self.assertEqual(plan["passes"], 12)
                self.assertEqual(plan["ticks"], [123, 124, 132, 183, 184, 192, 225, 226, 234])
                self.assertEqual(plan["packets"][0], plan["packets"][1])
                signatures.add(plan["plan_sha256"])
            self.assertEqual(len(signatures), 2)
            saved = c.call("ride_apply", **request, revision=trial["revision"], approve=True)
            self.assertNotEqual(source.read_bytes(), original)
            c.call("ride_undo", undo=saved["undo"], revision=saved["revision"])
            self.assertEqual(source.read_bytes(), original)

    def test_locked_or_invalid_targets_and_noop(self):
        with self.session(False) as c:
            for locked in (True, False):
                first = c.call("ride_edit", id="drifting",
                               edits=[dict(op="modulator", modulator=dict(TRACK, locked=locked))])
                for goal in [dict(tick=12, value=1), dict(tick=5, binding=2, value=1)]:
                    with self.assertRaises(ValueError):
                        c.call("ride_optimize", proposal=first["proposal"], modulation=dict(id="wind", goals=[goal]))
                goal = dict(id="wind", goals=[dict(tick=6, value=1)])
                if locked:
                    with self.assertRaises(ValueError):
                        c.call("ride_optimize", proposal=first["proposal"], modulation=goal)
                else:
                    result = c.call("ride_optimize", proposal=first["proposal"], modulation=goal)
                    self.assertIsNone(result["proposal"])
            self.assertEqual(json.loads(self.fx.read_bytes()), ride.fixture())


if __name__ == "__main__":
    unittest.main()
