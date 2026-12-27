from pathlib import Path
import signal
import tempfile
import unittest
from unittest.mock import patch
import client_jvm as cj

import client_report as report
import client_study as study


class ClientMatrix(unittest.TestCase):
    def test_stop_is_deferred_through_cleanup_and_restores_handlers(self):
        previous = {s: signal.getsignal(s) for s in (signal.SIGINT, signal.SIGTERM)}
        with patch.object(study.os, "write") as notice, study.graceful_stop() as check:
            check()
            signal.raise_signal(signal.SIGINT)
            with self.assertRaises(study.StopRequested):
                check()
            signal.raise_signal(signal.SIGTERM)
            notice.assert_called_once()
        self.assertEqual(previous, {s: signal.getsignal(s) for s in previous})

    def test_status_distinguishes_restarts_and_only_counts_checked_runs(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(study, "ROOT", Path(tmp).resolve()):
            batch = "20260101-010101-123456"
            root = study.ROOT/batch
            root.mkdir()
            study.checkpoint.save(root/"plan.json", dict(protocol="client-1", clients=study.specs("warm"),
                                                        sequence=["play"]*3))
            for attempt in (0, 1):
                out = root/f"session-{attempt:03}/client-00"
                for n in (0, 1, 3):
                    live = out/f"live-{n:03}"
                    live.mkdir(parents=True)
                    study.checkpoint.save(live/"checked.json", dict(stats=dict(worst=33, over=[0,0,0])))
                if attempt == 0:
                    (out/"client-jvm").mkdir()
                    study.checkpoint.save(out/"client-jvm/manifest.json", {})
            with patch.object(study.server, "exclusive", side_effect=AssertionError):
                g, = study.main(["--status", batch])["groups"]
                self.assertFalse(g["sealed"])
                self.assertEqual([r["completed"] for r in g["attempts"]], [1, 1])
                self.assertEqual([r["phase"] for r in g["attempts"]], ["中断留档", "已采样"])
                for invalid in (["--status", "../"], ["--status", batch, "--full"]):
                    with self.assertRaises(ValueError):
                        study.main(invalid)

    def test_same_duration_and_record_before_local(self):
        self.assertEqual(len(study.sequence(320, 30, True)), 113)
        seq = study.sequence(320, 2, False)
        self.assertEqual(len(seq), 8)
        self.assertEqual(seq[seq.index("local")-1], "record")
        self.assertTrue(set(seq) >= {"blank","play","receive","local"})
        self.assertEqual(study.specs("default-light"), [dict(preset="default", jfr=False, detailed=False)])
        for bad in ("none", "warm,foo", "default-light-light", ""):
            with self.assertRaises(ValueError):
                study.specs(bad)

    def test_windows_do_not_include_warmup_or_idle(self):
        measured = report.windows([(100, 200), (250, 260)])
        self.assertEqual([measured(t) for t in (5,100,199,200,249,250,260)],
                         [False,True,True,False,False,True,False])
        with self.assertRaises(ValueError):
            report.windows([(100,200),(199,210)])

    def test_only_time_overlap_and_same_gc_id_count(self):
        pause = dict(epochMs=220, ms=73, gcId=2, kind="Remark", name="Pause Remark")
        diag = dict(clientGc=[pause], clientSafepoints=[dict(epochMs=220,ms=75,name="G1PauseRemark")])
        details = dict(waits=[], pauses=[dict(pause,gcId=3)], phases=[])
        partial = report.explain(100,180,diag,details)
        self.assertEqual(partial["gc"]["overlapMs"],33)
        self.assertIsNone(partial["jfr"])
        self.assertFalse(partial["match"].startswith("GC "))
        details["pauses"].append(pause)
        full = report.explain(140,220,diag,details)
        self.assertEqual(full["match"], "GC Remark · JFR 同期")
        self.assertEqual(full["safepoint"]["overlapMs"],75)
        self.assertIsNone(report.explain(220,290,diag,None)["gc"])

    def test_report_keeps_trace_text_inert(self):
        with tempfile.TemporaryDirectory() as out:
            summary=dict(schema="client-jvm-1",groups=[dict(label="</script><script>")])
            report.publish(summary,Path(out))
            self.assertNotIn("</script><script>",(Path(out)/"index.html").read_text())
            self.assertEqual(report.load(Path(out)/"summary.json"),summary)

    def test_resume_requires_server_archive_and_same_generation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/"plan.json").write_text("{}")
            self.assertFalse(study.finished(root, 0))
            run = root/"session-000"
            client = run/"client-00/client-jvm"
            client.mkdir(parents=True)
            study.checkpoint.save(root/"ok-00.json",dict(generation="a",session=run.name,
                                  plan=study.checkpoint.sha(root/"plan.json")))
            self.assertFalse(study.finished(root, 0))
            (run/"archive.json").write_text("{}")
            study.checkpoint.save(client/"manifest.json",dict(vm=dict(generation="b")))
            with self.assertRaises(ValueError):
                study.finished(root, 0)
            study.checkpoint.save(client/"manifest.json",dict(vm=dict(generation="a")))
            self.assertTrue(study.finished(root, 0))
            (root/"plan.json").write_text('{"changed":true}')
            with self.assertRaises(ValueError):
                study.finished(root, 0)

    def test_playback_is_explicit_and_does_not_replace_an_existing_client(self):
        with self.assertRaises(ValueError):
            cj.launch("default", playback=True)
        with patch.object(cj, "status", return_value={"pid": 1}), patch.object(cj, "_start") as start:
            with self.assertRaises(RuntimeError):
                cj.launch("default", playback=True, jfr=False, detailed=False)
            start.assert_not_called()
        with patch.object(cj, "status", return_value=None), patch.object(cj, "_start") as start:
            cj.launch("warm", playback=True, jfr=False, detailed=False)
            self.assertTrue(start.call_args.kwargs["playback"])
            self.assertFalse(start.call_args.args[0]["jfr"])

    def test_evidence_checks_replay_and_receive(self):
        row = dict(diagnostics=dict(startEpochMs=5),fences=[dict(packets=2,requested=2)],
                   samples=[dict(alive=1,evicted=0),dict(alive=0,evicted=0)],frames=[dict(intervalMs=10)])
        self.assertEqual(study.check(row,"local",[(2,2)])["worst"],10)
        with self.assertRaises(ValueError):
            study.check(row,"local",[(1,2)])
        with self.assertRaises(ValueError):
            study.check(row,"receive",[(2,2)])
