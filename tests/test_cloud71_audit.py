"""Independent regression of the retained 0.71 rapid turns and projection sensitivity."""
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest


@unittest.skipUnless(os.environ.get("MCFX_CLOUD_STUDY"), "需要 0.71 点睛 Observer 档案")
class CloudAudit(unittest.TestCase):
    def test_offline_motion_sensitivity(self):
        root = Path(os.environ["MCFX_CLOUD_STUDY"]).resolve()
        script = Path(__file__).resolve().parents[1]/"examples/cloud71_audit.py"
        result = json.loads(subprocess.check_output([sys.executable, "-B", script, "--study", root, "--json"]))
        self.assertEqual(result["fast"], [273, 161, 258, 189])
        self.assertEqual(result["sameCommandsAC"], [258, 273])
        self.assertEqual(result["packets"]["258"], [42, 0])
        self.assertEqual(result["packets"]["273"], [0, 22])
        views = result["views"]
        self.assertEqual(set(views), {"front", "detail", "side", "top"})
        front, near = views["front"], views["detail"]
        self.assertEqual(front["byFov"]["77"]["delta"]["misses"], 75)
        self.assertEqual(front["byTick"]["258"]["delta"]["misses"], 47)
        self.assertEqual(near["byFov"]["77"]["delta"]["misses"], -88)
        self.assertEqual(near["byTick"]["273"]["delta"]["misses"], -73)
        self.assertAlmostEqual(front["without"]["258"]["delta"]["gap"], 1.31, places=2)
        self.assertAlmostEqual(near["without"]["273"]["delta"]["gap"], -.56, places=2)
        for fov in ("76", "77", "78"):
            self.assertGreater(front["byFov"][fov]["delta"]["gap"], 0)
            self.assertLess(near["byFov"][fov]["delta"]["gap"], 0)
        self.assertGreater(front["byFov"]["76"]["delta"]["outside"], 0)
        self.assertLess(front["byFov"]["78"]["delta"]["outside"], 0)
        self.assertGreater(views["side"]["byFov"]["76"]["delta"]["gap"], 0)
        self.assertLess(views["side"]["byFov"]["78"]["delta"]["gap"], 0)
        tails = near["upperTailGapByPose"]["258"]
        for name in ("dian_c", "rush_b", "rush_c"):
            self.assertGreater(tails["258"][name] - tails["257"][name], 25)
        # Each omitted frame must be subtracted from both raw denominators.
        for view in views.values():
            for t, subset in view["without"].items():
                for name in ("dian_c", "rush_b", "rush_c"):
                    full = view["byFov"]["77"][name]
                    drop = view["byTick"][t][name]
                    for field, hits, total in [("gap", "misses", "samples"), ("outside", "distant", "pixels")]:
                        expected = 100*(full[hits]-drop[hits])/(full[total]-drop[total])
                        self.assertAlmostEqual(subset[name][field], expected)
