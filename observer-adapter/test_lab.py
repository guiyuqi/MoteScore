"""Offline regression tests. No local server or game window needed."""
import base64
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch
import zipfile

from PIL import Image

import client
import lab


class LabTests(unittest.TestCase):
    @patch('lab.subprocess.run')
    def test_tmux_access_error_never_reinitializes_lab(self, command):
        command.return_value = Mock(returncode=1)
        for message in ("error connecting to /tmp/tmux-1000/mcfx-lab (Operation not permitted)",
                        "error connecting to /tmp/tmux-1000/mcfx-lab (Permission denied)",
                        "unexpected tmux failure"):
            command.return_value.stderr = message
            with patch("lab.versions.profile") as profile:
                with self.assertRaisesRegex(RuntimeError, "tmux"):
                    lab.start()
                profile.assert_not_called()
        self.assertEqual(command.call_count, 3)

    @patch('lab.subprocess.run')
    @patch('lab.time.sleep')
    def test_tmux_last_session_exit_needs_a_confirmed_status(self, sleep, command):
        for message in ("server exited unexpectedly\n", "no current target\n"):
            command.reset_mock()
            sleep.reset_mock()
            race = Mock(returncode=1, stderr=message)
            missing = Mock(returncode=1, stderr="can't find session: =lab")
            command.side_effect = [race, missing, race, Mock(returncode=0), race, race]
            self.assertFalse(lab.running())
            self.assertTrue(lab.running())
            with self.assertRaisesRegex(RuntimeError, "tmux"):
                lab.running()
            self.assertEqual(sleep.call_count, 3)

    @patch('lab.subprocess.run')
    def test_tmux_distinguishes_missing_and_active_lab(self, command):
        command.return_value = Mock(returncode=1)
        for message in ("no server running on /tmp/tmux-1000/mcfx-lab", "can't find session: =lab",
                        "error connecting to /tmp/tmux-1000/mcfx-lab (No such file or directory)",
                        "error connecting to /tmp/tmux-1000/mcfx-lab (Connection refused)"):
            command.return_value.stderr = message
            self.assertFalse(lab.running())
        command.return_value.returncode = 0
        self.assertTrue(lab.running())

    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.path = Path(root.name) / "sample.zip"

    def make_zip(self, *, version="1.21.8", bad_digest=False, duplicate=False, **fields):
        fn = "data/demo/function/spawn.mcfunction"
        script = b"return 1"
        metadata = json.dumps({"pack": {"pack_format": 81}}).encode()
        files = {fn: script, "pack.mcmeta": metadata}
        manifest = dict(id="fixture", backend="baked", namespace="demo", minecraft_version=version,
                        pack_format=81, generator="mcfx/baked-v1",
                        outputs={k: hashlib.sha256(v).hexdigest() for k,v in files.items()})
        manifest.update(fields)
        if bad_digest:
            files[fn] = b"return 2"
        if duplicate:
            files["extra"] = b"extra"
        with zipfile.ZipFile(self.path, "w") as z:
            for k,v in files.items():
                z.writestr(k,v)
            z.writestr("mcfx-manifest.json", json.dumps(manifest))

    def test_pack(self):
        self.make_zip()
        self.assertEqual(lab.pack_info(self.path)["function"], "demo:spawn")

    @patch("lab.time.sleep")
    @patch("lab.command")
    def test_reload_check_retries_only_read_and_rejects_persistent_failure(self, command, sleep):
        command.side_effect = ["", "file/mcfx_lab", "file/mcfx.zip file/mcfx_lab"]
        lab.check_enabled()
        self.assertEqual(command.call_count, 3)
        self.assertTrue(all(c.args == ("datapack list enabled",) for c in command.call_args_list))
        command.reset_mock()
        command.side_effect = None
        command.return_value = "file/mcfx.zip"
        with self.assertRaises(RuntimeError):
            lab.check_enabled()
        self.assertEqual(command.call_count, 4)
        self.assertEqual(sleep.call_count, 5)

    def test_reject_invalid_before_deploy(self):
        for case in [dict(version="26.3"), dict(bad_digest=True), dict(duplicate=True),
                     dict(namespace="demo\nstop"), dict(backend="scene-bundle", scenes=[])]:
            with self.subTest(case=case):
                self.make_zip(**case)
                with self.assertRaises(ValueError):
                    lab.pack_info(self.path)

    def test_refuse_other_servers_and_players(self):
        for name, address in [(client.PLAYER,"elsewhere"), ("other",client.ADDRESS)]:
            inspector = client.Inspector.__new__(client.Inspector)
            inspector.call = Mock(return_value=[{"text":json.dumps(dict(
                inWorld=True, player=dict(name=name), server=dict(address=address)))}])
            with self.assertRaises(RuntimeError):
                inspector.join()
            inspector.call.assert_called_once_with("get_state")

    def test_capture_requires_png(self):
        inspector = client.Inspector.__new__(client.Inspector)
        inspector.call = Mock(return_value=[{"type": "text", "text": "OK"}])
        with self.assertRaises(RuntimeError):
            inspector.screenshot()
        with io.BytesIO() as buf:
            Image.new("RGB", (4,4)).save(buf, format="PNG")
            png = buf.getvalue()
        inspector.call.return_value = [{"type": "image", "mimeType": "image/png",
                                         "data": base64.b64encode(png).decode()}]
        self.assertEqual(inspector.screenshot(), png)

    def test_rollback(self):
        self.make_zip()
        old = self.path.with_name("mcfx.zip")
        old.write_bytes(b"original")
        with patch.object(lab, "ROOT", old.parent), patch.object(lab, "PACK", old), \
             patch.object(lab, "start"), patch.object(lab, "clear"), \
             patch.object(lab, "reload_pack", side_effect=[RuntimeError("load failed"),None]) as reload:
            with self.assertRaisesRegex(RuntimeError, "load failed"):
                lab.deploy(self.path)
            self.assertEqual(old.read_bytes(), b"original")
            self.assertEqual(reload.call_count, 2)


if __name__ == "__main__":
    unittest.main()
