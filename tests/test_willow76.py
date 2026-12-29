"""0.76 predeclared windows, independent repeats and dual-render evidence."""
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import unittest
from zipfile import ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"examples"))
import willow76_report as report
import leap_pixels as pixels
import temporal_pixels as tp

FINS = ("liu_a", "liu_b", "liu_c")
FAST = [*range(154, 160), *range(182, 188), *range(246, 259)]
SLOW = [139, 165, 173, 191, 233, 245]
SHOTS = sorted([1, *FAST, *SLOW])
TOTALS = dict(willow=9138, twig76=2022, slow76=948, turn76=948, lend76=948,
              liu_a=4546, liu_b=4546, liu_c=4546)


class SegmentedStudy(unittest.TestCase):
    def test_only_the_balance_setting_changes(self):
        first = report.read(report.source("fin_c"))
        for name, balance in zip(FINS, (None, "even", "joint"), strict=True):
            current = report.read(report.source(name))
            expected = dict(deepcopy(first), id=name, label=current["label"])
            for layer in expected["emitters"]:
                if layer["id"] in pixels.TAILS and balance:
                    layer["cadence"]["screen"]["balance"] = balance
            self.assertEqual(current, expected)

    def test_replanned_grid_keeps_old_studies_intact(self):
        self.assertEqual(report.SERIES.names, tuple(TOTALS))
        self.assertEqual(report.SHOTS, SHOTS)
        self.assertEqual({k: v[1] for k, v in report.CAPS.items()}, TOTALS)
        self.assertEqual(len(SHOTS), 32)
        self.assertEqual(set(SHOTS) - set(pixels.SHOTS), {246,247,248,249})
        self.assertEqual(set(pixels.SHOTS) - set(SHOTS), {160,161,188,189})
        self.assertEqual(report.common.LEAP_SERIES.shots, pixels.SHOTS)
        groups = [dict(name=g, ids=[dict(id=k) for k in ids], shots=SHOTS) for g, ids in report.WILLOW]
        for i, group in enumerate(groups[2:]):
            self.assertEqual(tuple(r["id"] for r in group["ids"]), FINS[i:]+FINS[:i])
        groups[3]["shots"] = pixels.SHOTS
        with self.assertRaisesRegex(ValueError, "快刻"):
            pixels.measure(None, groups, dict.fromkeys(pixels.VIEWS), {}, FINS, report.WINDOWS)

    def test_reject_unfunded_overlapping_or_lost_phases(self):
        phase = dict(start=1, end=3, floor=.96, initial=100, retained=96, donated=4, received=0,
                     policy="detail", mean_before=.3, mean_after=.2, loss_px=5)
        frames = [dict(active=0<t<3, before=.3, after=.2, removed=0, added=0) for t in range(240)]
        def checked(phases):
            data = dict(received=0, donated=0, moves=[], interpolated=0, frames=frames, phases=phases)
            layers = dict(mark=dict(screen=dict(profile="auto", balance="joint")))
            return report.common.screen_summary("slow76", dict(id="mark", screen=data), layers, 240, report.SERIES)
        self.assertEqual(checked([phase])["phases"], [phase])
        for bad in ([phase,phase], [], [dict(phase,end=2)], [dict(phase,donated=5,retained=95)],
                    [dict(phase,mean_after=.31)], [dict(phase,loss_px=13)]):
            with self.assertRaises(ValueError):
                checked(bad)

    def test_local_exposure_and_global_weighting_do_not_overwrite_each_other(self):
        frames = []
        for i, k in enumerate(FINS):
            for j, g in enumerate(("rush", "echo", "reprise")):
                for t in FAST:
                    width = {250:(75.,122.,90.),258:(132.,81.,115.)}.get(t, (145.,)*3)[j]
                    arc = dict(longestPx=width+i, missing=255 if t==253 and i==j else 20,
                               maxRun=1, longestArc=.3, pairs=0, repeated=0)
                    frames.append(dict(group=g, id=k, tick=t, view="detail",
                                       counts=dict(tailSites=10*(j+1), tailMissing=(1,4,12)[j],samples=50),
                                       arcs=dict(tail_high=arc, tail_low=dict(arc, longestPx=244.))))
        result = dict(frames=frames,method=dict(fast=FAST, slow=SLOW),fast={k:{} for k in FINS})
        report.checkpoints(result)
        self.assertEqual(len(result["sameGrid"]["ticks"]), 21)
        self.assertEqual(result["onset"]["ticks"], [246,247,248,249])
        for i, key in enumerate(FINS):
            self.assertEqual(result["fast"][key], dict(critical={"250":122.+i, "258":132.+i}, vanished=1))
            self.assertEqual(result["late"]["versions"][key]["tailGap"], round(17/60, 6))
        frames[0] = deepcopy(frames[1])
        with self.assertRaisesRegex(ValueError,"重复"):
            report.checkpoints(result)

    def test_missing_recheck_is_not_evidence_for_no_stall(self):
        first = dict(group="leap", id="twig76", test="profile", trial=1, view="top", packets=2022,
                     stalls=[], longest=dict(elapsedMs=45), maxFrame=67, maxTickMs=40,
                     clientFrames=dict(over=[1], incidents=[dict(tick=82, stage="render", ms=67)]))
        repeat = [dict(first, test="recheck", id=key, trial=i, maxFrame=30, packets=TOTALS[key],
                       clientFrames=dict(over=[0], incidents=[]))
                  for key in ("willow", "twig76") for i in (1,2)]
        with self.assertRaisesRegex(ValueError, "recheck"):
            report.common.compact_runs([first, *repeat[:-1]], report.SERIES)
        rows = report.common.compact_runs([first, *repeat], report.SERIES)
        self.assertEqual(len(rows), 5)
        self.assertEqual(rows[0]["longFrames"][0]["ms"], 67)


