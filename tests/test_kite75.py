"""Check the fixed 0.75 comparison, including disappointing takes and warnings."""
from collections import Counter
from contextlib import redirect_stdout
from copy import deepcopy
import gzip
from hashlib import sha256
from io import StringIO
import json
import os
from pathlib import Path
import sys
import unittest
from zipfile import ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"examples"))
import kite75_report as report
import leap_pixels as pixels
import temporal_pixels as tp


FINS = ("fin_a", "fin_b", "fin_c")
FAST = [*range(154, 162), *range(182, 190), *range(250, 259)]
SLOW = [139, 165, 173, 191, 233, 245]
SHOTS = sorted([1, *FAST, *SLOW])
TOTALS = dict(kite75=9138, silk75=2022, line75=948, pair75=948, blank75=948,
              fin_a=4546, fin_b=4546, fin_c=4546)


class ContourStudy(unittest.TestCase):
    def test_sources_change_only_the_two_tail_policies(self):
        previous = report.read(report.source("fish_c"))
        self.assertEqual(report.FINS, FINS)
        for name, mode in zip(FINS, (None, "balanced", "contour"), strict=True):
            actual = report.read(report.source(name))
            expected = dict(deepcopy(previous), id=name, label=actual["label"])
            tails = {e["id"]: e["cadence"]["screen"] for e in expected["emitters"]
                     if e["id"] in ("tail_high", "tail_low")}
            self.assertEqual(len(tails), 2)
            if mode:
                for screen in tails.values():
                    screen.update(continuity=mode, max_break_px=120.)
            self.assertEqual(actual, expected)

    def test_locked_budget_rotation_and_exposures(self):
        self.assertEqual(report.SERIES.names, tuple(TOTALS))
        self.assertEqual({k: v[1] for k, v in report.CAPS.items()}, TOTALS)
        self.assertEqual(report.SHOTS, SHOTS)
        groups = [dict(name=g, ids=[dict(id=k) for k in ids], shots=SHOTS)
                  for g, ids in report.KITE]
        for i, group in enumerate(groups[2:]):
            self.assertEqual(tuple(r["id"] for r in group["ids"]), FINS[i:]+FINS[:i])
        cameras = dict.fromkeys(pixels.VIEWS)
        groups[3]["shots"] = SHOTS[:-1]
        with self.assertRaisesRegex(ValueError, "快刻"):
            pixels.measure(None, groups, cameras, {}, FINS)
        groups[3].update(shots=SHOTS, ids=groups[2]["ids"])
        with self.assertRaisesRegex(ValueError, "轮换"):
            pixels.measure(None, groups, cameras, {}, FINS)

    @staticmethod
    def exposures():
        rows = []
        for i, key in enumerate(FINS):
            for j, group in enumerate(("rush", "echo", "reprise")):
                for t in FAST:
                    # Different worst takes, an even longer lower-tail break and
                    # a neighbouring tick that must not enter either checkpoint.
                    length = {250: (80., 132., 90.), 258: (161., 100., 79.)}.get(t, (190.,)*3)[j]
                    high = dict(longestPx=length+i, missing=255 if j == i and t == 251 else 254,
                                maxRun=1, longestArc=.8, pairs=0, repeated=0)
                    counts = dict(tailSites=10*(j+1), tailMissing=(1, 4, 12)[j], samples=50)
                    rows.append(dict(group=group, id=key, tick=t, view="detail", counts=counts,
                                     arcs=dict(tail_high=high, tail_low=dict(high, longestPx=300., missing=255))))
        return dict(frames=rows, method=dict(fast=FAST), fast={k: {} for k in FINS})

    def test_worst_upper_tail_includes_regressions_and_excludes_other_cameras(self):
        trial = self.exposures()
        extra = next(r for r in trial["frames"] if r["tick"] == 251)
        trial["frames"].extend([dict(extra, tick=245), dict(extra, tick=250, view="front")])
        with redirect_stdout(StringIO()):
            report.checkpoints(trial)
        for i, key in enumerate(FINS):
            self.assertEqual(trial["fast"][key]["critical"], {"250": 132.+i, "258": 161.+i})
            self.assertEqual(trial["fast"][key]["vanished"], 1)
            self.assertEqual(trial["near258"][key], dict(longestPx=300., gap=round(17/60, 6),
                                                       takes=dict(rush=.1, echo=.2, reprise=.4)))

    def test_missing_exposure_or_duplicated_final_rotation_is_rejected(self):
        trial = self.exposures()
        trial["frames"].pop(0)
        with self.assertRaisesRegex(ValueError, "轮次"):
            report.checkpoints(trial)
        trial = self.exposures()
        trial["frames"][-1]["group"] = "rush"
        with self.assertRaisesRegex(ValueError, "三次"):
            report.checkpoints(trial)

    def test_one_long_frame_requires_both_kites_twice_and_preserves_first_take(self):
        first = dict(group="leap", id="silk75", test="profile", trial=1, view="top", packets=2022,
                     stalls=[], longest=dict(elapsedMs=45), maxFrame=67, maxTickMs=40,
                     clientFrames=dict(over=[1], incidents=[dict(tick=82, stage="render", ms=67)]))
        runs = [first]+[dict(first, test="recheck", id=key, trial=i, maxFrame=30, packets=TOTALS[key],
                            clientFrames=dict(over=[0], incidents=[]))
                       for key in ("kite75", "silk75") for i in (1, 2)]
        with self.assertRaisesRegex(ValueError, "recheck"):
            report.common.compact_runs(runs[:-1], report.SERIES)
        compact = report.common.compact_runs(runs, report.SERIES)
        self.assertEqual(len(compact), 5)
        self.assertEqual(compact[0]["longFrames"], [dict(t=82, stage="render", ms=67)])


