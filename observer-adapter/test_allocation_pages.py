"""Boundaries are deliberately tiny to expose accidental span addition."""
import json
import os
from pathlib import Path
import tempfile
import unittest

from allocation_pages import Analysis, Recording, ns


def event(rec, start, end, thread="main", committed=0):
    rec.read("page", [str(ns(start)), str(ns(end)), thread, "9", "Medium", "33554432",
                      str(committed), "true", ""])


def capture(rec, alert=True):
    # 0..40 and 50..130 ticks. 10..120 is the distinct completion interval.
    data = dict(fences=[
        dict(tick=0, tickCostMs=40, serverMs=0, completeMs=10),
        dict(tick=1, tickCostMs=80, serverMs=50, completeMs=120, packets=0, commands=0,
             enqueueMs=95, main=dict(markerMs=15, beforeMarkerMs=25))],
        serverProbe=dict(originNs=0, offsetNs=0, safepoints=[dict(name="p", endMs=42, ms=1)],
                         schedule=[[45,0,0,0], [135,ns(14),ns(3),2]]))
    gaps = [dict(tick=1, intervals=dict(elapsedMs=111), stage="s")] if alert else []
    result = Analysis(rec)
    result.add(1, "blank", data, 1, dict(startNs=0, endNs=ns(120), wallSpreadMs=1),
               dict(endNs=ns(130)), [(ns(40),ns(42))], [], gaps)
    return result.summary()


