"""Event bridge checks. No client, server or user-owned world is touched."""
from copy import deepcopy
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from zipfile import ZipFile

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import observer_event as event
import observer_optimize as bridge
from observer_receipts import CAMERAS, digest, read


def sample_plan():
    def window(contact):
        return dict(event="touch", occurrence=2, target="pond", contact=contact,
                    start=contact, ticks=[contact - 1, contact, contact + 1], offsets=[-1, 0, 1], omitted=[])

    hashes = [digest(b"original"), digest(b"candidate")]
    plan = dict(format="mcfx-event-plan-v1", evidence="event_retest_plan", id="note",
                order=["A", "B", "A"], passes=3, renderer="vanilla", tail=80, scope="local",
                lighting="studio", deployment="reload", policy=dict(mode="report_only"), aim=3.15,
                compiler="0.83.1", revision=hashes[0], ticks=[1, 2, 3, 4], recommended=None,
                duration=5, views=["front"], emitters=["pond"], windows=[window(2), window(3)],
                packets=[[0, 0, 1, 0, 0], [0, 0, 0, 2, 0]], input_sha256=hashes,
                target_ordinals=[[[], [], [0], [], []], [[], [], [], [1], []]])
    plan["plan_sha256"] = event.fingerprint(plan)
    return plan


def write_pack(plan, path, index):
    win = plan["windows"][index]
    count = sum(plan["packets"][index])
    costs = dict(peak_sites=count, particle_commands=count)
    stats = dict(**costs, requested_particles=count, peak_requested=count, deployment=plan["policy"])
    tick = f'matches {win["contact"]} run function note:frames/0'
    prefix = "data/note/function/"
    particle = b"particle minecraft:dust{color:[1,1,1],scale:0.5} ~ ~3 ~ 0 0 0 0 1 normal\n"
    files = {prefix + "tick.mcfunction": tick.encode(),
             prefix + "frames/0.mcfunction": particle.replace(b"~ ~3", b"~3 ~3") * index + particle}
    meta = dict(input_sha256=plan["input_sha256"][index], outputs={k: digest(v) for k, v in files.items()},
                minecraft_version="1.21.8", namespace="note", id="note", compiler_version=plan["compiler"],
                duration_ticks=5, loop=False, stats=stats, motion=False, backend="baked")
    with ZipFile(path, "w") as z:
        for name, data in files.items():
            z.writestr(name, data)
        z.writestr("mcfx-manifest.json", bridge.encode(meta))
    return dict(sha256=digest(path.read_bytes()), id="note", function="note:spawn",
                score="note", duration=5, costs=costs, loop=False)


def fixture(root, plan, corrupt=None):
    paths = [root / "A.zip", root / "B.zip"]
    a, b = [write_pack(plan, p, i) for i, p in enumerate(paths)]
    archive = root / "profile.zip"
    manifest = dict(version="1.21.8", views=plan["views"], runs=0, shots=plan["ticks"], length=85,
                    deployment="reload", lighting="studio", aim=3.15, packs=[a, b, a])
    camera = dict(zip(("x", "y", "z", "yaw", "pitch"), CAMERAS[0]),
                  dimension="minecraft:overworld", gamemode="SPECTATOR")
    stream = BytesIO()
    Image.new("RGB", (1280, 720)).save(stream, format="PNG")
    with ZipFile(archive, "w") as z:
        z.writestr("plan.json", bridge.encode(manifest))
        for i, slot in enumerate("ABC"):
            prefix = f"{slot}/front/exact/"
            sha = manifest["packs"][i]["sha256"]
            packets = plan["packets"][1 if slot == "B" else 0] + [0] * 80
            if slot == "B" and corrupt == "counts":
                packets[2], packets[3] = packets[3], packets[2]
            raw = dict(width=1280, height=720, particles="ALL", serverProbe=dict(dropped=False),
                       plan=dict(id="A" if corrupt == "id" else slot,
                                 length=85, shots=plan["ticks"], mode="exact"),
                       deployment=dict(sourceSha256=sha, sha256=sha),
                       fences=[dict(tick=t, packets=n, requested=n) for t, n in enumerate(packets)],
                       samples=[dict(tick=t, alive=0, pending=0, evicted=0) for t in range(85)])
            z.writestr(prefix + "camera.json", bridge.encode(camera))
            z.writestr(prefix + "raw.json", bridge.encode(raw))
            for t in plan["ticks"]:
                # Tick 1 is absent from B's own window but required in all 3 passes.
                if not (corrupt == "unused" and t == 1 and slot == "B"):
                    z.writestr(prefix + f"{t:04}.png", stream.getvalue())
    return paths, archive


