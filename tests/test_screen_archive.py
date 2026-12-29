"""Restoring an old study must survive a compiler upgrade and rotated takes."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]


@unittest.skipUnless((ROOT.parent / "servers/server_test.py").exists(), "requires workspace adapter")
class ScreenRetention(unittest.TestCase):
    def test_rebuild_pins_only_measured_zips_without_replacing_saved_history(self):
        sys.path.insert(0, str(ROOT))
        sys.path.insert(0, str(ROOT.parent / "lib"))
        try:
            from workspace import retain_screen_capture
        finally:
            del sys.path[:2]
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp).resolve()
            target = dist / "fish_c-1.21.8.zip"
            target.write_bytes(b"measured")
            digest = hashlib.sha256(target.read_bytes()).hexdigest()
            root = dist / "studies/leap74"
            for group in ("rush", "echo", "reprise", "leap"):
                folder = root / group
                folder.mkdir(parents=True)
                plan = dict(packs=[dict(id="fish_c", sha256=digest if group != "leap" else "other")])
                (folder / "plan.json").write_text(json.dumps(plan))
            retain_screen_capture(target, "fish_c", digest)
            self.assertFalse(list(root.glob("*/legacy")))
            for _ in range(2):
                retain_screen_capture(target, "fish_c", "new")
            copies = list(root.glob("*/legacy/*.zip"))
            self.assertEqual({p.parent.parent.name for p in copies}, {"rush", "echo", "reprise"})
            self.assertTrue(all(p.read_bytes() == b"measured" for p in copies))
            copies[0].write_bytes(b"conflict")
            with self.assertRaises(ValueError):
                retain_screen_capture(target, "fish_c", "new")
            self.assertEqual(copies[0].read_bytes(), b"conflict")
            self.assertEqual(target.read_bytes(), b"measured")


if __name__ == "__main__":
    unittest.main()
