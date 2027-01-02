"""Drive the real mcfx MCP stdio loop against disposable projects only.

Run after building the CLI. MCFX_TEST_CLI can point at a specific executable.
No Cargo, Observer, local project edits or previously captured receipts are needed.
"""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest


ROOT = Path(__file__).resolve().parents[1]
CACHE = ROOT.parent / ".research"
sys.path.insert(0,str(ROOT))
import build_cache
TARGET = Path(os.environ["CARGO_TARGET_DIR"]) if "CARGO_TARGET_DIR" in os.environ else build_cache.target_root(CACHE) / "particle-target"
CLI = Path(os.getenv("MCFX_TEST_CLI", TARGET / "debug/mcfx")).resolve()
EXTRACT = dict(op="extract", track="drift", layers=["lamp", "wick"])
KEY = dict(op="key", track="drift", key=dict(tick=4, value=[4, -2, 0]))
CUE = dict(op="link", response=dict(id="water", source="drift", target="wave",
                                    kind="touch", level=0, at=0, anchor=[0, 0, 0], delay=1))


def fixture():
    def ring(name):
        return dict(id=name, source=dict(type="generator", kind="ring", settings=dict(
            count={"const": 8}, radius={"const": 0.5})),
            schedule=dict(type="once", at_tick=0),
            output=dict(particle="minecraft:dust",
                        config=dict(color={"const": [1, 0.2, 0]}, scale={"const": 0.5})))

    lamp, wick, wave = map(ring, ("lamp", "wick", "wave"))
    for item in (lamp, wick):
        item["schedule"] = dict(type="repeating", start_tick=0, end_tick=12, interval_ticks=1)
        item["transform"] = dict(translation=dict(keyframes=[
            dict(tick=0, value=[0, 3, 0]), dict(tick=8, value=[8, -1, 0])]))
    wick["transform"]["rotation_deg"] = {"const": [0, 20, 0]}
    return dict(format="mc-particle-effect", id="drifting", schema_version=1,
                minecraft_version="1.21.8", timeline=dict(duration_ticks=12, loop=False),
                emitters=[lamp, wick, wave])


class Session:
    """One isolated proposal and undo history per child process."""
    def __init__(self, child):
        self.child, self.sequence = child, 0
        self.rpc("initialize", dict(protocolVersion="2025-06-18", capabilities={},
                                   clientInfo=dict(name="ride-regression", version="1")))
        self.rpc("notifications/initialized", {}, notify=True)
        self.project = self.call("project_list")
        self.tools = {t["name"] for t in self.rpc("tools/list", {})["tools"]}

    def rpc(self, method, params, notify=False):
        message = dict(jsonrpc="2.0", method=method, params=params)
        if not notify:
            self.sequence += 1
            message["id"] = self.sequence
        self.child.stdin.write(json.dumps(message) + "\n")
        self.child.stdin.flush()
        if notify:
            return
        line = self.child.stdout.readline()
        if not line:
            raise AssertionError("mcfx closed stdio during " + method)
        reply = json.loads(line)
        if reply.get("id") != self.sequence:
            raise AssertionError("mismatched response id")
        if "error" in reply:
            raise ValueError(reply["error"]["message"])
        return reply["result"]

    def call(self, name, **args):
        result = self.rpc("tools/call", dict(name=name, arguments=args))
        if result["isError"]:
            raise ValueError(result["content"][0]["text"])
        return result["structuredContent"]


