"""Offline checks. No client, lab, network or compiler is started."""
import gzip
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import observer_optimize as bridge
import observer_receipts as receipts


def scene():
    plan = dict(slow=[3], fast=[4, 5], critical=[5], emitters=["line"])
    items = [dict(key=k) for k in "ABC"]
    frames, runs = [], []
    for i, group in enumerate(receipts.GROUPS):
        for view in receipts.VIEWS:
            for slot, key in zip("ABC", receipts.roll("ABC", i)):
                row = dict(id=key, slot=slot, group=group, view=view)
                runs.append(dict(**row, stalls=0, client_incidents=0, max_frame_ms=14, max_interval_ms=60))
                for t in (3, 4, 5):
                    missing = 100 if key == "B" else 200
                    arc = dict(sites=255, missing=missing, longestPx=40)
                    frames.append(dict(**row, tick=t, missing=missing, sites=1000, arcs={"line": arc}))
    return plan, items, frames, runs


class Gates(unittest.TestCase):
    def setUp(self):
        self.plan, self.items, self.frames, self.runs = scene()

    def compare(self):
        return receipts.rank(self.plan, self.items, self.frames, self.runs)

    def test_steady_gain_and_stall_veto(self):
        self.assertEqual(self.compare()["recommended"], "B")
        self.runs[0]["stalls"] = 1
        self.assertIsNone(self.compare()["recommended"])
        self.runs[0].update(stalls=0, client_incidents=1)
        self.assertIsNone(self.compare()["recommended"])

    def test_slow_loss_and_single_local_break(self):
        for row in self.frames:
            if row["id"] == "B" and row["tick"] == 3:
                row["missing"] = 207
        self.assertIn("slow.gap", self.compare()["variants"]["B"]["blocked"])
        for row in self.frames:
            if row["id"] == "B":
                row["missing"] = 100
                if row["tick"] == 5 and row["view"] == "detail" and row["group"] == "echo":
                    row["arcs"]["line"]["longestPx"] += 13
        result = self.compare()
        self.assertIn("tick.5.detail.line", result["variants"]["B"]["blocked"])
        self.assertIsNone(result["recommended"])

    def test_identical_command_prefix_is_a_control(self):
        for item in self.items:
            item["commands"] = ["same"] * 6
        self.items[1]["commands"][4] = "changed"
        variant = self.compare()["variants"]["B"]
        self.assertEqual(variant["control_segments"], ["slow"])
        self.assertNotIn("slow.gap", variant["gains"])
        self.items[1]["commands"][4] = "same"
        self.assertIsNone(self.compare()["recommended"])

    def test_tied_or_irreproducible_candidates(self):
        for row in self.frames:
            if row["id"] == "C":
                row["missing"] = 100
        self.assertIsNone(self.compare()["recommended"])
        for row in self.frames:
            if row["id"] == "A" and row["group"] == "rush":
                row["missing"] = 400
        self.assertIn("within_repeat_noise", self.compare()["variants"]["B"]["blocked"])

    def test_incomplete_evidence(self):
        self.runs[0] = self.runs[1]
        with self.assertRaises(ValueError):
            self.compare()
        self.setUp()
        self.frames[0]["arcs"]["line"]["sites"] = 254
        with self.assertRaises(ValueError):
            self.compare()
        self.setUp()
        self.frames[0] = self.frames[1]
        with self.assertRaises(ValueError):
            self.compare()

    def test_cost_sha_and_rotation(self):
        near = dict(zip(receipts.COSTS, [10, 2, 10, 2]))
        items = [dict(id="sample", sha256=k*64, namespace=k, near=near) for k in "abc"]
        packs = [dict(id=i["id"], sha256=i["sha256"], costs=dict(particle_commands=10, peak_sites=2),
                      duration=30, loop=False, score=i["namespace"], function=i["namespace"]+":spawn") for i in items]
        plan = dict(version="1.21.8", views=list(receipts.VIEWS), runs=1, length=110, shots=[1, 3, 4, 5],
                    lighting="studio", aim=3.15, packs=packs)
        expected = dict(self.plan, duration=30)
        receipts.verify_plan(plan, expected, items)
        for edit in [dict(views=["front"]*4), dict(shots=[1, 3, 5]), dict(packs=packs[::-1]),
                     dict(packs=[dict(packs[0], costs={}), *packs[1:]]),
                     dict(packs=[dict(packs[0], sha256="1"*64), *packs[1:]])]:
            with self.assertRaises(ValueError):
                receipts.verify_plan(dict(plan, **edit), expected, items)

    def test_empty_background_requires_both_samples(self):
        item = dict(sha256="a"*64, near=dict(zip(receipts.COSTS, [1]*4)))
        data = dict(plan=dict(mode="exact", length=3, shots=[1, 2]), particles="ALL", width=1280, height=720,
                    deployment=dict(sha256=item["sha256"]),
                    samples=[dict(tick=i, alive=0, pending=0) for i in range(3)],
                    fences=[dict(tick=i, packets=int(i==2), requested=int(i==2)) for i in range(3)])
        receipts.telemetry(data, "exact", data["plan"], item)
        data["samples"][1]["pending"] = 1
        with self.assertRaises(ValueError):
            receipts.telemetry(data, "exact", data["plan"], item)
        data["samples"].pop(1)
        with self.assertRaises(ValueError):
            receipts.telemetry(data, "exact", data["plan"], item)

    def test_thresholds_and_delivery(self):
        item = dict(sha256="a"*64, near=dict(zip(receipts.COSTS, [4, 2, 4, 2])))
        data = dict(plan=dict(mode="live", length=2, shots=[]), particles="ALL", width=1280, height=720,
                    deployment=dict(sha256=item["sha256"]), frames=[dict(tick=0, intervalMs=50)],
                    fences=[dict(tick=i, elapsedMs=i*100, packets=2, requested=2) for i in (0, 1)])
        result = receipts.telemetry(data, "live", data["plan"], item)
        self.assertEqual((result["stalls"], result["client_incidents"]), (0, 0))
        data["frames"][0]["intervalMs"] += .001
        data["fences"][1]["elapsedMs"] += .001
        result = receipts.telemetry(data, "live", data["plan"], item)
        self.assertEqual((result["stalls"], result["client_incidents"]), (1, 1))
        data["fences"][1]["packets"] = 1
        with self.assertRaises(ValueError):
            receipts.telemetry(data, "live", data["plan"], item)


