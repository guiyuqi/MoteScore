"""A stale local HTTP connection must not replay an already recorded sequence."""
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import sampling


class CameraAfterCapture(unittest.TestCase):
    def run_capture(self, seconds, changed=False, disconnected=False):
        camera = dict(x=0, y=20, z=0, yaw=0, pitch=90)
        view = dict(inWorld=True, window=dict(mouseWidth=1280), player=camera)
        with tempfile.TemporaryDirectory() as d, patch.object(sampling, "record", return_value="capture") as record, \
                patch.object(sampling.client, "Inspector") as fresh, patch.object(sampling.review, "connect") as connect, \
                patch.object(sampling.time, "monotonic", side_effect=[1, 1+seconds]):
            connect.return_value.state.side_effect = [view, TimeoutError()]
            fresh.return_value.state.return_value = dict(view, inWorld=not disconnected,
                                                        player=dict(camera, x=2 if changed else 0))
            def run():
                return sampling.capture_pass("front", 1, {}, [], 380, Path(d), True)
            if changed or disconnected:
                with self.assertRaisesRegex(RuntimeError, "机位|已失效"):
                    run()
            else:
                self.assertEqual(run(), "capture")
            self.assertEqual(connect.return_value.state.call_count, 1 if seconds >= 30 else 2)
            self.assertEqual((connect.call_count, record.call_count, fresh.call_count), (1, 1, 1))
            self.assertEqual((Path(d)/"camera.json").exists(), not (changed or disconnected))

    def test_verify_once_after_short_read_timeout(self):
        self.run_capture(19)

    def test_reopen_after_save_without_repositioning(self):
        self.run_capture(35)

    def test_keep_rejecting_changed_or_missing_view(self):
        self.run_capture(19, changed=True)
        self.run_capture(35, disconnected=True)
