import contextlib
import hashlib
import json
from zipfile import ZipFile
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch, Mock

import workspace


class ExampleCache(unittest.TestCase):
    def test_invalid_namespace_stops_before_the_first_compilation(self):
        with patch.object(workspace, "EXAMPLES", ("valid", "too_long")):
            with self.assertRaisesRegex(ValueError, "fxtoo_long"):
                workspace.build_examples(None, iter(("valid", "too_long")), None)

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


    def test_same_version_rejects_changed_demo_and_source(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            sample, src, demo = (root / n for n in ("pack.zip", "example.json", "demo.zip"))
            files = {"samples/test-1.21.8.zip": sample, "examples/test.mcfx.json": src}
            with ZipFile(sample, "w") as z:
                z.writestr("mcfx-manifest.json", json.dumps({"input_sha256": hashlib.sha256(b"A").hexdigest()}))
            for name, a, b in [("test", b"A", b"A"), ("other", b"A", b"A"),
                                ("test", b"A", b"B"), ("test", b"B", b"B")]:
                src.write_bytes(a)
                with ZipFile(demo, "w") as z:
                    z.writestr("mcfx-preview.json", json.dumps({"effect": name}))
                    z.writestr("content/mcfx/test.mcfx.json", b)
                if name == "test" and a == b == b"A":
                    workspace.check_capture_sources(demo, files, ("test",))
                else:
                    with self.assertRaises(ValueError):
                        workspace.check_capture_sources(demo, files, ("test",))

    def test_portable_contour_guide_resolves_both_movies_and_mcp_at_bundle_root(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "CONTOUR.md"
            path.write_text("[MCP](MCP.md) [影片](../dist/studies/edge73/gallery/edge73-shader.mp4) "
                            "[实测](../dist/studies/edge73/film.json)", encoding="utf-8")
            self.assertEqual(workspace.windows_guide(path),
                             "[MCP](../MCP.md) [影片](../observation/edge73/edge73-shader.mp4) "
                             "[实测](../observation/edge73/film.json)")

    def test_start_guide_keeps_local_and_optional_light_links(self):
        notes = ("[入门](LIGHT.md) [MCP](MCP.md) [习作](../examples/LAMP81.md) "
                 "[图](../dist/studies/lamp81/gallery/index.html) [用时](../dist/studies/pacing801/index.html)")
        self.assertEqual(workspace.portable_start(notes),
                         "[入门](docs/LIGHT.md) [MCP](MCP.md) [习作](examples/LAMP81.md) "
                         "[图](observation/lamp81/index.html) [用时](observation/pacing801/index.html)")

    def test_portable_mcp_keeps_colour_study_anchor_after_moving_to_root(self):
        notes = "[试色](../examples/AUTUMN80.md#枝干提亮实机复测) [操作](COLOR.md) [试笔](#试笔)"
        self.assertEqual(workspace.portable_mcp(notes),
                         "[试色](examples/AUTUMN80.md#枝干提亮实机复测) [操作](docs/COLOR.md) [试笔](#试笔)")

    def test_portable_mcp_retains_light_evidence_and_finds_optional_gallery(self):
        text = "[记录](grading-0810.json) [实机](../dist/studies/lamp81/gallery/grade/index.html)"
        portable = workspace.portable_mcp(text)
        self.assertEqual(portable, "[记录](docs/grading-0810.json) [实机](observation/lamp81/grade/index.html)")
        self.assertEqual(workspace.gallery_release.core_links("MCP.md", portable, {"docs/grading-0810.json"}),
                         "[记录](docs/grading-0810.json) [实机 · 选装](gallery.html#lamp81)")

    def test_portable_example_uses_the_same_mcp_manual_as_the_editor(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "FROST79.md"
            path.write_text("[MCP](../docs/MCP.md) [精修](../docs/REFINE.md) "
                            "[画廊](../dist/studies/frost79/gallery/index.html)", encoding="utf-8")
            self.assertEqual(workspace.windows_guide(path),
                             "[MCP](../MCP.md) [精修](../docs/REFINE.md) "
                             "[画廊](../observation/frost79/index.html)")

    def test_study_guides_relocate_all_local_and_optional_galleries(self):
        for group in workspace.STUDY_SOURCES.values():
            for name in group:
                if not name.endswith(".md"):
                    continue
                with self.subTest(name=name):
                    self.assertIn(name, workspace.PORTABLE_GUIDES)
                    text = workspace.windows_guide(workspace.ROOT / name)
                    if name in ("docs/UNIFIED.md", "docs/INSPECTION.md", "examples/FERRY82.md"):
                        self.assertNotIn("](../dist/studies/", text)
                        slim = workspace.gallery_release.core_links(name, text, set())
                        self.assertIn("gallery.html#ferry82", slim)
                        self.assertNotIn("](../observation/", slim)

    def test_archive_requires_every_local_guide_reference(self):
        for with_frame in [False, True]:
            with ZipFile(io.BytesIO(), "w") as z:
                z.writestr("docs/test.md", "[outside](https://example.com) [sect](#frame) ![frame](../frames/01.png)")
                if with_frame:
                    z.writestr("frames/01.png", b"sample")
                    workspace.check_guide_links(z)
                else:
                    with self.assertRaisesRegex(ValueError, "01.png"):
                        workspace.check_guide_links(z)

    def test_preflight_detects_space_on_host_separately(self):
        with patch.dict(workspace.os.environ, WSL_DISTRO_NAME="test"), patch.object(Path, "is_mount", return_value=True), \
                patch.object(workspace.shutil, "disk_usage", side_effect=(Mock(free=2**40), Mock(free=2**20))):
            with self.assertRaisesRegex(OSError, "/mnt/c"):
                workspace.check_space(Path("/tmp"), 512)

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