class Boundary(unittest.TestCase):
    def setUp(self):
        self.args = SimpleNamespace(allow_capture=True, project=Path.cwd(), compiler=Path("mcfx"))
        self.proxy = bridge.Bridge(None, self.args)
        self.proxy.last = "f"*64, dict(proposals=["alpha", "beta"])
        self.request = dict(plan_sha256="f"*64, approve=True)

    @patch.object(bridge, "enqueue")
    def test_capture_requires_bound_explicit_consent(self, submit):
        self.assertNotIn("observer_enqueue", {t["name"] for t in bridge.tools(False)})
        for edit in [dict(plan_sha256="a"*64), dict(approve=1), dict(approve=False),
                     dict(pack="external.zip"), dict(command="status")]:
            with self.assertRaises(ValueError):
                self.proxy.local("observer_enqueue", dict(self.request, **edit))
        submit.assert_not_called()
        with patch.object(self.proxy, "call", return_value=dict(plan_sha256="a"*64)):
            with self.assertRaises(ValueError):
                self.proxy.local("observer_enqueue", self.request)
        with patch.object(self.proxy, "call", return_value=dict(self.request, proposals=["a", "b"])):
            submit.return_value = dict(job="a"*24)
            self.proxy.local("observer_enqueue", self.request)
            with self.assertRaises(ValueError):
                self.proxy.local("observer_enqueue", self.request)
        submit.assert_called_once()

    def test_interruption_has_no_automatic_retry(self):
        with TemporaryDirectory() as tmp, patch.object(bridge, "HOME", Path(tmp)):
            root = bridge.locate(self.args.project, "a"*24)
            root.mkdir(parents=True)
            bridge.save(root/"status.json", dict(phase="queued"))
            (bridge.HOME / "capture.lock").write_text(root.name)
            status = self.proxy.local("observer_status", dict(job=root.name))
            self.assertEqual(status["phase"], "interrupted")
            self.assertEqual(bridge.read(root/"status.json")["phase"], "queued")

    def test_rotations_and_result_binding(self):
        with TemporaryDirectory() as tmp, patch.object(bridge, "HOME", Path(tmp)):
            root = bridge.locate(self.args.project, "a"*24)
            root.mkdir(parents=True)
            bridge.save(root/"status.json", dict(phase="queued", archives={}, plan_sha256="s"))
            checksum = bridge.save(root/"snapshot.json", dict(plan_sha256="s", slow=[3],
                                  fast=[4, 5], revision=None, policy={}))
            paths = list("ABC")
            with patch.object(bridge, "compile_packs", return_value=(paths, [])), \
                 patch.object(bridge, "profile", return_value=Path("mock-batch")) as launch, \
                 patch.object(bridge, "evaluate", return_value=dict(recommended=None, runs=[])):
                bridge.worker(root, self.args.compiler, checksum)
            self.assertEqual([x.args[2] for x in launch.call_args_list], [list(k) for k in ("ABC", "BCA", "CAB")])
            self.assertTrue(all(x.args[3] == [1, 3, 4, 5] for x in launch.call_args_list))
            status = self.proxy.local("observer_status", dict(job=root.name))
            self.assertEqual((status["completed"], status["phase"]), (72, "complete"))
            result = self.proxy.local("observer_compare", dict(job=root.name))
            self.assertEqual(result["plan_sha256"], "s")

    def test_no_external_paths(self):
        for args in (dict(job="../../out"), dict(study="../study"), dict(job="A"*24),
                     dict(job="a"*24, study="kite75")):
            with self.assertRaises(ValueError):
                self.proxy.local("observer_compare", args)

    def test_cached_result_sha_and_project_revision(self):
        with TemporaryDirectory() as tmp, patch.object(bridge, "HOME", Path(tmp)):
            root = bridge.locate(self.args.project, "a"*24)
            root.mkdir(parents=True)
            result = dict(recommended="C", inputs=[dict(id="trial")], revision="old",
                          policy={}, plan_sha256="x", runs=[], emitters=["line"])
            sha = bridge.save(root/"result.json", result)
            bridge.save(root/"status.json", dict(result_sha256=sha, phase="complete", plan_sha256="x"))
            with patch.object(self.proxy, "call", return_value=dict(revision="new", policy={})):
                value = self.proxy.local("observer_compare", dict(job=root.name))
            self.assertIsNone(value["recommended"])
            self.assertTrue(value["obsolete"])
            bridge.save(root/"result.json", dict(result, recommended="B"))
            with self.assertRaises(ValueError):
                self.proxy.local("observer_compare", dict(job=root.name))


