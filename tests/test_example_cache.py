import contextlib
import json
from zipfile import ZipFile
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import workspace


class ExampleCache(unittest.TestCase):
    def test_windows_bundle_rejects_stale_scene_with_fresh_pattern(self):
        with tempfile.TemporaryDirectory() as directory:
            def sample(name, version, game="1.21.8"):
                path = Path(directory) / name
                with ZipFile(path, "w") as pack:
                    pack.writestr("mcfx-manifest.json", json.dumps(
                        {"compiler_version": version, "minecraft_version": game}))
                return path

            files = {"samples/new.zip": sample("new.zip", "0.59.0"), "other.md": None}
            workspace.check_sample_versions(files, "0.59.0")
            for version, game in [("0.58.0", "1.21.8"), ("0.59.0", "26.3")]:
                files["samples/scene.zip"] = sample("scene.zip", version, game)
                with self.assertRaisesRegex(ValueError, "scene.zip"):
                    workspace.check_sample_versions(files, "0.59.0")


    def test_examples_and_practice_have_distinct_standalone_namespaces(self):
        patterns = ["fx" + name for name in workspace.EXAMPLES]
        self.assertEqual(len(patterns), len(set(patterns)))
        practice = {"fx" + name for name in workspace.PRACTICE
                    if name != "training" and not name.startswith("field")}
        self.assertFalse(set(patterns).intersection(practice | {"fxtrain", "fxfield"}))

    def test_pattern_namespaces_fit_and_do_not_shadow_combat_samples(self):
        self.assertTrue(all(len("fx" + name) <= 9 for name in workspace.EXAMPLES))
        for collection in (workspace.HUNT, workspace.VOLLEY, workspace.CHAIN,
                           workspace.SHADE, workspace.TEMPER, workspace.BREACH,
                           workspace.SEAL, workspace.VEIL):
            with self.subTest(collection=collection):
                conflicts = set(workspace.EXAMPLES).intersection(collection)
                # The two existing 0.21/0.40 ember archives must stay reproducible.
                if collection is workspace.VOLLEY:
                    conflicts.discard("ember")
                self.assertFalse(conflicts, conflicts)

    def test_receipt_checks_compiler_source_and_pack(self):
        with tempfile.TemporaryDirectory() as temp, contextlib.redirect_stdout(io.StringIO()):
            dst = Path(temp)
            src = dst / "gilt.mcfx.json"
            src.write_bytes(b'{"minecraft_version":"1.21.8"}')
            exe = dst / "mcfx"
            exe.write_bytes(b"compiler")
            calls = []

            def compile_fixture(cmd, check):
                self.assertTrue(check)
                calls.append(cmd)
                if cmd[-1] != "--check":
                    cmd[-1].mkdir()
                    (cmd[-1] / "pack.mcmeta").write_bytes(src.read_bytes())

            def build(force=False):
                workspace.build_examples(exe, ["gilt", "gilt"], dst, force)

            with patch.object(workspace, "EXAMPLE", src), patch.object(workspace, "CACHE", dst), \
                 patch.object(workspace.subprocess, "run", compile_fixture):
                build()
                build()
                self.assertEqual(len(calls), 2)
                (dst / "gilt-1.21.8.zip").write_bytes(b"bad")
                build()
                src.write_bytes(src.read_bytes() + b" ")
                build()
                exe.write_bytes(b"updated")
                build()
                build(True)
                self.assertEqual(len(calls), 10)
                self.assertTrue(all(cmd[-1] == "--check" for cmd in calls[1::2]))
