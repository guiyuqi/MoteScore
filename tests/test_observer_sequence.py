"""Same-clock masks and two-renderer event receipts, without a running lab."""
from copy import deepcopy
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from test_observer_event import ROOT, client, event, fixture, sample_plan
import mcp_ride as ride
import observer_optimize as bridge

ARCHIVE = ROOT / "dist/studies/rhythm841"


def sequence(plan):
    """Overlap a deliberately invisible first ring with both real shots."""
    plan = deepcopy(plan)
    plan.update(format="mcfx-event-plan-v2")
    for index, win in enumerate(plan["windows"]):
        win.update(key="ring2")
        early = dict(win, key="ring1", occurrence=1, contact=win["contact"] - 1, offsets=[0, 1, 2])
        plan["windows"][index] = [early, win]
        plan["target_ordinals"][index] = [[[] for _ in plan["packets"][index]], plan["target_ordinals"][index]]
    plan["plan_sha256"] = event.fingerprint(plan)
    return plan


class SequenceReview(unittest.TestCase):
    def test_same_tick_still_accounts_for_the_weaker_ring(self):
        plan = sample_plan()
        with TemporaryDirectory() as tmp:
            report = event.evaluate(sequence(plan), *fixture(Path(tmp), plan))
        self.assertEqual([r["tick"] for r in report["frames"]], [1, 2, 3, 1, 2, 3])
        self.assertEqual([r["occurrence"] for r in report["frames"]], [1, 1, 1, 2, 2, 2])
        self.assertEqual([r["ASha"] for r in report["frames"][:3]],
                         [r["ASha"] for r in report["frames"][3:]])
        self.assertIsNone(report["by_occurrence"]["1"])
        self.assertEqual(report["by_occurrence"]["2"]["count"], 2)
        self.assertEqual(report["unmeasured"], 3)
        self.assertEqual(report["guidance"], "insufficient_coverage")
        self.assertIsNone(report["recommended"])

    def test_duplicate_identities_and_double_charged_points_are_invalid(self):
        for issue in ("identity", "point", "order", "event", "length", "deleted"):
            p = sequence(sample_plan())
            for windows in p["windows"]:
                if issue == "identity":
                    windows[0]["key"] = "ring2"
                elif issue == "point":
                    p["target_ordinals"][0][0][2] = [0]
                elif issue == "order":
                    windows.reverse()
                elif issue == "event":
                    windows[0]["event"] = "other"
                elif issue == "length":
                    p["target_ordinals"][0] = []
                elif issue == "deleted":
                    p["windows"][0][0]["key"] = "deleted"
            p["plan_sha256"] = event.fingerprint(p)
            with self.subTest(issue=issue), self.assertRaises(ValueError):
                event.verify(p)

    def test_both_renderers_need_gains_and_no_individual_loss(self):
        def receipt(renderer):
            return dict(evidence="observer_event_exact", renderer=renderer, id="scene", revision="old",
                        policy={}, input_sha256=["before", "after"], packs=["a", "b", "a"],
                        windows=[[dict(omitted=[])] for _ in range(2)], frames=[], ticks=[4, 8], views=["front"], emitters=["water"], profile=renderer,
                        passes=[dict(run=renderer)], guidance="review_sequence", plan_sha256=renderer,
                        by_occurrence={"1": {"count": 1}, "2": {"count": 1}}, by_view={"front": {"count": 2}},
                        unpaired=[], unmeasured=0, drops=[],
                        summary=dict(contrast=dict(aboveSpread=1, baseline=0.1, candidate=0.2), density=dict(aboveSpread=0)))
        a, b = receipt("vanilla"), receipt("complementary")
        self.assertEqual(event.compare_sequence([a, b])["recommended"], "B")
        for issue in [dict(views=["top"]), dict(profile=a["profile"]), dict(passes=a["passes"]),
                      dict(frames=[dict(view="top", key="k123", offset=0, mask="changed")]),
                      dict(renderer="vanilla"), dict(evidence="observer_grade_exact"), dict(id="other"),
                      dict(packs=["a", "d", "a"]), dict(input_sha256=["a", "d"])]:
            with self.subTest(issue=issue), self.assertRaises(ValueError):
                event.compare_sequence([a, dict(b, **issue)])
        for change in [dict(by_occurrence={"1": None}), dict(unpaired=[{"offset": 0}]),
                       dict(unmeasured=1), dict(drops=[dict(offset=9, occurrence=3)]),
                       dict(obsolete=True), dict(summary=None),
                       dict(summary=dict(contrast=dict(aboveSpread=1, baseline=0.2, candidate=0.1),
                                         density=dict(aboveSpread=0)))]:
            with self.subTest(change=change):
                result = event.compare_sequence([a, dict(b, **change)])
                self.assertIsNone(result["recommended"])
                self.assertEqual(result["guidance"], "keep_original")
                self.assertTrue(result["blocked"][0].startswith("complementary:"))
        proxy = client(ROOT)
        for jobs in [["a" * 24] * 2, ["a" * 24], ["a" * 24, "../../tmp"], [None, "b" * 24]]:
            with self.subTest(jobs=jobs), self.assertRaises(ValueError):
                proxy.local("observer_compare", dict(jobs=jobs))


