"""Read-only lifetime assessment and a preview-gated local change over real MCP."""
import json
import os
import unittest

import mcp_ride as ride


@unittest.skipUnless(os.environ.get("MCFX_TEST_CLI"), "set MCFX_TEST_CLI to the current compiler")
class Lifetime(unittest.TestCase):
    session = ride.Ride.session

    def setUp(self):
        ride.Ride.setUp(self)
        doc = json.loads((ride.ROOT / "examples/share86.mcfx.json").read_bytes())
        doc["id"] = "drifting"
        self.original = json.dumps(doc, ensure_ascii=False).encode()
        self.fx.write_bytes(self.original)

    def test_local_margin_and_per_phase_guard(self):
        sample = dict(observations=[dict(tick=105, alive=55)])
        with self.session(False) as c:
            before = c.call("ride_read", id="drifting", risk=sample)["risk"]
            self.assertEqual(before["ticks"][105]["observed"], 55)
            self.assertEqual(before["limit"], 54)
            self.assertEqual(before["rounds"], 128)
            trial = c.call("ride_optimize", id="drifting", risk=sample)
            check = trial["visual"]["risk"]
            self.assertTrue(check["eligible"])
            self.assertEqual(check["before"], before)
            self.assertEqual(len(check["phases"]), 3 * 2 * 4 * 5)
            self.assertFalse(any(row["regression"] for row in check["phases"]))
            self.assertIsNone(check["after"]["ticks"][105]["observed"])
            self.assertLess(check["after"]["ticks"][105]["guarded"], before["ticks"][105]["guarded"])
            self.assertTrue(trial["requires_preview"])
            preview = c.call("ride_preview", proposal=trial["proposal"], include_document=True)
            original = json.loads(self.original)
            changed = preview["document"]["responses"][1]["repeat"]["looks"]
            self.assertLess(changed["k90"]["grain"], 1.)
            original["responses"][1]["repeat"]["looks"] = changed
            self.assertEqual(preview["document"], original)
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_no_risk_no_proposal_and_invalid_requests(self):
        with self.session(False) as c:
            trial = c.call("ride_optimize", id="drifting", risk=dict(limit=200))
            self.assertIsNone(trial["proposal"])
            self.assertFalse(trial["eligible"])
            for opts in (dict(rounds=1), dict(unknown=1), dict(observations=[dict(tick=400, alive=20)])):
                with self.assertRaises(ValueError):
                    c.call("ride_read", id="drifting", risk=opts)
            with self.assertRaises(ValueError):
                c.call("ride_optimize", id="drifting", risk={}, focus=dict(event="splash"))
            self.assertEqual(self.fx.read_bytes(), self.original)


if __name__ == "__main__":
    unittest.main()
