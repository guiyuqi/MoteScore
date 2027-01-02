"""Real MCP stdio, isolated three-member projects and offline Observer plans."""
import json
import os
import unittest

import mcp_ride as ride
import test_mcp_timeline as clocks


def edit(op, **fields):
    return dict(op=op, id="motif", **fields)


def arc():
    return dict(id="arch", members=["motif", "mid", "east"], matching="fixed",
                start=24, end=168, keys=[
                    dict(tick=0, form="offset"),
                    dict(tick=84, form="guide", points=[[-3, 3, 0], [0, 4, 0], [3, 3, 0]]),
                    dict(tick=144, form="line", spacing=2, offset=[0, 3, 0])])


@unittest.skipUnless(os.getenv("MCFX_TEST_CLI"), "set MCFX_TEST_CLI")
class Formation(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp
    install = clocks.ComponentTime.install

    def installed_score(self, clip):
        path = self.install()
        d = json.loads(path.read_bytes())
        d["components"][0]["formation"] = dict(clips=[clip])
        path.write_bytes((json.dumps(d, indent=2) + "\n").encode())
        return path

    def test_blank_score_preview_paired_retest_approval_and_exact_undo(self):
        path = self.install()
        initial = path.read_bytes()
        query = dict(id="timing", formation="motif", ticks=[23, 24, 108, 168, 169])
        with self.session() as c:
            read = c.call("ride_read", **query)
            self.assertIsNone(read["formation"]["score"])
            self.assertEqual(read["formation"]["clips"], [])
            draft = c.call("ride_edit", **query, edits=[edit("formation", score=dict(clips=[arc()]))])
            self.assertTrue(draft["eligible"], draft["blocked"])
            self.assertEqual(draft["revision"], read["revision"])
            self.assertCountEqual(draft["affected"], ["mark", "mid_mark", "east_mark"])
            review = draft["review"]["formation"]
            self.assertEqual([s["active"] for s in review["samples"]], [[], ["arch"], ["arch"], ["arch"], []])
            self.assertEqual([a["tick"] for a in review["clips"][0]["assignments"]], [24, 108, 168])
            for point, target in zip(review["samples"][2]["positions"], arc()["keys"][1]["points"], strict=True):
                for x, y in zip(point, target, strict=True):
                    self.assertAlmostEqual(x, y)
            token = draft["proposal"]
            approval = dict(proposal=token, revision=read["revision"], approve=True)
            spec = dict(proposal=token, formation=dict(id="motif", budget=32), views=["front", "top"])
            with self.assertRaises(ValueError):
                c.call("ride_apply", **approval)
            with self.assertRaises(ValueError):
                c.call("ride_retest", **spec)
            preview = c.call("ride_preview", proposal=token, tick=108, include_document=True)
            self.assertTrue(preview["requires_approval"])
            self.assertEqual(preview["metrics"]["frame"]["commands"], 12)
            self.assertEqual(preview["ride_review"]["review"]["formation"], review)
            self.assertEqual(preview["document"]["emitters"], json.loads(initial)["emitters"])
            self.assertEqual(preview["document"]["components"][0]["formation"], review["score"])
            plan = c.call("ride_retest", **spec)
            self.assertTrue(plan["estimated"])
            self.assertNotIn("texts", plan)
            self.assertEqual(plan["formation"], review["score"])
            self.assertEqual(plan["renderer"], "vanilla")
            self.assertEqual(plan["views"], spec["views"])
            self.assertEqual(plan["schedule"], ["original", "candidate", "original"])
            self.assertEqual(plan["passes"], 6)
            self.assertEqual([(x["peak"], x["total"]) for x in plan["diagnostics"]], [(12, 948)] * 2)
            self.assertTrue({24, 108, 168}.issubset(plan["ticks"]))
            shader = c.call("ride_retest", **spec, renderer="complementary", include_inputs=True)
            self.assertEqual(shader["renderer"], "complementary")
            self.assertEqual(shader["ranked"], plan["ranked"])
            self.assertEqual([json.loads(t) for t in shader["texts"]], [json.loads(initial), preview["document"]])
            short = c.call("ride_retest", **dict(spec, formation=dict(id="motif", budget=2)))
            self.assertEqual(short["budget"], 2)
            self.assertEqual(short["ranked"], plan["ranked"][:2])
            self.assertEqual(len(short["ticks"]), 2)
            for result in (plan, short):
                self.assertEqual(result["ticks"], sorted({r["tick"] for r in result["ranked"]}))
                self.assertEqual(len(result["ticks"]), len(result["ranked"]))
                for row in result["ranked"]:
                    self.assertIn(row["view"], spec["views"])
                    self.assertTrue(1 <= row["from"] <= row["tick"] <= row["to"] < 320)
            for invalid in (dict(approve=False), dict(revision="old")):
                with self.assertRaises(ValueError):
                    c.call("ride_apply", **dict(approval, **invalid))
            self.assertEqual(path.read_bytes(), initial)
            saved = c.call("ride_apply", **approval)
            self.assertEqual(json.loads(path.read_bytes()), preview["document"])
            current = c.call("ride_read", **query, ensemble="motif")
            self.assertEqual(current["formation"], review)
            self.assertEqual(current["group_asset"]["ensemble"]["formation"], review["score"])
            c.call("ride_undo", undo=saved["undo"], revision=saved["revision"])
            self.assertEqual(path.read_bytes(), initial)

    def test_edit_an_existing_score_and_keep_the_parent_branch_intact(self):
        path = self.installed_score(arc())
        initial = path.read_bytes()
        tail = dict(arc(), id="tail", start=180, end=240, keys=[dict(tick=0, form="offset")])
        rise = dict(tick=21, form="line", offset=[0, 4, 0])
        with self.session() as c:
            a = c.call("ride_edit", id="timing", formation="motif", edits=[
                edit("group_clip", clip=tail),
                edit("group_clip", clip=dict(tail, end=230)),
                edit("formation_key", clip="tail", key=rise),
                edit("formation_key", clip="tail", key=dict(rise, offset=[0, 5, 0])),
            ], ticks=[201])
            result = a["review"]["formation"]
            self.assertEqual([clip["end"] for clip in result["clips"]], [168, 230])
            self.assertEqual([k["tick"] for k in result["clips"][1]["assignments"]], [180, 201])
            self.assertEqual(result["samples"][0]["positions"][1], [0, 5, 0])
            b = c.call("ride_edit", proposal=a["proposal"], formation="motif", edits=[
                edit("remove_formation_key", clip="tail", tick=21),
                edit("remove_group_clip", clip="arch"),
            ])
            tail_only, = b["review"]["formation"]["clips"]
            self.assertEqual(tail_only["id"], "tail")
            self.assertEqual(len(tail_only["assignments"]), 1)
            for action in (edit("remove_group_clip", clip="tail"), edit("clear_formation")):
                d = c.call("ride_edit", proposal=b["proposal"], edits=[action], formation="motif")
                self.assertEqual(d["review"]["formation"]["clips"], [])
                self.assertIsNone(d["review"]["formation"]["score"])
            parent = c.call("ride_read", proposal=a["proposal"], ticks=[201], formation="motif")
            self.assertEqual(parent["formation"], result)
            self.assertEqual(path.read_bytes(), initial)
            # The approved branch contains only the later clip.
            c.call("ride_preview", proposal=b["proposal"], tick=201)
            saved = c.call("ride_apply", proposal=b["proposal"], revision=b["revision"], approve=True)
            self.assertEqual(c.call("ride_read", id="timing", formation="motif")["formation"],
                             b["review"]["formation"])
            c.call("ride_undo", undo=saved["undo"], revision=saved["revision"])
            self.assertEqual(path.read_bytes(), initial)

    def test_assignment_only_keeps_a_strict_improvement(self):
        # Fixed left/right assignments cross exactly at tick 108. A shorter
        # correspondence keeps all three lights in their original slots.
        crossing = dict(arc(), pins={"mid": 1}, end=192, keys=[
            dict(tick=0, form="offset"),
            dict(tick=168, form="custom", points=[[2, 2.85, 0.8], [0, 2.85, 0.4], [-2, 2.85, 0]])])
        path = self.installed_score(crossing)
        initial = path.read_bytes()
        options = dict(id="motif", clip="arch", settings=dict(mode="space", gap=0.8))
        with self.session() as c:
            trial = c.call("ride_optimize", id="timing", formation=options, ticks=[108])
            report = trial["visual"]
            self.assertEqual(report["method"], "formation_assignment")
            self.assertTrue(report["changed"])
            self.assertTrue(trial["eligible"], trial["blocked"])
            self.assertEqual(report["settings"]["preference"], "balanced")
            self.assertLess(report["after"]["score"], report["before"]["score"])
            self.assertLess(report["after"]["space_mean"], report["before"]["space_mean"])
            for metric in ("total", "peak", "upper"):
                self.assertEqual(report["before"][metric], report["after"][metric])
            self.assertEqual([f["tick"] for f in report["after"]["frames"]], [108])
            candidate = c.call("ride_preview", proposal=trial["proposal"], include_document=True)["document"]
            expected = json.loads(initial)
            expected["components"][0]["formation"]["clips"][0]["matching"] = report["matching"]
            self.assertEqual(candidate, expected)
            keep = c.call("ride_optimize", proposal=trial["proposal"], formation=options)
            self.assertFalse(keep["visual"]["changed"])
            self.assertIsNone(keep["proposal"])
            self.assertEqual(keep["blocked"], ["keep_original"])
            self.assertEqual(path.read_bytes(), initial)

    def test_invalid_group_camera_or_budget_and_changed_source(self):
        path = self.installed_score(arc())
        initial = path.read_bytes()
        with self.session() as c:
            for bad in (edit("group_clip", clip=dict(arc(), id="conflict")),
                        edit("group_clip", clip=dict(arc(), pins={"mid": 1, "east": 1})),
                        edit("group_clip", clip=dict(arc(), members=["missing"])),
                        edit("remove_formation_key", clip="arch", tick=0),
                        edit("formation_key", clip="arch", key=dict(tick=145, form="line"))):
                with self.subTest(edit=bad["op"]), self.assertRaises(ValueError):
                    c.call("ride_edit", id="timing", edits=[bad])
            q = dict(id="motif")
            for bad in (dict(views=["front", "front"]), dict(views=[]), dict(views=["diagonal"]),
                        dict(formation=dict(q, budget=0)), dict(formation=dict(q, budget=33)),
                        dict(formation=dict(q, clip="arch")), dict(encounter=q)):
                with self.subTest(retest=bad), self.assertRaises(ValueError):
                    c.call("ride_retest", id="timing", **({"formation": q} | bad))
            with self.assertRaises(ValueError):
                c.call("ride_optimize", id="timing", formation=q, encounter=q)
            for bad in (dict(q, budget=1), dict(q, clip="missing"), dict(q, settings=dict(locked=["mid"]))):
                with self.assertRaises(ValueError):
                    c.call("ride_optimize", id="timing", formation=bad)
            change = [edit("clear_formation")]
            limited = c.call("ride_edit", id="timing", limits=dict(peak=1), edits=change)
            self.assertIn("peak", limited["blocked"])
            c.call("ride_preview", proposal=limited["proposal"])
            with self.assertRaises(ValueError):
                c.call("ride_retest", proposal=limited["proposal"], formation=q)
            draft = c.call("ride_edit", id="timing", edits=change)
            token = draft["proposal"]
            c.call("ride_preview", proposal=token)
            path.write_bytes(initial + b"\n")
            with self.assertRaises(ValueError):
                c.call("ride_retest", proposal=token, formation=q)
            with self.assertRaises(ValueError):
                c.call("ride_apply", proposal=token, approve=True, revision=draft["revision"])
            self.assertEqual(path.read_bytes(), initial + b"\n")

    def test_measured_overlap_takes_priority_but_a_wrong_camera_or_revision_cannot(self):
        from hashlib import sha256
        path = self.installed_score(arc())
        digest = sha256(path.read_bytes()).hexdigest()
        def window(shared):
            return dict(visible=100, ambiguous=shared, ratio=shared / 100)
        row = dict(id="timing", view="side", tick=107, mode="vanilla",
                   image="b"*64, blank="c"*64, margin=dict(left=30, right=200, top=36, bottom=40),
                   windows={"1": window(2), "3": window(6), "12": window(70)})
        method = dict(size=[1280,720], windows=[1,3,12], fov=77, radiusPx=6, rgbThreshold=32)
        ledger = dict(sourceSha256={"timing":digest}, minecraft="1.21.8", method=method,
                      component="motif", rows=[row])
        query=dict(id="timing", views=["side"], formation=dict(id="motif",budget=1))
        with self.session() as c:
            result = c.call("ride_retest", **query, measurements=ledger)
            self.assertEqual(result["ticks"],[107])
            self.assertEqual(result["ranked"][0]["reason"], "observed_tail")
            self.assertAlmostEqual(result["measured"]["rows"][0]["trail_gain"], 0.64)
            self.assertEqual(len(result["plan_sha256"]),64)
            for wrong in (dict(sourceSha256={"timing":"a"*64}), dict(targeted=[row]),
                          dict(method=dict(method, fov=71)), dict(rows=[dict(row, view="front")]),
                          dict(rows=[dict(row, mode="shader")]), dict(component="wrong"),
                          dict(rows=[dict(row,windows={"1":window(102)})])):
                with self.assertRaises(ValueError):
                    c.call("ride_retest", **query, measurements=dict(ledger,**wrong))

    def test_review_recorded_double_swallow_frames_when_available(self):
        path = ride.ROOT / "docs/playback-0920.json"
        if not path.exists():
            self.skipTest("Observer ledger to be supplied by the capture stage")
        data = json.loads(path.read_bytes())["framing"]
        source=self.fx.with_name("sy92_c.mcfx.json")
        source.write_bytes((ride.ROOT / "examples" / source.name).read_bytes())
        with self.session() as c:
            for mode, renderer, count in (("vanilla","vanilla",40),("shader","complementary",20)):
                plan = c.call("ride_retest", id="sy92_c", formation=dict(id="swift",budget=6),
                              renderer=renderer, measurements=data)
                measured=plan["measured"]
                self.assertEqual(measured["mode"],mode)
                self.assertEqual(len(measured["rows"]), count)
                self.assertEqual(measured["source_sha256"],data["sourceSha256"]["sy92_c"])
                self.assertLessEqual(len(plan["ticks"]),6)
                self.assertIn("measured_baseline", {x["source"] for x in plan["ranked"]})


class FormationSchema(unittest.TestCase):
    def test_group_choreography_and_particle_arrival_keep_distinct_schema_definitions(self):
        def unique(pairs):
            self.assertEqual(len(pairs),len(dict(pairs)), "duplicate key in effect schema")
            return dict(pairs)
        defs=json.loads((ride.ROOT / "schema/effect-v1.schema.json").read_bytes(),object_pairs_hook=unique)["$defs"]
        self.assertEqual(defs["component"]["properties"]["formation"]["$ref"], "#/$defs/groupFormation")
        self.assertIn("clips",defs["groupFormation"]["properties"])
        self.assertNotIn("clips",defs["formation"]["properties"])
        self.assertNotEqual(defs["groupFormationKey"],defs["formationKey"])
