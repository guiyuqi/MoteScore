"""Stage pairing, directional vetoes and exact receipt replay for 0.89.1."""
from pathlib import Path
import os
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from examples import isolated891 as probe


class Match(unittest.TestCase):
    def test_union_of_local_offsets_is_complete_in_both_environments(self):
        _, plan = probe.preflight()
        self.assertEqual(plan["images"], 528)
        self.assertEqual(plan["ticks"], [
            1,93,102,105,111,117,135,144,147,153,159,183,192,195,201,207,222,225,231,234,240,246])
        self.assertTrue(set(plan["clock"]) <= set(plan["ticks"]))
        starts = plan["start"]
        partial = probe.phase_plan(starts, anchors=[93,135,222], clock=(), duration=240, cap=7)
        self.assertEqual(partial["ticks"], [1,93,102,105,111,117])
        self.assertEqual(partial["phase"], [93])
        self.assertEqual([r["reason"] for r in partial["omitted"]], ["capacity","duration"])
        for invalid in [{"a":[]}, {"a":[0],"b":[0,1]}, {"a":[-2]}, {"a":[True]}]:
            with self.assertRaises(ValueError):
                probe.phase_plan(invalid)

    def test_same_work_tick_would_measure_the_wrong_pose(self):
        _, plan = probe.preflight()
        frames = {}
        for key, lags in plan["start"].items():
            for layer, lag in zip(probe.stems.LAYERS, lags, strict=True):
                for view in probe.p.VIEWS:
                    for t in plan["ticks"]:
                        n = 1 if t-lag in plan["phase"] else 80
                        frames[key,layer,view,t] = dict(sites=255,missing=n,longestPx=n)
        rows = probe.views(frames, plan["start"],plan["phase"])
        self.assertEqual(len(rows),24)
        self.assertTrue(all(not r["loss"] for r in rows.values()))
        # One damaged sample on one camera must not be hidden by the other 95.
        key = "pf89_c","east_stem","detail",246
        frames[key]["longestPx"] = 20
        rows = probe.views(frames, plan["start"],plan["phase"])
        self.assertEqual(rows["pf89_c/east_stem/detail"]["loss"], ["longestPx"])
        del frames[key]
        with self.assertRaises(KeyError):
            probe.views(frames, plan["start"],plan["phase"])

    def test_detect_a_local_failure_and_a_reversal_in_the_repeat(self):
        mode = {}
        for render in probe.p.MODES:
            repeat, views = {}, {}
            for key in probe.stems.ORDER[1:]:
                for member in probe.stems.LAYERS:
                    repeat[key+"/"+member] = dict(old=dict(gapRate=-.1,longestPx=0),
                                                   new=dict(gapRate=-.2,longestPx=-.1))
                    for view in probe.p.VIEWS:
                        views[f"{key}/{member}/{view}"] = dict(loss=[],delta=dict(gapRate=-.1,longestPx=0))
            mode[render] = dict(repeat=repeat,views=views)
        self.assertTrue(all(v["eligible"] for v in probe.decisions(mode).values()))
        mode["shader"]["views"]["pf89_b/stem/detail"] = dict(loss=["gapRate"], delta=dict(gapRate=.2,longestPx=0))
        mode["vanilla"]["repeat"]["pf89_c/mid_stem"]["new"]["gapRate"] = .1
        flags = probe.decisions(mode)
        self.assertFalse(any(v["eligible"] for v in flags.values()))
        self.assertEqual(flags["pf89_b"]["opposed"],["pf89_b/stem/detail/gapRate"])
        self.assertEqual(flags["pf89_c"]["repeatReversals"], ["vanilla/mid_stem/gapRate"])


@unittest.skipUnless(os.getenv("MCFX_FLOCK90_STUDY"), "需要蒲风 0.89.1 定向实拍")
class Archive(unittest.TestCase):
    def test_real_photos_rerun_in_place_without_extracting(self):
        result = probe.analyze(Path(os.environ["MCFX_FLOCK90_STUDY"]))
        self.assertEqual(probe.p.encode(result), probe.LEDGER.read_bytes())
        for mode in result["modes"].values():
            self.assertEqual(mode["receipt"]["frames"], 264)
            self.assertEqual(len(mode["views"]), 24)
            self.assertEqual(len(mode["phase"]), 6)
            self.assertTrue(all(v["candidate"]["samples"]==16 for v in mode["phase"].values()))
