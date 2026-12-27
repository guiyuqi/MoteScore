from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import allocation_report as a


def sample(at, amount, name="X", stack=("f",)):
    return a.Sample(at, amount, "main", name, "other", "", stack)


class AllocationTests(unittest.TestCase):
    def test_half_open_sparse_and_missing(self):
        rows = [sample(1, 1), sample(2, 100, stack=()), sample(3, 1)]
        self.assertEqual(a.cut(rows, 1, 3), rows[:2])
        self.assertEqual(a.cut(rows, 3, 4), rows[2:])
        result = a.weighted(rows)
        self.assertEqual((result["weightBytes"], result["missingStacks"]), (102, 1))
        self.assertLess(result["effectiveSamples"], 1.1)
        self.assertEqual(a.weighted(rows[1:2])["evidence"], "missing")
        self.assertEqual(a.weighted([])["evidence"], "none")
        with self.assertRaises(ValueError):
            a.cut(rows, 10, 9)

    def test_weighted_stack_order_and_distinct_callers(self):
        rows = [sample(2, 2), sample(3, 1), sample(4, 100, stack=("f", "parent"))]
        keys = a.sites(rows, 2)
        self.assertEqual([x["samples"] for x in keys], [1, 2])
        self.assertEqual(keys[0]["weightBytes"], 100)
        self.assertEqual(a.split(rows, "thread")[0]["weightBytes"], 103)

    def test_alert_clips_previous_second_and_never_adds_pauses(self):
        rows = [sample(n*10**6, 1) for n in (999, 1000, 1999, 2000, 2119, 2120)]
        flight = (None, rows, [(1990*10**6,2050*10**6),(2060*10**6,2110*10**6)], [])
        fs = [{"completeMs": 2000}, {"completeMs": 2120}]
        gap = dict(tick=1, stage="服务端推进", phase="播放", intervals=dict(elapsedMs=120))
        r = a.incident(1, "play", gap, fs, flight, 0)
        self.assertEqual((r["samples"], r["before"]["samples"]), (2, 2))
        self.assertEqual(r["gcOverlapMs"], 50)
        self.assertFalse(r["gcMatched"])

    def test_whole_tick_counter_is_independent(self):
        w = a.Window()
        w.add((None, [], [], []), [dict(commands=1, main=dict(allocatedBytes=4096))], 1, 2, 0)
        self.assertEqual(w.summary()["mainKiBTick"], 4)
        self.assertEqual(w.summary()["samples"], 0)
        w.add((None, [], [], []), [dict(commands=1, main={})], 2, 3, 0)
        self.assertIsNone(w.summary()["mainKiBTick"])

    @patch.object(a.clocktrace, "analyze", return_value=dict(stalls=[], longest=dict(elapsedMs=50)))
    @patch.object(a.jfr_report, "correlate", return_value=dict(startNs=0, endNs=100, pidMatched=True,
                                                              status="full", wallSpreadMs=.5))
    def test_local_replay_and_phase_boundary(self, correlate, clock):
        fs = [dict(commands=1, main={}, serverMs=0), dict(commands=0, main={}, serverMs=.00005)]
        runs = [(1, "local", dict(plan=dict(id="L")), {}),
                (2, "play", dict(plan=dict(id="A"), fences=fs), dict(duration=1))]
        flight = (dict(sha256="sha"), [sample(50, 88)], [], [])
        group, spans = a.analyze(flight, runs)
        self.assertEqual((group["serverRuns"], group["runs"], group["commands"]), (1, 2, 1))
        self.assertEqual([p["samples"] for p in group["phases"]], [0, 1])
        self.assertEqual(spans, [(0, 100)])
        with self.assertRaises(ValueError):
            a.analyze(flight, runs+runs)
        correlate.return_value["status"] = "clock-drift"
        with self.assertRaises(ValueError):
            a.analyze(flight, runs)

    @patch.object(a.subprocess, "run")
    def test_missing_or_foreign_flight(self, run):
        with TemporaryDirectory() as temp:
            d = Path(temp)
            (d/"lab.jfr").write_bytes(b"test")
            a.checkpoint.save(d/"archive.json", dict(sha256=a.checkpoint.sha(d/"lab.jfr")))
            a.checkpoint.save(d/"jvm.json", dict(pid=42, args=[]))
            for pid, lost in ((43, 0), (42, 1)):
                run.return_value.stdout = f"meta\t1\t100\t{pid}\t{lost}\n"
                with self.assertRaises(ValueError):
                    a.read_flight(d, dict(args=[]))
            (d/"lab.jfr").write_bytes(b"changed")
            with self.assertRaises(ValueError):
                a.read_flight(d, dict(args=[]))

    def test_offline_output_escaped(self):
        with TemporaryDirectory() as temp:
            d = Path(temp)
            payload = dict(label="</script><b>")
            a.publish(payload, d)
            self.assertEqual(a.load(d/"summary.json"), payload)
            self.assertNotIn(payload["label"], (d/"index.html").read_text())

    def test_bad_batch_and_duplicate_rejected(self):
        for ids in (["../x"], ["20261227-131342-545564"]*2):
            with self.assertRaises(ValueError):
                a.main(ids+["--out", "/tmp"])


if __name__ == "__main__":
    unittest.main()
