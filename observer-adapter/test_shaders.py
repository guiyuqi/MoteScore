"""Offline checks. No Windows process, HTTP request or mod download."""
import base64
import hashlib
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import client
import client_jvm
import safepoint
import sampling
import shaders


def profile(name):
    # These fixtures exercise the ordinary launcher, even inside an isolated lab.
    return patch.dict(os.environ, MCFX_SHADER=name, MCFX_ISOLATED="0")


class ShaderProfile(unittest.TestCase):
    def test_opt_in_and_pinned_versions(self):
        with profile(""):
            self.assertFalse(shaders.active())
        with profile("complementary"):
            self.assertTrue(shaders.active())
        with profile("../other"), patch("client.subprocess.run") as run:
            with self.assertRaisesRegex(ValueError, "MCFX_SHADER"):
                client.launch()
            run.assert_not_called()
        with self.assertRaisesRegex(ValueError, "1.21.8"):
            shaders.prepare(None, "26.3")
        self.assertEqual(set(shaders.FILES), {
            "ComplementaryReimagined_r5.10.1.zip",
            "iris-fabric-1.9.6+mc1.21.8.jar",
            "sodium-fabric-0.7.2+mc1.21.8.jar",
        })
        for url, digest in shaders.FILES.values():
            self.assertTrue(url.startswith("https://cdn.modrinth.com/data/"))
            self.assertRegex(digest, "^[a-f0-9]{128}$")

    def test_validate_before_publishing_and_on_every_cache_hit(self):
        name, data = "test.jar", b"locally supplied bytes"
        pins = {name: ("https://example.invalid/test.jar", hashlib.sha512(data).hexdigest())}
        def download(command, check):
            self.assertTrue(check)
            Path(command[command.index("-o") + 1]).write_bytes(data)
        with (TemporaryDirectory() as temp, patch.object(shaders, "FILES", pins),
              patch("shaders.subprocess.run", side_effect=download) as run):
            path = Path(temp) / "complementary" / name
            expected = [dict(name=name, hash=hashlib.sha256(data).hexdigest())]
            for _ in range(2):
                self.assertEqual(shaders.prepare(temp, "1.21.8"), expected)
            run.assert_called_once()
            path.write_bytes(b"broken")
            with self.assertRaisesRegex(ValueError, "校验失败"):
                shaders.prepare(temp, "1.21.8")
            path.unlink()
            pins[name] = (pins[name][0], "0"*128)
            with self.assertRaisesRegex(ValueError, "下载内容校验失败"):
                shaders.prepare(temp, "1.21.8")
            self.assertEqual(list(path.parent.iterdir()), [])
            path.symlink_to(path.parent / "missing")
            with self.assertRaisesRegex(ValueError, "无效"):
                shaders.prepare(temp, "1.21.8")

    def test_matching_profile_for_window_vm_and_gc_queries(self):
        for name, suffix in (("", ""), ("complementary", "-complementary")):
            with (profile(name), patch("shutil.which", return_value="powershell.exe"),
                  patch("subprocess.run", return_value=SimpleNamespace(stdout=b"", returncode=0)) as run):
                client._window(False)
                self.assertIsNone(client_jvm.status())
                self.assertEqual(safepoint.read(), [])
                commands = [c.args[0][-1] for c in run.call_args_list]
                self.assertEqual(len(commands), 3)
                commands[1] = base64.b64decode(commands[1]).decode("utf-16-le")
                for command in commands:
                    self.assertIn(r"'MCFX-Observer\1.21.8" + suffix + "'", command)
                    self.assertNotIn("Stop-Process", command)

    def test_profile_switch_does_not_leave_shader_mods_in_vanilla_launch(self):
        with TemporaryDirectory() as temp:
            hmcl = Path(temp) / "hmcl"
            instance = hmcl / "versions" / "1.21.8-Fabric" / "1.21.8-Fabric"
            instance.parent.mkdir(parents=True)
            meta = dict(mainClass="net.fabricmc.loader.impl.launch.knot.KnotClient",
                        patches=[dict(id="game", version="1.21.8")], libraries=[], assetIndex=dict(id="test"))
            Path(str(instance)+".json").write_text(json.dumps(meta))
            Path(str(instance)+".jar").write_bytes(b"")
            inputs = {p: p.read_bytes() for p in hmcl.rglob("*") if p.is_file()}
            cache = Path(temp) / "cache"
            cache.mkdir()
            for name in ("complementary", ""):
                with (profile(name), patch.dict(os.environ, MCFX_HMCL=str(hmcl)),
                      patch.object(client, "CACHE", cache), patch("os.umask"),
                      patch("client.prepare_mods", return_value=["plain"]),
                      patch("shaders.prepare", return_value=["iris", "sodium", "pack"]) as prepare,
                      patch("subprocess.check_output", return_value="C:/test"),
                      patch("subprocess.run") as run):
                    client.launch()
                    run.assert_called_once()
                    self.assertEqual(run.call_args.args[0][0], "powershell.exe")
                    spec = json.loads((cache/"launch.json").read_bytes())
                    self.assertEqual(spec["mods"], ["plain"])
                    if name:
                        prepare.assert_called_once_with(cache, "1.21.8")
                        self.assertEqual(spec["shaders"], ["iris", "sodium", "pack"])
                    else:
                        prepare.assert_not_called()
                        self.assertNotIn("shaders", spec)
                    self.assertTrue((cache / name / "mcinspector.json").is_file())
            self.assertEqual({p: p.read_bytes() for p in hmcl.rglob("*") if p.is_file()}, inputs)

    def test_existing_profile_cannot_be_reused_across_renderers(self):
        with TemporaryDirectory() as temp, patch.object(client, "CACHE", Path(temp)):
            inspector = client.CACHE / "mcinspector.json"
            token = client.CACHE / "mcfx-observer.token"
            original = b'{"auth_token":"original"}'
            inspector.write_bytes(original)
            token.write_bytes(b"previous")
            for name in ("", "complementary"):
                with (profile(name), patch("http.client.HTTPConnection") as conn,
                      patch.object(client, "launch") as launch):
                    client.prepare_credentials()
                    root = client.CACHE / name
                    saved = json.loads((root / inspector.name).read_bytes())["auth_token"]
                    key = (root / token.name).read_text()
                    self.assertEqual(saved == "original", not name)
                    self.assertEqual(key == "previous", not name)
                    response = conn.return_value.getresponse.return_value
                    response.status = 401
                    with self.assertRaisesRegex(RuntimeError, "MCFX_SHADER"):
                        client.ensure()
                    launch.assert_not_called()
                    request = conn.return_value.request
                    self.assertEqual(request.call_args.args[3]["Authorization"], "Bearer " + saved)
                    response.status = 200
                    response.read.return_value = b"{}"
                    sampling.request("status")
                    self.assertEqual(request.call_args.args[3]["Authorization"], "Bearer " + key)
            self.assertEqual(inspector.read_bytes(), original)
            self.assertEqual(token.read_bytes(), b"previous")

    def test_extended_startup_wait_does_not_restart_or_hide_identity_errors(self):
        slow = RuntimeError("render thread did not respond within 10 seconds")
        inspector = Mock()
        inspector.state.side_effect = [slow, {"inWorld": False, "screen": "title"}]
        with (profile("complementary"), patch.object(client, "launch") as launch,
              patch.object(client, "Inspector", side_effect=[TimeoutError(), inspector, inspector]),
              patch("time.sleep"), patch("time.monotonic", side_effect=[0, 1, 231])):
            self.assertIs(client.ensure(), inspector)
            launch.assert_not_called()
        for name, err in (("", slow), ("complementary", RuntimeError("wrong client"))):
            inspector.state.side_effect = err
            with profile(name), patch("time.sleep"):
                with self.assertRaisesRegex(RuntimeError, str(err)):
                    client.wait_ready(inspector=inspector)

    def test_resume_requires_original_rendering_profile_but_status_is_offline(self):
        args = SimpleNamespace(action="profile", resume="batch")
        for name, plan in (("", {"renderer":"complementary"}), ("complementary", {})):
            with (profile(name), patch("sampling.checkpoint.local_root", return_value=Path("batch")),
                  patch("sampling.checkpoint.load", return_value=({}, plan, [])),
                  patch("sampling.checkpoint.Progress") as progress, patch("sampling.quiet_builds") as lock):
                progress.return_value.todo = [1]
                progress.return_value.reused = 0
                args.action = "profile"
                with self.assertRaisesRegex(ValueError, "MCFX_SHADER"):
                    sampling.run(args)
                args.action = "profile-status"
                self.assertEqual(sampling.run(args), progress.return_value.summary.return_value)
                lock.assert_not_called()

    def test_only_shader_plans_get_an_extra_renderer_field(self):
        args = SimpleNamespace(views="front,side", runs=1, pack="art.zip", ticks="1", tail=80,
                               lighting="studio", aim=3.15)
        builds = [(Path(args.pack), dict(duration=4, loop=False, id="art"))]
        for name in ("", "complementary"):
            with (profile(name), TemporaryDirectory() as temp,
                  patch("sampling.lab.ROOT", Path(temp)), patch("sampling.lab.start") as server,
                  patch("sampling.batch.sources", return_value=builds),
                  patch("sampling.checkpoint.initialize") as init):
                sampling.create(args)
                plan = init.call_args.args[1]
                self.assertEqual(plan.get("renderer"), name or None)
                server.assert_not_called()


if __name__ == "__main__":
    unittest.main()
