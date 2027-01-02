"""Offline checks for comparison, resampling, evidence limits, and the sealed study."""
import json
import os
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from examples import fidelity871 as f


def sample(b, a=.2, c=.2):
    return {k:dict(contrast=x, density=x) for k,x in zip("ABC", (a,b,c))}


def lifetime(peak=7):
    return dict(limit=10, peak=peak, historicalLive=[dict(peak=peak)])


class DualFidelity(unittest.TestCase):
    def test_history_recomputes_five_specific_sign_disagreements(self):
        _, audit, plan = f.history()
        self.assertEqual((audit["measured"], audit["opposed"], audit["insufficient"]), (20,5,4))
        self.assertEqual([(r["view"], r["tick"]) for r in audit["rows"] if r["status"] == "opposed"],
                         [("front",192), ("side",183), ("side",234), ("detail",192), ("top",234)])
        self.assertEqual(plan["shots"], [123,124,126,132,133,183,184,192,193,225,226,234,235,243,298])
        self.assertEqual(plan["images"], 360)
        self.assertTrue(all(r["vanilla"] is None and r["shader"] is None for r in audit["rows"] if r["tick"]==123))

    def test_new_art_uses_own_windows_and_never_invents_coverage(self):
        values = dict(a=dict(contrast=.08), b=dict(contrast=.12))
        screens = dict(front={"0":dict(pixels=55, vanilla=values, shader=dict(a=values["b"],b=values["a"])),
                              "2":dict(pixels=90, shader=values)})
        result = f.audit_windows(screens, "a", "b")
        self.assertEqual((result["opposed"],result["insufficient"]), (1,1))
        self.assertEqual(result["rows"][0]["vanilla"], .04)
        self.assertIsNone(result["rows"][1]["vanilla"])
        plan = f.plan_retest(result,"a","b",3,2,1)
        self.assertEqual(plan["order"], ["a","b","a"])
        self.assertEqual(plan["shots"], [0])
        self.assertEqual({r["cause"] for r in plan["omitted"]}, {"budget","duration"})
        self.assertEqual(len(plan["omitted"]), len({r["tick"] for r in plan["omitted"]}))

    def test_inside_repeat_band_is_not_a_gain(self):
        self.assertEqual(f.compare_aba(100, sample(.39,.2,.35))["status"], "uncertain")
        self.assertEqual(f.compare_aba(100, sample(.21))["density"]["direction"], 0)
        self.assertEqual(f.compare_aba(100, sample(.31))["status"], "gain")
        partial = sample(.3)
        del partial["C"]
        self.assertEqual(f.compare_aba(100, partial)["status"], "insufficient")
        self.assertEqual(f.compare_aba(31, sample(.9))["status"], "insufficient")
        self.assertEqual(f.compare_aba(32, sample(float("nan")))["status"], "insufficient")

    def test_preferences_change_priority_but_never_lift_safety_blocks(self):
        rows = [f.dual_row("front",0,40,dict(vanilla=sample(.1),shader=sample(.4))),
                f.dual_row("front",1,40,dict(vanilla=sample(.5),shader=sample(.1))),
                f.dual_row("front",2,40,dict(vanilla=sample(.4)))]
        self.assertEqual(rows[0]["conflicts"], ["contrast","density"])
        self.assertEqual(rows[-1]["confidence"], "missing")
        policies = f.evaluate_dual(rows, lifetime(11))
        self.assertEqual(policies["vanilla"]["queue"][0]["tick"],0)
        self.assertEqual(policies["shader"]["queue"][0]["tick"],1)
        self.assertEqual(policies["balanced"]["primary"],2)
        for policy in policies.values():
            self.assertEqual(policy["attention"],3)
            self.assertEqual(set(policy["blockers"]), {"missing", "lifetime", "opposed"})
            self.assertEqual(policy["status"], "blocked")
        with self.assertRaises(ValueError):
            f.evaluate_dual(rows+rows, lifetime())

    def test_distinct_metrics_are_not_averaged_away(self):
        mix = sample(.6)
        mix["B"]["density"] = .05
        row = f.dual_row("top",22,100,dict(vanilla=mix, shader=sample(.7)))
        self.assertEqual(row["vanilla"]["status"],"mixed")
        self.assertEqual(row["conflicts"],["density"])
        safe = f.dual_row("top",22,100,dict(vanilla=sample(.6), shader=sample(.7)))
        self.assertEqual(f.evaluate_dual([safe],lifetime())["balanced"]["status"],"review")
        self.assertEqual(f.evaluate_dual([safe],lifetime(),[23])["balanced"]["status"], "blocked")

    @unittest.skipUnless(os.getenv("MCFX_FIDELITY871_STUDY"), "需原始双环境复测目录")
    def test_rebuild_from_sealed_archives(self):
        root = Path(os.environ["MCFX_FIDELITY871_STUDY"])
        ledger = f.analyze(root)
        self.assertEqual(f.encode(ledger), f.LEDGER.read_bytes())
        f.validate_gallery(root / "gallery", ledger)


if __name__ == "__main__":
    unittest.main()