class PageTests(unittest.TestCase):
    def test_whole_tick_completion_and_marker_parts(self):
        r = Recording(zgc=True)
        event(r, 12, 40)  # completion only
        event(r, 53, 100, "gc-old")
        event(r, 78, 125, "main", 33554432)
        event(r, 130, 145)  # right endpoint is exclusive
        r.moves = [(ns(50), ns(100), 5), (ns(50), ns(110), 7)]
        r.labels[5].append((ns(50), ns(100), "y: Concurrent Relocate"))
        p = capture(r)
        self.assertEqual(p["count"], 3)
        self.assertEqual(p["mainEvents"], 2)
        self.assertEqual((p["inside"]["ticks"],p["outside"]["ticks"]), (1,1))
        self.assertEqual(p["phases"]["tail"]["slowRate"], 1)
        self.assertEqual(p["modes"]["blank"]["slowRate"], .5)
        self.assertEqual(p["relocations"][0]["name"], "y: Concurrent Relocate")
        w = p["windows"][0]
        self.assertEqual(w["mainPageMs"], 47)
        self.assertEqual(w["completion"]["mainPageMs"], 42)
        self.assertEqual(w["pages"][2]["markerParts"],
                         dict(setup=0, beforeMarker=2, marker=15, afterMarker=30))
        self.assertEqual((w["gcMs"],w["safepointMs"]), (0,0))
        self.assertEqual((w["completion"]["gcMs"], w["completion"]["safepointMs"]), (2,1))
        self.assertEqual(w["scheduler"]["waitMs"],3)
        self.assertNotIn("linux", w)

    def test_no_pages_and_slow_tick_without_gap(self):
        p = capture(Recording(), alert=False)
        self.assertIsNone(p["inside"])
        self.assertIsNone(p["peakMainMs"])
        self.assertIsNone(p["windows"][0]["completion"])
        self.assertEqual(p["all"]["slow"],1)

    def test_no_main_page_for_worker_or_previous_tick(self):
        r = Recording(zgc=True)
        event(r, 10, 50)
        event(r, 50, 130, "gc-young")
        r.moves = [(ns(20),ns(50),8)]
        p = capture(r)
        self.assertEqual(p["inside"]["ticks"],0)
        self.assertIsNone(p["inside"]["slowRate"])
        self.assertIsNone(p["windows"][0]["mainPageMs"])
        self.assertEqual(p["windows"][0]["completion"]["mainPageMs"],40)

    def test_bracketing_samples_and_wrong_process(self):
        rows = [dict(start="a", monotonicNs=ns(t), majorFaults=i, minorFaults=i*3,
                     memoryKiB=dict(MemAvailable=2048-i*512, VmSwap=1024),
                     pressureUs={"memory.some": i*1200}) for i,t in enumerate((42,60,138))]
        with tempfile.TemporaryDirectory() as folder:
            d = Path(folder)
            (d/"host.jsonl").write_text("".join(json.dumps(row)+"\n" for row in rows))
            (d/"mcfx-memory.log").write_text(
                "[100000000ns][gc,phases   ] GC(5) y: Concurrent Relocate 50.000ms\n"
                "[100000000ns][gc,phases   ] GC(5) y: Concurrent Relocate Remset FP 50.000ms\n")
            with self.assertRaises(ValueError):
                Recording().attach(d,dict(start="b",args=[]))
            r = Recording()
            r.read("relocate",["50000000","100000000","5"])
            r.attach(d, dict(start="a",args=["-XX:+UseZGC"]))
            p = capture(r)
            self.assertEqual(p["relocations"][0]["name"],"y: Concurrent Relocate")
            h = p["windows"][0]["linux"]
            self.assertEqual((h["minorFaults"], h["majorFaults"]), (6,2))
            self.assertEqual(h["systemPressureMs"]["memory.some"],2.4)
            self.assertEqual((h["spanMs"], h["minAvailableMiB"], h["peakSwapMiB"]), (96,1,1))

    def test_rank_limit_preserves_alert_references(self):
        r = Recording(zgc=True)
        for _ in range(60):
            event(r, 0, 5, "gc")
        event(r, 128, 129)
        p = capture(r)
        self.assertEqual((p["count"], len(p["events"])),(61,49))
        self.assertEqual(p["events"][-1]["id"], p["windows"][0]["pages"][0]["id"])
        for args in ((8,7,"main",0), (7,8,"main",-1)):
            with self.assertRaises(ValueError):
                event(r, *args)

    @unittest.skipUnless(os.getenv("MCFX_PAGES_STUDY"), "optional pass67 sealed replay")
    def test_0671_sealed_comparison(self):
        report = json.loads(Path(os.environ["MCFX_PAGES_STUDY"]).read_bytes())
        groups = {g["batch"]:g for g in report["groups"]}
        g = groups["20261227-160627-923246"]
        self.assertEqual(g["recording"], "bc116484986b078434a6a8fa95e1189179da4b6260236001604c8e72b3a6e733")
        p = g["pages"]
        self.assertEqual((g["serverRuns"], p["all"]["ticks"], p["all"]["slow"]), (7,2240,2))
        self.assertEqual((p["inside"]["ticks"], p["inside"]["slow"], p["outside"]["ticks"]), (55,2,2185))
        self.assertIn(("y: Concurrent Relocate",3), [(r["name"],r["ticks"]) for r in p["relocations"]])
        self.assertEqual((p["count"], p["mainEvents"]), (18,7))
        self.assertEqual([(w["run"],w["tick"],w["gapMs"],w["mainPageMs"]) for w in p["windows"]],
                         [(1,165,961.888,910.638503),(5,269,179.797,60.979055),(6,87,111.863,None)])
        pages = [e for e in p["events"] if e["eventThread"]=="main" and e["type"]=="Medium"]
        self.assertEqual([(e["size"],e["committed"],e["nonBlocking"]) for e in pages],
                         [(33554432,33554432,True),(33554432,0,True)])
        for w, phase in zip(p["windows"], ("beforeMarker","marker")):
            ref = next(e for e in w["pages"] if e["eventThread"]=="main")
            self.assertEqual(ref["markerParts"][phase], w["mainPageMs"])
            self.assertEqual((w["commands"], w["linux"]["majorFaults"], w["gcMs"],w["safepointMs"]), (0,0,0,0))
            self.assertLess(w["completion"]["gcMs"], .04)
        p = groups["20261227-155929-930808"]["pages"]
        self.assertEqual((p["all"]["ticks"],p["all"]["slow"],p["count"]), (2240,1,0))
        self.assertAlmostEqual(p["windows"][0]["gcMs"],213.599,places=3)

    @unittest.skipUnless(os.getenv("MCFX_PAGES_LONG_STUDY"), "optional 0.68.1 full playback")
    def test_long_playback_keeps_page_and_presentation_incidents_separate(self):
        source = Path(os.environ["MCFX_PAGES_LONG_STUDY"])
        server = {g["batch"]: g for g in json.loads(source.read_bytes())["groups"]}
        client = {g["batch"]: g for g in json.loads((source.parent / "client/summary.json").read_bytes())["groups"]}
        pre, fixed = "20261227-200344-627079", "20261227-203900-202130"
        self.assertEqual(server[pre]["sha256"], server[fixed]["sha256"])
        for batch, config, gaps, slow, frames in (
                (pre, "gen-pretouch", 27, 5, 28), (fixed, "gen-fixed", 2, 1, 1)):
            g, c = server[batch], client[batch]
            self.assertEqual((g["serverJVM"], g["clientJVM"]), (config, "default"))
            self.assertEqual((g["serverRuns"], g["ticks"], g["commands"]), (113, 36160, 1012367))
            self.assertEqual((g["gaps"], len(c["gaps"]), g["pages"]["all"]["slow"]), (gaps, gaps, slow))
            self.assertEqual(len(c["incidents"]), frames)
            self.assertEqual({(r["run"], r["tick"]) for r in c["gaps"]},
                             {(w["run"], w["tick"]) for w in g["pages"]["windows"] if w["gapMs"] is not None})

        pages = server[pre]["pages"]
        w, = [w for w in pages["windows"] if (w["run"], w["tick"]) == (6, 209)]
        self.assertEqual((w["gapMs"], w["gcMs"], w["stallMs"]), (3620.074, 0, 0))
        ref, = w["pages"]
        page, = [e for e in pages["events"] if e["id"] == ref["id"]]
        self.assertEqual((page["eventThread"], page["type"], page["size"], page["committed"]),
                         ("main", "Small", 2097152, 0))
        self.assertEqual(w["mainPageMs"], 3567.156935)
        self.assertEqual(ref["markerParts"]["beforeMarker"], page["durationMs"])
        self.assertLessEqual(page["startMs"] + page["durationMs"], w["startMs"] + w["main"]["beforeParticleMs"])
        self.assertLess(w["mainPageMs"], w["tickMs"])
        self.assertGreater(w["safepointMs"] + w["mainPageMs"], w["tickMs"])
        self.assertEqual(server[fixed]["pages"]["mainEvents"], 0)
        frame = max(client[pre]["incidents"], key=lambda e: e["ms"])
        self.assertEqual((frame["run"], frame["parts"]["窗口交换"], frame["gcMs"]), (64, 1218.503, 0))


if __name__ == "__main__":
    unittest.main()
