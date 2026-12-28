"""Projection, temporal selection and independent checks of Observer pixels."""
import hashlib
import io
import json
import os
from pathlib import Path
import sys
import unittest
from zipfile import ZipFile

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"examples"))
import temporal_pixels as tp


class TemporalPixels(unittest.TestCase):
    def test_camera_axes_and_spectator_eye(self):
        # At this eye level the optical axis intersects the spawn at y=3.15.
        front = dict(x=0, y=-57+3.15-1.62, z=8, yaw=-180, pitch=0)
        xyz = [[0, 3.15, 0], [1, 3.15, 0], [0, 4.15, 0]]
        xy = tp.project(xyz, front, 90)
        np.testing.assert_allclose(xy, [[639.5, 359.5], [684.5, 359.5], [639.5, 314.5]])
        side = dict(front, x=-8, z=0, yaw=-90)
        top = dict(front, y=front["y"]+8, z=0, pitch=90)
        np.testing.assert_allclose(tp.project([[0, 3.15, 1]], side, 90), [[684.5, 359.5]])
        np.testing.assert_allclose(tp.project([[0, 3.15, 1]], top, 90), [[639.5, 404.5]])
        with self.assertRaises(ValueError):
            tp.project([[0, 3.15, 9]], front)

    def test_gaps_borders_and_crossings(self):
        a = np.array([[0, 10], [10, 10]])
        b = np.array([[30, 10], [40, 10]])
        graph, sites = tp.samples([a, b, b])
        self.assertEqual(len(graph), 22)
        self.assertEqual(len(sites), 16)
        self.assertFalse(np.any((sites[:, 0] > 10) & (sites[:, 0] < 30)))
        self.assertEqual(sites[0].tolist(), [6, 10])

    def test_pixel_thresholds_and_blank_failure(self):
        frame = Image.frombytes("RGB", (3, 1), bytes([0, 32, 0, 33, 0, 0, 0, 0, 33]))
        base = Image.frombytes("RGB", (3, 1), bytes(9))
        self.assertEqual(tp.foreground(frame, base).tolist(), [[1, 0], [2, 0]])
        with self.assertRaises(ValueError):
            tp.blank_frames(None, dict(id="dian_c", packets=[1, 0]))
        with self.assertRaises(ValueError):
            tp.blank_frames(None, dict(id="dian_c", packets=[0, 0], views={"front": {"alive": [0, 1]}}))

    def test_empty_edges_and_dense_spots(self):
        sites = np.array([[20, 30], [60, 30], [100, 30]])
        blank = tp.counts(np.empty((0, 2)), sites, sites)
        self.assertEqual(tp.rates(blank), dict(gap=1, dense=0, outside=None))
        pixels = [[20+x, 30+y] for x in range(-4, 5) for y in range(-4, 5)]
        pixels.extend([[66, 30], [116, 30], [100, 47]])
        n = tp.counts(np.array(pixels), sites, sites)
        self.assertEqual(n, dict(samples=3, misses=1, crowded=1, pixels=84, distant=1))

    def test_motion_is_in_world_units(self):
        geom = {str(t): [dict(id="test", points=[[x, 0, t] for x in (1, 2)])] for t in [0, 2]}
        self.assertEqual(tp.velocity(geom, 2), 1)
        geom["2"][0]["id"] = "moved"
        with self.assertRaises(ValueError):
            tp.velocity(geom, 2)
        rows = {2: [[1, 1, 1]], 4: [[2, 1, 1]]}
        self.assertEqual(tp.movement(rows, [5])[5], dict(start=2, end=4, mean=.5, p90=.5))

    def test_fixed_common_curves_and_speed_selection(self):
        doc = json.loads(tp.load_centers(Path(__file__).parent))
        speed = {t: tp.velocity(doc["dian_c"], t) for t in tp.RUSH}
        self.assertEqual(sorted(speed, key=speed.get, reverse=True)[:4], [273, 161, 258, 189])
        for t in tp.ORCHID:
            self.assertEqual(len(tp.curves(doc["lan_a"], t)), 10)


