"""Observer presentation and I/O regressions. No game or live process required."""
import hashlib
import io
import json
import os
from pathlib import Path
import tempfile
import threading
import unittest
from unittest.mock import patch

import checkpoint
import io_report as report
import memory_lab
import presentation


def host(ms, value, enabled=True):
    io_counts = dict(read_bytes=value * 4096, write_bytes=value * 8192, syscr=value, syscw=value,
                     rchar=value * 1000, wchar=value * 4000, cancelled_write_bytes=0)
    return dict(monotonicNs=ms * 1000000, pressureUs={"io.full": 250 * value},
                processIo=io_counts if enabled else None)


def display(t, state=3):
    return (t, t-1000, state, 731, 411, t * 256, t * 16)


class Spans(unittest.TestCase):
    def test_separate_io_counters_from_pressure(self):
        rows = [host(100, 0), host(550, 4), host(1070, 6)]
        s = report.storage_span(rows, 90_000_000, 20, 525)
        self.assertEqual((s["spanMs"], s["samples"]), (970, 3))
        self.assertEqual(s["ioFullMs"], 1.5)
        self.assertIsNone(s["ioSomeMs"])
        self.assertEqual(s["process"]["read_bytes"], 24576)
        self.assertEqual(s["writeMiB"], .046875)
        self.assertIsNone(report.storage_span(rows, 0, 99, 600))
        self.assertIsNone(report.storage_span(rows, 0, 551, 519.1))

    def test_legacy_does_not_infer_zero_io(self):
        rows = [host(0, 0, False), host(500, 10, False)]
        s = report.storage_span(rows, 0, 4, 470)
        self.assertEqual(s["ioFullMs"], 2.5)
        self.assertIsNone(s["readMiB"])
        self.assertIsNone(s["writeMiB"])
        self.assertIsNone(report.display_span([], 0, 1))
        self.assertEqual(report.read_display(Path("missing"), None, {})[0], [])

    def test_reversed_io_counters_rejected(self):
        for key in ("read_bytes", "write_bytes", "syscr", "cancelled_write_bytes"):
            rows = [host(0, 1), host(500, 2)]
            rows[1]["processIo"][key] = -1
            with self.assertRaisesRegex(ValueError, "倒退"):
                report.storage_span(rows, 0, 0, 500)

    def test_display_context_is_not_in_frame_evidence(self):
        rows = [display(1000), display(1125, 4), display(1250, 2)]
        span = report.display_span(rows, 1020, 1125)
        self.assertEqual((span["before"], span["after"], span["inside"]),
                         ("background", "foreground", 0))
        self.assertEqual(span["transitions"], 1)
        self.assertEqual(span["insideStates"], {})
        span = report.display_span(rows, 1050, 1230)
        self.assertEqual(span["insideStates"], {"foreground": 1})
        self.assertEqual(span["sizes"], [[731, 411]])
        self.assertEqual(span["longestSampleMs"], 125)
        self.assertEqual(span["writeMiB"], round(4000 / report.MIB, 6))
        self.assertIsNone(report.display_span(rows, 1200, 1251))

    def test_gap_frame_join_uses_real_intervals(self):
        # One frame covers the middle two gaps, despite being labelled tick 3.
        raw = dict(diagnostics=dict(startEpochMs=1000),
                   frames=[dict(elapsedMs=360, intervalMs=240, swapMs=132)],
                   fences=[dict(elapsedMs=k) for k in range(0, 490, 120)])
        event = dict(index=0, tick=3, ms=240, mode="play", parts={"窗口交换": 132},
                     stage="窗口交换区间", phase="播放", gc=dict(overlapMs=44), match="无主要 JVM 暂停重合")
        row, = report.frame_details(5, [event], {4: {}, 2: {}, 3: {}, 1: {}}, raw,
                                    [display(t) for t in [1000, 1125, 1250, 1375]], "a")
        self.assertEqual(row["relatedGaps"], [2, 3])
        self.assertTrue(row["swapDominant"])
        self.assertEqual(row["clientGcMs"], 44)
        self.assertEqual(row["window"]["inside"], 2)
        self.assertIsNone(row["gapMs"])

    def test_slow_tick_and_completion_use_different_brackets(self):
        raw = dict(diagnostics=dict(startEpochMs=1000), serverProbe=dict(originNs=500_000_000),
                   fences=[dict(elapsedMs=10), dict(elapsedMs=302, tickCostMs=90)])
        event = dict(raw="r", run=1, tick=1, phase="play", stage="服务端推进", mode="play",
                     startMs=100, gapMs=292, tickMs=90, gcMs=20, safepointMs=30, mainPageMs=71,
                     main=dict(cpuMs=3, particleMs=0), commands=0, safepoints=[], pages=[],
                     completion=dict(startMs=10, durationMs=270))
        gap = dict(intervals={"elapsedMs": 292}, gc=None)
        row, = report.tick_details(1, [event], {1: gap}, raw, [host(t, n) for n, t in
                                     enumerate([500, 599, 705, 810])], [], "r")
        self.assertTrue(row["slow"])
        self.assertEqual(row["tickIo"]["spanMs"], 106)
        self.assertEqual(row["completionIo"]["spanMs"], 310)
        self.assertEqual(row["mainPageMs"], 71)
        self.assertEqual(row["clientGcMs"], 0)
        for gaps, sha in (({}, "r"), ({1: gap}, "b")):
            with self.assertRaises(ValueError):
                report.tick_details(1, [event], gaps, raw, [], [], sha)