@unittest.skipUnless(os.environ.get("MCFX_KITE_STUDY"), "需要 0.75 的 Observer 档案")
class Captures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = Path(os.environ["MCFX_KITE_STUDY"])
        cls.gallery = cls.root/"gallery"
        cls.data = report.read(cls.gallery/"report.json")
        cls.groups = cls.data["groups"]
        cls.metrics = cls.data["pixels"]

    def test_frozen_budgets_original_pack_and_every_rotation(self):
        path = self.root/"schedules.json.gz"
        self.assertEqual(self.data["schedulesSha256"], report.digest(path))
        versions = json.loads(gzip.decompress(path.read_bytes()))
        self.assertEqual(report.common.schedules(versions, report.SERIES), self.data["schedules"])
        self.assertEqual(self.groups, report.read(self.root/"art.json")+report.read(self.root/"repeats.json"))
        commands = {}
        for group, (tag, names) in zip(self.groups, report.KITE, strict=True):
            self.assertEqual(group["name"], tag)
            self.assertEqual(tuple(r["id"] for r in group["ids"]), names)
            self.assertEqual(group["shots"], report.common.ART_SHOTS.get(tag, SHOTS))
            with ZipFile(self.root/tag/"profile.zip") as z:
                plan = json.loads(z.read("plan.json"))
                self.assertEqual(plan["shots"], group["shots"])
                self.assertEqual(tuple(p["id"] for p in plan["packs"]), names)
                for slot, item, pack in zip("ABC", group["ids"], plan["packs"]):
                    name = item["id"]
                    after = versions[name]["after"]
                    self.assertEqual(report.digest(report.pack_path(self.root/tag, name)), pack["sha256"])
                    self.assertEqual(sum(item["packets"]), TOTALS[name])
                    self.assertEqual(max(item["packets"]), after["peak"])
                    rows = report.scheduled_particles(self.root/tag, item)
                    self.assertEqual(commands.setdefault(name, rows), rows)
                    for view in pixels.VIEWS:
                        raw = json.loads(z.read(f"{slot}/{view}/exact/raw.json"))
                        self.assertEqual(raw["deployment"]["id"], name)
                        self.assertEqual(raw["deployment"]["sourceSha256"], pack["sha256"])
                        self.assertEqual(item["packets"], [r["packets"] for r in raw["fences"]])
                        self.assertEqual(item["packets"], [r["requested"] for r in raw["fences"]])
        self.assertEqual(self.data["baseline"], report.baseline(self.root, self.groups[2], commands))
        self.assertEqual(self.data["baseline"]["fin_a"]["id"], "fish_c")

    def test_both_renderers_and_all_live_warnings(self):
        hero = self.groups[0]["ids"][0]
        with ZipFile(self.root/"leap/profile.zip") as z:
            camera = json.loads(z.read("A/detail/exact/camera.json"))
        seen = set()
        for mode, directory in (("vanilla", self.root), ("shader", self.root/"shader")):
            movie = self.data["films"][mode]
            meta = report.read(directory/"film.json")
            self.assertEqual(movie["traceSha256"], report.common.check_film(meta, hero, camera, seen))
            self.assertEqual(report.digest(self.gallery/movie["file"]), meta["mp4Sha256"])
            self.assertEqual(movie["mp4Sha256"], meta["mp4Sha256"])
        self.assertEqual(len(seen), 20)
        self.assertEqual(len({m["mp4Sha256"] for m in self.data["films"].values()}), 2)
        runs = report.read(self.root/"gaps.json")["runs"]
        self.assertEqual(self.data["runs"], report.common.compact_runs(runs, report.SERIES))
        self.assertEqual([r for r in runs if r["test"] == "profile"], report.read(self.root/"diagnosis.json"))

    def test_alert_windows_retain_only_affected_live_rounds(self):
        data = report.read(self.root/"incidents.json")
        runs = self.data["runs"]
        self.assertEqual(data["liveRuns"], len(runs))
        self.assertEqual(len(data["windows"]), sum(bool(r["stalls"] or r["longFrames"]) for r in runs))
        for receipt in data["windows"]:
            group, phase, key = receipt["group"], receipt["test"], receipt["id"]
            match, = [r for r in runs if (group, phase, key, receipt["view"], receipt["trial"]) ==
                      (r["group"], r["series"], r["id"], r["view"], r["trial"])]
            events = Counter((e["kind"], e["tick"]) for e in receipt["events"])
            expected = Counter(("receive", x["t"]) for x in match["stalls"])
            expected.update(("frame", x["t"]) for x in match["longFrames"])
            self.assertEqual(events, expected)
            with ZipFile(self.root/group/(phase+".zip")) as archive:
                raw = archive.read(receipt["path"])
            self.assertEqual(sha256(raw).hexdigest(), receipt["raw"])
            for row in receipt["fences"]:
                self.assertTrue(any(abs(e["tick"] - row["tick"]) <= 40 for e in receipt["events"]))

    def test_all_exposures_present_and_critical_rates_computed_from_raw_counts(self):
        rows = self.metrics["frames"]
        self.assertEqual(self.metrics["method"]["fast"], FAST)
        self.assertEqual(self.metrics["method"]["slow"], SLOW)
        expected = Counter((tag, slot, key, view, t) for tag, ids in report.KITE[2:]
                           for slot, key in zip("ABC", ids) for view in pixels.VIEWS for t in SHOTS[1:])
        self.assertEqual(Counter((r["group"], r["slot"], r["id"], r["view"], r["tick"]) for r in rows), expected)
        for key in FINS:
            for period, ticks in (("fast", FAST), ("slow", SLOW)):
                selected = [r for r in rows if r["id"] == key and r["tick"] in ticks]
                missing = sum(r["counts"]["tailMissing"] for r in selected)
                sites = sum(r["counts"]["tailSites"] for r in selected)
                self.assertEqual(self.metrics[period][key]["tailGap"], round(missing/sites, 6))
            near = [r for r in rows if r["view"] == "detail" and r["id"] == key and r["tick"] in FAST]
            stats = self.metrics["fast"][key]
            self.assertEqual(stats["vanished"], sum(r["arcs"]["tail_high"]["missing"] == 255 for r in near))
            for tick in (250, 258):
                chosen = [r for r in near if r["tick"] == tick]
                worst = max(r["arcs"]["tail_high"]["longestPx"] for r in chosen)
                self.assertEqual(stats["critical"][str(tick)], worst)
                self.assertEqual(self.metrics[f"near{tick}"][key]["takes"], {
                    r["group"]: round(r["counts"]["tailMissing"]/r["counts"]["tailSites"], 6)
                    for r in chosen})

    def test_both_critical_instants_against_the_original_detail_pngs(self):
        # Direct circular masks at the original, unrounded projected coordinates.
        # Neither the KD-tree nor the rounded overlay defines the reference.
        geometry = json.loads(tp.load_centers(self.root))["dian_c"]
        offsets = np.array([(x, y) for x in range(-6, 7) for y in range(-6, 7) if x*x+y*y <= 36])
        for group in self.groups[2:]:
            tag = group["name"]
            with ZipFile(self.root/tag/"profile.zip") as z:
                for slot, item in zip("ABC", group["ids"]):
                    key = item["id"]
                    prefix = f"{slot}/detail/exact"
                    camera = json.loads(z.read(prefix+"/camera.json"))
                    base = self.gallery/group["folder"]/key/"detail"
                    for t in (1, 250, 258):
                        self.assertEqual((base/f"{t:04}.png").read_bytes(), z.read(f"{prefix}/{t:04}.png"))
                    blank = tp.rgb(base/"0001.png")
                    for t in (250, 258):
                        row, = (r for r in self.metrics["frames"] if r["group"] == tag and r["id"] == key
                                and r["view"] == "detail" and r["tick"] == t)
                        uv = tp.foreground(tp.rgb(base/f"{t:04}.png"), blank)
                        mask = np.zeros((tp.HEIGHT, tp.WIDTH), dtype=bool)
                        mask[uv[:, 1], uv[:, 0]] = True
                        for tail in pixels.TAILS:
                            line = tp.project(tp.curves(geometry, t)[tail], camera)
                            centers = np.rint((line[:-1]+line[1:])/2).astype(int)
                            valid = ((centers >= 6) & (centers < [tp.WIDTH-6, tp.HEIGHT-6])).all(axis=1)
                            x, y = (centers[valid, None, :]+offsets).T
                            missing = np.zeros(255, dtype=bool)
                            missing[valid] = ~mask[y, x].any(axis=0)
                            bounds = np.flatnonzero(np.diff(np.r_[False, missing, False])).reshape(-1, 2)
                            length = np.linalg.norm(np.diff(line, axis=0), axis=1)
                            longest = max((length[a:b].sum() for a, b in bounds), default=0.)
                            arc = row["arcs"][tail]
                            self.assertEqual(arc["breaks"], bounds.tolist())
                            self.assertEqual(arc["missing"], int(missing.sum()))
                            self.assertEqual(arc["longestPx"], round(float(longest), 4))


if __name__ == "__main__":
    unittest.main()
