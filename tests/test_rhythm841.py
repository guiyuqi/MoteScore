"""Independent checks for the three-contact Observer retest."""
import os
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "examples"), str(HERE.parent)]
import rhythm841 as study


class ContactOwnership(unittest.TestCase):
    def test_overlapping_owners_must_be_distinct_even_for_repeated_particle_positions(self):
        commands = [[1, 1, 1, 2, 3], [], [4]]
        owners = [[[0, 1], [], []], [[4], [], []], [[3], [], [0]]]
        self.assertEqual(study.separate(commands, owners), ([[1], [], []], [2, 1, 2]))
        for first in ([1], [5], [-1], [], [0, 0]):
            owners[1][0] = first
            with self.assertRaises(ValueError):
                study.separate(commands, owners)

    def test_lookbacks_and_releases_do_not_alias_neighbouring_contacts(self):
        self.assertEqual(study.SHOTS, sorted(set(study.SHOTS)))
        self.assertEqual([s for s in study.SHOTS if s in study.CONTACTS], [123, 183, 225])
        for k, t in enumerate(study.CONTACTS):
            self.assertEqual(study.SHOTS[k*4:k*4+4], [t-6, t, t+9, t+30])


@unittest.skipUnless(os.environ.get("MCFX_RHYTHM_STUDY"), "需要 0.84.1 的三次触水档案")
class Captures(unittest.TestCase):
    def test_replay_both_renderers_including_control_frames_and_regression_details(self):
        data, _ = study.analyze(Path(os.environ["MCFX_RHYTHM_STUDY"]))
        self.assertEqual(data, study.read(study.LEDGER))
        self.assertIsNone(data["recommended"])
        self.assertEqual(data["water"][0], [196]*3)
        self.assertEqual(sum(data["water"][1]), 588)
        self.assertEqual(data["water"][1][1], 196)
        self.assertEqual(data["vanilla"]["packs"], data["shader"]["packs"])
        for a, b in zip(data["vanilla"]["frames"], data["shader"]["frames"], strict=True):
            self.assertEqual((a["view"], a["tick"], a["mask"]), (b["view"], b["tick"], b["mask"]))
            self.assertEqual(a["offset"], a["tick"] - data["contacts"][a["occurrence"]-1])
        for mode in ("vanilla", "shader"):
            records = data[mode]
            self.assertEqual(len(records["frames"]), 48)
            self.assertEqual(sum(r["control"] for r in records["frames"]), 12)
            self.assertEqual(set(records["by_occurrence"]), {"1", "2", "3"})
            self.assertEqual(sum(x["count"] for x in records["by_occurrence"].values() if x)
                             + records["unmeasured"], 36)
            self.assertTrue(all(d["offset"] >= 0 for d in records["drops"]))


if __name__ == "__main__":
    unittest.main()
