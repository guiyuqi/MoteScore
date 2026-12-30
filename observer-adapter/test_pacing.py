"""Intervals measure the GL call, not display latency. No game needed."""
import copy
import os
from pathlib import Path
import unittest

import client_study
import isolation
import pacing


def raw():
    def row(tick, start, duration):
        # Render 1 ms, blit 2, events 1 each, limit 3, task 1, residue 1.
        parts = (1, 3, 3, 4, 4, duration-6, duration-6, duration-5, duration-5, duration-2,
                 duration-2, duration-1)
        return dict(tick=tick, elapsedMs=start+duration, intervalMs=duration, renderMs=1,
                    swapMs=duration-8, sync=dict(focused=True, limit=120, duplicate=False,
                    ns=[x*1000000 for x in parts]))
    return dict(frames=[row(0, 0, 20), row(3, 20, 140), row(4, 160, 20)],
                fences=[dict(tick=n, packets=3, elapsedMs=b, networkMs=a, queueMs=b-a)
                        for n, (a,b) in enumerate([(10,18), (26, 158.6), (34,159), (35,159.5), (166,179)])],
                pacing=dict(refreshHz=165, fullscreen=False, version=1), width=1280, height=720,
                particles="ALL", maxFps=120, vsync=False)


class FrameSync(unittest.TestCase):
    def test_same_clock_not_tick_label_and_no_double_count(self):
        d = pacing.analyze(raw())
        self.assertEqual([(x["kind"], x["tick"]) for x in d["alerts"]], [("gap",1), ("frame",3)])
        gap, frame = d["alerts"]
        self.assertEqual(gap["frames"], [1])
        self.assertAlmostEqual(gap["stageMs"]["swap"], 128)
        self.assertEqual(gap["stageMs"]["pollBefore"], 0)
        self.assertEqual(frame["stageMs"]["swap"], 130)
        self.assertEqual(frame["stageMs"]["other"], 1)
        self.assertAlmostEqual(sum(gap["stageMs"].values())+gap["missingMs"],gap["queueMs"])
        self.assertEqual(sum(frame["stageMs"].values()), 140)
        self.assertEqual(d["worst"]["tick"], 1)
        self.assertEqual(len(d["longQueues"]), 3)
        self.assertEqual(d["limits"], {"120":3})

    def test_single_poll_shader_signature_requires_consistent_absence(self):
        r = raw()
        for frame in r["frames"]:
            frame["sync"]["ns"][2:4] = [-1, -1]
        with self.assertRaises(ValueError):
            pacing.analyze(r)
        d = pacing.analyze(r, True)
        self.assertNotIn("pollBefore", d["stages"])
        self.assertEqual(d["stages"]["other"]["p95"], 2)
        self.assertEqual(d["stages"]["swap"]["p95"], 130)
        self.assertEqual(sum(d["alerts"][1]["stageMs"].values()), 140)
        r["frames"][1]["sync"]["ns"][2] = 3000000
        with self.assertRaises(ValueError):
            pacing.analyze(r, True)

    def test_partial_and_duplicate_marks_are_missing(self):
        r = raw()
        for bad in ({"duplicate":True},{"ns":[-1]*12}):
            x = copy.deepcopy(r)
            x["frames"][1]["sync"].update(bad)
            d = pacing.analyze(x)
            self.assertEqual(d["missing"],1)
            self.assertIsNone(d["alerts"][1]["stageMs"])
            self.assertAlmostEqual(d["worst"]["missingMs"],132.6)
        for row in r["frames"]:
            row.pop("sync")
        with self.assertRaises(ValueError):
            pacing.analyze(r)

    def test_pre_epoch_arrival_preserves_unobserved_prefix(self):
        d=raw()
        d["fences"]=[dict(tick=0,packets=0,networkMs=-.6399,elapsedMs=.1967,queueMs=.8366)]
        a=pacing.analyze(d)["worst"]
        self.assertEqual(a["missingMs"],.6399)
        self.assertEqual(a["stageMs"]["render"],.1967)
        d["fences"][0].update(networkMs=-1,queueMs=-1)
        with self.assertRaises(ValueError):
            pacing.analyze(d)

    def test_invalid_marks_and_overlaps_are_rejected(self):
        for i,v in ((0,-2),(0,0),(1,4000000),(5,9999999999),(8,False)):
            r = raw()
            r["frames"][1]["sync"]["ns"][i] = v
            with self.assertRaises(ValueError):
                pacing.analyze(r)
        for key, v in (("queueMs",1), ("networkMs",-1), ("elapsedMs",float("nan"))):
            r = raw()
            r["fences"][2][key] = v
            with self.assertRaises(ValueError):
                pacing.analyze(r)

    def test_window_boundaries_and_multiple_frames(self):
        r = raw()
        r["fences"] = [dict(tick=0,packets=0,elapsedMs=199,networkMs=10,queueMs=189)]
        d = pacing.analyze(r)["worst"]
        self.assertEqual(d["missingMs"],19)
        self.assertAlmostEqual(sum(d["stageMs"].values()),170)
        self.assertEqual(d["frames"],[1])

    def test_launch_flags_are_isolated(self):
        self.assertEqual(client_study.treatment_for("full"),(2,None))
        old = dict(os.environ)
        with isolation.environment("complementary", pacing="shader-vsync"):
            self.assertEqual(os.environ["MCFX_PACING"],"shader-vsync")
            self.assertEqual(os.environ["MCFX_PHASES"],"1")
        self.assertEqual(old,dict(os.environ))
        with self.assertRaises(ValueError):
            pacing.display("daily")
        for profile in pacing.PROFILES:
            r = raw()
            p = dict(profile=profile, pacing=pacing.display(profile))
            if profile.removeprefix("shader-") != "window":
                with self.assertRaises(ValueError):
                    pacing.check_settings(r,p)
            r.update(maxFps=p["pacing"]["fps"],vsync=p["pacing"]["sync"])
            r["pacing"]["fullscreen"] = p["pacing"]["fullscreen"]
            pacing.check_settings(r,p)
            r.pop("pacing")
            with self.assertRaises(ValueError):
                pacing.check_settings(r,p)

    @unittest.skipUnless(os.getenv("MCFX_PACING_STUDY"), "需要原始收据")
    def test_archive(self):
        root = Path(os.environ["MCFX_PACING_STUDY"])
        d = isolation.read(root/"pacing.json")
        self.assertEqual(pacing.summary(copy.deepcopy(d["groups"])),d["matrix"])
        for g in d["groups"]:
            out = isolation.session_dir(isolation.group(root,g["index"]))/"client-00"
            for row in (g["warmup"], *g["runs"]):
                raw_file = out/f'live-{row["index"]:03}'/"raw.json"
                self.assertEqual(isolation.checkpoint.sha(raw_file),row["rawSha256"])
                self.assertEqual(pacing.analyze(isolation.read(raw_file),g["profile"].startswith("shader-")),row["pacing"])
        self.assertEqual(pacing.page(d), (root/"index.html").read_text())
