import io
import os
import unittest
from contextlib import redirect_stderr
from unittest.mock import patch

import memory_guard


def snapshot(**overrides):
    return dict(dict(availableMiB=2048, commitFreeMiB=6500,
                     pagesRead=10, pagesOut=0, guestMiB=4096), **overrides)


class MemoryGuardTests(unittest.TestCase):
    def gate(self, *samples, **options):
        with patch("memory_guard.read", side_effect=samples) as read, \
                patch("memory_guard.time.sleep") as wait, redirect_stderr(io.StringIO()):
            result = memory_guard.gate(**options)
        self.assertEqual(len(samples), read.call_count)
        self.assertEqual(len(samples) - 1, wait.call_count)
        self.assertFalse(result["paused"])
        return result["resumed"]

    def test_stable_active_pass_never_waits(self):
        self.assertFalse(self.gate(snapshot(availableMiB=850)))

    def test_startup_requires_two_clean_samples(self):
        self.assertTrue(self.gate(snapshot(), snapshot(commitFreeMiB=3000),
                                  snapshot(), snapshot(), starting=True))

    def test_pressure_resets_hysteresis(self):
        self.assertTrue(self.gate(snapshot(availableMiB=186), snapshot(),
                                  snapshot(guestMiB=999), snapshot(),
                                  snapshot(availableMiB=830, pagesOut=50000),
                                  snapshot(), snapshot()))

    def test_timeout_is_a_recoverable_checkpoint(self):
        with self.assertRaisesRegex(RuntimeError, "--resume"):
            self.gate(snapshot(commitFreeMiB=512), timeout=0)

    @patch.dict(os.environ, dict(MCFX_ISOLATED="1", MCFX_CLIENT_CLOCK="0"), clear=True)
    def test_resume_restores_both_and_leaves_parent_untouched(self):
        with self.assertRaisesRegex(RuntimeError, "中断"):
            with memory_guard.protect(dict(memoryGuard=1, clientClock=1)):
                self.assertEqual(os.getenv("MCFX_MEMORY_GUARD"), "1")
                self.assertEqual(os.getenv("MCFX_CLIENT_CLOCK"), "1")
                raise RuntimeError("中断")
        self.assertIsNone(os.getenv("MCFX_MEMORY_GUARD"))
        self.assertEqual(os.getenv("MCFX_CLIENT_CLOCK"), "0")

    def test_offline_cannot_impersonate_live(self):
        for options in ({}, dict(MCFX_CLIENT_OFFLINE="1", MCFX_ISOLATED="1")):
            with patch.dict(os.environ, options, clear=True):
                with self.assertRaisesRegex(ValueError, "MCFX_ISOLATED"):
                    with memory_guard.protect(dict(clientClock=1, memoryGuard=1)):
                        self.fail("缺少隔离实测配置")
                with memory_guard.protect({}):
                    self.assertIsNone(os.getenv("MCFX_CLIENT_CLOCK"))
                    self.assertIsNone(os.getenv("MCFX_MEMORY_GUARD"))


    @patch.dict(os.environ, dict(MCFX_MEMORY_GUARD="1"))
    def test_memory_timeout_does_not_reopen_an_idle_camera_or_arm(self):
        import sampling
        with patch.object(memory_guard, "gate", side_effect=RuntimeError("--resume")), \
                patch.object(sampling.review, "connect") as camera, patch.object(sampling, "record") as record:
            with self.assertRaisesRegex(RuntimeError, "--resume"):
                sampling.capture_pass("detail", 3.15, {}, [], 320, None, True)
            camera.assert_not_called()
            record.assert_not_called()

    @patch.dict(os.environ, dict(MCFX_CLIENT_OFFLINE="1", MCFX_ISOLATED="1"))
    def test_direct_targeted_recheck_also_refuses_offline_log_collection(self):
        import sampling
        with patch.object(sampling.lab, "start") as start:
            with self.assertRaisesRegex(ValueError, "MCFX_CLIENT_OFFLINE"):
                with sampling.session(dict(clientClock=1), None):
                    self.fail("定向复测不能跳过日志")
            start.assert_not_called()
    def test_active_alarm_prevents_capture_without_touching_lab(self):
        import tempfile
        with tempfile.NamedTemporaryFile() as file, patch.dict(os.environ, {"MCFX_MEMORY_STOP_FILE": file.name}):
            with self.assertRaisesRegex(memory_guard.PressureError, "--resume"):
                memory_guard.gate()

    def test_read_only_page_burst_does_not_mask_heavy_writes(self):
        self.assertFalse(self.gate(snapshot(availableMiB=900, pagesRead=4000)))
        self.assertTrue(self.gate(snapshot(availableMiB=900, pagesOut=5000), snapshot(), snapshot()))

    def test_lower_heap_is_explicit_and_verified(self):
        import client_jvm
        import lab
        self.assertEqual(lab.JVM_PRESETS["lean"][:2], ("-Xms384M", "-Xmx1280M"))
        self.assertEqual(lab.JVM_PRESETS["default"][:2], ("-Xms512M", "-Xmx3072M"))
        flags = dict(InitialHeapSize=384 << 20, MaxHeapSize=1536 << 20, MinHeapFreeRatio=20,
                     MaxHeapFreeRatio=40, UseG1GC=True, ClassUnloadingWithConcurrentMark=True)
        vm = dict(preset="lean", flags=flags)
        client_jvm._verify(vm, dict(preset="lean"))
        flags["MaxHeapSize"] = 2560 << 20
        with self.assertRaisesRegex(RuntimeError, "参数"):
            client_jvm._verify(vm, dict(preset="lean"))
