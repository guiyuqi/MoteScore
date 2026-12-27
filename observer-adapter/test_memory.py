"""Offline checks for isolated memory diagnostics. No game or server process."""
from contextlib import ExitStack
import hashlib
import os
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import lab
import jfr_report
import memory_phases as mp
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
        for mode,minutes in (("unknown",5),("clean",0),("clean",61)):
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


    def test_single_variable_preset_and_durations(self):
        self.assertEqual(lab.JVM_PRESETS["defer"],
                         (*lab.JVM_PRESETS["default"],"-XX:-ClassUnloadingWithConcurrentMark"))
        choices=memory_lab.matrix_choices("clean:defer,reload:default",None,None)
        self.assertEqual(choices,[("clean","defer"),("reload","default")])
        for minutes,runs in ((3,12),(15,57),(30,113),(60,225)):
            plan=memory_lab.plan_for(self.packs[:1],"defer","reload",minutes,"detail",3.15,80)
            self.assertEqual(len(plan["sequence"]),runs)
            self.assertEqual(plan["length"],320)
        with self.assertRaises(ValueError):
            memory_lab.plan_for(self.packs,"defer","reload",3,"detail",3.15,80)

    def test_g1_multiple_pauses_share_id_and_do_not_add_subphases(self):
        text=(
            "[20000000ns][gc,start ] GC(5) Pause Remark\n"
            "[61000000ns][gc,phases] GC(5) G1 Complete Cleaning 36.214ms\n"
            "[68000000ns][gc,phases] GC(5) Class Unloading 45.123ms\n"
            "[70000000ns][gc       ] GC(5) Pause Remark 231M->231M(512M) 50.000ms\n"
            "[80000000ns][gc,start ] GC(5) Pause Cleanup\n"
            "[81000000ns][gc       ] GC(5) Pause Cleanup 230M->230M(512M) 1.000ms\n"
            "[90000000ns][gc,start ] GC(6) Pause Young (Mixed) (G1 Evacuation Pause)\n"
            "[141000000ns][gc,phases] GC(6)   Pre Evacuate Collection Set: 0.1ms\n"
            "[141000000ns][gc,phases] GC(6)   Evacuate Collection Set: 49.51ms\n"
            "[141200000ns][gc,phases] GC(6)     Object Copy (ms): Min: 24.11, Max: 45.25, Sum: 200.0\n"
            "[141300000ns][gc,phases] GC(6)   Post Evacuate Collection Set: 0.3ms\n"
            "[142000000ns][gc       ] GC(6) Pause Young (Mixed) (G1 Evacuation Pause) 230M->99M(512M) 52.000ms\n")
        values=mp.g1_pauses(text)
        self.assertEqual([p["kind"] for p in values],["Remark","Cleanup","Mixed"])
        self.assertNotIn("cleaningMs",values[1])
        self.assertEqual(values[0]["cleaningMs"],36.214)
        self.assertEqual(values[2]["evacuationMs"],49.51)
        self.assertEqual(values[2]["objectCopyMs"],45.25)
        data=dict(serverProbe=dict(originNs=21000000,offsetNs=1000000),
                  fences=[dict(completeMs=10),dict(completeMs=55),dict(completeMs=85)])
        observed=mp.matched_phases(values,data)
        matches=mp.overlapping(observed,data,dict(tick=1))
        self.assertEqual(len(matches),1)
        self.assertEqual(matches[0]["overlapMs"],40)
        self.assertEqual(matches[0]["classUnloadingMs"],45.123)
        self.assertNotIn("endNs",mp.public_pauses(matches)[0])
        data["serverProbe"]["gc"]=[dict(id=r["gcId"],ms=r["ms"],endMs=r["endMs"],
                                          source="GC(5) Pause Remark") for r in observed]
        self.assertEqual(mp.matched_phases(values,data),observed)
        data["serverProbe"]["gc"][0]["endMs"]+=100
        with self.assertRaises(ValueError):
            mp.matched_phases(values,data)

    def test_class_deltas_and_full_collections_across_resets(self):
        entries=[("jdk.ClassLoadingStatistics",t,t,-1,"unloaded",u)
                 for t,u in [(25,0),(69,24),(118,24)]]
        entries.extend([("jdk.MetaspaceSummary",30,30,0,"metaspace",2**20),
                        ("jdk.MetaspaceSummary",118,118,1,"metaspace",3*2**20),
                        ("jdk.EvacuationInformation",33,33,0,"copied",2**19),
                        ("jdk.GCHeapSummary",118,118,1,"heap",2**21),
                        ("jdk.GCPhasePause",39,43,1,"Pause Remark",4),
                        ("jdk.GCPhasePause",103,113,2,"Pause Remark",10)])
        windows=[(20,60),(100,120)]
        jfr=memory_report.classify(entries,windows)
        hosts=[dict(monotonicNs=t,memoryKiB=dict(VmRSS=t*1024)) for t in (20,55,99,119)]
        records=[dict(kind="Full",ms=.000001,endNs=t) for t in (10,80)]
        for i,(a,b) in enumerate(windows):
            records.append(dict(kind="Remark",endNs=b-1,ms=.000001,gcId=i+1,cleaningMs=i+.5))
        rows=[dict(play=i,maxProbe={"main":{"maxTicksPerFrame":3}},reloadMs=20+i,
                   uptimeStartNs=a,uptimeEndNs=b,pauses=[records[2+i]])
              for i,(a,b) in enumerate(windows)]
        gap=dict(play=0,pauses=[dict(records[2])],catchUp=2)
        values=mp.enrich(jfr,windows,windows,hosts,rows,[gap],[{},{}],records,1800)
        self.assertEqual((values["startupFullGc"],values["fullGc"],values["liveFullGc"]),(1,1,0))
        self.assertEqual(values["rssDeltaMiB"],99)
        self.assertEqual(values["metaspaceDeltaMiB"],2)
        self.assertIsNone(values["heapDeltaMiB"])
        self.assertEqual(values["gapsPerHour"],2)
        self.assertEqual(values["longFramesPerHour"],4)
        self.assertEqual(values["maxCatchUp"],2)
        self.assertEqual(values["reloadMs"],41)
        self.assertEqual(values["cleaningMs"],1.5)
        self.assertEqual(gap["pauses"][0]["nearbyUnloaded"],24)
        self.assertEqual(rows[1]["pauses"][0]["nearbyUnloaded"],0)
        self.assertIsNone(mp.near_classes([(0,22),(4_000_000_000,26)],1))
        self.assertEqual(jfr["memory"]["copied"][0],.5)

    def test_old_jfr_without_class_or_heap_samples(self):
        windows=[(1,15)]
        hosts=[dict(monotonicNs=1,memoryKiB=dict(VmRSS=1024))]
        row=dict(play=0,maxProbe={"main":{"maxTicksPerFrame":4}},reloadMs=None,pauses=[],
                 uptimeStartNs=1,uptimeEndNs=15)
        values=mp.enrich(memory_report.classify([],windows),windows,windows,hosts,
                         [row],[],[],[],180)
        self.assertEqual(values["maxCatchUp"],0)
        self.assertEqual(values["maxTicksPerFrame"],4)
        self.assertEqual(values["reloads"],0)
        for field in ("cleaningMs","classUnloadingMs","metaspaceDeltaMiB","heapDeltaMiB","unloadedDelta"):
            self.assertIsNone(values[field])

    def test_stack_shoulders_do_not_fill_in_missing_tick_samples(self):
        items=["5\tjdk.ExecutionSample\tA.main > B.go","10\tjdk.ObjectAllocationSample\tA.alloc",
               "21\tjdk.NativeMethodSample\t"]
        contexts=jfr_report.stack_windows(items,10,21)
        self.assertEqual(contexts["before"]["samples"],1)
        self.assertEqual(contexts["within"]["samples"],0)
        self.assertEqual(contexts["within"]["events"],1)
        self.assertEqual(contexts["after"]["samples"],1)
        self.assertEqual(contexts["after"]["examples"][0]["methods"],[])
        with self.assertRaises(ValueError):
            jfr_report.stack_windows(["1000000022\tjdk.ExecutionSample\tA"],10,21)

    def test_phase_log_requires_closure_and_orders_rotation(self):
        close="[901000000ns][gc ] GC(4) Pause Full (Metadata GC Threshold) 121M->99M(512M) 10.000ms\n"
        begin=("[891000000ns][gc,start] GC(4) Pause Full (Metadata GC Threshold)\n"
               "[898000000ns][gc,phases] GC(4) Phase 1: Class Unloading and Cleanup 4.020ms\n")
        self.assertFalse(mp.g1_pauses(close))
        self.assertFalse(mp.g1_pauses(begin))
        (self.base/"mcfx-memory.log").write_text(close)
        (self.base/"mcfx-memory.log.1").write_text(begin)
        self.assertEqual(mp.g1_pauses(mp.read_details(self.base)),
                         [dict(kind="Full",gcId=4,endNs=901000000,ms=10.0,fullCleanupMs=4.02)])

    def test_readonly_inspection_rejects_out_of_range_or_invalid_targets(self):
        plan=memory_lab.plan_for(self.packs,"default","clean",5,"detail",3.15,80)
        (self.base/"plan.json").write_text(json.dumps(plan))
        for target in ("0:2","2:320","22:0","2:-1"):
            with self.assertRaises(ValueError):
                memory_report.inspect_tick(self.base,target)


    def test_interrupted_prefix_must_be_sealed_and_contiguous(self):
        group=self.base/"trial"
        group.mkdir()
        plan=memory_lab.plan_for(self.packs,"defer","clean",30,"detail",3.15,80)
        for i in (0,1):
            sub=group/f"live-{i:03}"
            sub.mkdir()
            (sub/"checked.json").write_text("{}")
        seal=group/"interrupted.json"
        for count in (0,True,1,3,114):
            seal.write_text(json.dumps(dict(plays=count)))
            with self.assertRaises(ValueError):
                memory_report.verified_length(group,plan,interrupted=True)
        seal.write_text('{"plays":2}')
        self.assertEqual(memory_report.verified_length(group,plan,interrupted=True),2)
        with self.assertRaises(ValueError):
            memory_report.verified_length(group,plan)
        (group/"completed.json").write_text('{"plays":114}')
        for interrupted in (True,False):
            with self.assertRaises(ValueError):
                memory_report.verified_length(group,plan,interrupted=interrupted)

    def test_interrupted_output_is_read_only_separate_and_rejects_merge(self):
        plan=memory_lab.plan_for(self.packs,"defer","clean",30,"detail",3.15,80)
        group=self.base/"trial"
        group.mkdir()
        (group/"interrupted.json").write_text('{"plays":1}')
        (group/"plan.json").write_text(json.dumps(plan))
        dest=self.base/"diagnostics"
        sample=dict(summary=dict(mode="clean",preset="defer",runs=1),frames=[],gaps=[],
                    rows=[dict(play=0,id="mist",packets=0,longestMs=1,
                               maxFrameMs=2,pauseMs=None,maxTickMs=3)])
        with patch("memory_report.audit", return_value=sample):
            with self.assertRaises(ValueError):
                memory_report.publish(dest,[group],recheck=True)
            with self.assertRaises(ValueError):
                memory_report.publish(dest,[group,group],recheck=True,interrupted=True)
            self.assertFalse(dest.exists())
            result=memory_report.publish(dest,[group],recheck=True,interrupted=True)
            self.assertEqual((result["schema"],result["verifiedRuns"],result["plannedRuns"]),(2,1,114))
            self.assertTrue(result["interrupted"])
            self.assertIn("中断记录",(dest/"index.html").read_text())
            self.assertFalse((group/"summary.json").exists())
            with self.assertRaises(FileExistsError):
                memory_report.publish(dest,[group],recheck=True,interrupted=True)

    def test_stack_times_use_first_observation_and_hide_dynamic_addresses(self):
        stacks=jfr_report.stack_windows([
            "8000000\tjdk.Deoptimization\tLambda.0xabcdef.run",
            "7000000\tjdk.Deoptimization\tLambda.0x001122.run"],1000000,9000000)
        row,=stacks["within"]["examples"]
        self.assertEqual(row,dict(type="jdk.Deoptimization",methods=["Lambda.hidden.run"],
                                  firstOffsetMs=6,count=2))


    def trial_files(self):
        base=self.base/"vm"
        out=self.base/"archive"
        base.mkdir()
        out.mkdir()
        (base/"mcfx-clock.tsv").write_text("clock 2\nproc 123 main1\n")
        for name in ("mcfx-memory.log","mcfx-gc.log"):
            (base/name).write_text("log")
        (out/"jvm.json").write_text('{"pid":"123"}')
        (out/"host.jsonl").write_text("{}")
        chunk=b"FLR\0"+bytes(4)+(68).to_bytes(8,"big")+bytes(52)
        return base,out,chunk

    def test_jfr_primary_fails_while_exit_capture_remains_intact(self):
        base,out,chunk=self.trial_files()
        (base/"mcfx-session.jfr").write_bytes(chunk[:-1])
        (base/"mcfx-exit.jfr").write_bytes(chunk*2)
        self.assertEqual(memory_lab.archive_trial(base,out),"mcfx-exit.jfr")
        self.assertEqual((out/"lab.jfr").read_bytes(),chunk*2)
        self.assertEqual((out/"mcfx-session.jfr").read_bytes(),chunk[:-1])
        self.assertTrue((base/"mcfx-exit.jfr").is_file())
        with self.assertRaises(FileExistsError):
            memory_lab.archive_trial(base,out)

    def test_jfr_primary_preferred_and_backup_retained(self):
        base,out,chunk=self.trial_files()
        (base/"mcfx-session.jfr").write_bytes(chunk)
        (base/"mcfx-exit.jfr").write_bytes(chunk*2)
        self.assertEqual(memory_lab.archive_trial(base,out),"mcfx-session.jfr")
        self.assertEqual((out/"lab.jfr").read_bytes(),chunk)
        self.assertEqual((out/"mcfx-exit.jfr").read_bytes(),chunk*2)

    def test_stopped_vm_requires_valid_logs_and_recording(self):
        base,out,chunk=self.trial_files()
        (base/"mcfx-exit.jfr").write_bytes(chunk)
        (base/"mcfx-memory.log").write_text("")
        with self.assertRaises(RuntimeError):
            memory_lab.archive_trial(base,out)
        self.assertFalse((out/"lab.jfr").exists())
        self.assertTrue((base/"mcfx-exit.jfr").is_file())
        self.assertFalse(memory_lab.intact_jfr(base/"mcfx-clock.tsv"))
        self.assertFalse(memory_lab.intact_jfr(base/"missing"))

    def test_exit_dump_setting_is_scoped_to_memory_trial(self):
        plan=memory_lab.plan_for(self.packs[:1],"default","clean",1,"detail",3.15,80)
        def observe(*_):
            self.assertEqual(os.environ["MCFX_MEMORY_EXIT_DUMP"],"1")
            raise RuntimeError("exit")
        with patch.dict(os.environ,{"MCFX_MEMORY_EXIT_DUMP":"prior"}),patch(
                "memory_lab.collect",side_effect=observe),patch("checkpoint.require_space"):
            with self.assertRaisesRegex(RuntimeError,"exit"):
                memory_lab.run(plan,self.packs[:1],self.base/"run")
            self.assertEqual(os.environ["MCFX_MEMORY_EXIT_DUMP"],"prior")


if __name__=="__main__":
    unittest.main()
