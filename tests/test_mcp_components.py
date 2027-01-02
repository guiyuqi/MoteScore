"""Exercise component proposals and dual-renderer reports in disposable projects."""
import json
import os
import unittest

import mcp_ride as ride


CAPTURE = dict(op="capture_component", id="flame", layers=["lamp"])
ARRAY = dict(op="arrange_component", id="flame", layout=dict(kind="line", count=3, step=[2, 0, 0]))
# Three 8-particle lamps and one wick on each of 12 ticks, plus the initial wave.
ALLOCATION = dict(peak=40, total=392)


def change(copy, **values):
    return dict(op="set_copy", id="flame", copy=copy, values=values)


@unittest.skipUnless(os.environ.get("MCFX_TEST_CLI"), "set MCFX_TEST_CLI to a current binary")
class ComponentProposals(unittest.TestCase):
    session = ride.Ride.session
    setUp = ride.Ride.setUp

    def example(self, key):
        target = self.fx.with_name(key + ".mcfx.json")
        target.write_bytes((ride.ROOT / "examples" / target.name).read_bytes())
        return target

    def test_expansion_requires_allocation_preview_and_exact_undo(self):
        edits = [CAPTURE, ARRAY]
        with self.session() as c:
            blocked = c.call("ride_edit", id="drifting", edits=edits)
            self.assertFalse(blocked["eligible"])
            self.assertIn("peak", blocked["blocked"])
            self.assertIn("total", blocked["blocked"])
            for b in (dict(peak=39, total=392), dict(peak=40, total=391)):
                limited = c.call("ride_edit", id="drifting", edits=edits, component_budget=b)
                self.assertFalse(limited["eligible"])
            trial = c.call("ride_edit", id="drifting", edits=edits, component_budget=ALLOCATION)
            self.assertTrue(trial["eligible"] and trial["requires_preview"])
            for key in ("near", "source"):
                counts = trial["metrics"][key]
                self.assertEqual((counts["peak_sites"], counts["peak_requested"]), (40, 40))
                self.assertEqual((counts["particle_commands"], counts["requested_particles"]), (392, 392))
            copies = trial["review"]["components"][0]["instances"]
            self.assertEqual([x["pivot"] for x in copies], [[2, 0, 0], [4, 0, 0]])
            request = dict(proposal=trial["proposal"])
            with self.assertRaises(ValueError):
                c.call("ride_edit", **request, edits=[change("extra", offset=[6, 0, 0])],
                       component_budget=dict(peak=48, total=488))
            saved = dict(request, approve=True, revision=trial["revision"])
            with self.assertRaises(ValueError):
                c.call("ride_apply", **saved)
            preview = c.call("ride_preview", **request, include_document=True)
            self.assertEqual(len(preview["document"]["emitters"]), 3)
            self.assertEqual(len(preview["document"]["components"][0]["instances"]), 2)
            self.assertEqual(self.fx.read_bytes(), self.original)
            receipt = c.call("ride_apply", **saved)
            self.assertNotEqual(self.fx.read_bytes(), self.original)
            c.call("ride_undo", undo=receipt["undo"], revision=receipt["revision"])
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_locked_copies_reject_changes_and_reallocation(self):
        with self.session(False) as c:
            locked = c.call("ride_edit", id="drifting", component_budget=ALLOCATION,
                            edits=[CAPTURE, change("fixed", locked=True, offset=[1, 0, 0])])
            key = dict(proposal=locked["proposal"])
            for edit in (change("fixed", tint=[1, 0, 0]),
                         change("fixed", locked=False, scale=2),
                         dict(op="remove_copy", id="flame", copy="fixed"),
                         dict(op="arrange_component", id="flame", layout=dict(kind="ring", count=1, radius=2))):
                with self.assertRaises(ValueError):
                    c.call("ride_edit", **key, edits=[edit])
            with self.assertRaises(ValueError):
                c.call("ride_optimize", **key, component=dict(id="flame", copy="fixed", ticks=[0]))
            unlocked = c.call("ride_edit", **key, edits=[change("fixed", locked=False)])
            self.assertFalse(unlocked["review"]["components"][0]["instances"][0]["instance"]["locked"])
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_source_snapshot_library_and_namespaced_install(self):
        with self.session(False) as c:
            proposal = c.call("ride_edit", id="drifting", component_budget=ALLOCATION, edits=[CAPTURE, ARRAY])
            source = c.call("ride_read", proposal=proposal["proposal"], component="flame")["component_asset"]
            self.assertEqual(source["format"], "mcfx-component-v1")
            self.assertEqual([e["id"] for e in source["emitters"]], ["lamp"])
            self.assertNotIn("components", source)
            library = self.root / "content/fx_components/flame.json"
            library.parent.mkdir(exist_ok=True)
            library.write_text(json.dumps(source), encoding="utf8")
            fetched = c.call("ride_read", id="drifting", library="flame")["library_asset"]
            self.assertEqual(fetched, source)
            install = dict(op="install_component", id="mini", asset=fetched)
            item = c.call("ride_edit", id="drifting", component_budget=ALLOCATION, edits=[install])
            self.assertTrue(item["eligible"])
            self.assertEqual(item["review"]["components"][0]["layers"], ["mini_lamp"])
            for bad in (dict(fetched, minecraft_version="26.3"), dict(fetched, components=[])):
                with self.assertRaises(ValueError):
                    c.call("ride_edit", id="drifting", edits=[dict(install, asset=bad)], component_budget=ALLOCATION)
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_generated_layer_and_stale_proposal(self):
        source = self.example("ink88")
        with self.session() as c:
            edits = [dict(op="set_copy", id="motif", copy="mid", values=dict(tint=[.4,.7,.8]))]
            trial = c.call("ride_edit", id="ink88", edits=edits)
            self.assertTrue(trial["eligible"])
            self.assertIn("mid_mark", trial["affected"])
            c.call("ride_preview", proposal=trial["proposal"])
            external = source.read_bytes() + b"\n"
            source.write_bytes(external)
            with self.assertRaises(ValueError):
                c.call("ride_apply", proposal=trial["proposal"], revision=trial["revision"], approve=True)
            self.assertEqual(source.read_bytes(), external)

    def test_spatial_fit_reduces_overlap_preserving_both_neighbours(self):
        source = self.example("ink88")
        doc = json.loads(source.read_bytes())
        copies = doc["components"][0]["instances"]
        copies[0]["offset"] = [0, 0, 0]
        source.write_text(json.dumps(doc), encoding="utf-8")
        initial = source.read_bytes()
        with self.session() as c:
            result = c.call("ride_optimize", id="ink88", component=dict(
                id="motif", copy="mid", ticks=[93, 135, 183], radius=2))
            fit = result["visual"]
            self.assertTrue(result["eligible"])
            self.assertEqual(fit["metric"], "overlap_xy_zy_xz")
            self.assertLess(sum(fit["after"]), sum(fit["before"]))
            for old, new in zip(fit["before"], fit["after"], strict=True):
                self.assertLessEqual(new, old)
            actual = c.call("ride_preview", proposal=result["proposal"], tick=93,
                            include_document=True)["document"]
            self.assertEqual(actual["emitters"], doc["emitters"])
            self.assertEqual(actual["components"][0]["instances"][1], copies[1])
            self.assertNotEqual(actual["components"][0]["instances"][0]["offset"], [0, 0, 0])
            self.assertEqual(source.read_bytes(), initial)
            saved = c.call("ride_apply", proposal=result["proposal"], revision=result["revision"], approve=True)
            self.assertEqual(json.loads(source.read_bytes()), actual)
            c.call("ride_undo", revision=saved["revision"], undo=saved["undo"])
            self.assertEqual(source.read_bytes(), initial)

    def test_fit_eastern_bell_without_writing_the_original(self):
        source = self.example("hl88_b")
        original = source.read_bytes()
        with self.session(False) as c:
            result = c.call("ride_optimize", id="hl88_b", component=dict(
                id="bells", copy="east", event="east_pulse", tick=231, max_shift=6))
            fit = result["visual"]
            self.assertEqual(fit["evidence"], "offline_estimate")
            self.assertEqual((fit["before"][0], fit["after"][0]), (6, 0))
            self.assertTrue(fit["requires_visual_retest"] and result["requires_preview"] and result["eligible"])
            pulse, = (i for i in result["review"]["instances"] if i["event"] == "east_pulse")
            self.assertEqual(pulse["contact"]["tick"], 231)
            self.assertEqual(source.read_bytes(), original)

    def test_paired_evidence_requires_the_measured_revision(self):
        source = self.example("chm87_c")
        ledger = json.loads((ride.ROOT / "docs/grading-0871.json").read_bytes())
        request = dict(id="chm87_c", fidelity=dict(priority="balanced", ledger=ledger))
        with self.session(False) as c:
            report = c.call("ride_read", **request)["fidelity"]
            self.assertEqual(report["evidence"], "supplied_ledger")
            self.assertEqual((len(report["history"]), len(report["attention"])), (9, 34))
            self.assertEqual(report["policy"]["status"], "blocked")
            self.assertTrue(all(0 < len(group) <= 12 for group in report["batches"]))
            source.write_bytes(source.read_bytes() + b"\n")
            with self.assertRaises(ValueError):
                c.call("ride_read", **request)


if __name__ == "__main__":
    unittest.main()