KITE = receipts.ROOT / "dist/studies/kite75"


@unittest.skipUnless((KITE / "rush/profile.zip").exists(), "需本地 kite75 原始实测档案")
class Replay(unittest.TestCase):
    def test_075_observer_evidence(self):
        result = receipts.archived("kite75")
        self.assertEqual(result["frames"], 1116)
        self.assertEqual(result["variants"]["fin_c"]["control_segments"], ["slow"])
        self.assertEqual(result["variants"]["fin_c"]["first_change"], 246)
        self.assertEqual(result["variants"]["fin_a"]["slow"]["gap"], .276236)
        self.assertEqual(sum(r["stalls"] for r in result["alerts"]), 6)
        self.assertEqual(sum(r["client_incidents"] for r in result["alerts"]), 5)
        self.assertIsNone(result["recommended"])

    def test_exact_pixels_independent_of_gallery(self):
        with ZipFile(KITE/"rush/profile.zip") as z:
            prefix = "A/front/exact/"
            photos = {t: z.read(prefix + f"{t:04}.png") for t in (1, 139)}
            camera = json.loads(z.read(prefix + "camera.json"))
        raw = gzip.decompress((receipts.ROOT/"examples/cloud71.centerlines.json.gz").read_bytes())
        layers = json.loads(raw)["dian_c"]["139"]
        points = {"139": {r["id"]: r["points"] for r in layers if r["id"] in ("tail_high", "tail_low")}}
        with self.assertRaises(ValueError):
            receipts.projected({"offscreen": [[10000, 0, 0]] * 256}, camera)
        frame, = receipts.measure(photos, camera, points)
        self.assertEqual((frame["sites"], frame["missing"]), (324, 79))
        self.assertEqual(frame["arcs"]["tail_high"]["longestPx"], 23.7462)


