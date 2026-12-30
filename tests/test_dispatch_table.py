import sys
import unittest
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"observer-adapter"))
import dispatch_table as dt


class Dispatch(unittest.TestCase):
    def reader(self, files):
        return lambda key: files[key.removesuffix(".mcfunction")].encode()

    def test_scoped_positioned_calls_preserve_repeated_ids_and_holes(self):
        files = dict(tick="matches 1..6 run function base:mcfx/p/routes/1_6")
        files["routes/1_6"] = ("matches 1..3 run function base:mcfx/p/frames/8\n"
                               "matches 6 positioned ~1 ~2 ~3 run function base:mcfx/p/frames/8")
        rows = list(dt.calls(self.reader(files), "base", 8, scope="mcfx/p/"))
        self.assertEqual([t for t, _, _ in rows],[1,2,3,6])
        self.assertEqual(rows[-1][1]," positioned ~1 ~2 ~3")
        self.assertTrue(all(r[2]=="frames/8" for r in rows))

    def test_compact_order_and_collision_detection(self):
        files = {"frames/2":"particle a\nfunction fx:static/1\nparticle a",
                 "static/1":"particle b\nparticle c"}
        self.assertEqual(list(dt.frame_lines(self.reader(files),"fx","frames/2")),
                         [b"particle a",b"particle b",b"particle c",b"particle a"])

    def test_inconsistent_children_are_not_silently_skipped(self):
        root = "matches 0..4 run function fx:routes/0_4"
        for bad in (None,root, "matches 0..5 run function fx:frames/1",
                    "matches 0..2 run function fx:frames/1",
                    "matches 0..4 run function x:frames/3",
                    "matches 0..4 run function fx:frames/1\nmatches 4 run function fx:frames/2",
                    "matches 0..4 run function fx:routes/1_4", "matches 4 run function fx:distance/4"):
            with self.subTest(bad=bad),self.assertRaises(ValueError):
                files={"tick":root}
                if bad is not None:
                    files["routes/0_4"]=bad
                list(dt.calls(self.reader(files),"fx",5))
