import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

from release_cache import retire


class Releases(unittest.TestCase):
    def test_manual_cleanup_keeps_last_good_package_if_latest_crc_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            dist = Path(directory).resolve()
            old = dist / "MCFX-Studio-0.58.0-windows-x64.zip"
            new = dist / "MCFX-Studio-0.59.0-windows-x64.zip"
            with ZipFile(old, "w") as z:
                for f in ("mcfx.exe", "mcfx-studio.exe", "START-HERE.md"):
                    z.writestr(f, b"sample")
            new.write_bytes(old.read_bytes().replace(b"sample", b"damage", 1))
            with self.assertRaisesRegex(ValueError, "校验失败"):
                retire(dist, clean=True)
            self.assertTrue(old.exists())
            self.assertTrue(new.exists())

    def test_only_older_verified_studio_packages(self):
        with tempfile.TemporaryDirectory() as directory:
            dist = Path(directory).resolve()

            def write(name, valid=True):
                p = dist / name
                with ZipFile(p, "w") as z:
                    if valid:
                        for f in ("mcfx.exe", "mcfx-studio.exe", "START-HERE.md"):
                            z.writestr(f, b"sample")
                return p

            old = write("MCFX-Studio-0.9.0-windows-x64.zip")
            new = write("MCFX-Studio-0.58.0-windows-x64.zip")
            keep = [
                new, write("MCFX-Studio-0.11.0-windows-x64.zip", False),
                write("MCFX-Observer-0.45.0-ever.zip"),
                write("MCFX-Studio-0.1.0-windows-x64.backup.zip"),
                write("MCFX-Studio-0.60.0-windows-x64.zip", False),
                write("my-world.zip"),
            ]
            link = dist / "MCFX-Studio-0.3.0-windows-x64.zip"
            link.symlink_to(new)
            self.assertEqual(retire(dist), old.stat().st_size)
            self.assertFalse(retire(dist, old, clean=True))
            self.assertTrue(old.exists())
            size = old.stat().st_size
            self.assertEqual(retire(dist, new, clean=True), size)
            self.assertFalse(old.exists())
            self.assertTrue(link.is_symlink())
            self.assertTrue(all(p.is_file() for p in keep))
            self.assertEqual(retire(dist, new, clean=True), 0)
