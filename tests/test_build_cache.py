"""The cache policy is testable in isolation without Rust or a live server."""
import contextlib
import io
import os
from pathlib import Path
import tempfile
import unittest

import build_cache as cache


class CachePolicy(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.disposable = []
        self.keep = []
        redirect = contextlib.redirect_stdout(io.StringIO())
        redirect.__enter__()
        self.addCleanup(redirect.__exit__, None, None, None)
        for name in cache.PROFILES:
            d = self.root / name
            (d / "deps").mkdir(parents=True)
            (self.root / name.split("/")[0] / "CACHEDIR.TAG").write_bytes(cache.SIGNATURE)
            self.disposable.extend([d/"deps/object", d/"mcfx.d"])
            self.keep.extend([d/"mcfx",d/"mcfx-studio.exe",d/"custom.json"])
        self.keep.extend(self.root / f for f in ("archive.zip", "profile.zip", "project.json"))
        for path in self.keep + self.disposable:
            path.write_bytes(b"preserve")

    def test_status_and_retention(self):
        self.assertGreater(cache.manage(self.root),0)
        self.assertEqual(cache.manage(self.root,"clean",2**31),0)
        self.assertTrue(all(f.is_file() for f in self.disposable))
        cache.manage(self.root,"clean")
        self.assertTrue(all(f.read_bytes()==b"preserve" for f in self.keep))
        self.assertFalse(any(f.exists() for f in self.disposable))
        self.assertEqual(cache.manage(self.root),0)

    @unittest.skipIf(os.name=="nt","needs symlink privileges")
    def test_refuse_links_even_inside_objects(self):
        for link in (self.root/"studio-test/debug/build",self.root/"studio-test/debug/deps/link"):
            link.symlink_to(self.root)
            with self.assertRaises(ValueError):
                cache.manage(self.root,"clean")
            self.assertTrue(all(f.is_file() for f in self.keep + self.disposable))
            link.unlink()

    def test_missing_signature_stops_whole_clean(self):
        (self.root/"studio-test/CACHEDIR.TAG").unlink()
        with self.assertRaises(ValueError):
            cache.manage(self.root,"clean")
        self.assertTrue(all(f.is_file() for f in self.disposable))

    def test_active_build(self):
        with cache.building(self.root):
            with self.assertRaises(OSError):
                cache.manage(self.root,"clean")
            cache.after_success(self.root, release=True)
            self.assertTrue(all(f.is_file() for f in self.disposable))

    def test_native_cargo_lock(self):
        for marker in (".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"):
            with cache._lock(self.root/"studio-test/debug"/marker, True):
                with self.assertRaises(OSError):
                    cache.manage(self.root,"clean")
                self.assertTrue(all(f.is_file() for f in self.disposable))

    def test_executable_blocks_are_not_double_counted(self):
        profile = self.root/"particle-target/release"
        amount = cache.manage(self.root)
        os.link(profile/"mcfx",profile/"deps/link")
        self.assertEqual(cache.manage(self.root), amount)
        cache.manage(self.root, "clean")
        self.assertEqual((profile/"mcfx").read_bytes(), b"preserve")

    def test_success_and_opt_out(self):
        from unittest.mock import patch
        with patch.dict(os.environ, MCFX_KEEP_CACHE="1"):
            cache.after_success(self.root, True)
            self.assertTrue(all(f.is_file() for f in self.disposable))
        with patch.dict(os.environ, MCFX_KEEP_CACHE="0"):
            cache.after_success(self.root)
            self.assertTrue(all(f.is_file() for f in self.disposable))
            cache.after_success(self.root, True)
            self.assertFalse(any(f.exists() for f in self.disposable))

class SamplingIsolation(unittest.TestCase):
    def test_studio_releases_build_lock_before_opening_window(self):
        from unittest.mock import patch
        import workspace
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            def window(args, **kwargs):
                self.assertIn("mcfx-studio", str(args[0]))
                self.assertEqual(args[1:], ["test.json"])
                with cache._lock(root/"mcfx-build.lock", True):
                    pass
            with patch.object(workspace, "CACHE", root), patch.object(workspace, "cargo") as build, \
                    patch.object(workspace.subprocess, "run", side_effect=window) as launch, \
                    patch("sys.argv", ["workspace.py","run","studio","test.json"]):
                workspace.main()
                build.assert_called_once_with("build", "--release", desktop=True)
                launch.assert_called_once()
                with cache._lock(root/"mcfx-build.lock", True), self.assertRaises(SystemExit):
                    workspace.main()
                build.assert_called_once()