@unittest.skipUnless(CLI.is_file(), "build the CLI first or set MCFX_TEST_CLI")
class Ride(unittest.TestCase):
    def setUp(self):
        scratch = CACHE / "fire82"
        temp = TemporaryDirectory(prefix="mcp-ride-", dir=scratch if scratch.is_dir() else None)
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.fx = self.root / "content/mcfx/drifting.mcfx.json"
        self.fx.parent.mkdir(parents=True)
        self.original = (json.dumps(fixture(), indent=2) + "\n").encode()
        self.fx.write_bytes(self.original)
        self.pack = self.root / "src/constellation"
        self.pack.mkdir(parents=True)
        (self.root / "project.json").write_text(json.dumps(dict(
            id="constellation", label="星图工坊", namespace="constellation",
            datapack="src/constellation", minecraft_version="1.21.8")), encoding="utf8")
        (self.pack / "pack.mcmeta").write_text(json.dumps(dict(pack=dict(
            description="motion test", pack_format=81))), encoding="utf8")

    @contextmanager
    def session(self, write=True):
        command = [str(CLI), "mcp", "--project", str(self.root)]
        if write:
            command.append("--write")
        with subprocess.Popen(command, cwd=self.root, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True, encoding="utf8") as child:
            try:
                yield Session(child)
            finally:
                child.stdin.close()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    raise
        self.assertEqual(child.returncode, 0)

    def test_extract_key_and_event_require_preview_approval_and_exact_undo(self):
        with self.session() as c:
            self.assertTrue(c.project["writable"])
            self.assertTrue({"ride_read", "ride_edit", "ride_preview", "ride_apply", "ride_undo"} <= c.tools)
            initial = c.call("ride_read", id="drifting")
            self.assertEqual(initial["duplicates"], [["lamp", "wick"]])
            rev = initial["revision"]
            first = c.call("ride_edit", id="drifting", revision=rev, edits=[EXTRACT], ticks=[4])
            self.assertTrue(first["eligible"])
            self.assertEqual(first["review"]["trajectories"][0]["samples"][0]["position"], [4, 1, 0])
            self.assertEqual(first["baseline"]["source"], first["metrics"]["source"])
            staged = c.call("ride_edit", proposal=first["proposal"], edits=[KEY, CUE], ticks=[0, 4, 8])
            self.assertTrue(staged["eligible"] and staged["requires_preview"])
            self.assertEqual(staged["revision"], rev)
            self.assertEqual(staged["affected"], ["lamp", "wave", "wick"])
            result = staged["review"]
            self.assertEqual(result["trajectories"][0]["samples"][1]["position"], [4, -2, 0])
            event, = result["cues"]
            self.assertTrue(event["active"])
            self.assertEqual(event["contact"]["tick"], 3)
            self.assertAlmostEqual(event["contact"]["fraction"], 0.4)
            self.assertAlmostEqual(event["contact"]["position"][0], 2.4)
            self.assertEqual(event["start"], 4)
            args = dict(proposal=staged["proposal"], revision=rev, approve=True)
            # Merely reading a candidate or previewing its parent never approves it.
            c.call("ride_read", proposal=staged["proposal"])
            c.call("ride_preview", proposal=first["proposal"])
            with self.assertRaisesRegex(ValueError, "preview"):
                c.call("ride_apply", **args)
            preview = c.call("ride_preview", proposal=args["proposal"], tick=4, include_document=True)
            self.assertTrue(preview["requires_approval"])
            self.assertEqual(preview["ride_review"]["review"], result)
            self.assertEqual(preview["metrics"]["frame"]["commands"], 24)
            doc = preview["document"]
            self.assertEqual(doc["emitters"][1]["transform"], {"rotation_deg": {"const": [0, 20, 0]}})
            self.assertNotIn("translation", doc["emitters"][0]["transform"])
            for bad in (dict(args, approve=False), dict(args, revision="old")):
                with self.assertRaises(ValueError):
                    c.call("ride_apply", **bad)
            with self.assertRaises(ValueError):
                c.call("cadence_apply", **args)
            self.assertEqual(self.fx.read_bytes(), self.original)
            saved = c.call("ride_apply", **args)
            self.assertFalse(saved["built"])
            self.assertNotEqual(saved["revision"], rev)
            self.assertEqual(json.loads(self.fx.read_bytes()), doc)
            self.assertEqual(c.call("ride_read", id="drifting", ticks=[0, 4, 8]), result)
            undo = dict(undo=saved["undo"], revision=saved["revision"])
            changed = self.fx.read_bytes()
            self.fx.write_bytes(changed + b"\n")
            with self.assertRaisesRegex(ValueError, "conflict"):
                c.call("ride_undo", **undo)
            self.assertEqual(self.fx.read_bytes(), changed + b"\n")
            self.fx.write_bytes(changed)
            self.assertEqual(c.call("ride_undo", **undo)["revision"], rev)
            self.assertEqual(self.fx.read_bytes(), self.original)
            with self.assertRaisesRegex(ValueError, "expired"):
                c.call("ride_undo", **undo)
            self.assertEqual(list(self.pack.iterdir()), [self.pack / "pack.mcmeta"])

    def test_branch_retimes_existing_cue_then_unlinks_and_bakes_members(self):
        with self.session() as c:
            parent = c.call("ride_edit", id="drifting", edits=[EXTRACT, CUE])
            self.assertEqual(parent["review"]["cues"][0]["start"], 7)
            relink = dict(CUE, response=dict(CUE["response"], level=0.5, delay=2))
            branch = c.call("ride_edit", proposal=parent["proposal"], edits=[KEY, relink])
            event, = branch["review"]["cues"]
            self.assertEqual(event["contact"]["tick"], 2)
            self.assertEqual(event["start"], 4)
            self.assertEqual(c.call("ride_read", proposal=parent["proposal"])["cues"][0]["start"], 7)
            baked = c.call("ride_edit", proposal=branch["proposal"], edits=[
                dict(op="unlink", id="water"), dict(op="remove_key", track="drift", tick=4),
                dict(op="detach", layer="lamp"), dict(op="detach", layer="wick"),
                dict(op="remove_track", track="drift")])
            preview = c.call("ride_preview", proposal=baked["proposal"], include_document=True)
            self.assertEqual(baked["review"]["cues"], [])
            self.assertEqual(baked["review"]["rides"], [])
            for layer in preview["document"]["emitters"][:2]:
                keys = layer["transform"]["translation"]["keyframes"]
                self.assertEqual(len(keys), 12)
                self.assertEqual(keys[4]["value"], [4, 1, 0])
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_budget_cannot_be_relaxed_by_a_follow_up_and_drafts_are_read_only(self):
        with self.session() as c:
            limited = c.call("ride_edit", id="drifting", limits=dict(peak=1), edits=[EXTRACT])
            second = c.call("ride_edit", proposal=limited["proposal"], limits=dict(peak=9999), edits=[KEY])
            for draft in (limited, second):
                self.assertIn("peak", draft["blocked"])
                self.assertEqual(draft["limits"]["peak"], 1)
                self.assertFalse(draft["eligible"])
                c.call("ride_preview", proposal=draft["proposal"])
                with self.assertRaisesRegex(ValueError, "budget"):
                    c.call("ride_apply", proposal=draft["proposal"], revision=draft["revision"], approve=True)
            transient = c.call("ride_edit", document=fixture(), edits=[EXTRACT])
            self.assertIn("inline_document", transient["blocked"])
            c.call("ride_preview", proposal=transient["proposal"])
            with self.assertRaises(ValueError):
                c.call("ride_apply", proposal=transient["proposal"], revision=limited["revision"], approve=True)
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_external_budget_or_source_edits_invalidate_pending_proposals(self):
        with self.session() as c:
            pending = c.call("ride_edit", id="drifting", edits=[EXTRACT])
            c.call("ride_preview", proposal=pending["proposal"])
            args = dict(proposal=pending["proposal"], revision=pending["revision"], approve=True)
            policy = self.fx.with_name("drifting.budget.json")
            policy.write_bytes((ROOT / "examples/profiles/viewers781.budget.json").read_bytes())
            with self.assertRaisesRegex(ValueError, "conflict"):
                c.call("ride_apply", **args)
            self.assertEqual(self.fx.read_bytes(), self.original)
            policy.unlink()
            self.fx.write_bytes(self.original + b"\n")
            with self.assertRaisesRegex(ValueError, "conflict"):
                c.call("ride_preview", proposal=pending["proposal"])
            with self.assertRaisesRegex(ValueError, "conflict"):
                c.call("ride_apply", **args)
            self.assertEqual(self.fx.read_bytes(), self.original + b"\n")

    def test_default_session_cannot_write_and_bad_batches_do_not_leak(self):
        with self.session(write=False) as c:
            self.assertFalse(c.project["writable"])
            self.assertFalse({"ride_apply", "ride_undo"} & c.tools)
            invalid = dict(CUE, response=dict(CUE["response"], target="wick"))
            with self.assertRaises(ValueError):
                c.call("ride_edit", id="drifting", edits=[EXTRACT, invalid])
            with self.assertRaises(ValueError):
                c.call("ride_read", id="drifting", ticks=[12])
            self.assertEqual(c.call("ride_read", id="drifting")["rides"], [])
            proposal = c.call("ride_edit", id="drifting", edits=[EXTRACT, CUE])
            c.call("ride_preview", proposal=proposal["proposal"])
            with self.assertRaisesRegex(ValueError, "write disabled"):
                c.call("ride_apply", proposal=proposal["proposal"], revision=proposal["revision"], approve=True)
            self.assertEqual(self.fx.read_bytes(), self.original)


if __name__ == "__main__":
    unittest.main()
