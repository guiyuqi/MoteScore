"""No Minecraft, Java, PowerShell or network required."""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
import copy
import os
import unittest

import checkpoint
import client_study
import isolation as iso
import isolation_report as rpt
import shaders


class Processor(unittest.TestCase):
    def test_high_load_is_not_silently_discarded(self):
        w = []
        self.assertEqual(iso.host_cpu(dict(cpu=97, processorTime=18, idleTime=76), w), 24)
        self.assertEqual(w, ["CPU 负载与总占用读数相差较大"])
        w.clear()
        self.assertEqual(iso.host_cpu(dict(cpu=15, processorTime=86, idleTime=14), w), 86)
        self.assertIn("宿主 CPU 较忙或不可读", w)

    def test_bad_time_pair_and_missing_counters_fall_back_conservatively(self):
        w = []
        self.assertEqual(iso.host_cpu(dict(cpu=79, processorTime=14, idleTime=13), w), 79)
        self.assertEqual(len(w), 2)
        self.assertIsNone(iso.host_cpu(dict(cpu=None), w))
        self.assertIn("宿主 CPU 较忙或不可读", w)


def fake_run(mode, stamp, bad=False):
    network = mode not in ("idle", "local")
    return dict(mode=mode, network=network, maxGap=135 if network and bad else 50 if network else None,
                rawSha256=stamp, longFrames=int(bad and not network), gaps=int(bad) if network else None,
                alerts=[dict(kind="gap" if network else "frame")] if bad else [],
                maxFrame=63 if bad and not network else 18, p99=13, packets=0, alive=0)


def group(n):
    return dict(jdk="jdk", settings=[1280,720,120,False,"ALL"], camera=[12,0,1,7,8],
                profile="base", index=n, referenceSha256="abc", warmup=fake_run("warmup",f"{n}w",True),
                runs=[fake_run(m,f"{n}:{i}",i<3) for i,m in enumerate(("idle","play","play","local"))])