class Recording(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.path = self.folder/"presentation.tsv"
        self.vm = dict(pid=13, start="1024", generation="a"*32)
        self.rows = b"window 1 13 1024\r\n1000 0 3 731 411 8192 32\r\n1125 125 4 731 411 8250 64\r\n"
        self.receipt = dict(count=2, generation=self.vm["generation"],
                            sha256=hashlib.sha256(self.rows).hexdigest())

    def test_monitor_closes_the_pipe_and_seals(self):
        from unittest.mock import Mock
        proc = Mock(stdin=io.BytesIO(), stdout=io.BytesIO(self.rows), returncode=0)
        with patch.object(presentation, "launch", return_value=proc):
            with presentation.monitor(self.vm, self.folder, lambda _msg: None) as receipt:
                pass
        self.assertEqual(receipt, self.receipt)
        self.assertTrue(proc.stdin.closed and proc.stdout.closed)
        rows, issue = report.read_display(self.path, receipt, self.vm)
        self.assertIsNone(issue)
        self.assertEqual(len(rows), 2)
        self.path.write_bytes(self.rows + b"\n")
        with self.assertRaisesRegex(ValueError, "指纹"):
            report.read_display(self.path, receipt, self.vm)

    def test_reading_errors_do_not_hide_ownership_or_clock_jumps(self):
        bad = io.BytesIO(self.rows.replace(b"window 1 13", b"window 1 14"))
        ready = threading.Event()
        result = dict(count=0)
        presentation.drain(bad, self.path, self.vm, ready, result)
        self.assertTrue(ready.is_set())
        self.assertIn("error", result)
        self.path.write_bytes(self.rows)
        for receipt, vm in [(dict(self.receipt, count=3), self.vm), (self.receipt, dict(self.vm, start="2")),
                            (dict(self.receipt, generation="other"), self.vm)]:
            with self.assertRaises(ValueError):
                report.read_display(self.path, receipt, vm)
        self.path.write_bytes(self.rows.replace(b"1125", b"1400"))
        rows, reason = report.read_display(
            self.path, dict(self.receipt, sha256=checkpoint.sha(self.path)), self.vm)
        self.assertEqual(rows, [])
        self.assertIn("墙钟", reason)

    def test_host_sampling_buffer_drains_on_interruption(self):
        first = dict(host(0, 1), start="x")
        with patch.object(memory_lab, "host_sample", return_value=first):
            with self.assertRaises(RuntimeError):
                with memory_lab.monitor("1", self.folder):
                    raise RuntimeError("interrupt")
        self.assertEqual(json.loads((self.folder/"host.jsonl").read_bytes()), first)

    def test_cli_rejects_duplicate_and_unsafe_paths(self):
        key = "20261227-200344-627079"
        for args in ([key, key, "--out", str(self.folder)], ["../outside", "--out", str(self.folder)],
                     [key, "--out", str(report.lab.HOME_LAB/"tmp")]):
            with self.assertRaises(ValueError):
                report.main(args)
        self.assertFalse(any(self.folder.iterdir()))

    def test_report_escapes_unsafe_content(self):
        summary = dict(groups=[dict(label="</script><script>bad")])
        report.publish(summary, self.folder)
        self.assertNotIn("</script><script>bad", (self.folder/"index.html").read_text())
        self.assertEqual(report.load(self.folder/"summary.json"), summary)

    @unittest.skipUnless(os.getenv("MCFX_IO_STUDY"), "optional live Observer comparison")
    def test_io_study(self):
        doc = report.load(Path(os.environ["MCFX_IO_STUDY"]))
        self.assertEqual(doc["schema"], "io-presentation-1")
        groups = {g["batch"]: g for g in doc["groups"]}
        pre = groups["20261227-200344-627079"]
        self.assertEqual((pre["slowTicks"], pre["gaps"], pre["longFrames"]), (5, 27, 28))
        self.assertFalse(pre["hasWindow"] or pre["hasProcessIo"])
        w, = [r for r in pre["windows"] if r["kind"] == "tick" and (r["run"], r["tick"]) == (6, 209)]
        self.assertEqual((w["gapMs"], w["mainPageMs"], w["ioFullMs"]), (3620.074, 3567.156935, 3367.512))
        self.assertIsNone(w["readMiB"])
        self.assertTrue(any(r["kind"] == "frame" and r["run"] == 64 and r["swapMs"] == 1218.503
                            and r["swapDominant"] for r in pre["windows"]))
        self.assertEqual(groups["20261227-203900-202130"]["gaps"], 2)
        fresh = [g for g in groups.values() if g["hasWindow"] and g["hasProcessIo"]]
        self.assertTrue(fresh)
        for g in fresh:
            self.assertTrue(g["sources"]["presentation"])
            self.assertEqual(len(g["trend"]), g["runs"])
            self.assertTrue(all(t["window"]["inside"] > 0 for t in g["trend"]))
            self.assertTrue(all(t["storage"]["process"]["read_bytes"] >= 0
                                for t in g["trend"] if t["mode"] != "local"))


if __name__ == "__main__":
    unittest.main()
