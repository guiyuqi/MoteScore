"""Offline regression checks for repeated markers and incomplete phase evidence."""
import json
import os
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from examples import risk861 as review


class LifetimeReceipts(unittest.TestCase):
    def test_duplicate_samples_preserve_peak_without_inventing_missing_tick(self):
        row = review.alive(dict(fences=[{}] * 107, samples=[
            dict(tick=tick, alive=n, pending=0)
            for tick, n in ((103, 41), (105, 55), (105, 46), (106, 43))]))
        self.assertEqual(row["peak"], 55)
        self.assertEqual(row["t105"], [55, 46])
        self.assertEqual(row["multiple"], {"105": [55, 46]})
        self.assertEqual(row["over"], [dict(t=105, alive=55)])
        self.assertIn(104, row["missing"])

    def test_admitted_span_rounds_down_and_never_extends_an_empty_event(self):
        self.assertEqual(review.phase_ticks([123, 125, 195]), (123, 137, 159, 180, 196))
        self.assertEqual(review.phase_ticks([125]), (125, 125, 125, 125, 126))
        with self.assertRaises(ValueError):
            review.phase_ticks([])

    def test_document_preserves_retest_and_historical_holes(self):
        ledger = json.loads(review.LEDGER.read_bytes())
        history = ledger["historical"]["live"]
        self.assertEqual([r["t105"] for r in history], [[55, 46], [46], []])
        self.assertEqual(ledger["replay"]["summary"]["clocks"], 8)
        self.assertEqual([r["pack"] for r in ledger["pair"]["live"]],
                         [review.BASE, review.CANDIDATE, review.BASE])
        self.assertEqual(ledger["pair"]["interruption"]["resumeExitCode"], 0)
        self.assertEqual(ledger["changed"], 18)
        prior = ledger["events"]
        self.assertEqual(prior["totals"]["completeDetail"]["missing"], [0]*5)
        self.assertEqual(prior["totals"]["shader"]["missing"][1:], [144]*4)
        self.assertEqual(sum(len(w["modes"]["retest"]["detail"]["images"])
                             for w in prior["works"].values()), 105)
        for work in prior["works"].values():
            for mode in work["modes"].values():
                for evidence in mode.values():
                    pairs = [(p["event"], p["tick"]) for p in evidence["detail"]]
                    self.assertEqual(len(pairs), len(set(pairs)))
                    for j in range(5):
                        self.assertEqual(sum(evidence[key][j] for key in ("missing", "measured", "uncertain")), 9)

    @unittest.skipUnless(os.getenv("MCFX_RISK861_STUDY"), "需原始复测目录")
    def test_recompute_from_recorded_server_clocks(self):
        root = Path(os.environ["MCFX_RISK861_STUDY"])
        report = review.analyze(root)
        self.assertEqual(review.encode(report), review.LEDGER.read_bytes())
        review.validate_gallery(root / "gallery", report)
