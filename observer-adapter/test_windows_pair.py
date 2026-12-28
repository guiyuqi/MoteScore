"""Offline checks. No JVM, server, desktop, network or profile is started."""
from contextlib import contextmanager
from copy import deepcopy
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

import windows_pair as pair


@contextmanager
def directory():
    with TemporaryDirectory() as folder:
        yield Path(folder)


def preview(root):
    source = root / "preview"
    world = source/"world"
    for d in ("playerdata", "datapacks", "region"):
        (world/d).mkdir(parents=True)
        (world/d/"old").write_bytes(b"old")
    (world/"level.dat").write_bytes(b"stage")
    (world/"session.lock").write_bytes(b"lock")
    (source/"lighting").write_text("studio")
    (source/"eula.txt").write_text("eula=true\n")
    (source/"secret").write_text("unrelated")
    pair.save(source/"usercache.json", [dict(name=pair.client.PLAYER, uuid=str(pair.uuid.uuid4())),
                                          dict(name="Unrelated", uuid=str(pair.uuid.uuid4()))])
    return source


class LocalPair(unittest.TestCase):
    def test_only_own_input_tree(self):
        with directory() as root:
            src = preview(root)
            controls = root/"controls"
            controls.mkdir()
            (controls/"file").write_bytes(b"latest")
            world_digest = pair.fingerprint(src)
            jar = root/".research"/"server.jar"
            jar.parent.mkdir()
            jar.write_bytes(b"official")
            pack = root/"test.zip"
            pack.write_bytes(b"new")
            template = root/"template"
            profile = dict(server_jar="server.jar", server_url="a/"+pair.sha1(b"official").hexdigest()+"/b")
            with (patch.multiple(pair.lab, PREVIEW=src, TOOLS=root, CONTROLS=controls),
                  patch.object(pair.lab.versions,"profile",return_value=profile),
                  patch.object(pair.lab,"pack_info",return_value=dict(id="test")),
                  patch.object(pair.clocktrace,"jvm_options",
                               return_value=["-javaagent:"+str(template/"probe/clock.jar")])):
                setup = pair.prepare(template,pack,dict(id="test"))
            self.assertEqual(world_digest, pair.fingerprint(src))
            self.assertEqual(setup["treeSha256"], pair.fingerprint(template))
            self.assertEqual([p["name"] for p in json.loads((template/"whitelist.json").read_text())],
                             [pair.client.PLAYER])
            self.assertNotIn("rcon.password", (template/"server.properties").read_text())
            self.assertEqual(pair.PROPS["server-ip"],"127.0.0.1")
            self.assertEqual(pair.PROPS["enable-rcon"],"false")
            self.assertFalse((template/"secret").exists())
            world=template/"world"
            self.assertFalse((world/"playerdata").exists())
            self.assertFalse((world/"session.lock").exists())
            self.assertEqual(sorted(p.name for p in (world/"datapacks").iterdir()),["mcfx.zip","mcfx_lab"])
            self.assertEqual((world/"datapacks/mcfx.zip").read_bytes(), b"new")

    def test_refuse_missing_consent_link_and_bad_studio(self):
        with directory() as root:
            src=preview(root)
            (src/"lighting").write_text("day")
            with self.assertRaises(ValueError):
                pair.preflight(src)
            (src/"lighting").write_text("studio")
            (src/"eula.txt").write_text("eula=false")
            with self.assertRaises(ValueError):
                pair.preflight(src)
            (src/"world/link").symlink_to(src/"secret")
            with self.assertRaises(ValueError):
                pair.fingerprint(src/"world")

    def test_lab_busy_refuses_before_touching_client_or_copying(self):
        with (patch.object(pair.lab, "running", return_value=True), patch.object(pair.lab,"ROOT",pair.lab.PREVIEW),
              patch.object(pair.client_jvm, "status") as status, patch.object(pair,"prepare") as stage):
            with self.assertRaises(RuntimeError):
                pair.run(Mock())
            stage.assert_not_called()
            status.assert_not_called()

    def test_console_stops_only_its_child(self):
        proc=Mock(stdin=io.StringIO(),stdout=io.StringIO(
            "There are 1 players online: MCFXObserver\nSet mcfx_lab for mcfxpair_test to 1\n"))
        proc.poll.return_value=None
        server=pair.Console(proc)
        with patch.object(pair.secrets,"token_hex",return_value="test"):
            self.assertIn("MCFXObserver",server.command("list"))
        with self.assertRaises(RuntimeError):
            server.command("a\nstop")
        proc.stdin.close=Mock()
        server.close()
        self.assertEqual(proc.stdin.getvalue(), "list\nscoreboard players set mcfxpair_test mcfx_lab 1\nstop\n")
        proc.wait.assert_called_once_with(timeout=90)
        proc.kill.assert_not_called()

    def test_failure_restores_sampler_does_not_call_lab_stop(self):
        before=pair.lab.ROOT, pair.lab.command, pair.client.ensure
        with patch.object(pair.lab,"stop") as stop, self.assertRaisesRegex(RuntimeError,"abort"):
            with pair.local_session(Path("throwaway"),Mock()):
                self.assertEqual(pair.lab.ROOT,Path("throwaway"))
                raise RuntimeError("abort")
        self.assertEqual(before,(pair.lab.ROOT,pair.lab.command,pair.client.ensure))
        stop.assert_not_called()

    def test_unique_ids_identical_trace_and_camera(self):
        first=dict(id="a", countSha256="hash", client=dict(particles="all"), camera=dict(x=2))
        second=dict(first, id="b")
        pair.equivalent([first,second])
        for field in first:
            bad=dict(second)
            bad[field]="a" if field=="id" else None
            with self.subTest(field=field), self.assertRaises(ValueError):
                pair.equivalent([first,bad])

    def test_zero_or_missing_receipt_no_silent_success(self):
        raw=dict(plan=dict(id="a",length=81,mode="live",shots=[]),frames=[dict(intervalMs=1)],
                 samples=[dict(evicted=0,alive=0)],serverProbe=dict(dropped=0,gc=[]),
                 transport=dict(version=1,pulses=[[0,0,0],[25,0,0]]),
                 fences=[dict(tick=t,packets=int(t==0),commands=int(t==0),requested=int(t==0),
                              elapsedMs=t*50,autoSaveMs=0) for t in range(81)])
        raw.update(dict.fromkeys(pair.DISPLAY,1))
        info=dict(duration=1,costs=dict(particle_commands=1))
        camera=dict.fromkeys(("x","y","z","yaw","pitch","dimension"),0)
        self.assertEqual(pair.inspect_take(raw,camera,info)["packets"],1)
        for field,key,value in (("transport","pulses",[]),("serverProbe","dropped",1),
                                ("fences","packets",0),("samples","alive",1)):
            bad=deepcopy(raw)
            data=bad[field]
            (data if isinstance(data,dict) else data[0])[key]=value
            with self.subTest(field=field), self.assertRaises(ValueError):
                pair.inspect_take(bad,camera,info)


if __name__ == "__main__":
    unittest.main()
