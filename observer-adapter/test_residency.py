"""Exercise exact reload treatment, co-resident assembly, and recovery checks offline."""
from contextlib import ExitStack
import hashlib
import json
from pathlib import Path
import re
import shutil
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import checkpoint
import lab
import residency


class TelemetryTemplateTests(unittest.TestCase):
    def test_all_script_targets_exist_in_compact_and_standalone_template(self):
        template = Path(__file__).with_name("telemetry.html").read_text(encoding="utf-8")
        ids = re.findall(r' id="([^"]+)"', template)
        refs = set(re.findall(r"(?:\$|table|buttons)\('([^']+)'", template))
        self.assertTrue({"thread", "threadSection", "threadDelays", "deployments"} <= refs)
        self.assertEqual(set(), refs - set(ids))
        self.assertEqual(len(ids), len(set(ids)))


class ResidentTests(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.root = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        self.builds = [self.pack("one"), self.pack("two")]
        stack.enter_context(patch.object(lab, "ROOT", self.root))
        stack.enter_context(patch.object(lab, "PACK", self.root/"current.zip"))
        self.calls = {name: stack.enter_context(patch.object(lab, name))
                      for name in ("running", "clear", "reload_pack", "check_enabled", "select")}
        self.calls["running"].return_value = True
        shutil.copyfile(self.builds[0][0], lab.PACK)

    def test_control_reload_requires_same_jvm_and_exact_content(self):
        source = self.root / "controls"
        source.mkdir()
        (source / "load.mcfunction").write_text("return 1")
        with patch.object(lab, "CONTROLS", source), \
                patch.object(lab, "control_witness", return_value=dict(pid="42",files={"load":"1"})) as stamp:
            self.assertTrue(lab.refresh_controls())
            self.assertFalse(lab.refresh_controls())
            stamp.return_value = dict(pid="43",files={"load":"1"})
            self.assertTrue(lab.refresh_controls())
            stamp.return_value = dict(pid="43",files={"load":"2"})
            self.assertTrue(lab.refresh_controls())
            self.assertTrue(lab.refresh_controls(force=True))
            self.calls["reload_pack"].side_effect = RuntimeError("failed load")
            with self.assertRaises(RuntimeError):
                lab.refresh_controls(force=True)
            self.calls["reload_pack"].side_effect = None
            self.assertTrue(lab.refresh_controls())
            stamp.return_value = None
            self.assertTrue(lab.refresh_controls())
            self.assertTrue(lab.refresh_controls())
            self.assertFalse((self.root/"loaded-controls.json").exists())

    def pack(self, ns, tag="dispatch"):
        files = {"pack.mcmeta": b'{"pack":{"pack_format":81}}',
                 f"data/{ns}/function/spawn.mcfunction": b"return 1",
                 residency.TICK: residency.encode(dict(values=[ns+":"+tag])),
                 residency.LOAD: residency.encode(dict(values=[ns+":load"]))}
        doc = dict(generator="mcfx/baked-v1", backend="baked", id=ns, namespace=ns,
                   minecraft_version="1.21.8", pack_format=81, duration_ticks=1, loop=False,
                   outputs={k: hashlib.sha256(v).hexdigest() for k,v in files.items()})
        path = self.root/(ns+".zip")
        with zipfile.ZipFile(path, "w") as z:
            for k,v in files.items():
                z.writestr(k,v)
            z.writestr("mcfx-manifest.json", json.dumps(doc))
        return path, lab.pack_info(path)

    def test_deploy_same_payload_only_reloads_when_requested(self):
        a,b = self.builds
        choice = residency.Deployment("auto", self.builds, self.root)
        skip = choice.select(*a)
        self.assertFalse(skip["reloaded"])
        self.assertIsNone(skip["reloadMs"])
        self.assertIsNone(skip["lastReloadNs"])
        switch = choice.select(*b)
        self.assertTrue(switch["changed"] and switch["reloaded"])
        self.assertFalse(switch["force"])
        reuse = choice.select(*b)
        self.assertFalse(reuse["reloaded"])
        self.assertEqual(reuse["lastReloadNs"],switch["readyNs"])
        force = residency.Deployment("reload",self.builds,self.root)
        again = force.select(*b)
        self.assertTrue(again["force"] and again["reloaded"])
        self.assertFalse(again["changed"])
        self.assertEqual(self.calls["reload_pack"].call_count,2)
        data = dict(serverProbe=dict(originNs=reuse["lastReloadNs"]+11_250_000))
        residency.annotate(data,reuse,self.root)
        self.assertEqual(data["deployment"]["sinceReloadMs"],11.25)

    def test_resident_switch_keeps_function_bytes_and_no_second_reload(self):
        sha = residency.digest(self.builds)
        choice = residency.Deployment("resident", self.builds, self.root, sha)
        for i, member in enumerate(self.builds):
            receipt = choice.select(*member)
            self.assertEqual(receipt["reloaded"], i==0)
            self.assertEqual(receipt["sourceSha256"], member[1]["sha256"])
            self.assertEqual(receipt["sha256"], sha)
        self.calls["reload_pack"].assert_called_once()
        self.assertEqual(self.calls["select"].call_args.args[0]["function"], "two:spawn")
        with zipfile.ZipFile(lab.PACK) as z:
            self.assertEqual(json.loads(z.read(residency.TICK))["values"], ["one:dispatch","two:dispatch"])
            self.assertEqual(z.read("data/one/function/spawn.mcfunction"), b"return 1")
        self.assertEqual(residency.digest(self.builds), sha)

    def test_collision_invalid_tag_wrong_checkpoint_and_unknown_preset(self):
        for builds in (self.builds[:1], self.builds[:1]*2, [self.builds[0],self.pack("third","bad")]):
            with self.assertRaises(ValueError):
                residency.digest(builds)
        with self.assertRaisesRegex(ValueError,"一致"):
            residency.Deployment("resident",self.builds,self.root,"abc")
        with self.assertRaises(RuntimeError):
            lab.start(jvm="fixed")
        with self.assertRaises(ValueError):
            lab.start(jvm="--Xunknown")
        self.calls["reload_pack"].assert_not_called()

    def test_recover_only_known_resident_snapshot(self):
        original, info = self.builds[0]
        shutil.copyfile(original, self.root/"original.zip")
        for key,(source,_) in zip("AB",self.builds):
            shutil.copyfile(source, self.root/(key+".zip"))
        checkpoint.save(self.root/"active.json",dict(id=info["id"],sha256=info["sha256"],lighting="day"))
        plan = dict(packs=[i for _,i in self.builds],deployment="resident",residentSha256=residency.digest(self.builds))
        lab.PACK.write_bytes(b"another deployment")
        with self.assertRaisesRegex(ValueError,"其他数据包"):
            checkpoint.restore(self.root,plan)
        residency.combine(self.builds,lab.PACK)
        with patch.object(lab,"command"),patch.object(lab,"stage"),patch("sampling.request"):
            checkpoint.restore(self.root,plan)
        self.assertEqual(lab.PACK.read_bytes(), original.read_bytes())
        self.assertFalse((self.root/"active.json").exists())