@unittest.skipUnless(os.environ.get("MCFX_CLOUD_STUDY"), "需要 0.71 的 Observer 实拍")
class ObserverPixels(unittest.TestCase):
    def test_formation_and_turn_against_raw_archive(self):
        from scipy.ndimage import distance_transform_edt

        root = Path(os.environ["MCFX_CLOUD_STUDY"])
        record = json.loads((root/"lan70.json").read_bytes())
        report = record["continuity"]
        raw = tp.load_centers(root)
        self.assertEqual(hashlib.sha256(raw).hexdigest(), report["centerlinesSha256"])
        curves = json.loads(raw)
        self.assertEqual(len(record["pairedFrames"]), 108)
        self.assertEqual(record["rush"]["cameras"], record["cameras"])

        def capture(archive, filename):
            with Image.open(io.BytesIO(archive.read(filename))) as image:
                return np.asarray(image.convert("RGB"), dtype=np.int16)

        with ZipFile(root/"rush/profile.zip") as rush:
            blank = capture(rush, "A/detail/exact/0001.png")
        for group, name, tick in [("orchid", "lan_a", 212), ("rush", "dian_c", 161)]:
            stats = report[group]["views"]["detail"]
            self.assertLessEqual(stats["calibration"]["77"]["p90Px"], 2)
            self.assertLess(stats["calibration"]["77"]["p90Px"], stats["calibration"]["70"]["p90Px"])
            paths = [tp.project(line["points"], record["cameras"]["detail"])
                     for line in curves[name][str(tick)]]
            graph, sites = tp.samples(paths)
            dx, dy = np.meshgrid(np.arange(-6, 7), np.arange(-6, 7))
            disc = dx**2 + dy**2 <= 36
            gx, gy = graph.T
            mask = np.ones(blank.shape[:2], dtype=bool)
            mask[gy, gx] = False
            distances = distance_transform_edt(mask)
            with ZipFile(root/group/"profile.zip") as archive:
                plan = json.loads(archive.read("plan.json"))
                for slot, info in zip("ABC", plan["packs"], strict=True):
                    row = stats["frames"][str(tick)][info["id"]]
                    frame = capture(archive, f"{slot}/detail/exact/{tick:04}.png")
                    # Compare signed RGB deltas and literal discs, independently of the KD trees.
                    changed = np.any(np.abs(frame-blank) > 32, axis=2)
                    self.assertEqual(row["pixels"], changed.sum())
                    count = [changed[y-6:y+7, x-6:x+7][disc].sum() for x, y in sites]
                    self.assertEqual(row["samples"], len(count))
                    self.assertEqual(row["misses"], count.count(0))
                    self.assertEqual(row["crowded"], sum(n >= 46 for n in count))
                    if group == "orchid":
                        self.assertEqual(row["distant"], changed[distances > 16].sum())
                    else:
                        # The final measurement also excludes the projected eyes and fins.
                        self.assertLessEqual(row["distant"], changed[distances > 16].sum())

    def test_fast_turn_keeps_all_views_and_distinguishes_missing_and_stray_pixels(self):
        root = Path(os.environ["MCFX_CLOUD_STUDY"])
        summary = json.loads((root / "lan70.json").read_bytes())["continuity"]["rush"]
        self.assertEqual(summary["ticks"], list(tp.RUSH))
        # Select by centreline motion only, before comparing variants. A poor
        # result from a given camera must not remove that camera or that tick.
        self.assertEqual(summary["fast"], [273, 161, 258, 189])
        self.assertEqual(set(summary["views"]), {"front", "side", "top", "detail"})
        for view, records in summary["views"].items():
            for field, ticks in [("totals", tp.RUSH), ("fastTotals", summary["fast"])]:
                total = records[field]
                self.assertEqual(set(total), {"dian_c", "rush_b", "rush_c"})
                for name, row in total.items():
                    with self.subTest(view=view, name=name, field=field):
                        frames = [records["frames"][str(t)][name] for t in ticks]
                        for k in ("misses", "samples", "crowded", "distant", "pixels"):
                            self.assertEqual(row[k], sum(f[k] for f in frames))
                        self.assertAlmostEqual(row["gap"], row["misses"]/row["samples"], places=6)
                        self.assertAlmostEqual(row["outside"], row["distant"]/row["pixels"], places=6)
                        self.assertAlmostEqual(row["dense"], row["crowded"]/row["samples"], places=6)