@unittest.skipUnless(os.environ.get("MCFX_TEST_CLI"), "set MCFX_TEST_CLI to the current native compiler")
class NativeSequence(unittest.TestCase):
    session = ride.Ride.session
    query = dict(event="splash", preset="balanced", joint=True, offsets=[-6, 0, 9, 30])

    def setUp(self):
        ride.Ride.setUp(self)
        self.fx.unlink()
        for name in ("pearl84", "win84_c"):
            self.fx = self.fx.with_name(name + ".mcfx.json")
            self.fx.write_bytes((ROOT / "examples" / self.fx.name).read_bytes())
        self.original = self.fx.read_bytes()

    @unittest.skipUnless((ROOT / "docs/grading-0841.json").is_file() and
                         all((ARCHIVE / k / "profile.zip").is_file() for k in ("vanilla", "shader")),
                         "需要三次触水复测原始档案")
    def test_bridge_pair_reopens_all_24_real_passes_from_a_read_only_session(self):
        ledger = bridge.read(ROOT / "docs/grading-0841.json")
        jobs = ["d" * 24, "e" * 24]
        with TemporaryDirectory() as tmp, patch.object(bridge, "HOME", Path(tmp)), \
                patch.object(bridge, "PROFILES", ARCHIVE):
            proxy = client(self.root, False)
            for job, mode in zip(jobs, ("vanilla", "shader"), strict=True):
                folder = bridge.locate(self.root, job)
                folder.mkdir(parents=True)
                for k in ("A.zip", "B.zip"):
                    (folder / k).write_bytes((ARCHIVE / k).read_bytes())
                verified = ledger[mode]
                plan = bridge.read(ARCHIVE / (verified["renderer"] + "-plan.json"))
                self.assertEqual(len(verified["passes"]), 12)
                self.assertEqual(len(verified["frames"]), 48)
                self.assertEqual(plan["input_sha256"], [ledger["original"], ledger["candidate"]])
                bridge.save(folder / "status.json", dict(phase="complete", archives=dict(event=mode),
                            plan_sha256=plan["plan_sha256"], saved_plan_sha256=bridge.save(folder / "plan.json", plan),
                            result_sha256=bridge.save(folder / "result.json", verified)))
            with self.session(False) as c, patch.object(proxy, "call", side_effect=lambda name, args: c.call(name, **args)):
                result = proxy.local("observer_compare", dict(jobs=jobs))
            self.assertEqual(result["guidance"], "keep_original")
            self.assertIsNone(result["recommended"])
            self.assertEqual(set(result["renderers"]), {"vanilla", "complementary"})
            self.assertEqual(set(result["blocked"]), {"vanilla:regression", "vanilla:incomplete",
                                                      "complementary:regression", "complementary:incomplete"})
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_same_layer_shares_a_tick_without_double_counting(self):
        with self.session(False) as c:
            seq = dict(event="splash", offsets=[-6, 0, 42, 60])
            p = c.call("ride_retest", id="pearl84", sequence=seq)
            event.verify(p)
            self.assertLess(len(p["ticks"]), 12)
            self.assertEqual(p["format"], "mcfx-event-plan-v2")
            self.assertEqual([w["key"] for w in p["windows"][0]], ["k123", "k183", "k225"])
            for owners in p["target_ordinals"]:
                self.assertEqual([sum(map(len, item)) for item in owners], [350] * 3)
                for tick, old, new in [(183, 0, 1), (225, 1, 2)]:
                    self.assertEqual(len(owners[old][tick]), 14)
                    self.assertEqual(len(owners[new][tick]), 14)
                    self.assertTrue(set(owners[old][tick]).isdisjoint(owners[new][tick]))
            for shape in [dict(focus=dict(event="splash"), sequence=seq),
                          dict(sequence=dict(seq, occurrences=[1, 1])),
                          dict(sequence=dict(seq, occurrences=[2, 1])),
                          dict(sequence=dict(seq, offsets=[-1, 0, 1, 2, 3])),
                          dict(sequence=dict(seq, offsets=[-1])),
                          dict(sequence=dict(seq, preset="custom", weights=[0.5]))]:
                with self.subTest(shape=shape), self.assertRaises(ValueError):
                    c.call("ride_retest", id="pearl84", **shape)

    def test_preview_keep_original_and_undo(self):
        with self.session() as c:
            r = c.call("ride_read", id="win84_c")
            q = c.call("ride_optimize", id="win84_c", sequence=self.query)
            self.assertEqual([w["contact"] for w in q["visual"]["windows"]], [123, 183, 225])
            self.assertTrue(q["eligible"], q["blocked"])
            self.assertEqual(q["visual"]["chosen"], q["visual"]["selected"])
            with self.assertRaisesRegex(ValueError, "preview"):
                c.call("ride_retest", proposal=q["proposal"], sequence=self.query)
            c.call("ride_preview", proposal=q["proposal"])
            for renderer in ("vanilla", "complementary"):
                plan = c.call("ride_retest", proposal=q["proposal"], sequence=self.query, renderer=renderer)
                event.verify(plan)
                self.assertEqual(plan["packets"][0], plan["packets"][1])
                self.assertEqual(plan["ticks"], [117, 123, 132, 153, 177, 183, 192, 213, 219, 225, 234, 255])
            self.assertEqual(self.fx.read_bytes(), self.original)
            saved = c.call("ride_apply", proposal=q["proposal"], revision=r["revision"], approve=True)
            self.assertNotEqual(self.fx.read_bytes(), self.original)
            c.call("ride_undo", undo=saved["undo"], revision=saved["revision"])
            self.assertEqual(self.fx.read_bytes(), self.original)
            locked = c.call("ride_edit", id="win84_c", edits=[
                dict(op="instance", id="splash", edit=dict(key=k, locked=True))
                for k in ["k123", "k225"]])
            q = c.call("ride_optimize", proposal=locked["proposal"], sequence=self.query)
            self.assertIsNone(q["proposal"])
            self.assertFalse(q["eligible"])
            self.assertEqual(q["visual"]["selected"], "original")


