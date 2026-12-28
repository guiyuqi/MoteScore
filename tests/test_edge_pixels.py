"""Validate 0.73 interval tracking and the relationship to the two Observer films."""
from collections import Counter
from copy import deepcopy
import csv
import gzip
import hashlib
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
import edge73_report as report
import edge_pixels as ep
import temporal_pixels as tp


def horizontal(x=100, y=180):
    return np.column_stack((x+2*np.arange(256), np.full(256, y)))


class TailIntervals(unittest.TestCase):
    def test_padded_endpoints_and_radius(self):
        line = horizontal()
        # Midpoints at 101, 103, ... 609. Both points exactly 6 px away count.
        stats, _ = ep.interval_stats(line, cKDTree([[109, 180]]), 1)
        self.assertEqual(stats["sites"], 255)
        self.assertEqual(stats["missing"], 248)
        self.assertEqual(stats["arcRange"], [8, 255])
        self.assertEqual(stats["longestPx"], 494)
        self.assertAlmostEqual(stats["longestArc"], 247/255, places=6)
        covered, _ = ep.interval_stats(line, cKDTree(line), 1)
        self.assertEqual(covered["arcRange"], [0, 0])
        self.assertEqual(covered["maxRun"], 0)
        with self.assertRaisesRegex(ValueError, "256"):
            ep.interval_stats(line[:-1], cKDTree(line), 2)

    def test_pair_only_visible_intervals_and_reset_on_a_cut(self):
        empty = cKDTree([[900, 350]])
        _, state = ep.interval_stats(horizontal(), empty, 154)
        # x positions 1, 3 and 5 have clipped search discs.
        stats, state = ep.interval_stats(horizontal(0), empty, 155, state)
        self.assertEqual((stats["sites"], stats["pairs"], stats["repeated"]), (252, 252, 252))
        self.assertEqual(stats["maxRun"], 2)
        stats, state = ep.interval_stats(horizontal(), empty, 156, state)
        self.assertEqual((stats["pairs"], stats["repeated"]), (252, 252))
        self.assertEqual(state[2][:4].tolist(), [1, 1, 1, 3])
        stats, _ = ep.interval_stats(horizontal(), empty, 158, state)
        self.assertEqual((stats["pairs"], stats["repeated"], stats["maxRun"]), (0, 0, 1))

    def test_separate_tail_indices_exposures_views_and_works(self):
        observe = ep._capture()
        high, low = horizontal(), horizontal(y=220)

        def frame(tick, points, **kwargs):
            row = dict(group="rush", view="front", id="edge_a", tick=tick)
            row.update(kwargs)
            observe(row, (high, low), cKDTree(points))
            return [row["arcs"][k]["maxRun"] for k in ep.TAILS]

        self.assertEqual(frame(154, high), [0, 1])
        self.assertEqual(frame(155, high, group="echo"), [0, 1])
        self.assertEqual(frame(155, high, view="detail"), [0, 1])
        self.assertEqual(frame(155, high, id="edge_c"), [0, 1])
        self.assertEqual(frame(155, high), [0, 2])
        self.assertEqual(frame(156, low), [1, 0])

    def test_pool_counts_without_carrying_unselected_neighbours(self):
        rows = []
        for name in ep.FISH:
            for n, sites in enumerate((2, 2, 6), start=1):
                counts = dict(tailSites=sites, tailMissing=2, samples=sites, changes=1, changeSum=.5)
                arc = dict(maxRun=n, longestArc=.15, longestPx=3., pairs=10, repeated=3)
                rows.append(dict(id=name, tick=n, group="echo", view="top", counts=counts,
                                 arcs=dict(tail_low=arc)))
        single = ep._summarize(rows, [3])["edge_c"]
        self.assertIsNone(single["variation"])
        self.assertIsNone(single["repeatRate"])
        self.assertEqual(single["maxRun"], 1)
        pair = ep._summarize(rows, iter([2, 3]))["edge_b"]
        self.assertEqual(pair["maxRun"], 2)
        self.assertEqual(pair["repeatRate"], .3)
        self.assertEqual(pair["tailGap"], .5)
        self.assertEqual(pair["worst"], dict(tick=2, group="echo", view="top"))

    def test_capture_order_and_fixed_windows(self):
        self.assertEqual(len(ep.SHOTS), 32)
        self.assertFalse(set(ep.SLOW).intersection(ep.FAST))
        groups = [dict(name=name, ids=[dict(id=k) for k in ids], shots=ep.SHOTS)
                  for name, ids in report.EDGE]
        cameras = dict.fromkeys(ep.VIEWS)
        groups[-1]["shots"] = ep.SHOTS[:-1]
        with self.assertRaisesRegex(ValueError, "快刻"):
            ep.measure(None, groups, cameras, {})
        groups[-1]["ids"] = groups[2]["ids"]
        with self.assertRaisesRegex(ValueError, "轮换"):
            ep.measure(None, groups, cameras, {})


