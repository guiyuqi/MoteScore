"""Check the gallery's click targets against the authored schedules, without a capture."""
import json
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory
import unittest

EXAMPLES = Path(__file__).resolve().parents[1] / "examples"
sys.path.insert(0, str(EXAMPLES))
from hall87_report import MOMENTS, SERIES, TICKS, common


class HallGallery(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.template = (EXAMPLES / "hall87_gallery.html").read_text(encoding="utf-8")
        cls.doc = json.loads((EXAMPLES / "hall87.mcfx.json").read_bytes())

    def test_three_lanes_match_the_original_pulses_and_layers(self):
        ranges = re.findall(r'data-start="(\d+)" data-end="(\d+)"', self.template)
        times = []
        for e in self.doc["emitters"]:
            if e["id"].endswith("_wave"):
                s = e["schedule"]
                ticks = range(s["start_tick"], s["end_tick"], s["interval_ticks"])
                times.append((ticks[0], ticks[-1]))
        self.assertEqual(sorted(times), [(int(x), int(y)) for x, y in ranges])
        self.assertEqual(len(times), 3)
        for start, _ in times:
            self.assertIn(start, MOMENTS["leap"])
            self.assertTrue({start, start+1, start+2}.issubset(TICKS["leap"]))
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
        self.assertIn("../../risk861/gallery/index.html", page)
        for fragment in ("", "#pair", "#events"):
            self.assertIn(f'href="previous/index.html{fragment}"', page)
        self.assertIn('href="hall87.mp4"', page)
        self.assertIn('href="hall87-shader.mp4"', page)
        self.assertNotIn("听雨", page)


if __name__ == "__main__":
    unittest.main()