class FocusedReplay(unittest.TestCase):
    def test_partial_grid_requires_every_requested_view_without_recommending_edits(self):
        plan, items, frames, runs = scene()
        for views in ([], ["front", "front"], ["outside"], "front"):
            with self.assertRaises(ValueError):
                receipts.cameras(dict(views=views))
        with self.assertRaises(ValueError):
            receipts.cameras(dict(views=["detail"], passes=72))
        plan.update(views=["detail"], passes=18)
        with self.assertRaises(ValueError):
            receipts.rank(plan, items, frames, runs)
        frames = [r for r in frames if r["view"] == "detail"]
        runs = [r for r in runs if r["view"] == "detail"]
        output = receipts.rank(plan, items, frames, runs)
        self.assertEqual(output["scope"], "local")
        self.assertIn("partial_views", output["variants"]["B"]["blocked"])
        self.assertIsNone(output["recommended"])
        self.assertEqual((output["frames"], output["live_runs"]), (27, 9))
        with self.assertRaises(ValueError):
            receipts.rank(plan, items, frames, runs[:-1])

    def test_retest_worker_preserves_approved_scope_and_progress(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            plan = dict(views=["detail"], passes=18, slow=[2], fast=[8, 9], critical=[8],
                        retest={}, revision=None, deployment="auto", policy={}, plan_sha256="s")
            checksum = bridge.save(root/"snapshot.json", plan)
            bridge.save(root/"status.json", dict(phase="queued", completed=0, passes=18, archives={}))
            order = []

            def inspect(folder, group, packs, shots, views, deployment):
                progress = bridge.read(folder/"status.json")
                self.assertEqual(progress["completed"], 6 * len(order))
                self.assertEqual(shots, [1, 2, 8, 9])
                self.assertEqual(views, ["detail"])
                self.assertEqual(deployment, "auto")
                order.append("".join(packs))
                return Path(group)

            with patch.object(bridge, "staged_packs", return_value=(list("ABC"), [])), \
                 patch.object(bridge, "profile", side_effect=inspect), \
                 patch.object(bridge, "evaluate", return_value=dict(recommended=None, runs=[])):
                bridge.worker(root, Path("unused"), checksum)
            self.assertEqual(order, ["ABC", "BCA", "CAB"])
            state = bridge.read(root/"status.json")
            self.assertEqual(state["phase"], "complete")
            self.assertEqual(state["completed"], state["passes"])

    def test_only_changed_outputs_prompt_retests(self):
        plan, items, frames, runs = scene()
        for row in frames:
            if row["id"] == "C" and row["tick"] == 4 and row["view"] == "front":
                row["arcs"]["line"]["longestPx"] += 18
        for item in items:
            item["commands"] = ["same"] * 6
        items[2]["commands"][5] = "later"
        self.assertEqual(receipts.rank(plan, items, frames, runs)["retests"], [])
        items[2]["commands"][4] = "start"
        pick, = receipts.rank(plan, items, frames, runs)["retests"]
        self.assertEqual((pick["view"], pick["tick"], pick["layer"]), ("front", 4, "line"))
        self.assertEqual(pick["paired_px"], [18]*3)
        self.assertEqual(pick["baseline_range_px"], 0)

    def test_window_never_interpolates_missing_original_frames(self):
        segments = dict(slow=[5, 10], fast=[16, 18, 19, 20, 21, 22, 23])
        self.assertEqual(receipts.retest_window(segments, 18),
                         dict(critical=[18, 19, 20], slow=[10], fast=[18, 19, 20]))
        self.assertEqual(receipts.retest_window(segments, 20)["critical"], [18, 19, 20, 21, 22])
        for t in (1, 17, 19.0, True):
            with self.assertRaises(ValueError):
                receipts.retest_window(segments, t)

    def test_no_external_paths_and_no_indirect_consent(self):
        proxy = bridge.Bridge(None, SimpleNamespace(allow_capture=False, project=Path.cwd()))
        self.assertIn("observer_retest", proxy.extra)
        for args in (dict(job="../../outside"), dict(study="kite75", job="a"*24), dict(study="kite75", view="front"),
                     dict(study="kite75", path="pack.zip"), dict(study="kite75", approve=True)):
            with self.assertRaises(ValueError):
                proxy.local("observer_retest", args)

    def test_job_approval_binds_history_and_camera(self):
        plan, items, frames, runs = scene()
        result = dict(receipts.rank(plan, items, frames, runs), plan_sha256="s")
        ref = dict(frames=frames, packets=[[0]*6]*3, policy={}, compiler="0.77.0", duration=6,
                   settings={}, deployment="reload", lines={str(t): {} for t in (3, 4, 5)})
        with TemporaryDirectory() as tmp, patch.object(bridge, "HOME", Path(tmp)):
            project = Path.cwd()
            prior = bridge.locate(project, "a"*24)
            prior.mkdir(parents=True)
            bridge.save(prior/"status.json",
                        dict(phase="complete", plan_sha256="s",
                             result_sha256=bridge.save(prior/"result.json", result),
                             reference_sha256=bridge.save(prior/"reference.json", ref)))
            proxy = bridge.Bridge(None, SimpleNamespace(allow_capture=True, project=project, compiler="mcfx"))
            args = dict(job=prior.name, view="detail", tick=5)
            view = proxy.local("observer_retest", args)
            self.assertNotIn("lines", view)
            self.assertNotIn("packets", view)
            self.assertEqual(view["passes"], 18)
            consent = dict(plan_sha256=view["plan_sha256"], approve=True)
            with patch.object(bridge, "enqueue") as submit:
                other = proxy.local("observer_retest", dict(args, view="side"))
                with self.assertRaises(ValueError):
                    proxy.local("observer_enqueue", consent)
                consent.update(plan_sha256=other["plan_sha256"])
                bridge.save(prior/"reference.json", dict(ref, duration=7))
                with self.assertRaisesRegex(ValueError, "摘要不同"):
                    proxy.local("observer_enqueue", consent)
                submit.assert_not_called()
                bridge.save(prior/"reference.json", ref)
                submit.return_value = dict(job="b"*24)
                proxy.local("observer_enqueue", consent)
                with self.assertRaises(ValueError):
                    proxy.local("observer_enqueue", consent)
                submit.assert_called_once()
                self.assertEqual(submit.call_args.args[2]["views"], ["side"])

    @unittest.skipUnless((receipts.ROOT/"dist/studies/willow76/rush/profile.zip").is_file(),
                         "需本地 willow76 实测档案")
    def test_willow76_replay_uses_original_packs_and_real_local_pixels(self):
        plan = bridge.retest_plan(Path.cwd(), dict(study="willow76", view="detail", tick=257))
        self.assertEqual(plan["critical"], [255, 256, 257, 258])
        self.assertEqual(plan["slow"], [245])
        prior = plan["retest"]["previous"]
        self.assertEqual([round(x["checkpoints"]["257"]["contours"]["detail.tail_high"]["longest_px"], 2)
                          for x in prior.values()], [108.91, 111.36, 115.12])
        # Decode just the matching shots from the real archives, without
        # relabelling them as new captures or writing to the original files.
        with TemporaryDirectory() as tmp:
            paths, items = bridge.staged_packs(Path(tmp), plan)
            self.assertEqual([receipts.digest(p.read_bytes()) for p in paths],
                             [i["sha256"] for i in items])
            rows = []
            for i, group in enumerate(receipts.GROUPS):
                folder = receipts.ROOT/"dist/studies/willow76"/group
                with ZipFile(folder/"profile.zip") as z:
                    for slot, item in zip("ABC", receipts.roll(items, i)):
                        prefix = f"{slot}/detail/exact/"
                        shots = {t: z.read(prefix+f"{t:04}.png") for t in [1, *plan["slow"], *plan["fast"]]}
                        camera = json.loads(z.read(prefix+"camera.json"))
                        for sample in receipts.measure(shots, camera, plan["lines"]):
                            rows.append(dict(group=group, view="detail", id=item["key"], **sample))
            self.assertEqual(prior, receipts.subset_metrics(plan, items, rows))
            with patch.object(bridge, "study_pack", return_value=paths[1]):
                with self.assertRaisesRegex(ValueError, "原始实测包已变化"):
                    bridge.staged_packs(Path(tmp), plan)


if __name__ == "__main__":
    unittest.main()