class Receipts(unittest.TestCase):
    def test_verified_status_alone_does_not_authorize_a_changed_png(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            report.write(folder/"plan.json", dict(shots=[4]))
            report.write(folder/"verified.json", dict(verified=8, pending=[], needsRollback=False))
            passes = {}
            with ZipFile(folder/"profile.zip", "w") as z:
                z.write(folder/"plan.json", "plan.json")
                for view in report.VIEWS:
                    for mode in ("exact", "live-1"):
                        prefix = f"A/{view}/{mode}"
                        files = dict.fromkeys(("camera.json", "raw.json"), b"{}")
                        if mode == "exact":
                            files["0004.png"] = view.encode()
                        for name, body in files.items():
                            z.writestr(prefix+"/"+name, body)
                        passes[prefix] = dict(files={k: hashlib.sha256(v).hexdigest()
                                                     for k, v in files.items()})
            checkpoint = dict(plan=report.digest(folder/"plan.json"), passes=passes, timing=True,
                              avoid_save=True, quiet=True, compact=True,
                              settings=dict(width=1280, height=720, maxFps=120, particles="ALL", vsync=False))
            report.write(folder/"checkpoint.json", checkpoint)
            report.check_receipts(folder, ["demo"], [4])
            passes["A/side/exact"]["files"]["0004.png"] = passes["A/top/exact"]["files"]["0004.png"]
            report.write(folder/"checkpoint.json", checkpoint)
            with self.assertRaisesRegex(ValueError, "采集收据"):
                report.check_receipts(folder, ["demo"], [4])

    def test_gallery_manifest_requires_the_original_frame_in_the_original_slot(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            gallery = root/"gallery"
            group = dict(name="echo", folder="echo", shots=[1], ids=[dict(id="edge_b")])
            evidence, lines = {}, []
            for view in report.VIEWS:
                path = gallery/"echo/edge_b"/view/"0001.png"
                path.parent.mkdir(parents=True)
                path.write_bytes(view.encode())
                checksums = {path.name: report.digest(path)}
                evidence[f"A/{view}/exact"] = dict(files=checksums)
                lines.append(f"echo/edge_b/{view}/0001.png/{checksums[path.name]}\n")
            (root/"echo").mkdir()
            report.write(root/"echo/checkpoint.json", dict(passes=evidence))
            expected = hashlib.sha256("".join(sorted(lines)).encode()).hexdigest()
            self.assertEqual(report.gallery_sha256(gallery, [group]), expected)
            path.write_bytes(b"front")
            with self.assertRaisesRegex(ValueError, "首采原图"):
                report.gallery_sha256(gallery, [group])
            path.unlink()
            with self.assertRaisesRegex(ValueError, "缺少"):
                report.gallery_sha256(gallery, [group])

    def test_offline_report_does_not_interpret_script_tags_in_labels(self):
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

    def test_no_reusing_a_pass_or_reordering_the_movie(self):
        camera = dict(x=0, y=-55, z=6, yaw=-180, pitch=4.479, dimension="minecraft:overworld")
        hero = dict(id="hui73", sha="ab", packets=list(range(320)))
        ticks = [[n, n] for n in hero["packets"]]
        trace = hashlib.sha256(json.dumps(ticks).encode()).hexdigest()
        deployment = dict(id="hui73", sha256="ab", sourceSha256="ab", policy="auto")
        passes = [dict(plan=dict(id=str(i), mode="exact", length=320, shots=list(range(i, i+32))),
                       camera=camera, traceSha256=trace, deployment=deployment, markers=320,
                       maxTickMs=1, maxCpuMs=1, maxParticleMs=.25) for i in range(0, 320, 32)]
        meta = dict(sha256="ab", ticks=ticks, view="detail", fps=20, aim=3.15, passes=passes)
        seen = set()
        self.assertEqual(report.check_film(meta, hero, camera, seen), trace)
        with self.assertRaisesRegex(ValueError, "重复"):
            report.check_film(meta, hero, camera, seen)
        for key, value in (("traceSha256", "-"), ("camera", dict(camera, z=7)),
                           ("plan", dict(passes[0]["plan"], shots=[0]*32)),
                           ("deployment", dict(deployment, sourceSha256="bc"))):
            bad = deepcopy(meta)
            bad["passes"][0][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                report.check_film(bad, hero, camera, set())
        meta["ticks"][0][1] += 1
        with self.assertRaisesRegex(ValueError, "逐刻"):
            report.check_film(meta, hero, camera, set())

    def test_warnings_require_two_same_camera_rechecks_for_siblings(self):
        def one(key, stage, trial=1):
            return dict(group="edge", test=stage, view="top", id=key, trial=trial,
                        packets=1, longest=dict(elapsedMs=50), maxFrame=12, maxTickMs=1,
                        stalls=[], clientFrames=dict(over=[0], incidents=[]))
        initial = one("hui73", "profile")
        initial["clientFrames"].update(over=[1], incidents=[dict(tick=19, stage="渲染", ms=52)])
        initial["maxFrame"] = 52
        rows = [initial]+[one(k, "recheck", n) for k in ("hui73", "hua73") for n in (1, 2)]
        self.assertEqual(len(report.compact_runs(rows)), 5)
        rows[-1]["view"] = "front"
        with self.assertRaisesRegex(ValueError, "recheck"):
            report.compact_runs(rows)
        rows[-1]["view"] = "top"
        rows[-1]["stalls"] = [dict(tick=22, stage="主线程")]
        with self.assertRaisesRegex(ValueError, "quiet"):
            report.compact_runs(rows)


@unittest.skipUnless(os.environ.get("MCFX_EDGE_STUDY"), "需要 0.73 的 Observer 档案")
class Captures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = Path(os.environ["MCFX_EDGE_STUDY"])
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
        hero = self.groups[0]["ids"][0]
        with ZipFile(self.root/"edge/profile.zip") as z:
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

    def test_fixed_slow_and_fast_totals_ignore_exposure_cuts(self):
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
                            if t == 254:
                                self.assertEqual(arc["repeated"], int((previous[tail] & missing).sum()))
                            previous[tail] = missing


if __name__ == "__main__":
    unittest.main()
