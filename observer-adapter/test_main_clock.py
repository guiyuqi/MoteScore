from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import clocktrace
import jfr_report


class MainClock(unittest.TestCase):
    def setUp(self):
        root=tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.path=Path(root.name)/"mcfx-clock.tsv"
        self.path.with_name("mcfx-gc.log").write_text("test\n")
        self.text = """clock 2
proc 42 main1
wall 1000000000 2000 1000000000
anchor 1000000000 500 1000000000 0
sched 1001000000 400 0 0
sched 1080000000 500 17000000 2
r|0 write 1000000000 1001000000 300000 1 1008000000 1008200000
r|0 main 6000000 1234 1 1 1006000000 1002000000 1005000000
r|0 complete 1008500000 1
r|0 end 1009000000 0
r|1 write 1050000000 1051000000 0 0 1190000000 1191000000
r|1 main 2000000 5678 3 7 1180000000 0 0
r|1 complete 1192000000 1
r|1 end 1194000000 0
r|2 write 1195000000 1196000000 0 0 1197000000 1198000000
r|2 main 1000000 7 0 0 1196000000 0 0
r|2 complete 1199000000 1
r|2 end 1200000000 0
"""
        self.path.write_text(self.text)
        self.data=dict(plan=dict(id="r",mode="live"),deployment={"reloaded":False},
                       fences=[dict(tick=i,elapsedMs=x,networkMs=x,queueMs=0)
                               for i,x in enumerate([5,191,193])],
                       frames=[dict(tick=0,elapsedMs=5,intervalMs=5),
                               dict(tick=0,elapsedMs=190,intervalMs=185),
                               dict(tick=2,elapsedMs=200,intervalMs=10)])

    def join(self):
        d=self.data
        self.assertTrue(clocktrace.join(self.path,d["plan"],d["fences"],d))
        return clocktrace.analyze(d,2)

    def test_main_summary_and_frame_group(self):
        report=self.join()
        s=report["serverProbe"]["main"]
        self.assertEqual((s["maxTicksPerFrame"],s["maxCpuMs"],s["maxAllocatedBytes"]),(2,6,5678))
        self.assertEqual((s["maxRunQueueMs"],s["runQueueMs"]),(17,17))
        self.assertEqual(report["deployment"],dict(reloaded=False))
        gap,=report["stalls"]
        self.assertEqual((gap["ticksInFrame"],gap["catchUp"]),(2,1))
        self.assertEqual(gap["main"]["beforeMarkerMs"],129)
        self.assertEqual(gap["main"]["markerMs"],10)
        self.assertEqual(gap["main"]["tickMs"],144)
        self.assertEqual(gap["main"]["commands"],0)
        self.assertNotIn("particleSpanMs",gap["main"])
        self.assertEqual(self.data["fences"][0]["main"]["particleSpanMs"],3)
        self.assertIn("17.000",gap["evidence"][0])

    def test_no_counters_are_not_measured_zeros(self):
        self.path.write_text(self.text.replace("2000000 5678 3 7","-1 -1 -1 -1"))
        report=self.join()
        for key in ("maxCpuMs","maxBlockedMs","maxWaitedMs","maxAllocatedBytes"):
            self.assertNotIn(key,report["serverProbe"]["main"])
        self.assertNotIn("cpuMs",report["stalls"][0]["main"])

    def test_eight_sections_preserve_outer_clock(self):
        values=" ".join(str(k) for i in range(1,8) for k in (i*500000,i*100000))
        self.path.write_text(self.text.replace("main1\n","main1\nstages 1\n")+
                             "".join(f"r|{j} stages 7 {values}\n" for j in range(3)))
        self.join()
        stage=self.data["fences"][0]["stages"]
        self.assertEqual(stage["finish"],dict(ms=5.5,cpuMs=5.3))
        self.assertEqual(sum(x["ms"] for x in stage.values()),9)
        self.assertEqual(self.data["serverProbe"]["stageClock"],1)

    @patch('clocktrace.time.sleep')
    def test_missing_or_inconsistent_probe_fails(self,_):
        for source,bad in [("r|1 main","z|1 main"),("1180000000","900000000"),
                           ("17000000 2","17000000 -1"),("1002000000","1990000000")]:
            with self.subTest(source):
                self.path.write_text(self.text.replace(source,bad))
                with self.assertRaises(ValueError):
                    self.join()

    def test_jfr_clips_intervals_to_completion_gap(self):
        self.join()
        meta=dict(pid=42,startNs=0,endNs=3000000000)
        row=jfr_report.correlate(self.data,meta,[
            (2001000000,2010000000,"server","jdk.ThreadSleep","f"),
            (2080000000,2088000000,"server","jdk.ThreadPark","g"),
            (2200000000,2300000000,"server","jdk.FileRead","h")])
        self.assertEqual(row["status"],"full")
        gap=row["windows"][0]
        self.assertEqual(gap["tick"],1)
        self.assertEqual(gap["completions"]["maxOverlapMs"],{"jdk.ThreadSleep":1,"jdk.ThreadPark":8})
        self.assertEqual(gap["wholeTick"]["maxOverlapMs"],{"jdk.ThreadPark":8})
        self.assertEqual(jfr_report.correlate(self.data,dict(meta,endNs=1000),[])["status"],"not-recorded")
        self.assertEqual(jfr_report.correlate(self.data,dict(meta,endNs=2100000000),[])["status"],"partial")
        self.data["serverProbe"]["wallAnchors"].append([1200000000,2250,1200000000])
        self.assertEqual(jfr_report.correlate(self.data,meta,[])["status"],"clock-drift")
        with self.assertRaises(ValueError):
            jfr_report.correlate(self.data,dict(meta,pid=600),[])

    def test_dump_rejects_bad_names_and_existing_targets(self):
        with self.assertRaises(ValueError):
            clocktrace.snapshot_jfr(self.path.parent,"../probe")
        self.path.with_name("mcfx-probe.jfr").write_bytes(b"existing")
        with self.assertRaises(FileExistsError):
            clocktrace.snapshot_jfr(self.path.parent,"probe")