class Isolation(unittest.TestCase):
    def test_html_preserves_order_and_separates_gap_and_frame_alarms(self):
        data = group(4)
        line = rpt.strip(data)
        self.assertIn('href="#trial-5"', line)
        self.assertLess(line.index("预热"), line.index("空场"))
        self.assertLess(line.index("播放"), line.index("回放"))
        self.assertEqual(line.count("—"), 2)
        self.assertEqual(line.count("<b>间</b>"), 3)
        self.assertEqual(line.count("<b>帧</b>"), 1)
        self.assertIn("63.0<br>—", line)

    def test_pause_targets_only_the_live_controller_and_never_the_next_resume(self):
        with TemporaryDirectory() as td:
            root = Path(td)
            with self.assertRaises(ValueError):
                iso.request_pause(root)
            with iso.controller(root, lambda: None) as check:
                check()
                self.assertTrue(iso.status(root, [])["running"])
                self.assertTrue(iso.request_pause(root)["requested"])
                self.assertTrue(iso.status(root, [])["pauseRequested"])
                with self.assertRaises(iso.study.StopRequested):
                    check()
            self.assertFalse(iso.status(root, [])["running"])
            with iso.controller(root, lambda: None) as resumed:
                resumed()
                self.assertFalse(iso.status(root, [])["pauseRequested"])

    def test_free_memory_floor_stops_before_start_and_keeps_the_plan(self):
        for a, b in ((501, 4160), (6000, 1500)):
            with TemporaryDirectory() as td, patch.object(iso, "ready"), patch.object(
                    iso, "host", return_value=dict(availableMiB=a, guestAvailableMiB=b, warnings=[])), patch.object(
                    iso.study, "session") as start, patch.object(iso.server, "progress"):
                root = Path(td)
                trial = dict(profile="base", render="vanilla")
                with self.assertRaises(iso.study.StopRequested):
                    iso.run(root, [trial], lambda: None, 2000)
                start.assert_not_called()
                self.assertEqual(iso.read(next(root.glob("low-memory-*.json")))["minFreeMiB"], 2000)
                self.assertFalse(iso.group(root, 0).exists())

    def test_renderer_uses_disjoint_client_homes_and_restores_flags(self):
        prefix = r"MCFX-Observer\1.21.8"
        with patch.dict(os.environ, MCFX_SHADER="complementary", MCFX_TRANSPORT="0", MCFX_ISOLATED="0"):
            for mode, extra in (("vanilla",""), ("complementary","-complementary")):
                with self.assertRaises(ArithmeticError), iso.environment(mode):
                    self.assertEqual(shaders.directory(prefix), prefix+"-isolate"+extra)
                    self.assertEqual(os.getenv("MCFX_TRANSPORT"), "1")
                    raise ArithmeticError
                self.assertEqual(shaders.directory(prefix),prefix+"-complementary")
                self.assertEqual(os.getenv("MCFX_TRANSPORT"),"0")

    def test_unsealed_attempt_keeps_verified_alerts_but_is_never_pooled(self):
        with TemporaryDirectory() as td:
            base=Path(td)/"session-002"
            folder=base/"client-00"
            live=folder/"live-000"
            live.mkdir(parents=True)
            (folder/"live-001").mkdir()
            checkpoint.save(folder/"reference.json", [[], [[0,0],[1,1]]])
            raw = dict(frames=[dict(tick=1,intervalMs=57.25)],
                       fences=[dict(tick=i,elapsedMs=i*127,packets=i,commands=i,requested=i,main=0)
                               for i in range(2)],
                       samples=[dict(evicted=0,alive=0)],diagnostics={"a":1},serverProbe=dict(dropped=0))
            checkpoint.save(live/"raw.json",raw)
            checkpoint.save(live/"checked.json",dict(mode="warmup",source="abc",
                            raw=checkpoint.sha(live/"raw.json"),
                            stats=client_study.check(raw,"warmup",[[0,0],[1,1]])))
            plan=dict(profile="base",sequence=["play"],packs=[{},dict(sha256="abc",duration=2)])
            r=rpt.excluded_attempt(base,plan,1)
            self.assertEqual(r["incomplete"],[1])
            self.assertEqual([a["kind"] for a in r["verifiedRuns"][0]["alerts"]],["gap","frame"])
            raw["frames"][0]["intervalMs"]=11
            checkpoint.save(live/"raw.json",raw)
            self.assertEqual(rpt.excluded_attempt(base,plan,1)["incomplete"],[0,1])

    def test_refuses_a_running_client_in_either_profile(self):
        with patch.object(iso.cj, "status", side_effect=[None,None,None,{"pid":43}]), patch.object(iso.cj,"stop") as stop:
            with self.assertRaisesRegex(RuntimeError,"未关闭"):
                iso.ready()
            stop.assert_not_called()

    def test_abrupt_stop_recovery_ignores_wrong_server_or_client(self):
        from contextlib import nullcontext
        with TemporaryDirectory() as td:
            home = Path(td)
            trial = {"render":"vanilla"}
            dest = iso.group(home,0)
            folder = dest/"session-001"
            base = folder/"vm-test"
            out = folder/"client-00"
            for d in (base, out, dest/"session-000"):
                d.mkdir(parents=True)
            checkpoint.save(folder/"jvm.json", dict(pid="16",start="42"))
            checkpoint.save(out/"startup.json", dict(pid=80,generation="abc"))
            old = iso.lab.ROOT, iso.lab.LOG, iso.lab.PACK
            with (patch.object(iso.lab,"HOME_LAB",home), patch.object(iso.lab,"ensure_owner"),
                  patch.object(iso.sampling,"quiet_builds",return_value=nullcontext()),
                  patch.object(iso.lab,"running",return_value=True),
                  patch.object(iso.lab,"control_witness",return_value=dict(pid="16",start="44")) as who,
                  patch.object(iso.cj,"status",return_value=dict(pid=80,generation="other")),
                  patch.object(iso.lab,"stop") as stop,patch.object(iso.cj,"archive") as archive):
                with self.assertRaisesRegex(RuntimeError,"进程或启动时间"):
                    iso.recover(home,[trial])
                who.return_value["start"]="42"
                with self.assertRaisesRegex(RuntimeError,"中断记录不一致"):
                    iso.recover(home,[trial])
                self.assertEqual(old,(iso.lab.ROOT,iso.lab.LOG,iso.lab.PACK))
                stop.assert_not_called()
                archive.assert_not_called()
                self.assertFalse((folder/"recovered.json").exists())
                with (patch.object(iso.cj,"status",return_value=dict(pid=80,generation="abc")),
                      patch.object(iso.clocktrace,"snapshot_jfr"),
                      patch.object(iso.server,"archive_trial")):
                    info=iso.recover(home,[trial])
                    self.assertFalse(info["sealed"])
                    self.assertEqual(info["attempt"], "trial-00/session-001")
                    self.assertFalse(iso.sealed(dest))
                    stop.assert_called_once_with()
                    archive.assert_called_once_with(dict(pid=80,generation="abc"),out)
                    with self.assertRaisesRegex(ValueError,"中断副本"):
                        iso.recover(home,[trial])
                self.assertEqual(old,(iso.lab.ROOT,iso.lab.LOG,iso.lab.PACK))

    def test_keep_record_local_pairs_and_reverse_the_blocks(self):
        self.assertEqual(iso.order(["base","shader"],2),
                         [(0,"base"),(0,"shader"),(1,"shader"),(1,"base")])
        for names,n in [(["base","base"],1),(["no"],1),(["base"],0),(["base"],20)]:
            with self.assertRaises(ValueError):
                iso.order(names,n)
        for reverse in (True,False):
            seq = iso.sequence(reverse)
            self.assertEqual(len(seq),10)
            for mode, index in (("local",1),("idle",0)):
                i = seq.index(mode)
                self.assertGreater(i,0)
                self.assertEqual(client_study.treatment_for(seq[i-1]),(index,"record"))
                self.assertEqual(client_study.treatment_for(seq[i]),(index,"local"))
            self.assertEqual(seq.count("receive"),2)
            self.assertEqual(seq.count("play"),2)
        self.assertNotEqual(iso.sequence(False),iso.sequence(True))
        with self.assertRaises(ValueError):
            client_study.treatment_for("typo")

    def test_isolated_sessions_reject_changed_zip_or_plan(self):
        with TemporaryDirectory() as td, patch.object(iso,"ROOT",Path(td).resolve()):
            root=iso.ROOT/"20261229-160000-123456"
            dest=iso.group(root,0)
            dest.mkdir(parents=True)
            source=dest/"source-0.zip"
            source.write_bytes(b"frozen")
            checkpoint.save(dest/"plan.json",dict(packs=[dict(sha256=checkpoint.sha(source))]))
            checkpoint.save(root/"batch.json",dict(protocol=iso.PROTOCOL,trials=[checkpoint.sha(dest/"plan.json")]))
            source.write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError,"原包"):
                iso.open_batch(root.name)
            checkpoint.save(dest/"plan.json",{})
            with self.assertRaisesRegex(ValueError,"计划"):
                iso.open_batch(root.name)
            with self.assertRaises(ValueError):
                iso.open_batch("../"+root.name)

    def test_repeat_exposure_and_local_marker_accounting(self):
        table=rpt.aggregate([group(1),group(2)])
        self.assertEqual(rpt.counts(table,True),dict(runs=2,affected=2,network=2,gaps=2,longFrames=0))
        self.assertEqual(rpt.counts(table,False),dict(runs=8,affected=6,network=4,gaps=4,longFrames=2))
        play=next(r for r in table if r["mode"]=="play")
        self.assertEqual((play["affected"],play["affectedJvms"]),(4,2))
        self.assertIsNone(next(r for r in table if r["mode"]=="idle")["maxGap"])

    def test_ledger_binds_orders_and_keeps_non_formal_alerts_separate(self):
        g = group(0)
        g.update(repetition=0, server="default", client="default", attempt=1, preflight={},
                 renderer=dict(render="vanilla"), warnings=["preflight"], sealSha256="a", jfrSha256="b")
        g["warmup"].update(warnings=["warm"],index=0)
        g["runs"] = [dict(fake_run(mode,str(j),j == 2),index=j,warnings=["sample"])
                     for j,mode in enumerate(iso.sequence(False), 1)]
        table = rpt.aggregate([g])
        report = dict(groups=[g], schema=iso.PROTOCOL, matrix=table, minecraft="1.21.8", length=400,
                      view="side", tail=80, sources=[], resident="a", counts=rpt.counts(table,False),
                      warmup=rpt.counts(table,True), excluded=[{"incomplete":[1]}])
        out = rpt.ledger(report, {})
        self.assertEqual(out["groups"][0]["warmup"]["alerts"],[{"kind":"gap"}])
        self.assertEqual(out["groups"][0]["runs"][1]["alerts"],[{"kind":"frame"}])
        self.assertEqual(out["groups"][0]["runs"][0]["warnings"],["sample"])
        self.assertEqual(out["counts"]["network"],8)
        self.assertEqual(out["counts"]["gaps"],0)
        self.assertEqual(out["excluded"],report["excluded"])
        g["runs"].reverse()
        with self.assertRaises(ValueError):
            rpt.ledger(report,{})

    def test_reject_reused_runs_unmatched_camera_and_wrong_counts(self):
        a=group(1)
        for update in ({"camera":[0]*5},{"referenceSha256":"bad"},{"settings":[1,2]}):
            with self.assertRaises(ValueError):
                rpt.aggregate([a,dict(group(2),**update)])
        with self.assertRaises(ValueError):
            rpt.aggregate([a,copy.deepcopy(a)])
        a["runs"][0]["gaps"]=0
        with self.assertRaises(ValueError):
            rpt.aggregate([a])

    def test_idle_never_has_particles_or_network_evidence(self):
        data=dict(width=1280,height=720,maxFps=120,vsync=False,particles="ALL",plan=dict(treatment="local"),
                  samples=[dict(alive=0)],fences=[{}])
        def check():
            return rpt.check_contract(data,"idle",dict(length=1),[1280,720,120,False,"ALL"])
        self.assertEqual(check(),0)
        data["samples"][0]["alive"]=1
        with self.assertRaises(ValueError):
            check()
        data["samples"][0]["alive"]=0
        data["transport"]={}
        with self.assertRaises(ValueError):
            check()


if __name__ == "__main__":
    unittest.main()