@unittest.skipUnless(os.environ.get("MCFX_WILLOW_STUDY"), "需要 0.76 的 Observer 原始存档")
class Captures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root = Path(os.environ["MCFX_WILLOW_STUDY"])
        cls.gallery = cls.root/"gallery"
        cls.data = report.read(cls.gallery/"report.json")
        cls.groups = cls.data["groups"]
        cls.metrics = cls.data["pixels"]

    def test_recompute_raw_alerts_original_bytes_and_aa_measurements(self):
        self.assertEqual(report.pulse.study(self.root),report.read(self.root/"pulse.json"))
        expected = report.pulse.study(self.root, self.data)
        self.assertEqual(self.data["pulse"], {k:expected[k] for k in self.data["pulse"]})
        counts = expected["counts"]
        self.assertEqual(counts["captures"],56)
        self.assertEqual(counts["alerts"], counts["frames"]+counts["receives"])
        self.assertEqual(counts["windows"], len(expected["windows"]))
        self.assertEqual(len(expected["baseline"]), 75)
        for b in expected["baseline"]:
            self.assertEqual(b["rounds"], 3)
            chosen = [r["counts"] for r in self.metrics["frames"] if r["id"]==b["id"]
                      and r["tick"] in b["ticks"] and r["view"] in b["views"]]
            self.assertEqual(len(chosen),len(b["ticks"])*len(b["views"])*3)
            self.assertEqual(b["mean"],sum(c["tailMissing"] for c in chosen)/sum(c["tailSites"] for c in chosen))
        ctl = expected["control"]
        self.assertEqual(ctl["changed"]["liu_a"], [])
        self.assertEqual(ctl["firstChange"], min(t for ticks in ctl["changed"].values() for t in ticks))
        self.assertEqual(ctl["prefixTicks"], ctl["firstChange"])
        self.assertTrue(all(t>=133 for ticks in ctl["changed"].values() for t in ticks))

    def test_frozen_budgets_original_pack_and_every_rotation(self):
        path = self.root/"schedules.json.gz"
        self.assertEqual(self.data["schedulesSha256"], report.digest(path))
        versions = json.loads(gzip.decompress(path.read_bytes()))
        self.assertEqual(report.common.schedules(versions, report.SERIES), self.data["schedules"])
        self.assertEqual(self.groups, report.read(self.root/"art.json")+report.read(self.root/"repeats.json"))
        commands = {}
        for group, (tag, names) in zip(self.groups, report.WILLOW, strict=True):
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
        self.assertEqual(self.data["baseline"]["liu_a"]["id"], "fin_c")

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
        expected = Counter((tag, slot, key, view, t) for tag, ids in report.WILLOW[2:]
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

    def test_onset_and_critical_instants_against_the_original_detail_pngs(self):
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
                    for t in (1, 246, 249, 250, 258):
                        self.assertEqual((base/f"{t:04}.png").read_bytes(), z.read(f"{prefix}/{t:04}.png"))
                    blank = tp.rgb(base/"0001.png")
                    for t in (246, 249, 250, 258):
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
