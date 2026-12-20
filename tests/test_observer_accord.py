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


class MeleeTelemetry(unittest.TestCase):
    def read(self, *, last="[1000000]", **kwargs):
        info = dict(score="jtest", duration=2)
        counts = dict(starts=1, done=1, max=1, events=2, records=97, hits=0, lost=1)
        counts.update(kwargs)

        def command(line):
            if line.endswith("pages.s0"):
                return json.dumps([0] * 96)
            if line.endswith("pages.s1"):
                return last
            if line.endswith("pages.e0"):
                return "[1002053, 2080]"
            return f"#score has {counts.get(line.split()[3][1:], 0)} points"

        return adapter.measure_melee(info, {}, command)

    def test_preserves_paused_records_and_lost_targets(self):
        result = self.read()
        self.assertEqual(result["slotTrace"], [0] * 96 + [1000000])
        self.assertEqual(result["eventTrace"], [2080, 1002053])
        self.assertEqual((result["lost"], result["contacts"]), (1, 0))
        self.assertNotIn("hits", result)

    def test_incomplete_or_impossible_records(self):
        for kwargs in (dict(done=0), dict(max=13), dict(events=20000),
                       dict(last="[]"), dict(last="[2000000]"), dict(last="[0, 0]")):
            with self.subTest(kwargs=kwargs), self.assertRaises(RuntimeError):
                self.read(**kwargs)

    def test_checks_name_and_clock_before_commands(self):
        for info in (dict(score="x y", duration=1), dict(score="a", duration=1086)):
            with self.subTest(info=info), self.assertRaises(ValueError):
                adapter.measure_melee(info, {}, self.fail)


class TrialTelemetry(unittest.TestCase):
    def test_signal_pages_keep_simultaneous_notifications(self):
        replies = iter(["#ev has 97 points", str([16]*96), "[512]", "#ev has 0 points"])
        record = {}
        adapter.measure_trial(dict(duration=2, accord=[dict(score="a0"),dict(score="a1")]),
                              record, lambda line: next(replies))
        self.assertEqual(record["signalsByLane"], [[16]*96+[512], []])

    def test_bad_score_overflow_truncation_and_late_event(self):
        with self.assertRaises(ValueError):
            adapter.measure_trial(dict(score="a b",duration=1),{},self.fail)
        for raw in [["#ev has 4097 points"],["#ev has 2 points","[1]"],
                    ["#ev has 1 points","[512]"],["#ev has 1 points","[]"]]:
            replies=iter(raw)
            with self.subTest(raw=raw), self.assertRaises(RuntimeError):
                adapter.measure_trial(dict(score="a",duration=1),{},lambda line: next(replies))
