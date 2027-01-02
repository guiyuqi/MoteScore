"""The default edition must remain usable before any Observer capture."""
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import gallery_release as gallery
import workspace


class GalleryDistribution(unittest.TestCase):
    def test_motion_events_and_trail_attribution_are_portable(self):
        self.assertEqual(workspace.EXAMPLES[:8], workspace.SKIM93)
        self.assertEqual(workspace.SKIM93, ("skim93","touch93","tap93","pair93","chime93","yz93_a","yz93_b","yz93_c"))
        src = "[剪水](../dist/studies/skim93/gallery/index.html) [事件](WAKE93.md) [余辉](TRAIL921.md)"
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate(src), "[剪水](observation/skim93/index.html) [事件](docs/WAKE93.md) [余辉](docs/TRAIL921.md)")
        self.assertEqual(gallery.media_group("observation/skim93/index.html"), "skim93")

    def test_subgroups_and_framing_are_portable(self):
        self.assertEqual(workspace.EXAMPLES[8:16], workspace.WING92)
        self.assertEqual(workspace.WING92, ("wing92","split92","arc92","fork92","join92","sy92_a","sy92_b","sy92_c"))
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate("[燕阵](../dist/studies/wing92/gallery/index.html) [分合](SWARM92.md) [留白](FRAMING.md)"),
                             "[燕阵](observation/wing92/index.html) [分合](docs/SWARM92.md) [留白](docs/FRAMING.md)")
        self.assertEqual(gallery.media_group("observation/wing92/index.html"), "wing92")

    def test_encounter_and_calibration_are_portable(self):
        self.assertEqual(workspace.EXAMPLES[16:24], workspace.SWALLOW91)
        self.assertEqual(workspace.SWALLOW91, ("swal91","pass91","yield91","ring91","meet91","gy91_a","gy91_b","gy91_c"))
        src = "[双燕](../dist/studies/swallow91/gallery/index.html) [交会](ENCOUNTER91.md) [遮挡](OCCLUSION.md)"
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate(src), "[双燕](observation/swallow91/index.html) [交会](docs/ENCOUNTER91.md) [遮挡](docs/OCCLUSION.md)")
        self.assertEqual(gallery.media_group("observation/swallow91/index.html"), "swallow91")

    def test_flight_group_and_isolation_links(self):
        self.assertEqual(workspace.EXAMPLES[24:32], workspace.FLOCK90)
        self.assertEqual(workspace.FLOCK90, ("flock90","solo90","boat90","line90","gust90","hc90_a","hc90_b","hc90_c"))
        src = "[归雁](../dist/studies/flock90/gallery/index.html) [航线](FLIGHT90.md) [复测](ISOLATION.md)"
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate(src), "[归雁](observation/flock90/index.html) [航线](docs/FLIGHT90.md) [复测](docs/ISOLATION.md)")
        self.assertEqual(gallery.media_group("observation/flock90/index.html"),"flock90")

    def test_bloom_timeline_and_retests_are_portable(self):
        self.assertEqual(workspace.EXAMPLES[32:40], workspace.BLOOM89)
        self.assertEqual(workspace.BLOOM89, ("bloom89","bud89","light89","open89","wave89",
                                             "pf89_a","pf89_b","pf89_c"))
        src = ("[实拍](../dist/studies/bloom89/gallery/index.html) "
               "[时间轴](TIMELINE.md) [同阶段](PHASE.md) [测量](grading-0881.json) "
               "[作品](../examples/BLOOM89.md)")
        expected = ("[实拍](observation/bloom89/index.html) "
                    "[时间轴](docs/TIMELINE.md) [同阶段](docs/PHASE.md) [测量](docs/grading-0881.json) "
                    "[作品](examples/BLOOM89.md)")
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate(src), expected)
        self.assertIn("gallery.html#bloom89", gallery.core_links("MCP.md", expected, {}))
        self.assertEqual(gallery.media_group("observation/bloom89/index.html"), "bloom89")

    def test_puff_and_dual_review_are_portable(self):
        self.assertEqual(workspace.EXAMPLES[40:48], workspace.PUFF88)
        self.assertEqual(workspace.PUFF88, ("puff88", "tuft88", "ink88", "lamp88", "bend88",
                                           "hl88_a", "hl88_b", "hl88_c"))
        src = ("[双版](../dist/studies/puff88/gallery/index.html) "
               "[定向复测](../dist/studies/fidelity871/gallery/index.html#detail-192) "
               "[组件](COMPONENTS.md) [双环境](FIDELITY.md) [磁盘](CACHE.md) [练习](../examples/PUFF88.md)")
        expected = ("[双版](observation/puff88/index.html) "
                    "[定向复测](observation/puff88/previous/index.html#detail-192) "
                    "[组件](docs/COMPONENTS.md) [双环境](docs/FIDELITY.md) [磁盘](docs/CACHE.md) "
                    "[练习](examples/PUFF88.md)")
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate(src), expected)
        slim = gallery.core_links("MCP.md", expected, {})
        self.assertNotIn("observation/", slim)
        self.assertEqual(slim.count("gallery.html#puff88"), 2)
        self.assertEqual(gallery.media_group("observation/puff88/previous/index.html"), "puff88")

    def test_hall_and_lifetime_study_remain_portable(self):
        self.assertEqual(workspace.HALL87, ("hall87", "gust87", "air87", "fade87", "relay87",
                                           "chm87_a", "chm87_b", "chm87_c"))
        src = ("[原版与光影](../dist/studies/hall87/gallery/index.html) "
               "[寿命复测](../dist/studies/risk861/gallery/index.html) "
               "[调制](MODULATION.md) [风险](RISK.md) [练习](../examples/HALL87.md)")
        expected = ("[原版与光影](observation/hall87/index.html) "
                    "[寿命复测](observation/hall87/previous/index.html) "
                    "[调制](docs/MODULATION.md) [风险](docs/RISK.md) [练习](examples/HALL87.md)")
        self.assertEqual(workspace.portable_start(src), expected)
        self.assertEqual(gallery.media_group("observation/hall87/previous/index.html"), "hall87")

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dist = Path(tmp.name).resolve()

    def fixture(self):
        page = self.dist / "index.html"
        page.write_text("实机记录", encoding="utf-8")
        movie = self.dist / "film.mp4"
        movie.write_bytes(b"frames")
        return {"observation/reed77/index.html": page,
                "observation/reed77/reed77.mp4": movie,
                "observation/kite75/kite75.mp4": movie,
                "samples/a.zip": movie}

    def test_observer_manual_points_to_the_root_mcp_guide(self):
        src = ("[MCP](../../particle-engine/docs/MCP.md#试色) "
               "[诊断](../../particle-engine/docs/PACING.md) "
               "[示例](../../particle-engine/examples/LAMP81.md)")
        shipped = workspace.portable_observer(src)
        self.assertIn("[MCP](../MCP.md#试色)", shipped)
        self.assertIn("[诊断](PACING.md)", shipped)
        self.assertIn("[示例](../examples/LAMP81.md)", shipped)
        self.assertNotIn("../../particle-engine/", shipped)

    def test_bell_and_layer_links_survive_packaging(self):
        self.assertEqual(workspace.BELL86, ("bell86", "tone86", "drive86", "tempo86", "share86",
                                            "shw86_a", "shw86_b", "shw86_c"))
        src = ("[风铃](../dist/studies/bell86/gallery/index.html) "
               "[分层](../dist/studies/layers851/gallery/index.html) "
               "[节奏](LAYERS.md#复测) [片段](PARAMETERS.md) [练习](../examples/BELL86.md)")
        expected = ("[风铃](observation/bell86/index.html) "
                    "[分层](observation/bell86/previous/index.html) "
                    "[节奏](docs/LAYERS.md#复测) [片段](docs/PARAMETERS.md) [练习](examples/BELL86.md)")
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate(src), expected)
        slim = gallery.core_links("MCP.md", expected, {})
        self.assertNotIn("observation/", slim)
        self.assertEqual(slim.count("gallery.html#bell86"), 2)
        self.assertEqual(gallery.media_group("observation/bell86/previous/index.html"), "bell86")

    def test_rain_and_sequence_links_survive_packaging(self):
        self.assertEqual(workspace.RAIN85, ("rain85", "drop85", "chime85", "trio85", "pace85",
                                            "dew85_a", "dew85_b", "dew85_c"))
        src = ("[听雨](../dist/studies/rain85/gallery/index.html) "
               "[三次触水](../dist/studies/rhythm841/gallery/index.html) "
               "[节奏](RHYTHM.md#复测) [片段](RESPONSE-CLIPS.md) [练习](../examples/RAIN85.md)")
        expected = ("[听雨](observation/rain85/index.html) "
                    "[三次触水](observation/rain85/previous/index.html) "
                    "[节奏](docs/RHYTHM.md#复测) [片段](docs/RESPONSE-CLIPS.md) [练习](examples/RAIN85.md)")
        for relocate in (workspace.portable_start, workspace.portable_mcp):
            self.assertEqual(relocate(src), expected)
        slim = gallery.core_links("MCP.md", expected, {})
        self.assertNotIn("observation/", slim)
        self.assertEqual(slim.count("gallery.html#rain85"), 2)
        self.assertEqual(gallery.media_group("observation/rain85/previous/index.html"), "rain85")

    def test_pearl_and_followup_links_survive_packaging(self):
        self.assertEqual(workspace.PEARL84, ("pearl84","skip84","tip84","three84","heft84",
                                             "win84_a","win84_b","win84_c"))
        src = ("[跳珠](../dist/studies/pearl84/gallery/index.html) "
               "[双环境复测](../dist/studies/visibility831/gallery/index.html) "
               "[方法](VISIBILITY.md) [练习](../examples/PEARL84.md)")
        expected = ("[跳珠](observation/pearl84/index.html) "
                    "[双环境复测](observation/pearl84/previous/index.html) "
                    "[方法](docs/VISIBILITY.md) [练习](examples/PEARL84.md)")
        self.assertEqual(workspace.portable_start(src), expected)
        self.assertEqual(workspace.portable_mcp(src), expected)
        slim = gallery.core_links("MCP.md", expected, {})
        self.assertNotIn("observation/", slim)
        self.assertEqual(slim.count("gallery.html#pearl84"), 2)
        self.assertEqual(gallery.media_group("observation/pearl84/previous/index.html"), "pearl84")

    def test_dragonfly_and_followup_links_survive_packaging(self):
        self.assertEqual(workspace.SKIFF83, ("skiff83","dip83","join83","flap83","pond83",
                                             "fly83_a","fly83_b","fly83_c"))
        src = ("[蜓戏](../dist/studies/skiff83/gallery/index.html) "
               "[双环境复测](../dist/studies/adaptive821/gallery/index.html) "
               "[方法](ADAPTIVE.md) [练习](../examples/SKIFF83.md)")
        expected = ("[蜓戏](observation/skiff83/index.html) "
                    "[双环境复测](observation/skiff83/previous/index.html) "
                    "[方法](docs/ADAPTIVE.md) [练习](examples/SKIFF83.md)")
        self.assertEqual(workspace.portable_start(src), expected)
        self.assertEqual(workspace.portable_mcp(src), expected)
        slim = gallery.core_links("MCP.md", expected, {})
        self.assertNotIn("observation/", slim)
        self.assertEqual(slim.count("gallery.html#skiff83"), 2)
        self.assertEqual(gallery.media_group("observation/skiff83/previous/index.html"), "skiff83")
        self.assertEqual(gallery.media_group("observation/ferry82/grade/index.html"), "ferry82")

        self.assertEqual(workspace.portable_mcp("[方法](ADAPTIVE.md#复测)"), "[方法](docs/ADAPTIVE.md#复测)")
        self.assertIn("observation/ferry82/previous/index.html",
                      workspace.portable_start("[旧档](../dist/studies/inspect811/gallery/index.html)"))

    def test_followup_rejects_reused_holdout_and_mixed_receipts(self):
        docs = self.dist / "docs"
        docs.mkdir()
        older = dict(id="den82_c", original="base", candidate="first", shots=[72,141,163,169,187,275],
                     holdout=141, vanilla={"profile":"one"}, shader={"profile":"two"})
        (docs/"grading-0820.json").write_text(json.dumps(older))
        current = dict(first="first", candidate="second", shots=older["shots"],
                       vanilla=dict(previous="one", packs=["A","B","A"]), shader=dict(previous="two"),
                       strategy="balanced", holdout=141, holdout_ticks=[141],
                       adjustment=dict(protected=[163]), corrected=[163])
        def check(**changes):
            (docs/"grading-0821.json").write_text(json.dumps(dict(current, **changes)))
            workspace.add_followup({}, self.dist, "skiff83/", "0821")
        with patch.object(workspace,"ROOT",self.dist), patch.object(gallery,"digest",lambda f:f.stem), \
                patch.object(workspace,"add_retest") as add:
            check()
            add.assert_called_once_with({},self.dist/"gallery","skiff83/previous/","0821",{"den82_c":"base"})
            for other in (dict(holdout_ticks=[]), dict(corrected=[141],adjustment=dict(protected=[141])),
                          dict(shader=dict(previous="one")), dict(first="unrelated")):
                with self.assertRaises(ValueError):
                    check(**other)
            self.assertEqual(add.call_count, 1)

    def test_light_comparisons_and_pacing_work_with_or_without_local_recordings(self):
        sheet = "docs/LIGHT.md"
        links = ("[试色](../observation/lamp81/grade/index.html) "
                 "[时间线](../observation/pacing801/index.html)")
        slim = gallery.core_links(sheet, links, {})
        self.assertIn("gallery.html#lamp81", slim)
        self.assertIn("时间线（开发环境中的诊断资料）", slim)
        self.assertNotIn("observation/", slim)
        installed = {"observation/lamp81/grade/index.html", "observation/pacing801/index.html"}
        self.assertEqual(gallery.core_links(sheet, links, installed), links)
        root = self.dist / "studies/pacing801"
        root.mkdir(parents=True)
        (root / "pacing.json").write_bytes(b"{}")
        with self.assertRaisesRegex(ValueError, "帧同步"):
            workspace.add_diagnostics({}, self.dist, False)
        shutil.copyfile(workspace.ROOT / "docs/playback-0801.json", root / "pacing.json")
        (root / "index.html").write_bytes(b"test")
        files = {}
        workspace.add_diagnostics(files, self.dist, False)
        self.assertEqual(set(files), {"observation/pacing801/pacing.json", "observation/pacing801/index.html"})

    def test_no_study_in_core_no_dead_markdown_links(self):
        files = {}
        workspace.add_diagnostics(files, self.dist, False)
        self.assertFalse(files)
        with self.assertRaises(FileNotFoundError):
            workspace.add_diagnostics(files, self.dist, True)
        text = ("[竹](../observation/reed77/index.html) [膜](../previews/meteor.mp4) "
                "![镜](../observation/mirror/frames/mz_a/side/0141.png) [诊断](../observation/pulse751/index.html) "
                "[往期](../observation/willow76/index.html)")
        with ZipFile(io.BytesIO(), "w") as z:
            gallery.catalog(z, self.dist, "0.77.0", False)
            guide = gallery.core_links("docs/test.md", text, files)
            z.writestr("docs/test.md", guide)
            self.assertEqual(guide.count("gallery.html#classic"), 2)
            self.assertIn("gallery.html#reed77", guide)
            self.assertIn("gallery.html#willow76", guide)
            self.assertNotIn("![", guide)
            self.assertNotIn("observation/", guide)
            workspace.check_guide_links(z)
            self.assertNotIn("sha256", json.loads(z.read("galleries.json"))["groups"]["reed77"])
            html = z.read("gallery.html").decode()
            self.assertIn("MCFX-Gallery-reed77.zip", html)
            self.assertIn("Install-Gallery.ps1", html)
            z.writestr("docs/broken.md", gallery.core_links("docs/broken.md", "[bad](bad)", files))
            with self.assertRaisesRegex(ValueError, "bad"):
                workspace.check_guide_links(z)

    def test_shared_motion_gallery_includes_both_renderers_and_keeps_diagnostics_local(self):
        files = self.fixture()
        still = self.dist / "capture.png"
        still.write_bytes(b"vanilla")
        shaded = self.dist / "shaded.png"
        shaded.write_bytes(b"shaded")
        frames = ["frames/snow78/detail/0142.png", "shaded/snow78/detail/0142.png"]
        files.update({
            "observation/snow78/index.html": self.dist / "index.html",
            "observation/snow78/"+frames[0]: still,
            "observation/snow78/"+frames[1]: shaded,
            "observation/isolation771/index.html": self.dist / "index.html",
        })
        archive, _ = gallery.build(self.dist, "snow78", files)
        with ZipFile(archive) as z:
            self.assertEqual(set(z.namelist()), {gallery.IDENTITY, "index.html", *frames})
            self.assertEqual([z.read(path) for path in frames], [b"vanilla", b"shaded"])
        text = "[芦雪](../observation/snow78/index.html) [隔离](../observation/isolation771/index.html)"
        core = gallery.core_links("docs/test.md", text, {"observation/isolation771/index.html"})
        self.assertIn("gallery.html#snow78", core)
        self.assertIn("[隔离](../observation/isolation771/index.html)", core)
        portable = gallery.core_links("docs/test.md", text, set())
        self.assertNotIn("observation/", portable)

    def test_only_selected_gallery_deterministic_and_checksum_pinned(self):
        files = self.fixture()
        pack, sha = gallery.build(self.dist, "reed77", files)
        self.assertEqual(sha, gallery.read_checksum(pack))
        self.assertEqual(sha, hashlib.sha256(pack.read_bytes()).hexdigest())
        with ZipFile(pack) as z:
            self.assertEqual(z.namelist(), [gallery.IDENTITY, "index.html", "reed77.mp4"])
            self.assertEqual(json.loads(z.read(gallery.IDENTITY))["id"], "reed77")
        files = dict(reversed(list(files.items())))
        for p in files.values():
            os.utime(p, (1, 1))
        self.assertEqual(gallery.build(self.dist, "reed77", files), (pack, sha))
        with ZipFile(io.BytesIO(), "w") as z:
            gallery.catalog(z, self.dist, "0.77.0", False)
            data = json.loads(z.read("galleries.json"))
            self.assertEqual(data["groups"]["reed77"]["sha256"], sha)
            self.assertEqual(data["groups"]["reed77"]["bytes"], pack.stat().st_size)
            self.assertNotIn("sha256", data["groups"]["kite75"])
        files["observation/reed77/index.html"].write_bytes(b"altered")
        with self.assertRaisesRegex(ValueError, "已存在不同"):
            gallery.build(self.dist, "reed77", files)
        self.assertEqual(sha, gallery.read_checksum(pack))
        pack.write_bytes(b"broken")
        with self.assertRaisesRegex(ValueError, "校验失败"):
            gallery.read_checksum(pack)
        with ZipFile(io.BytesIO(), "w") as z, self.assertRaisesRegex(ValueError, "校验失败"):
            gallery.catalog(z, self.dist, "0.77.0", False)

    def test_unknown_name_and_unsafe_relative_paths_rejected(self):
        files = self.fixture()
        with self.assertRaises(ValueError):
            gallery.build(self.dist, "../reed77", files)
        for key in ("../escape", "/root", "a\\b", "./evil", "mod.jar", "script.exe", gallery.IDENTITY):
            with self.assertRaises(ValueError):
                gallery.members("reed77", {**files, f"observation/reed77/{key}": self.dist/"index.html"})
        original = self.dist / "original"
        (self.dist / "index.html").replace(original)
        (self.dist / "index.html").symlink_to(original)
        with self.assertRaisesRegex(ValueError, "链接"):
            gallery.build(self.dist, "reed77", files)

    def test_single_group_never_loads_other_media(self):
        def picked(files, dist, key):
            self.assertEqual(key, "reed77")
            files.update(self.fixture())

        with patch.object(workspace, "ROOT", self.dist), patch.object(workspace, "add_gallery", picked):
            (self.dist/"dist").mkdir()
            workspace.gallery_command(["build", "reed77"])
            workspace.gallery_command(["verify", "reed77"])
            with self.assertRaises(SystemExit):
                workspace.gallery_command(["build", "not-a-gallery"])
        with self.assertRaises(ValueError):
            gallery.members("reed77", {})

    def test_full_edition_links_and_selected_edition_remain_disjoint(self):
        with ZipFile(io.BytesIO(), "w") as z:
            gallery.catalog(z, self.dist, "0.77.0", True)
            index = z.read("gallery.html").decode()
            self.assertTrue(json.loads(z.read("galleries.json"))["offline"])
            for key in gallery.GALLERIES:
                self.assertIn("previews/index.html" if key == "classic" else f"observation/{key}/index.html", index)
            self.assertNotIn("Install-Gallery.ps1", index)
        # The edition switch never remaps the diagnostic reader's input to media.
        self.assertIsNone(gallery.media_group("observation/willow76/pulse.json"))
        self.assertEqual(gallery.media_group("observation/willow76/willow76.mp4"), "willow76")
        self.assertEqual(gallery.media_group("previews/skyfall.mp4"), "classic")

    def test_mislabelled_archive_is_not_pinned_even_with_a_matching_sidecar(self):
        archive, digest = gallery.build(self.dist, "reed77", self.fixture())
        destination = archive.with_name(gallery.filename("kite75"))
        archive.rename(destination)
        destination.with_suffix(".zip.sha256").write_text(f"{digest}  {destination.name}\n", encoding="ascii")
        with self.assertRaisesRegex(ValueError, "画廊身份"):
            gallery.read_checksum(destination)

    @unittest.skipUnless(os.environ.get("MCFX_TEST_PS_GALLERY") == "1", "requires Windows PowerShell")
    def test_windows_install_pinned_and_wrong_digest(self):
        if os.name != "nt":
            # The Windows client treats WSL shares as remote. Exercise a normal local extraction.
            win_temp = subprocess.check_output(["powershell.exe", "-NoProfile", "-NonInteractive",
                                                "-Command", "[IO.Path]::GetTempPath()"], text=True).strip()
            host = subprocess.check_output(["wslpath", "-u", win_temp], text=True).strip()
            tmp = tempfile.TemporaryDirectory(dir=host, prefix="mcfx-gallery-test-")
            self.addCleanup(tmp.cleanup)
            self.dist = Path(tmp.name).resolve()
        files = self.fixture()
        package, _ = gallery.build(self.dist, "reed77", files)
        script = self.dist / "Install-Gallery.ps1"
        shutil.copy2(workspace.ROOT / "Install-Gallery.ps1", script)
        with ZipFile(io.BytesIO(), "w") as z:
            gallery.catalog(z, self.dist, "0.77.0", False)
            (self.dist / "galleries.json").write_bytes(z.read("galleries.json"))
        if os.name == "nt":
            client = "powershell.exe"
            filename = str(script)
        else:
            client = "powershell.exe"
            filename = subprocess.check_output(["wslpath", "-w", script], text=True).strip()
        command = [client, "-NoProfile", "-NonInteractive", "-File", filename, "reed77"]
        target = self.dist / "gallery" / "reed77"
        original = package.read_bytes()
        package.write_bytes(b"changed")
        result = subprocess.run(command, capture_output=True)
        self.assertIn(b"checksum mismatch", result.stderr, result.stderr[:400])
        self.assertFalse(target.exists())
        package.write_bytes(original)
        wrong = [*command[:-1], "willow76", "-Source", package.name, "-Sha256", gallery.digest(package)]
        result = subprocess.run(wrong, cwd=self.dist, capture_output=True)
        self.assertIn(b"Wrong gallery package", result.stderr, result.stderr[:400])
        self.assertFalse((target.parent / "willow76").exists())
        result = subprocess.run(command, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr[:400])
        self.assertEqual((target / "reed77.mp4").read_bytes(), b"frames")
        self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
        self.assertEqual(list(target.parent.iterdir()), [target])


if __name__ == "__main__":
    unittest.main()
