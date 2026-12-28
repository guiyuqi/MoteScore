"""0.74 foreground overlays, fixed capture order and independent archive checks."""
from collections import Counter
from copy import deepcopy
import csv
import gzip
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

import numpy as np
from scipy.spatial import cKDTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"examples"))
import leap74_report as report
import leap_pixels as ep
import temporal_pixels as tp


class ScreenStudy(unittest.TestCase):
    def test_overlay_distinguishes_both_tails_and_cuts_streaks_between_takes(self):
        observe, overlay = ep.capture()
        x = np.arange(256)*2+10
        high = np.column_stack((x, np.full(256, 100)))
        low = high+[0, 100]

        def capture(tick, group="rush"):
            row = dict(id="fish_a", group=group, tick=tick, view="detail")
            observe(row, (high, low), cKDTree(np.vstack([high, low[100]])))
            return (row["arcs"][k] for k in ep.TAILS)

        top, bottom = capture(250)
        self.assertFalse(top["breaks"])
        self.assertEqual(bottom["breaks"], [[0, 97], [103, 255]])
        self.assertEqual(overlay["detail"][250]["tail_low"], low.tolist())
        _, repeated = capture(251)
        self.assertEqual(repeated["maxRun"], 2)
        self.assertEqual(repeated["repeated"], bottom["missing"])
        for tick, group in [(251, "echo"), (253, "rush")]:
            _, independent = capture(tick, group)
            self.assertEqual(independent["maxRun"], 1)
            self.assertFalse(independent["pairs"])

    def test_clipping_and_radius_are_respected_by_marks(self):
        observe, _ = ep.capture()
        line = np.column_stack((np.arange(256)*2, np.full(256, 90)))
        row = dict(id="fish_c", group="echo", tick=154, view="front")
        observe(row, (line, line), cKDTree([[21, 96]]))
        for arc in row["arcs"].values():
            # First three discs touch the left edge, centre #10 is exactly 6 px away.
            self.assertEqual(arc["breaks"], [[3, 10], [11, 255]])

    def test_fixed_window_and_rotation(self):
        self.assertEqual(len(ep.SHOTS), 32)
        self.assertFalse(set(ep.SLOW).intersection(ep.FAST))
        groups = [dict(name=name, ids=[dict(id=k) for k in ids], shots=ep.SHOTS)
                  for name, ids in report.LEAP]
        cameras = dict.fromkeys(ep.VIEWS)
        groups[-1]["shots"] = ep.SHOTS[:-1]
        with self.assertRaisesRegex(ValueError, "快刻"):
            ep.measure(None, groups, cameras, {})
        groups[-1]["ids"] = groups[2]["ids"]
        with self.assertRaisesRegex(ValueError, "轮换"):
            ep.measure(None, groups, cameras, {})

    def test_near_250_has_three_real_exposures_and_no_neighbouring_tick(self):
        rows = []
        for name in ep.FISH:
            for n, group in enumerate(ep.ROUNDS, 1):
                counts = dict(tailSites=10, tailMissing=n, samples=10, changes=1, changeSum=.5)
                arc = dict(maxRun=2, longestArc=.15, longestPx=3., pairs=10, repeated=3)
                rows.append(dict(id=name, tick=250, group=group, view="detail", counts=counts,
                                 arcs=dict(tail_low=arc)))
        result = ep.attention(rows+[dict(rows[0], view="front"), dict(rows[0], tick=251)])
        for r in result.values():
            self.assertEqual(r["gap"], .2)
            self.assertEqual(r["takes"], {"rush": .1, "echo": .2, "reprise": .3})
        with self.assertRaisesRegex(ValueError, "三次"):
            ep.attention(rows[1:]+[rows[-1]])

    def test_cross_layer_transfers_bind_both_ends_and_membership(self):
        a, b = "shadow", "practice"
        transfer = {"from": a, "to": b, "source": 95, "target": 96, "count": 1}
        layers = {k: dict(screen=dict(profile="repair", group="pair")) for k in [a, b]}
        frames = [dict(active=True, before=.5, after=.4, removed=0, added=0) for _ in range(240)]
        frames[96]["added"] = 1
        row = dict(id=b, screen=dict(moves=[transfer], frames=frames, interpolated=1,
                                     donated=0, received=1))
        def check():
            return report.screen_summary("share74", row, layers, 240)
        result = check()
        self.assertEqual(result["received"], 1)
        self.assertEqual(result["at"]["96"]["added"], 1)
        transfer["target"] = 94
        with self.assertRaisesRegex(ValueError, "逐刻"):
            check()
        layers[b]["screen"]["group"] = ""
        with self.assertRaisesRegex(ValueError, "跨组"):
            check()

    def test_offline_payload_keeps_hostile_label_as_text(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/"gallery").mkdir()
            label = "点睛 </script><script>wrong()</script>"
            report.write(root/"gallery/report.json", dict(label=label))
            report.page(root)
            html = (root/"gallery/index.html").read_text(encoding="utf-8")
            self.assertNotIn(label, html)
            payload = html.split('id="payload">', 1)[1].split("</script>", 1)[0]
            self.assertEqual(json.loads(payload)["label"], label)


