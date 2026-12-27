"""Cross-check the protected moon against the unmodified Observer captures."""
import io
import json
import os
from pathlib import Path
import unittest
from zipfile import ZipFile


@unittest.skipUnless(os.environ.get("MCFX_BRUSH_STUDY"), "需要 0.69 的 Observer 实拍")
class MoonCapture(unittest.TestCase):
    def test_moon_against_original_front_captures(self):
        from PIL import Image

        root = Path(os.environ["MCFX_BRUSH_STUDY"])
        measured = json.loads((root / "koi68.json").read_bytes())["moon"]
        ticks = [199, 211, 216, 221]
        rect = (712, 207, 846, 340)
        self.assertEqual(measured["ticks"], ticks)
        self.assertEqual(measured["rect"], list(rect))
        self.assertEqual((measured["view"], measured["base"], measured["threshold"]), ("front", 1, 32))
        counts = {}
        with ZipFile(root / "moon/profile.zip") as archive:
            for key, name in zip("ABC", ("flow_a", "flow_c", "moon69")):
                def pixels(tick):
                    filename = f"{tick:04}.png"
                    raw = archive.read(f"{key}/front/exact/{filename}")
                    self.assertEqual(raw, (root / "gallery/frames" / name / "front" / filename).read_bytes())
                    with Image.open(io.BytesIO(raw)) as frame:
                        self.assertEqual(frame.size, (1280, 720))
                        return frame.crop(rect).convert("RGB").tobytes()

                base = pixels(1)
                counts[name] = []
                for tick in ticks:
                    frame = pixels(tick)
                    # Use the raw RGB bytes independently of the report's ImageChops mask.
                    count = sum(any(abs(frame[p+c] - base[p+c]) > 32 for c in range(3))
                                for p in range(0, len(frame), 3))
                    counts[name].append(count)
        self.assertEqual(counts, measured["counts"])

        # Compare all four moments together. Random lifetimes vary between takes.
        def deviation(name):
            return sum(abs(a-b) for a, b in zip(counts["flow_a"], counts[name]))

        self.assertLess(deviation("moon69"), deviation("flow_c"))
