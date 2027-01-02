"""Check the gallery's click targets against the authored schedules, without a capture."""
import json
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory
import unittest

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"
sys.path.insert(0, str(EXAMPLES))
from puff88_report import MOMENTS, SERIES, TICKS, common


class PuffGallery(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.template = (EXAMPLES / "puff88_gallery.html").read_text(encoding="utf-8")
        cls.doc = json.loads((EXAMPLES / "puff88.mcfx.json").read_bytes())

    def test_three_lanes_derive_from_wind_and_component_offsets(self):
        ranges = re.findall(r'data-start="(\d+)" data-end="(\d+)"', self.template)
        wind, = self.doc["modulators"]
        component, = self.doc["components"]
        starts = [0] + [round(i["offset"][0] / wind["speed"]) for i in component["instances"]]
        intervals = [(dt + wind["curve"][1][0], dt + wind["curve"][-1][0]) for dt in starts]
        self.assertEqual(intervals, [(int(x), int(y)) for x, y in ranges])
        self.assertEqual(len(intervals), 3)
        self.assertEqual({b["delay"] for b in wind["bindings"] if b["layer"] == "wake"}, {14})
        for start, end in intervals:
            self.assertTrue({start, start+14, end}.issubset(TICKS["leap"]))
        for key, moments in MOMENTS.items():
            rendered = re.search(r"^  " + key + r":\[\[(.*)\]\]", self.template, re.M)
            self.assertEqual([int(x) for x in re.findall(r"(\d+),'", rendered[1])], moments)

    def test_report_embedding_and_portable_retest_targets(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            dest = root / "gallery"
            dest.mkdir()
            payload = {"title": self.doc["label"], "notice": "</script>"}
            (dest / "report.json").write_text(json.dumps(payload), encoding="utf-8")
            common.page(root, SERIES)
            page = (dest / "index.html").read_text(encoding="utf-8")
        data = re.search(r'id="payload">(.*?)</script>', page)[1]
        self.assertEqual(json.loads(data), payload)
        self.assertNotIn("__LEAP_REPORT__", page)
        self.assertIn("../../fidelity871/gallery/index.html", page)
        for fragment in ("", "#front-235", "#top-183"):
            self.assertIn(f'href="previous/index.html{fragment}"', page)
        self.assertIn('href="puff88.mp4"', page)
        self.assertIn('href="puff88-shader.mp4"', page)
        self.assertNotIn("听雨", page)


if __name__ == "__main__":
    unittest.main()
