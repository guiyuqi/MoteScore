"""Offline checks for isolated memory diagnostics. No game or server process."""
from contextlib import ExitStack
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import lab
import memory_lab
import memory_report


class MemoryTests(unittest.TestCase):
    def setUp(self):
        stack=ExitStack()
        self.addCleanup(stack.close)
        self.base=Path(stack.enter_context(tempfile.TemporaryDirectory()))
        self.home=self.base/"original"
        self.preview=self.base/"preview"
        self.preview.mkdir()
        self.world=self.home/"world"
        (self.world/"datapacks/user").mkdir(parents=True)
        (self.world/"datapacks/user/other.txt").write_text("other")
        (self.world/"datapacks/mcfx.zip").write_text("original")
        (self.world/"level.dat").write_text("stage")
        (self.world/"session.lock").write_text("old lock")
        (self.home/"lighting").write_text("studio")
        for key,value in (("HOME_LAB",self.home),("PREVIEW",self.preview),("ROOT",self.preview),
                          ("PACK",self.preview/"world/datapacks/mcfx.zip")):
            stack.enter_context(patch.object(lab,key,value))
        self.running=stack.enter_context(patch("lab.running",return_value=False))
        self.packs=[self.pack("mist"),self.pack("rain"),self.pack("dry")]

    def pack(self,name):
        files={"pack.mcmeta":b'{"pack":{"pack_format":81}}',
               f"data/{name}/function/spawn.mcfunction":b"return 1"}
        manifest=dict(minecraft_version=lab.VERSION, pack_format=81, generator="mcfx/baked-v1",
                      backend="baked",id=name,namespace=name,duration_ticks=240,loop=False,
                      outputs={k:hashlib.sha256(v).hexdigest() for k,v in files.items()})
        dest=self.base/(name+".zip")
        with zipfile.ZipFile(dest,"w") as z:
            for k,v in files.items():
                z.writestr(k,v)
            z.writestr("mcfx-manifest.json",json.dumps(manifest))
        return dest

    def test_copy_has_only_the_requested_pack(self):
        src=self.packs[0]
        self.assertEqual(lab.fresh_world(src),lab.pack_info(src))
        self.assertEqual((self.preview/"world/level.dat").read_text(),"stage")
        self.assertFalse((self.preview/"world/session.lock").exists())
        self.assertEqual(list(lab.PACK.parent.iterdir()),[lab.PACK])
        self.assertEqual(lab.PACK.read_bytes(),src.read_bytes())
        self.assertEqual((self.preview/"lighting").read_text(),"studio")
        with self.assertRaises(RuntimeError):
            lab.fresh_world(self.packs[1])
        self.assertEqual(lab.PACK.read_bytes(),src.read_bytes())
        self.assertEqual((self.world/"datapacks/mcfx.zip").read_text(),"original")

    def test_no_replacement_running_original_or_symlink(self):
        self.running.return_value=True
        with self.assertRaises(RuntimeError):
            lab.fresh_world(self.packs[0])
        self.running.return_value=False
        with patch.object(lab,"ROOT",self.home), self.assertRaises(RuntimeError):
            lab.fresh_world(self.packs[0])
        (self.world/"alias").symlink_to(self.base)
        with self.assertRaises(ValueError):
            lab.fresh_world(self.packs[0])
        self.assertFalse(lab.PACK.exists())

    def test_existing_vm_must_be_owned(self):
        self.running.return_value=True
        with patch("lab.subprocess.check_output",return_value=str(self.home)), self.assertRaises(RuntimeError):
            lab.ensure_owner()
        with patch("lab.subprocess.check_output",return_value=str(self.preview)):
            lab.ensure_owner()

    def test_balanced_long_run_and_presets(self):
        for preset in lab.JVM_PRESETS:
            plan=memory_lab.plan_for(self.packs,preset,"clean",5,"detail",3.15,80)
            self.assertEqual(plan["sequence"][:6],[0,1,2,2,1,0])
            self.assertEqual(len(plan["sequence"]),21)
            self.assertTrue(300*20<=len(plan["sequence"])*plan["length"])
            self.assertIsNone(plan["existing"])
        self.assertIn("-XX:+ZGenerational",lab.JVM_PRESETS["generational"])
        self.assertEqual(lab.JVM_PRESETS["generational"][:2],lab.JVM_PRESETS["default"])
        self.assertIn("-XX:+AlwaysPreTouch",lab.JVM_PRESETS["pretouch"])
        self.assertIn("-XX:MaxGCPauseMillis=40",lab.JVM_PRESETS["latency"])
        self.assertEqual(lab.JVM_PRESETS["default"],("-Xms512M","-Xmx3072M"))
        for mode,minutes in (("unknown",5),("clean",0),("clean",31)):
            with self.assertRaises(ValueError):
                memory_lab.plan_for(self.packs,"default",mode,minutes,"detail",3.15,80)

    def test_parallel_phase_maxima_and_allocations(self):
        events=[("jdk.GCPhaseParallel",5,10,19,"ObjCopy",70_000_000),
                ("jdk.GCPhaseParallel",5,11,19,"ObjCopy",72_000_000),
                ("jdk.ObjectAllocationSample",3,3,-1,"brigadier",1234),
                ("jdk.ObjectAllocationSample",6,6,-1,"other",4321),
                ("jdk.ObjectAllocationSample",18,18,-1,"probe",910),
                ("jdk.GCPhasePause",4,6,19,"GC pause",90_000_000),
                ("jdk.GarbageCollection",1,19,19,"G1New",180_000_000),
                ("jdk.ZAllocationStall",32,33,-1,"stall",5_000_000)]
        report=memory_report.classify(events,[(5,10),(20,30)])
        self.assertEqual(report["sampleWeightBytes"],dict(before=dict(brigadier=1234),
                         between=dict(probe=910),live=dict(other=4321)))
        self.assertEqual(report["pauses"][0]["workerMaxMs"],{"ObjCopy":72.0})
        self.assertEqual(report["pauses"][0]["collector"],"G1New")
        self.assertEqual(report["pauses"][0]["scope"],"live")
        self.assertEqual(report["allocationStalls"],[dict(scope="after",ms=5)])
        self.assertEqual(memory_report.gc_cpu("GC(19) User=0.13s Sys=0.01s Real=0.09s")[19][0]["realSeconds"],.09)

    def test_matrix_resume_only_reuses_uninterrupted_groups(self):
        configs=memory_lab.matrix_choices("clean:default,clean:generational",None,None)
        plans=[memory_lab.plan_for(self.packs,jvm,env,5,"detail",3.15,80) for env,jvm in configs]
        root=self.home/"memory"/"20261226-204520-000001"
        memory_lab.matrix_save(root,plans,self.packs)
        saved,paths=memory_lab.matrix_load(root)
        self.assertEqual(saved,plans)
        self.assertEqual(paths[1].read_bytes(),self.packs[1].read_bytes())
        trial,reused=memory_lab.attempt(root,0,saved[0])
        self.assertFalse(reused)
        trial.mkdir(parents=True)
        (trial/"checked.json").write_text("partial")
        next_trial,reused=memory_lab.attempt(root,0,saved[0])
        self.assertFalse(reused)
        self.assertNotEqual(trial,next_trial)
        next_trial.mkdir()
        (next_trial/"plan.json").write_text(json.dumps(saved[0]))
        (next_trial/"completed.json").write_text("{}")
        self.assertEqual(memory_lab.attempt(root,0,saved[0]),(next_trial,True))
        self.assertEqual((trial/"checked.json").read_text(),"partial")
        paths[1].write_bytes(paths[0].read_bytes())
        with self.assertRaises(ValueError):
            memory_lab.matrix_load(root)
        with self.assertRaises(ValueError):
            memory_lab.matrix_choices("clean:zgc,unknown:default",None,None)
        with self.assertRaises(ValueError):
            memory_lab.matrix_choices("clean:zgc","default",None)

    def test_host_coverage_times_and_counters(self):
        def sample(tick):
            return dict(start="42",monotonicNs=tick*1000000000,minorFaults=tick,majorFaults=0,
                        cpuTicks=tick*25,memoryKiB=dict(VmRSS=tick*1024, VmSwap=0,
                        MemAvailable=(512-tick)*1024),pressureUs={"cpu.some":tick*6000})
        rows=[sample(i) for i in range(12)]
        vm=dict(start="42",clockTicksPerSecond=100)
        report=memory_report.host_report(rows,1e9,10e9,vm)
        self.assertEqual(report["cpuSeconds"],2.25)
        self.assertEqual(report["peakRssMiB"],10)
        self.assertEqual(report["pressureMs"]["cpu.some"],54)
        with self.assertRaises(ValueError):
            memory_report.host_report(rows,1e9,12e9,vm)
        rows[4]["start"]="43"
        with self.assertRaises(ValueError):
            memory_report.host_report(rows,1e9,10e9,vm)

    def test_client_frame_relabelled_by_late_batch(self):
        data=dict(fences=[dict(elapsedMs=10),dict(elapsedMs=455)],
                  frames=[dict(tick=0,elapsedMs=12,intervalMs=8),
                          dict(tick=9,elapsedMs=465,intervalMs=453)])
        self.assertEqual(memory_report.client_overlap(data,dict(tick=1)),
                         dict(frameTick=9,overlapMs=443,frameMs=453))

    def test_allocation_stalls_only_include_live_zgc_intervals(self):
        jfr=dict(sampleWeightBytes={"before":{"brigadier":2**21},"live":{"netty":2**22}},
                 allocationStalls=[dict(scope="before",ms=99),dict(scope="live",ms=2)])
        for preset in ("zgc","generational"):
            self.assertEqual(memory_report.phase_details(jfr,preset),
                             dict(beforeParserMiB=2,liveParserMiB=0,zStalls=1,worstZStallMs=2))
        self.assertNotIn("zStalls",memory_report.phase_details(jfr,"latency"))
        jfr["allocationStalls"]=[]
        self.assertIsNone(memory_report.phase_details(jfr,"generational")["worstZStallMs"])

    def test_concurrent_phase_is_separate_from_pause(self):
        phases=memory_report.concurrent_gc(
            "[90000000ns][gc,phases   ] GC(2) Y: Pause Mark End 30.000ms\n"
            "[80000000ns][gc,phases   ] GC(3) Y: Concurrent Relocate 50.000ms\n"
            "[60000000ns][gc,marking  ] GC(4) Concurrent Mark 4.000ms\n")
        self.assertEqual(len(phases),2)
        data=dict(serverProbe=dict(originNs=50000000,offsetNs=10000000),
                  fences=[dict(serverMs=4,tickCostMs=60),dict(serverMs=77,tickCostMs=9)])
        self.assertEqual(memory_report.concurrent_overlap(phases,data,0),
                         dict(gcId=3,phase="Y: Concurrent Relocate",overlapMs=36))
        self.assertIsNone(memory_report.concurrent_overlap(phases,data,1))

    def test_public_report_never_embeds_paths_stacks_or_html(self):
        folder=self.base/"group"
        folder.mkdir()
        plan=memory_lab.plan_for(self.packs,"default","clean",5,"detail",3.15,80)
        (folder/"plan.json").write_text(json.dumps(plan))
        sample=dict(summary=dict(mode="clean",preset="default"),frames=[],gaps=[],
                    rows=[dict(play=0,id="</script>",packets=0,longestMs=1,
                               maxFrameMs=2,pauseMs=None,maxTickMs=3,jfrMatches=["sensitive"])],
                    logPath="private")
        (folder/"summary.json").write_text(json.dumps(sample))
        memory_report.publish(self.base,[folder])
        page=(self.base/"index.html").read_text()
        self.assertNotIn("sensitive",page)
        self.assertNotIn("private",page)
        self.assertIn(r"\u003c/script>",page)


if __name__=="__main__":
    unittest.main()