def client(root, capture=True):
    c = bridge.Bridge(None, SimpleNamespace(project=root, compiler=Path("mcfx"), allow_capture=capture))
    c.ready = True
    return c


class EventTest(unittest.TestCase):
    def test_verify_windows_counts_and_ordinals(self):
        plan = sample_plan()
        event.verify(plan)
        for key, value in [("ticks", [1, 2]), ("renderer", "unknown"), ("passes", 2),
                           ("views", ["front", "front"]), ("revision", "1" * 64),
                           ("plan_sha256", "1" * 64)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                event.verify(dict(plan, **{key: value}))
        for field, value in [("event", "other"), ("occurrence", 3), ("offsets", [0, 0, 1]),
                             ("contact", 1), ("target", "wrong")]:
            copy = deepcopy(plan)
            copy["windows"][1][field] = value
            copy["plan_sha256"] = event.fingerprint(copy)
            with self.subTest(field=field), self.assertRaises(ValueError):
                event.verify(copy)
        for ids in [[0, 0], [2], [False], [-1]]:
            copy = deepcopy(plan)
            copy["target_ordinals"][1][3] = ids
            copy["plan_sha256"] = event.fingerprint(copy)
            with self.assertRaisesRegex(ValueError, "下标"):
                event.verify(copy)
        for keys in [(None, None), ("k5", None), ("k5", "k9")]:
            changed = deepcopy(plan)
            changed["compiler"] = "0.84.0"
            for win, key in zip(changed["windows"], keys):
                if key:
                    win["key"] = key
            changed["plan_sha256"] = event.fingerprint(changed)
            with self.subTest(keys=keys), self.assertRaisesRegex(ValueError, "标识"):
                event.verify(changed)

    def test_capture_omits_zero_and_requires_a_common_phase(self):
        plan = sample_plan()
        a, b = plan["windows"]
        a["omitted"] = [-2]
        b["offsets"].insert(0, -2)
        b["ticks"].insert(0, 1)
        plan["plan_sha256"] = event.fingerprint(plan)
        event.verify(plan)
        a.update(offsets=[2], omitted=[-2], ticks=[4])
        b.update(offsets=[-2], omitted=[2], ticks=[1])
        plan["ticks"] = [1, 4]
        plan["plan_sha256"] = event.fingerprint(plan)
        with self.assertRaisesRegex(ValueError, "相对阶段"):
            event.verify(plan)

    def test_shifted_contact_captures_every_shot_at_the_correct_phase(self):
        plan = sample_plan()
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            report = event.evaluate(plan, *fixture(root, plan))
            self.assertIsNone(report["recommended"])
            self.assertEqual(report["summary"]["count"], 2)
            self.assertEqual([(r["tick"], r["candidate_tick"]) for r in report["frames"]],
                             [(1, 2), (2, 3), (3, 4)])
            self.assertTrue(report["frames"][0]["control"])
            self.assertEqual([len(r["images"]) for r in report["passes"]], [4, 4, 4])
            for damage in ("counts", "id", "unused"):
                with self.subTest(damage=damage), self.assertRaises(ValueError):
                    event.evaluate(plan, *fixture(root, plan, damage))

    def test_no_target_support_is_not_a_win(self):
        plan = sample_plan()
        plan["target_ordinals"] = [[[]] * 5 for _ in range(2)]
        plan["plan_sha256"] = event.fingerprint(plan)
        with TemporaryDirectory() as tmp:
            report = event.evaluate(plan, *fixture(Path(tmp), plan))
            self.assertIsNone(report["summary"])
            self.assertEqual(report["guidance"], "no_support")

    def test_precontact_mask_excludes_only_contemporaneous_neighbours(self):
        plan = sample_plan()
        cam = dict(zip(("x", "y", "z", "yaw", "pitch"), CAMERAS[0]))
        layers = []
        for win in plan["windows"]:
            # A neighbour overlaps the ripple from the impact tick onwards.
            # It must not mask the still from one tick before contact.
            pulse = {win["contact"]: [(0., 3., 0.)]}
            layers.append((pulse, pulse))
        rows = [row for row, area in event.phases(plan, cam, layers)]
        self.assertGreater(rows[0]["pixels"], 0)
        self.assertEqual([r["pixels"] for r in rows[1:]], [0, 0])

    @unittest.skipUnless(os.getenv("MCFX_TEST_CLI"), "set MCFX_TEST_CLI to the native 0.84 compiler")
    def test_compile_and_isolate_middle_ripple_on_an_overlapping_track(self):
        compiler = Path(os.environ["MCFX_TEST_CLI"]).resolve()
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            content = root / "content/mcfx"
            content.mkdir(parents=True)
            pack = root / "src/event"
            pack.mkdir(parents=True)
            bridge.save(root / "project.json", dict(id="event", label="Ripple", namespace="event",
                        datapack="src/event", minecraft_version="1.21.8"))
            bridge.save(pack / "pack.mcmeta", dict(pack=dict(description="event test", pack_format=81)))
            for name in ("win84_c", "pearl84"):
                file = name + ".mcfx.json"
                (content / file).write_bytes((ROOT / "examples" / file).read_bytes())
            args = SimpleNamespace(project=root, compiler=compiler, allow_capture=False)
            with subprocess.Popen([compiler, "mcp", "--project", root], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE) as proc:
                adapter = bridge.Bridge(proc, args)
                adapter.dispatch(dict(jsonrpc="2.0", id=1, method="initialize", params=dict(
                    protocolVersion="2025-06-18", capabilities={}, clientInfo=dict(name="events", version="1"))))
                adapter.dispatch(dict(jsonrpc="2.0", method="notifications/initialized"))
                for name, count in (("win84_c", 196), ("pearl84", 350)):
                    with self.subTest(name=name):
                        self.check_middle_ripple(root, adapter, name, count)

    def check_middle_ripple(self, root, adapter, name, count):
        # The adapter only stages an isolated preview. Do not enqueue or start Observer.
        source = dict(id=name)
        if name == "win84_c":
            edit = dict(key="k183", locked=True, transform=dict(tint=[.8, .9, 1.]))
            trial = adapter.call("ride_edit", dict(id=name, edits=[dict(op="instance", id="splash", edit=edit)]))
            self.assertTrue(trial["eligible"])
            source = dict(proposal=trial["proposal"])
            adapter.call("ride_preview", source)
        query = dict(**source, focus=dict(event="splash", occurrence=2), views=["side", "top"])
        result = adapter.dispatch(dict(jsonrpc="2.0", method="tools/call", id=2,
                                  params=dict(name="ride_retest", arguments=query)))["result"]
        self.assertFalse(result["isError"], result["content"][0]["text"][:300])
        preview = result["structuredContent"]
        self.assertNotIn("texts", preview)
        self.assertEqual(preview["ticks"], [177, 183, 186, 192, 201, 213])
        self.assertEqual(adapter.last[0], preview["plan_sha256"])
        plan = adapter.call("ride_retest", dict(query, include_inputs=True))
        self.assertEqual(plan["plan_sha256"], preview["plan_sha256"])
        folder = root / name
        folder.mkdir()
        paths = event.build(folder, adapter.args.compiler, plan)
        info, layers = event.inputs(paths[:2], plan)
        self.assertEqual(info[0], info[2])
        if name == "win84_c":
            self.assertNotEqual(*plan["input_sha256"])
        for win, (other, target) in zip(plan["windows"], layers):
            self.assertEqual((win["key"], win["contact"]), ("k183", 183))
            self.assertEqual(sum(map(len, target.values())), count)
            self.assertEqual(sum(map(len, other.values())), 9138 - count)
            self.assertEqual(sorted(target), list(range(183, 183 + count // 14 * 3, 3)))
        if name == "pearl84":
            # First and third water rings share ticks with the middle ring.
            # The two command sets at each joint tick must be disjoint.
            ids = plan["target_ordinals"][0]
            for occurrence, tick in [(1, 183), (3, 225)]:
                sibling = adapter.call("ride_retest", dict(id=name,
                                       focus=dict(event="splash", occurrence=occurrence)))
                neighbours = sibling["target_ordinals"][0][tick]
                self.assertEqual((len(ids[tick]), len(neighbours)), (14, 14))
                self.assertTrue(set(ids[tick]).isdisjoint(neighbours))
        for camera in CAMERAS:
            cam = dict(zip(("x", "y", "z", "yaw", "pitch"), camera))
            rows = list(event.phases(plan, cam, layers))
            self.assertEqual([r["tick"] for r, _ in rows], preview["ticks"])
            self.assertTrue(any(r["pixels"] >= 32 and not r["control"] for r, _ in rows))

    def test_capture_requires_fresh_approval_and_regeneration_for_id_or_proposal(self):
        plan = sample_plan()
        approval = dict(approve=True, plan_sha256=plan["plan_sha256"])
        for source in [dict(id="note"), dict(proposal="ride-trial")]:
            b = client(ROOT)
            reply = dict(result=dict(isError=False, structuredContent=plan))
            with patch.object(b, "relay", return_value=reply):
                b.dispatch(dict(jsonrpc="2.0", method="tools/call", id=1,
                                params=dict(name="ride_retest", arguments=source)))
            with patch.object(bridge, "enqueue", return_value=dict(job="j")) as enqueue:
                for args in [dict(approval, approve=False), dict(approval, plan_sha256="0" * 64)]:
                    with self.assertRaises(ValueError):
                        b.local("observer_enqueue", args)
                with patch.object(b, "call", return_value=dict(plan, plan_sha256="0" * 64)):
                    with self.assertRaises(ValueError):
                        b.local("observer_enqueue", approval)
                enqueue.assert_not_called()
                with patch.object(b, "call", return_value=plan) as call:
                    self.assertEqual(b.local("observer_enqueue", approval), dict(job="j"))
                    call.assert_called_once_with("ride_retest", dict(source, include_inputs=True))
                self.assertIsNone(b.last)
                with self.assertRaises(ValueError):
                    b.local("observer_enqueue", approval)
                enqueue.assert_called_once()
        self.assertNotIn("observer_enqueue", client(ROOT, False).extra)

    def test_worker_reopen_and_tamper(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            root = folder / "capture"
            root.mkdir()
            plan = sample_plan()
            paths, _ = fixture(root, plan)
            bridge.save(root / "status.json", dict(plan_sha256=plan["plan_sha256"]))
            sha = bridge.save(root / "snapshot.json", dict(plan, texts=["original", "candidate"]))
            with patch.object(event, "build", return_value=[*paths, paths[0]]), \
                 patch.object(bridge, "profile", return_value=root) as capture:
                bridge.worker(root, Path("mcfx"), sha)
                capture.assert_called_once_with(root, "event", [*paths, paths[0]],
                                                plan["ticks"], plan["views"], "reload", "vanilla")
            state = read(root / "status.json")
            result = bridge.completed(root, state)
            self.assertEqual(result["evidence"], "observer_event_exact")
            self.assertEqual(event.recheck(root, state, result, folder), result)
            self.assertNotIn("texts", read(root / "plan.json"))
            b = client(root, False)
            with patch.object(bridge, "PROFILES", folder), patch.object(bridge, "locate", return_value=root), \
                    patch.object(b, "call", return_value=dict(revision="new")):
                receipt = b.local("observer_compare", dict(job="a" * 24))
                self.assertTrue(receipt["obsolete"])
                self.assertEqual(receipt["guidance"], "source_changed")
            with self.assertRaisesRegex(ValueError, "无法复算"):
                event.recheck(root, state, dict(result, passes=[]), folder)
            bridge.save(root / "plan.json", dict(plan, views=["side"]))
            with self.assertRaisesRegex(ValueError, "内容发生变化"):
                event.recheck(root, state, result, folder)


    @unittest.skipUnless((ROOT / "dist/studies/visibility831/vanilla/profile.zip").is_file()
                         and (ROOT / "dist/studies/visibility831/shader/profile.zip").is_file()
                         and (ROOT / "docs/grading-0831.json").is_file(), "需要 0.83.1 两种环境的实拍档案")
    def test_reopen_fly83_c_real_archive(self):
        base = ROOT / "dist/studies/visibility831"
        ledger = read(ROOT / "docs/grading-0831.json")
        seen = set()
        for mode, renderer in (("vanilla", "vanilla"), ("shader", "complementary")):
            plan = read(base / (renderer + "-plan.json"))
            result = event.evaluate(plan, [base / "A.zip", base / "B.zip"], base / mode / "profile.zip")
            expected = ledger[mode]
            self.assertEqual(result["renderer"], renderer)
            for key in ("packs", "profile", "summary", "by_view"):
                self.assertEqual(result[key], expected[key])
            self.assertEqual(len(result["passes"]), 12)
            self.assertEqual(len(result["frames"]), 24)
            for report, frame in zip(result["frames"], expected["frames"], strict=True):
                self.assertEqual({k: report[k] for k in frame}, frame)
                self.assertEqual(report["tick"], report["candidate_tick"])
            self.assertEqual(len(result["drops"]), len(expected["drops"]))
            seen.update(r["run"] for r in result["passes"])
        self.assertEqual(len(seen), 24)


if __name__ == "__main__":
    unittest.main()
