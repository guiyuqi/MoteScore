"""Regression checks for the workspace Observer adapter, without a server."""
import json
from pathlib import Path
import unittest

import observer_accord as adapter


class AccordTelemetry(unittest.TestCase):
    def setUp(self):
        self.info = dict(score="joint", duration=97)
        self.lane = dict(score="joint0", id="left", start=0, end=97, casts=1, decisions=[])

    def test_names_and_bounds_precede_commands(self):
        for kwargs in (dict(score="other"), dict(id="a b"), dict(start=-1),
                       dict(end=98), dict(casts=True), dict(decisions=[-1]),
                       dict(decisions=[0]*4097)):
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                adapter.configure(self.info, [dict(self.lane, **kwargs)])
        with self.assertRaises(ValueError):
            adapter.configure(self.info, [self.lane, dict(self.lane, score="joint1")])

    def measure(self, last):
        adapter.configure(self.info, [self.lane])

        def command(line):
            if line.endswith(" p0"):
                return json.dumps([262147]*96)
            if line.endswith(" p1"):
                return last
            if "#starts" in line or "#done" in line:
                return "#score has 1 points"
            return "#score has 0 points"

        def trace(score, info, row):
            self.assertEqual((score, info), ("joint0", dict(predicted=[])))
            row.update(missing=0, extra=0, consistent=True, decisions=[])

        return adapter.measure(self.info, {}, command, trace)

    def test_tail_page_and_alignment(self):
        result = self.measure("[0]")
        self.assertEqual(result["members"][0]["ticks"], [262147]*96+[0])
        self.assertEqual(result["done"], 1)

    def test_bad_tail_fails_closed(self):
        for tail in ("", "[2,3]", "[-1]", "[2147483648]"):
            with self.subTest(tail=tail), self.assertRaises(RuntimeError):
                self.measure(tail)

    def test_optional_workspace_packs(self):
        folder = Path(__file__).resolve().parents[1] / "dist/accord"
        if not (folder / "estimates.json").exists():
            self.skipTest("requires generated demo packs")
        estimates = json.loads((folder / "estimates.json").read_text(encoding="utf-8"))
        self.assertEqual(len(estimates), 15)
        for name, data in estimates.items():
            info = dict(score="g"+name, duration=data["duration_ticks"])
            adapter.configure(info, data["battle"]["accord"])
            self.assertEqual(sum(m["casts"] for m in info["accord"]), data["casts"])
