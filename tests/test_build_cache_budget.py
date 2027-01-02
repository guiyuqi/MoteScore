"""Only use disposable cache trees, including when the caller has a configured target."""
from contextlib import redirect_stdout
from io import StringIO
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

import build_cache as cache


class PrivateCache(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.parent = Path(temp.name).resolve()
        self.cache = self.parent/"default"
        self.other = self.parent/"alternate"
        self.cache.mkdir()
        patcher = patch.dict(os.environ, MCFX_BUILD_CACHE=str(self.other), MCFX_CACHE_BUDGET_MIB="1", MCFX_KEEP_CACHE="0")
        patcher.start()
        self.addCleanup(patcher.stop)
        self.output = StringIO()
        quiet = redirect_stdout(self.output)
        quiet.__enter__()
        self.addCleanup(quiet.__exit__, None,None,None)

    def add_profile(self, root, name, age):
        directory = root/name
        deps = directory/"deps"
        deps.mkdir(parents=True)
        (root/name.split("/")[0]/"CACHEDIR.TAG").write_bytes(cache.SIGNATURE)
        (directory/"mcfx").write_bytes(b"binary")
        (deps/"object").write_bytes(os.urandom(600*1024))
        os.utime(deps, (age,age))
        return deps

    def test_status_does_not_create_a_cache(self):
        self.assertEqual(cache.manage(self.cache), 0)
        self.assertFalse(self.other.exists())
        self.assertIn("可用",self.output.getvalue())
        self.assertIn(str(self.other),self.output.getvalue())

    def test_private_directory_keeps_both_locks_and_leaves_old_targets_alone(self):
        original = self.add_profile(self.cache, cache.PROFILES[0], 10)
        self.other.mkdir()
        note = self.other/"README.md"
        note.write_text("keep")
        root = cache.target_root(self.cache)
        with cache.building(self.cache):
            for path in [root,self.cache]:
                with self.assertRaises(OSError),cache._lock(path/"mcfx-build.lock",True):
                    pass
            deps = self.add_profile(root,cache.PROFILES[1],12)
            with self.assertRaises(OSError):
                cache.manage(self.cache,"clean")
        with cache._lock(root/"mcfx-build.lock",True),self.assertRaises(OSError):
            cache.manage(self.cache,"clean")
        with cache._lock(deps.parent/".cargo-lock",True),self.assertRaises(OSError):
            cache.manage(self.cache,"trim")
        self.assertGreater(cache.manage(self.cache,"clean"),0)
        self.assertFalse(deps.exists())
        self.assertTrue((deps.parent/"mcfx").is_file() and original.exists())
        self.assertEqual(note.read_text(),"keep")

    def test_budget_reclaims_an_old_profile_only(self):
        with cache.building(self.cache):
            root = cache.target_root(self.cache)
            hot = self.add_profile(root,cache.PROFILES[0],120)
            cold = self.add_profile(root,cache.PROFILES[1],30)
        cache.after_success(self.cache)
        self.assertFalse(cold.exists())
        self.assertTrue(hot.exists())
        self.assertEqual(cache.manage(self.cache,"trim"),0)
        self.assertEqual((cold.parent/"mcfx").read_bytes(),b"binary")
        with patch.dict(os.environ,MCFX_CACHE_BUDGET_MIB="-1"):
            with self.assertRaises(ValueError):
                cache.manage(self.cache,"trim")
        self.assertTrue(hot.exists())
        cache.after_success(self.cache,release=True)
        self.assertFalse(hot.exists())

    def test_no_unmarked_adoption_or_deletion(self):
        root = cache.target_root(self.cache)
        deps = self.add_profile(root,cache.PROFILES[0],20)
        for action in ("status","trim","clean"):
            with self.assertRaises(ValueError):
                cache.manage(self.cache,action)
        with self.assertRaises(ValueError),cache.building(self.cache):
            pass
        self.assertTrue(deps.exists())
        for path in ("relative",str(self.cache/cache.PROFILES[0]/"deps")):
            with patch.dict(os.environ,MCFX_BUILD_CACHE=path),self.assertRaises(ValueError):
                cache.target_root(self.cache)

    def test_protected_files_cancel_the_whole_plan(self):
        with cache.building(self.cache):
            root = cache.target_root(self.cache)
            first = self.add_profile(root,cache.PROFILES[0],30)
            second = self.add_profile(root,cache.PROFILES[1],100)
        (second/"painting.mcfx.json").write_text("{}")
        with self.assertRaises(ValueError):
            cache.manage(self.cache,"trim")
        self.assertTrue(first.exists() and second.exists())

    def test_space_checks_include_the_host_and_the_alternate_volume(self):
        with patch.dict(os.environ,WSL_DISTRO_NAME="fixture"),patch.object(Path,"is_mount",return_value=True):
            for values, expected in (((9000,1),"/mnt/c"),((9000,9000,8),"alternate")):
                with patch.object(cache.shutil,"disk_usage",side_effect=[Mock(free=n*cache.MIB) for n in values]):
                    with self.assertRaisesRegex(OSError,expected),cache.building(self.cache):
                        pass
            self.assertFalse(self.other.exists())
            with patch.object(cache.shutil,"disk_usage",return_value=Mock(free=1024*cache.MIB)):
                cache.check_space(self.cache,512)
            self.assertIn("低磁盘空间",self.output.getvalue())