@unittest.skipUnless(os.environ.get("MCFX_TEST_CLI"), "set MCFX_TEST_CLI to the current native compiler")
class NativeClips(unittest.TestCase):
    session = ride.Ride.session
    clip = dict(op="clip", clip=dict(id="pond", label="点水", events=["splash", "foam"]))
    accent = dict(op="clip_instance", id="pond", edit=dict(key="k183", transform=dict(scale=1.1)))

    def setUp(self):
        ride.Ride.setUp(self)
        # Strip the unrelated static picture, keeping the actual motion,
        # hard limits, launch point, contact clocks and both response tracks.
        doc = bridge.read(ROOT / "examples/pearl84.mcfx.json")
        doc["id"] = "drifting"
        doc["emitters"] = [e for e in doc["emitters"] if e["id"] in ("dew", "light", "water", "spray")]
        self.original = bridge.encode(doc)
        self.fx.write_bytes(self.original)

    def test_clip_local_override_and_shared_socket(self):
        with self.session() as c:
            q = c.call("ride_edit", id="drifting", edits=[self.clip, self.accent])
            clip, = q["review"]["response_clips"]
            self.assertEqual(clip["events"], ["splash", "foam"])
            self.assertTrue(q["eligible"])
            first = c.call("ride_read", id="drifting")
            for old, new in zip(first["instances"], q["review"]["instances"], strict=True):
                if old["key"] == "k183":
                    self.assertAlmostEqual(new["scale"], old["scale"] * 1.1)
                else:
                    self.assertEqual(old, new)
            c.call("ride_preview", proposal=q["proposal"])
            p = c.call("ride_retest", proposal=q["proposal"], sequence=dict(event="foam", offsets=[0, 2, 5]))
            self.assertEqual(p["emitters"], ["spray"])
            self.assertEqual([sum(map(len, w)) for w in p["target_ordinals"][0]], [60] * 3)
            event.verify(p)
            saved = c.call("ride_apply", proposal=q["proposal"], revision=q["revision"], approve=True)
            s = c.call("ride_edit", id="drifting",
                       edits=[dict(op="reset_clip_instance", id="pond", key="k183"),
                              dict(op="clip_socket", id="pond", socket=dict(layer="dew", offset=[0, 0.5, 0]))])
            self.assertEqual(s["review"]["response_clips"][0]["edits"], [])
            self.assertFalse(any(i["active"] for i in s["review"]["instances"]))
            c.call("ride_undo", undo=saved["undo"], revision=saved["revision"])
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_portable_source_omits_instance_edits_and_counts_installed_layers(self):
        with self.session(False) as c:
            q = c.call("ride_edit", id="drifting", edits=[self.clip, self.accent])
            view = c.call("ride_read", proposal=q["proposal"], clip="pond")
            self.assertEqual(view["response_clips"][0]["edits"][0]["key"], "k183")
            asset = view["clip_asset"]
            self.assertEqual(asset["format"], "mcfx-response-clip-v1")
            self.assertEqual(asset["clip"]["edits"], [])
            self.assertEqual([r["id"] for r in asset["rules"]], ["splash", "foam"])
            install = dict(op="install_clip", id="new", event="splash", asset=asset)
            clone = c.call("ride_edit", id="drifting", edits=[install])
            self.assertEqual(clone["review"]["response_clips"][0]["events"], ["new_r1", "new_r2"])
            self.assertTrue({"new_l1", "new_l2"}.issubset(clone["affected"]))
            # Removing the work's joint cap permits more output in the
            # document, but the MCP baseline must still block the proposal.
            high = c.call("ride_edit", id="drifting", edits=[dict(op="event_budget", budget={}), install])
            self.assertFalse(high["eligible"])
            self.assertIn("total", high["blocked"])
            with self.assertRaises(ValueError):
                c.call("ride_edit", id="drifting", edits=[dict(install, asset=dict(asset, rules=[]))])
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_detach_bakes_the_instance_and_keeps_the_source_open(self):
        with self.session(False) as c:
            q = c.call("ride_edit", id="drifting", edits=[self.clip, self.accent])
            split = c.call("ride_edit", proposal=q["proposal"],
                           edits=[dict(op="detach_clip", id="pond", key="k183")])
            self.assertEqual(split["review"]["response_clips"][0]["detached"], ["k183"])
            standalone = [i for i in split["review"]["instances"] if i["active"] and i["key"] == "k183"]
            self.assertEqual(len(standalone), 2)
            self.assertTrue(all(i["event"] not in ("splash", "foam") for i in standalone))
            # Replacing either source without the internal identity fields
            # must not make a detached contact fire twice.
            event_id = standalone[0]["event"]
            edited = c.call("ride_edit", proposal=split["proposal"],
                            edits=[self.clip, dict(op="repeat", id=event_id, repeat=dict(every=3))])
            rows = edited["review"]["instances"]
            self.assertEqual(edited["review"]["response_clips"][0]["detached"], ["k183"])
            self.assertEqual(sum(i["active"] and i["key"] == "k183" for i in rows), 2)
            self.assertEqual([i["key"] for i in rows if i["event"] == event_id], ["k183"])
            with self.assertRaises(ValueError):
                c.call("ride_edit", proposal=split["proposal"],
                       edits=[dict(op="repeat", id=event_id, repeat=dict(only_key="k123"))])
            baked = c.call("ride_edit", proposal=q["proposal"], edits=[dict(op="unclip", id="pond")])
            self.assertEqual(baked["review"]["response_clips"], [])
            self.assertEqual(baked["review"]["instances"], q["review"]["instances"])
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_draft_patch_is_scoped_and_never_writes_project(self):
        with self.session() as c:
            policy = c.call("selection_read", id="drifting", emitters=["water"])["policy"]
            draft = dict(session="preview", format="mcfx-cadence-draft-v1",
                         policy=policy, document=self.original.decode())
            trial = c.call("ride_edit", draft=draft, edits=[self.clip, self.accent,
                           dict(op="instance", id="foam", edit=dict(key="k225", transform=dict(scale=1.3)))])
            self.assertFalse(trial["eligible"])
            review = c.call("ride_preview", proposal=trial["proposal"])
            patch_data = review["studio_patch"]
            self.assertEqual(patch_data["format"], "mcfx-event-patch-v1")
            self.assertEqual(set(patch_data["events"]["repeats"]), {"foam"})
            self.assertEqual(patch_data["events"]["clips"]["replace"][0]["id"], "pond")
            expanded = c.call("ride_edit", draft=draft, edits=[self.clip,
                              dict(op="clip_socket", id="pond", socket=dict(layer="dew", offset=[0, 0.5, 0]))])
            denied = c.call("ride_preview", proposal=expanded["proposal"])
            self.assertNotIn("studio_patch", denied)
            self.assertIn("studio_note", denied)
            self.assertEqual(self.fx.read_bytes(), self.original)


if __name__ == "__main__":
    unittest.main()
