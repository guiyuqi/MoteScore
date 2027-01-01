import json
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import client_jvm as cj
import safepoint


def vm(**changes):
    entry = dict(generation="ab"*16, pid=99, start="123456789", preset="default", jfr=False, detailed=True,
                 version="OpenJDK", flags=dict(UseG1GC=True, InitialHeapSize=512 << 20,
                     MaxHeapSize=2560 << 20, ClassUnloadingWithConcurrentMark=True))
    entry.update(changes)
    return entry


def lines(ms, body):
    return f"[1970-01-01T08:00:01.{ms:03}+0800][{ms * 1000000}ns]{body}\n"


def logs(folder, jfr=False):
    root = folder/"client-jvm"
    root.mkdir()
    # .1 precedes .0 in uptime order here. Do not use suffix order.
    (root/"mcfx-gc.log.1").write_text(lines(1, " Using G1"))
    (root/"mcfx-gc.log.0").write_text(lines(10, ' Safepoint "Cleanup", Total: 400000 ns'))
    (root/"mcfx-gc.log").write_text(
        lines(13, " GC(7) Pause Remark 500M->450M(700M) 2.000ms") +
        lines(13, ' Safepoint "G1PauseRemark", Reaching safepoint: 100 ns, At safepoint: 2000000 ns, Total: 2100000 ns'))
    (root/"mcfx-detail.log").write_text(
        lines(1, "[gc ] Using G1") + lines(11, "[gc,start ] GC(7) Pause Remark") +
        lines(12, "[gc,phases ] GC(7) Class Unloading: 1.111ms") +
        lines(13, "[gc ] GC(7) Pause Remark 500M->450M(700M) 2.000ms"))
    if jfr:
        chunk = b"FLR\0" + bytes(4) + (68).to_bytes(8, "big") + bytes(52)
        (root/"snapshot.jfr").write_bytes(chunk)
        (root/"exit.jfr").write_bytes(chunk * 2)
    files = {p.name: cj._digest(p) for p in root.iterdir()}
    manifest = dict(files=files, vm=vm(jfr=jfr), endEpochMs=1800, recording="snapshot.jfr" if jfr else None)
    (root/"manifest.json").write_text(json.dumps(manifest))
    return root


