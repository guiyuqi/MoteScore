"""Keep clock attribution independent of the rendered artwork."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import anomaly
import server_probe


def live():
    return dict(plan=dict(mode="live", length=8, id="0123456789abcdef"),
                fences=[dict(tick=t, elapsedMs=50*t + (72 if t>=6 else 0),
                             packets=int(1<=t<=4), requested=int(1<=t<=4)) for t in range(8)],
                samples=[dict(tick=t, alive=int(1<=t<=5),pending=0) for t in range(8) if t!=6],
                frames=[dict(tick=t,intervalMs=60,elapsedMs=t*50+40) for t in (0,2,5,7)])


class ClockWindows(unittest.TestCase):
    def test_all_regions_no_ghost_sample(self):
        r=anomaly.analyze(live())
        a,b,c,d,e=r["incidents"]
        self.assertEqual([x["phase"] for x in (a,b,c,d,e)],
                         ["首发前","发射期","余辉或排队","尾段缺测","消散后"])
        self.assertEqual((d["previous"],d["following"],d["alive"],d["direct"]),(5,7,None,False))
        self.assertIsNone(d["serverGcMs"])
        self.assertEqual((d["ticks"][0]["t"],d["ticks"][-1]["t"]),(2,7))
        self.assertEqual(e["alive"],0)

    def test_double_frame_and_multiple_samples(self):
        raw=live()
        raw["samples"].insert(2,dict(tick=2,alive=72,pending=2))
        raw["frames"].insert(2,dict(tick=2,intervalMs=65,elapsedMs=205,swapMs=58))
        r=anomaly.analyze(raw)["incidents"]
        self.assertEqual([x["t"] for x in r],[0,2,2,5,6,7])
        self.assertEqual(r[1]["alive"],72)
        self.assertIn("窗口交换占较大部分",r[2]["tags"])
        self.assertNotIn("窗口交换占较大部分",r[1]["tags"])

    def test_overlapping_clocks_and_bad_clock(self):
        raw=live()
        raw["frames"][1].update(watchdogMs=39)
        raw["diagnostics"]=dict(host=[[156,60],[300,120]])
        event=anomaly.analyze(raw)["incidents"][1]
        self.assertEqual(event["hostGapMs"],60)
        self.assertIn("宿主与客户端心跳同窗延迟",event["tags"])
        raw["samples"][6]["tick"]=1
        with self.assertRaises(ValueError):anomaly.analyze(raw)

    def test_distinct_runs_and_thresholds(self):
        raw=live()
        raw["frames"]=[dict(tick=2,intervalMs=50,elapsedMs=130)]
        raw["fences"][-2]["elapsedMs"]=350
        with TemporaryDirectory() as d:
            f=Path(d)/"raw.json"
            f.write_text(json.dumps(raw))
            self.assertEqual(anomaly.report([f])["events"],0)
            with self.assertRaises(ValueError):anomaly.report([f,f])

    def test_receive_and_frame_overlap_across_labels_but_never_infer_swap_start(self):
        raw=live()
        raw["fences"][6].update(networkMs=274,queueMs=98)
        raw["frames"]=[dict(tick=7,intervalMs=101,elapsedMs=373,swapMs=99),
                       dict(tick=7,intervalMs=69,elapsedMs=442,swapMs=67)]
        gap,frame,other=anomaly.analyze(raw)["incidents"]
        joined,=gap["related"]
        self.assertEqual((joined["t"],joined["index"],joined["kind"]),(7,2,"frame"))
        self.assertEqual((joined["overlapMs"],joined["queueInFrameMs"]),(100,98))
        self.assertEqual((joined["swapMinMs"],joined["swapMaxMs"]),(95.999,98.001))
        self.assertEqual(frame["related"][0]["index"],1)
        self.assertNotIn("related",other)
        del raw["fences"][6]["networkMs"]
        self.assertNotIn("queueInFrameMs",anomaly.analyze(raw)["incidents"][0]["related"][0])
        raw["frames"][0]["elapsedMs"]=473
        raw["frames"][1]["elapsedMs"]=542
        self.assertNotIn("related",anomaly.analyze(raw)["incidents"][0])

    def test_clock_reference_uses_other_ticks_in_the_same_phase(self):
        frames = [dict(stages={key:{"ms":i+1} for key in anomaly.STAGES}) for i in range(90)]
        windows = [dict(ticks=[{"t":i} for i in range(10,19)]),
                   dict(ticks=[{"t":i} for i in range(15,20)])]
        phases=["发射期"]*30+["消散后"]*19+["尾段缺测"]*41
        refs=anomaly.stage_reference(frames,windows,phases)
        self.assertEqual(refs["发射期"]["count"],20)
        self.assertEqual(refs["发射期"]["p95"]["functions"],29)
        self.assertEqual(refs["发射期"]["median"]["functions"],15.5)
        self.assertEqual(refs["消散后"],{"count":19})
        self.assertEqual(refs["尾段缺测"],{"count":41})

    def test_threshold_resolution_matches_import(self):
        raw=live()
        raw["frames"]=[dict(tick=2,intervalMs=50.000001,elapsedMs=130)]
        raw["fences"][6]["elapsedMs"]=350.000001
        events=anomaly.analyze(raw)["incidents"]
        self.assertEqual([e["kind"] for e in events],["frame","receive"])
        self.assertGreater(events[0]["ms"],50)
        self.assertGreater(events[1]["ms"],100)

    def test_stages_cpu_optional_and_missing_stages(self):
        row=[7]+[v for i in range(1,8) for v in (i*1_000_000,-1)]
        a=server_probe.tick_stages(row,9_000_000,-1)
        self.assertEqual(a["finish"],{"ms":2})
        raw=live()
        for f in raw["fences"]:f.update(main={},stages=a,tickCostMs=9)
        self.assertEqual(anomaly.analyze(raw)["stageTicks"],8)
        del raw["fences"][3]["main"]
        with self.assertRaises(ValueError):anomaly.analyze(raw)
        raw["fences"][3]["main"]={}
        del raw["fences"][3]["tickCostMs"]
        with self.assertRaises(ValueError):anomaly.analyze(raw)
        raw["fences"][3]["tickCostMs"]=10
        with self.assertRaises(ValueError):anomaly.analyze(raw)
        del raw["fences"][3]["stages"]
        with self.assertRaises(ValueError):anomaly.analyze(raw)
        with self.assertRaises(ValueError):server_probe.tick_stages(row,5,-1)
        with self.assertRaises(ValueError):server_probe.tick_stages(row[:-2],9_000_000,-1)

    def test_clip_frame_before_first_fence(self):
        raw=live()
        raw["frames"].insert(0,dict(tick=-1,elapsedMs=20,intervalMs=58))
        r=anomaly.analyze(raw)["incidents"][0]
        self.assertEqual(r["t"],-1)
        self.assertEqual(r["phase"],"首发前")
        self.assertIsNone(r["alive"])
