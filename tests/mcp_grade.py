"""Re-run the dated A/B/A experiment with the general-purpose colour reader."""
from pathlib import Path
import json
import os
import sys
import subprocess
import unittest
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import observer_grade as grades
import observer_optimize as bridge


class Grades(unittest.TestCase):
    def test_recheck_flags_changed_or_unavailable_selection_without_losing_receipts(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            server = bridge.Bridge(None, SimpleNamespace(project=root, compiler=Path("mcfx"), allow_capture=False))
            current = dict(revision="old", policy={"budget": 45})
            result = dict(current, evidence="observer_grade_exact", id="qiu81_c", emitters=["wood"],
                          guidance="review_local", recommended=None, frames=[{"tick": 171}])
            for selection, reason in (
                (current, None),
                (dict(current, revision="changed"), "source_changed"),
                (dict(current, policy={"budget": 44}), "source_changed"),
                (None, "source_unavailable"),
            ):
                with self.subTest(selection=selection), patch.object(bridge, "locate", return_value=root), \
                     patch.object(bridge, "read", return_value={}), patch.object(bridge, "completed", return_value=result), \
                     patch.object(grades, "recheck", return_value=dict(result)) as recheck, \
                     patch.object(server, "call", return_value=selection,
                                  side_effect=None if selection else ValueError("removed")) as call:
                    got = server.local("observer_compare", {"job": "f"*24})
                    recheck.assert_called_once_with(root, {}, result, bridge.PROFILES)
                    call.assert_called_once_with("selection_read", {"id": "qiu81_c", "emitters": ["wood"]})
                    self.assertEqual(got["frames"], [{"tick": 171}])
                    self.assertIsNone(got["recommended"])
                    self.assertEqual(got["guidance"], reason or "review_local")
                    self.assertEqual(got.get("obsolete", False), reason is not None)

    def test_receipt_rejects_same_identifier_on_altered_plan(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            data = dict(plan_sha256="abc", views=["front"], ticks=[95])
            blob = json.dumps(data).encode()
            state = dict(saved_plan_sha256=grades.digest(blob), plan_sha256="abc",
                         archives=dict(grade="study"))
            f = root / "plan.json"
            with patch.object(grades, "evaluate", return_value={"drops": []}) as measure:
                for key, value in (("views", ["side"]), ("ticks", [96]), ("renderer", "vanilla")):
                    f.write_bytes(json.dumps(dict(data, **{key: value})).encode())
                    with self.assertRaisesRegex(ValueError, "计划内容发生变化"):
                        grades.recheck(root, state, {}, root)
                measure.assert_not_called()
                f.write_bytes(blob)
                with self.assertRaisesRegex(ValueError, "无法复算"):
                    grades.recheck(root, state, {"drops": [1]}, root)
                self.assertEqual(grades.recheck(root, state, {"drops": []}, root), {"drops": []})

    def test_local_retest_refreshes_exact_committed_digest(self):
        with TemporaryDirectory() as temp:
            b = bridge.Bridge(None, SimpleNamespace(project=Path(temp), compiler=Path("mcfx"), allow_capture=True))
            stamp = "b"*64
            b.last = stamp, {"proposal":"appearance-1", "renderer":"vanilla"}
            with patch.object(b, "call", return_value=dict(plan_sha256="a"*64)) as call, \
                 patch.object(bridge, "enqueue", return_value={}) as queue:
                for v in (False, "true", True):
                    with self.assertRaises(ValueError):
                        b.local("observer_enqueue",dict(approve=v, plan_sha256=stamp))
                call.assert_called_once_with("appearance_retest",dict(b.last[1],include_inputs=True))
                queue.assert_not_called()
                call.return_value["plan_sha256"] = stamp
                b.local("observer_enqueue",dict(approve=True, plan_sha256=stamp))
                queue.assert_called_once()
                self.assertIsNone(b.last)

    @unittest.skipUnless(os.getenv("MCFX_LAMP_STUDY"), "需要 0.81 原始复测档案和编译器")
    def test_reopen_light_job_after_project_edit_with_real_compiler(self):
        """Rehydrate one verified receipt without a game, a writable MCP or a running worker."""
        profiles = (Path(os.environ["MCFX_LAMP_STUDY"]) / "grade").resolve()
        compiler = Path(os.getenv("MCFX_TEST_CLI", bridge.COMPILER)).resolve()
        plan = grades.read(profiles / "vanilla-plan.json")
        result = grades.read(profiles / "vanilla-result.json")
        with TemporaryDirectory() as td, patch.object(bridge, "PROFILES", profiles):
            root = Path(td).resolve()
            project = root / "demo"
            fx = project / "content/mcfx/qiu81_c.mcfx.json"
            fx.parent.mkdir(parents=True)
            original = (profiles / "original.mcfx.json").read_bytes()
            fx.write_bytes(original)
            pack = project / "src/constellation"
            pack.mkdir(parents=True)
            bridge.save(project / "project.json", dict(id="constellation", label="星图工坊",
                        namespace="constellation", datapack="src/constellation", minecraft_version="1.21.8"))
            bridge.save(pack / "pack.mcmeta", dict(pack=dict(description="mcfx", pack_format=81)))
            args = SimpleNamespace(project=project, compiler=compiler, allow_capture=False)
            job = "a"*24
            with patch.object(bridge, "HOME", root / "jobs"), subprocess.Popen(
                    [compiler, "mcp", "--project", project], stdin=subprocess.PIPE,
                    stdout=subprocess.PIPE) as proc:
                folder = bridge.locate(project, job)
                folder.mkdir(parents=True)
                for label in ("A.zip", "B.zip"):
                    (folder / label).write_bytes((profiles / label).read_bytes())
                state = dict(phase="complete", archives={"grade":"vanilla"},
                             plan_sha256=plan["plan_sha256"],
                             result_sha256=bridge.save(folder / "result.json", result),
                             saved_plan_sha256=bridge.save(folder / "plan.json", plan))
                bridge.save(folder / "status.json", state)
                client = bridge.Bridge(proc, args)
                client.dispatch(dict(jsonrpc="2.0", id=1, method="initialize", params=dict(
                    protocolVersion="2025-11-25", capabilities={}, clientInfo=dict(name="study", version="1"))))
                client.dispatch(dict(jsonrpc="2.0", method="notifications/initialized"))

                def review(reason=None):
                    got = client.local("observer_compare", dict(job=job))
                    expected = dict(result, recommended=None)
                    if reason:
                        expected.update(obsolete=True, guidance=reason)
                    self.assertEqual(got, expected)

                review()
                # Reload a second real receipt in a new job and make the marked
                # adjustment without capture permission or a writable project.
                job2 = "c"*24
                second = bridge.locate(project, job2)
                second.mkdir()
                other = grades.read(profiles / "complementary-plan.json")
                measured = grades.read(profiles / "complementary-result.json")
                for label in ("A.zip", "B.zip"):
                    (second / label).write_bytes((folder / label).read_bytes())
                bridge.save(second / "status.json", dict(phase="complete", archives={"grade":"shader"},
                            plan_sha256=other["plan_sha256"],
                            result_sha256=bridge.save(second / "result.json", measured),
                            saved_plan_sha256=bridge.save(second / "plan.json", other)))
                jobs = dict(jobs=[job, job2])
                limited = client.local("observer_iterate", dict(jobs, max_rounds=1))
                self.assertEqual(limited["stop"], "round_limit")
                self.assertIsNone(client.last)
                trial = client.local("observer_iterate", jobs)
                self.assertEqual(trial["correction_ticks"], [95, 134, 167, 195, 232])
                self.assertFalse(trial["project_written"])
                self.assertIsNone(trial["recommended"])
                proposal = trial["next_plan"]
                self.assertEqual(proposal["packets"], plan["packets"])
                self.assertEqual(proposal["input_sha256"][0], plan["input_sha256"][0])
                self.assertNotEqual(proposal["input_sha256"][1], plan["input_sha256"][1])
                self.assertNotIn("texts", proposal)
                with self.assertRaises(ValueError):
                    client.local("observer_enqueue", dict(approve=True, plan_sha256=proposal["plan_sha256"]))
                self.assertEqual(fx.read_bytes(), original)
                fx.write_bytes(original+b"\n")
                with self.assertRaisesRegex(ValueError, "源工程"):
                    client.local("observer_iterate", jobs)
                self.assertIsNone(client.last)
                review("source_changed")
                fx.write_bytes(original)
                budget = fx.with_name("qiu81_c.budget.json")
                budget.write_bytes((grades.ROOT / "examples/profiles/viewers781.budget.json").read_bytes())
                review("source_changed")
                budget.unlink()
                fx.unlink()
                review("source_unavailable")
                fx.write_bytes(original)
                review()
                self.assertEqual(fx.read_bytes(), original)

    @unittest.skipUnless(os.getenv("MCFX_AUTUMN_STUDY"), "需要原始 A/B/A 数据包和收据")
    def test_previous_grade_reader_reproduces_fully(self):
        root = Path(os.environ["MCFX_AUTUMN_STUDY"]) / "grade"
        base = grades.read(grades.ROOT / "docs/grading-0800.json")
        paths = [root / "original.zip", root / "candidate.zip"]
        with ZipFile(paths[0]) as z:
            meta = json.loads(z.read("mcfx-manifest.json"))
            rows = grades.helpers()[1].schedule(z, meta["namespace"], 320)
        for label, renderer in (("vanilla","vanilla"),("shader","complementary")):
            plan = dict(evidence="grade_retest_plan",format="mcfx-grade-plan-v1",
                        order=["A","B","A"],views=list(grades.VIEWS), ticks=base["shots"],
                        compiler=meta["compiler_version"],duration=320, id="maple80",
                        emitters=["wood","high","low"], policy=meta["stats"]["deployment"],
                        renderer=renderer,lighting="studio", aim=3.15,deployment="reload",tail=80,passes=12,
                        input_sha256=[base["original"],base["candidate"]],packets=list(map(len,rows)),
                        sampling=dict(compared=9138,resized=0,output_resized=0,identical=True,output_recolored=2140,
                                      first_output_appearance=base["first"]),near=meta["stats"],
                        plan_sha256="historical",revision=base["original"])
            z = root/label/"profile.zip"
            result = grades.evaluate(plan,paths,z)
            record = base[label]
            self.assertEqual(record["frames"],result["frames"])
            self.assertEqual(record["profile"],result["profile"])
            self.assertEqual(record["contrast"],result["summary"]["contrast"])
            self.assertEqual(record["density"],result["summary"]["density"])
            self.assertIsNone(result["recommended"])
            self.assertEqual([r["tick"] for r in result["drops"] if r["metric"]=="contrast"],
                             [167,134,195] if label=="vanilla" else [])
            for edit in (dict(passes=3),dict(views=["front"]*4),dict(ticks=[167]*2),
                         dict(aim=3.2),dict(packets=plan["packets"][1:])):
                with self.assertRaises(ValueError):
                    grades.verify(dict(plan, **edit))
            with self.assertRaises(ValueError):
                grades.evaluate(plan, paths[::-1], z)


if __name__ == "__main__":
    unittest.main()