@unittest.skipUnless(os.environ.get("MCFX_LEAP_STUDY"), "需要 0.74 的 Observer 档案")
class Captures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = Path(os.environ["MCFX_LEAP_STUDY"])
        cls.data = report.read(cls.root/"gallery/report.json")
        cls.groups = cls.data["groups"]
        cls.pixels = cls.data["pixels"]

    def test_each_image_and_trace_bound_to_its_own_take(self):
        self.assertEqual(self.groups, report.read(self.root/"art.json")+report.read(self.root/"repeats.json"))
        count = Counter()
        for group in self.groups:
            with ZipFile(self.root/group["name"]/"profile.zip") as z:
                self.assertEqual(group["shots"], json.loads(z.read("plan.json"))["shots"])
                for slot, item in zip("ABC", group["ids"]):
                    for view, values in item["views"].items():
                        prefix = f"{slot}/{view}/exact"
                        raw = json.loads(z.read(prefix+"/raw.json"))
                        self.assertEqual(item["packets"], [r["packets"] for r in raw["fences"]])
                        self.assertEqual(values["alive"], [r["alive"] for r in raw["samples"]])
                        self.assertTrue(all(r["packets"] == r["requested"] for r in raw["fences"]))
                        for t in group["shots"]:
                            path = self.root/"gallery"/group["folder"]/item["id"]/view/f"{t:04}.png"
                            self.assertEqual(path.read_bytes(), z.read(prefix+"/"+path.name))
                            count[group["folder"]] += 1
        self.assertEqual(count, dict(frames=924, echo=384, reprise=384))

    def test_schedules_films_and_performance(self):
        path = self.root/"schedules.json.gz"
        self.assertEqual(report.digest(path), self.data["schedulesSha256"])
        versions = json.loads(gzip.decompress(path.read_bytes()))
        self.assertEqual(report.schedules(versions), self.data["schedules"])
        self.assertEqual(self.data["baseline"]["fish_a"]["id"], "edge_c")
        receiver = self.data["schedules"]["share74"]["screen"]
        self.assertGreater(receiver["practice"]["received"], 0)
        self.assertEqual(receiver["practice"]["received"], receiver["shadow"]["donated"])
        broken = deepcopy(versions)
        broken["share74"]["layers"][0]["screen"]["received"] += 1
        with self.assertRaisesRegex(ValueError, "调配"):
            report.schedules(broken)
        hero = self.groups[0]["ids"][0]
        with ZipFile(self.root/"leap/profile.zip") as z:
            camera = json.loads(z.read("A/detail/exact/camera.json"))
        seen = set()
        for mode, film in self.data["films"].items():
            source = self.root/"shader" if mode == "shader" else self.root
            meta = report.read(source/"film.json")
            self.assertEqual(film["traceSha256"], report.check_film(meta, hero, camera, seen))
            self.assertEqual(report.digest(self.root/"gallery"/film["file"]), meta["mp4Sha256"])
        self.assertEqual(len(seen), 20)
        runs = report.read(self.root/"gaps.json")["runs"]
        self.assertEqual(self.data["runs"], report.compact_runs(runs))
        with (self.root/"playback.csv").open(encoding="utf-8-sig", newline="") as stream:
            table = list(csv.reader(stream))[1:]
        self.assertEqual([line[:5] for line in table],
                         [[str(r[k]) for k in ("group", "test", "id", "view", "trial")] for r in runs])
        self.assertEqual(56, sum(r["test"] == "profile" for r in runs))

    def test_screen_forecast_is_reversible_against_the_actual_frame_counts(self):
        versions = json.loads(gzip.decompress((self.root/"schedules.json.gz").read_bytes()))
        for group in self.groups[:3]:
            for item in group["ids"]:
                name = item["id"]
                chosen = self.data["schedules"][name]["screen"]
                base = versions[name]
                if name == "fish_a":
                    self.assertFalse(chosen)
                    continue
                self.assertTrue(any(s["added"] for s in chosen.values()))
                self.assertEqual(sum(s["donated"] for s in chosen.values()),
                                 sum(s["received"] for s in chosen.values()))
                for t in group["shots"]:
                    actual = item["packets"][t]
                    previous = actual
                    for layer in base["layers"]:
                        stats = chosen[layer["id"]]
                        self.assertEqual(set(stats["at"]), set(map(str, group["shots"])))
                        metric = stats["at"][str(t)]
                        self.assertEqual(metric, layer["screen"]["frames"][t])
                        self.assertLessEqual(metric["added"], layer["frames"][t]["after"])
                        previous += metric["removed"]-metric["added"]
                    self.assertGreaterEqual(previous, 0)
                    self.assertLessEqual(previous, base["before"]["peak"])
                    if name in ep.FISH:
                        a = self.groups[2]["ids"][0]
                        self.assertEqual(previous, a["packets"][t])

    def test_fixed_slow_and_fast_totals_ignore_exposure_cuts(self):
        self.assertEqual(self.pixels["near250"], ep.attention(self.pixels["frames"]))
        self.assertEqual(len(self.pixels["frames"]), 1116)
        self.assertEqual(len(self.pixels["calibration"]), 36)
        self.assertTrue(all(0 <= e["p90"] <= tp.ALIGNMENT_LIMIT and e["count"]
                            for e in self.pixels["calibration"].values()))
        for key in ep.FISH:
            for period, ticks in (("fast", ep.FAST), ("slow", ep.SLOW)):
                rows = [r for r in self.pixels["frames"] if r["tick"] in ticks and r["id"] == key]
                self.assertEqual(len({(r["group"], r["view"], r["tick"]) for r in rows}), 12*len(ticks))
                summary = self.pixels[period][key]
                total = sum(r["counts"]["tailSites"] for r in rows)
                missing = sum(r["counts"]["tailMissing"] for r in rows)
                self.assertEqual(summary["tailGap"], round(missing/total, 6))
                self.assertEqual(summary["changes"], 264 if period == "fast" else 0)
                if period == "slow":
                    self.assertIsNone(summary["repeatRate"])
                    self.assertIsNone(summary["variation"])

    def test_check_moving_intervals_against_independent_foreground_discs(self):
        # Count foreground pixels directly inside a 6 px disc. No KD-tree, no archive overlays.
        geometry = json.loads(tp.load_centers(self.root))["dian_c"]
        offsets = np.array([(x, y) for x in range(-6, 7) for y in range(-6, 7) if x*x+y*y <= 36])
        for group in self.groups[2:]:
            item = group["ids"][0]
            with ZipFile(self.root/group["name"]/"profile.zip") as z:
                for view in ep.VIEWS:
                    camera = json.loads(z.read(f"A/{view}/exact/camera.json"))
                    base = self.root/"gallery"/group["folder"]/item["id"]/view
                    blank = tp.rgb(base/"0001.png")
                    previous = {}
                    for t in (253, 254):
                        row, = (r for r in self.pixels["frames"] if r["id"] == item["id"]
                                and r["group"] == group["name"] and r["view"] == view and r["tick"] == t)
                        mask = np.zeros((tp.HEIGHT, tp.WIDTH), dtype=bool)
                        uv = tp.foreground(tp.rgb(base/f"{t:04}.png"), blank)
                        mask[uv[:, 1], uv[:, 0]] = True
                        lines = tp.curves(geometry, t)
                        for tail in ep.TAILS:
                            line = tp.project(lines[tail], camera)
                            probes = np.rint((line[1:]+line[:-1])/2).astype(int)
                            valid = ((probes >= 6) & (probes < [tp.WIDTH-6, tp.HEIGHT-6])).all(axis=1)
                            x, y = (probes[valid, None, :]+offsets).T
                            missing = np.zeros(255, dtype=bool)
                            missing[valid] = ~mask[y, x].any(axis=0)
                            arc = row["arcs"][tail]
                            self.assertEqual(arc["missing"], int(missing.sum()))
                            marker = np.zeros_like(missing)
                            for start, end in arc["breaks"]:
                                marker[start:end] = True
                            np.testing.assert_array_equal(marker, missing)
                            anchors = self.pixels["overlay"][view][str(t)][tail]
                            np.testing.assert_allclose(anchors, line, rtol=0, atol=.00501)
                            if t == 254:
                                self.assertEqual(arc["repeated"], int((previous[tail] & missing).sum()))
                            previous[tail] = missing


if __name__ == "__main__":
    unittest.main()