class ClientJvm(unittest.TestCase):
    @unittest.skipUnless(shutil.which("powershell.exe") and shutil.which("wslpath"), "Windows interop required")
    def test_profile_marker_may_refer_to_a_newer_unrelated_process(self):
        # Run only the read-only profile predicate, never the game launcher.
        script = Path(__file__).with_name("client.ps1").read_text(encoding="utf-8")
        prefix = script[script.index("function Test-ObserverProfileActive"):script.index("foreach ($profileDir")]
        with TemporaryDirectory() as tmp:
            path = subprocess.check_output(["wslpath", "-w", tmp], text=True).strip()
            setup = "$ErrorActionPreference='Stop'\n$game='" + path.replace("'", "''") + "'\n"
            trial = r"""
if (Test-ObserverProfileActive $game) { throw 'absent marker' }
$marker = Join-Path $game 'observer.pid'
$PID | Set-Content -LiteralPath $marker
if (!(Test-ObserverProfileActive $game)) { throw 'ambiguous owner must block' }
(Get-Item -LiteralPath $marker).LastWriteTimeUtc = [DateTime]::UtcNow.AddDays(-2)
if (Test-ObserverProfileActive $game) { throw 'reused PID' }
if ([int](Get-Content -LiteralPath $marker) -ne $PID) { throw 'must not mutate marker' }
"""
            subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                            setup + prefix + trial + cj._IDENTITY + "\nthrow 'stale PID accepted'"],
                           check=True, timeout=30)

    def test_verify_flags_and_generation(self):
        selected = vm(preset="latency")
        with self.assertRaises(RuntimeError):
            cj._verify(selected, {"preset": "latency"})
        selected["flags"]["MaxGCPauseMillis"] = 40
        cj._verify(selected, {"preset": "latency"})
        with self.assertRaises(RuntimeError):
            cj._verify(selected, {"generation": "cd"*16, "preset": "latency"})
        with self.assertRaises(RuntimeError):
            cj._verify(vm(preset="generational"), {"preset": "generational"})

    def test_refuses_unknown_client(self):
        with patch.object(cj, "_ps") as call:
            with self.assertRaises(ValueError):
                cj.stop(vm(generation="../other"))
            with self.assertRaises(ValueError):
                cj.stop(vm(pid="5"))
            with self.assertRaises(ValueError):
                cj.launch("automatic")
            call.assert_not_called()
        with patch.object(cj, "_ps", return_value="closed") as call:
            cj.stop(vm())
            script = call.call_args.args[0]
            for guard in ("ProcessId", "MCFXObserver", "KnotClient", "no-sockets", "$p.Id -ne 99",
                          "$start -cne '123456789'", "ab"*16, "CloseMainWindow"):
                self.assertIn(guard, script)
            self.assertNotIn("Stop-Process", script)

    def test_timeout_only_closes_own_generation(self):
        with (patch.object(cj, "status", return_value=None), patch.object(cj, "_ps") as call,
              patch.object(cj.client, "launch"), patch.object(cj.time, "monotonic", side_effect=(0, 121)),
              patch.object(cj.secrets, "token_hex", return_value="cd"*16)):
            with self.assertRaises(RuntimeError):
                cj.launch()
            self.assertIn("$generation -cne '" + "cd"*16 + "'", call.call_args.args[0])
            self.assertIn("CloseMainWindow", call.call_args.args[0])
        with patch.object(cj, "status", return_value=vm()), patch.object(cj, "_ps") as call:
            with self.assertRaises(RuntimeError):
                cj.launch()
            call.assert_not_called()

    def test_offline_includes_smooth_frames_and_rotations(self):
        with TemporaryDirectory() as folder:
            folder = Path(folder)
            logs(folder)
            report = cj.read(folder)
            data = dict(diagnostics=dict(startEpochMs=1005), frames=[dict(elapsedMs=21, intervalMs=12)])
            with patch.dict("os.environ", MCFX_CLIENT_OFFLINE="1"), patch.object(safepoint, "read") as read:
                safepoint.attach(data)
                read.assert_not_called()
                cj.attach(data, report)
            d = data["diagnostics"]
            self.assertEqual(len(d["clientSafepoints"]), 2)
            self.assertEqual(d["clientSafepoints"][1]["reachMs"], .0001)
            self.assertEqual(d["pauses"], [dict(name="G1PauseRemark", end=8, ms=2.1)])
            self.assertEqual(d["clientGc"][0]["classUnloadingMs"], 1.111)
            self.assertEqual(d["clientGc"][0]["remarkStages"]["Class Unloading:"], 1.111)
            self.assertEqual(d["clientGc"][0]["gcId"], 7)
            self.assertEqual(report["phases"][0]["epochMs"], 1013)
            data["frames"][0]["elapsedMs"] = 1000
            with self.assertRaises(ValueError):
                cj.attach(data, report)

    def test_archived_identity_and_tamper(self):
        with TemporaryDirectory() as folder:
            folder = Path(folder)
            root = logs(folder, jfr=True)
            flight = dict(pid=99, bootEpochMs=1000, named=True)
            with patch.object(cj, "read_flight", return_value=flight) as read:
                self.assertEqual(cj.read(folder)["flight"], flight)
                read.assert_called_once_with(root/"snapshot.jfr")
                flight["pid"] = 100
                with self.assertRaises(ValueError):
                    cj.read(folder)
            (root/"mcfx-gc.log.1").write_text("other")
            with self.assertRaises(ValueError):
                cj.read(folder)

    def test_flight_weights_samples_and_nesting(self):
        rows = ["phase\t1100\t4000000\t8\t0\tPause Remark", "phase\t1099\t3000000\t8\t1\tClass Unloading",
                "allocation\t1101\t128\tRender thread\tByte\tA.a", "allocation\t1100\t300\tNetty\tString\tB.b",
                "unload\t1100", "unload\t1100", "unloaded\t1200\t55", "metaspace\t1290\t524288",
                "heap\t1290\t1048576", "sample\t1240\tRender thread\tA.a",
                "wait\t1260\t20000000\tRender thread\tjdk.ThreadPark\tA.b",
                "meta\t1001\t1300\t99\t1000\t0\ttrue"]
        f = cj._flight_events(rows)
        self.assertEqual(f["pauses"][0]["ms"], 4)
        self.assertEqual(f["phases"][0]["ms"], 3)
        self.assertEqual(f["heap"], [[1290, 1]])
        self.assertEqual(f["metaspace"], [[1290, .5]])
        self.assertEqual(f["classUnloads"], [[1100, 2]])
        self.assertEqual(f["unloaded"], [[1200, 55]])
        self.assertEqual(f["threads"], {"Render thread": 1})
        self.assertEqual(f["waits"][0]["ms"], 20)
        self.assertEqual([s["bytes"] for s in f["allocations"]], [300, 128])
        self.assertEqual(list(f["allocations"].window(1090, 1100)), [f["allocations"][0]])
        with self.assertRaises(ValueError):
            cj._flight_events(rows[:-1] + ["meta\t1001\t1300\t99\t1000\t1\ttrue"])

    def test_failed_snapshot_closes_the_verified_generation(self):
        with TemporaryDirectory() as folder:
            instance = vm(jfr=True)
            with (patch.object(cj.subprocess, "check_output", return_value="temporary"),
                  patch.object(cj, "_ps", side_effect=TimeoutError),
                  patch.object(cj, "stop") as stop,
                  patch.object(cj, "_discard") as discard):
                with self.assertRaises(TimeoutError):
                    cj.archive(instance, Path(folder))
                stop.assert_called_once_with(instance)
                discard.assert_not_called()

    def test_cleanup_checks_files_and_uses_distinct_archive(self):
        with TemporaryDirectory() as folder:
            folder = Path(folder)
            root = logs(folder, jfr=True)
            (folder/"startup.json").write_text(json.dumps(vm(jfr=True)))
            with (patch.object(cj.subprocess, "check_output", return_value=r"\\wsl.localhost\Ubuntu\home\test"),
                  patch.object(cj, "_ps", return_value="4") as ps):
                self.assertEqual(cj.cleanup(folder), 4)
                self.assertEqual(ps.call_args.args[0].count("Get-FileHash"), 2)
                (root/"snapshot.jfr").write_bytes(b"FLR\0")
                with self.assertRaises(ValueError):
                    cj.cleanup(folder)
                ps.assert_called_once()
            hashes = {p.name: cj._digest(p) for p in root.iterdir() if p.name != "manifest.json"}
            self.assertEqual(cj._check_files(root, vm(jfr=True), hashes), "exit.jfr")

    def test_g1_padded_object_copy_is_max_not_sum(self):
        samples = [(1000, 0, "[gc,start ] GC(9) Pause Young (Normal)"),
                   (1001, 1, "[gc,phases] GC(9)  Object Copy (ms): Min:  0.2, Max:  1.8, Sum: 17.9"),
                   (1002, 2, "[gc       ] GC(9) Pause Young (Normal) 10M->1M(512M) 2.070ms")]
        gc = [dict(gcId=9, endNs=2, kind="Young", ms=2.07)]
        cj._phases(samples, gc, False)
        self.assertEqual(gc[0]["objectCopyMs"], 1.8)

    def test_zgc_excludes_concurrent(self):
        z = [(10, 1, "[gc,phases ] GC(0) y: Pause Mark Start 0.320ms"),
             (12, 2, "[gc,phases ] GC(0) y: Concurrent Mark 2.17ms"),
             (13, 3, "[gc,phases ] GC(0) y: Pause Mark End 0.001ms")]
        self.assertEqual([p["kind"] for p in cj._phases(z, [], True)], ["Mark Start", "Mark End"])


if __name__ == "__main__":
    unittest.main()
