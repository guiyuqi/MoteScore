"""Layer-level observations, uncertainty gates and follow-ups, with no lab access."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import numpy as np

from test_observer_event import ROOT, client, event, fixture, sample_plan
from test_observer_sequence import sequence
import observer_layers as layers
from observer_receipts import CAMERAS


def impact(layer="water", occluded=False, weak=False, isolate=False, clock=0, switched=False):
    empty = np.zeros((720,1280,3), np.uint8)
    bright = empty.copy()
    bright[358:362,638:642] = 255
    cam = dict(zip(("x","y","z","yaw","pitch"),CAMERAS[0]))
    win = dict(key="k183", event="water", target=layer, contact=183, start=183, occurrence=2)
    # Project exactly to the optical axis.
    from math import tan, radians
    coords = [(0, 57 + cam["y"] + 1.62 - tan(radians(cam["pitch"]))*8, 0)]
    points = {183:coords}
    clocks = [(points if occluded else {},points)] * 2
    pics = [bright,empty] if weak else [empty,bright]
    if not isolate:
        pics.append(bright if switched else pics[0])
    return layers.measure([win,win], clocks, cam, "front", clock, pics, [empty,empty] if isolate else None)


class Layers(unittest.TestCase):
    def test_single_bad_local_gap_blocks_both_and_isolation_never_promotes(self):
        gain = impact()
        self.assertEqual(gain["scores"]["gap"]["state"], "gain")
        self.assertEqual(gain["samples"][1]["missing"], 0)
        good = layers.breakdown([gain])
        self.assertFalse(layers.paired({"vanilla":good, "complementary":good})["blocked"])
        loss = impact("spray", weak=True)
        bad = layers.breakdown([gain,loss])
        self.assertIn("regression",layers.reasons(bad))
        self.assertEqual(bad["groups"]["layer"]["spray"]["gap"]["loss"],1)
        with self.assertRaisesRegex(ValueError,"错位"):
            layers.paired({"vanilla":good,"complementary":bad})
        self.assertIn("isolation_only",layers.reasons(layers.breakdown([impact(isolate=True)])))
        self.assertFalse(impact(isolate=True)["scores"])

    def test_occluded_controls_and_random_variation(self):
        hidden = impact(occluded=True)
        self.assertEqual(hidden["pixels"],0)
        self.assertIsNone(hidden["samples"][0]["gap"])
        self.assertIn("occluded",hidden["uncertainty"])
        self.assertFalse(hidden["scores"])
        unstable = impact(switched=True)
        self.assertEqual(unstable["scores"]["gap"]["state"],"noise")
        self.assertEqual(unstable["scores"]["gap"]["spread"],1.)
        self.assertEqual(impact(clock=-1)["phase"],"control")
        focus = layers.choose({"vanilla":layers.breakdown([unstable,hidden])})
        self.assertEqual(focus["offsets"],[-1,0,1])
        self.assertEqual(focus["reason"],"uncertain")

    def test_new_receipts_keep_old_fields_and_bind_measured_masks(self):
        p = sample_plan()
        grouped = sequence(p)
        with TemporaryDirectory() as tmp:
            paths,archive = fixture(Path(tmp),p)
            delayed = event.evaluate(grouped,paths,archive,with_layers=True)
            self.assertTrue(delayed["frames"][0]["control"])
            self.assertTrue(delayed["layers"]["frames"][0]["control"])
            for version in grouped["windows"]:
                version[0]["start"] = version[0]["contact"]
            grouped["plan_sha256"] = event.fingerprint(grouped)
            bare = event.evaluate(grouped,paths,archive)
            new = event.evaluate(grouped,paths,archive,with_layers=True)
        measured = new.pop("layers")
        self.assertEqual(new,bare)
        self.assertEqual(len(measured["frames"]),6)
        self.assertGreater(measured["summary"]["uncertain"],0)
        self.assertEqual(measured["frames"][0]["key"],"ring1")
        self.assertEqual(measured["frames"][3]["key"],"ring2")

    def test_targeted_replay_requires_same_token_and_contact(self):
        row = impact(occluded=True)
        reports = {m:dict(layers=layers.breakdown([row])) for m in ("vanilla","complementary")}
        proxy = client(ROOT,False)
        args = dict(proposal="ride-test", renderer="vanilla",jobs=["a"*24,"b"*24])
        result = dict(input_sha256=["x","y"],revision="x",blocked=["vanilla:regression"],renderers=reports)
        candidate = dict(input_sha256=["x","y"],revision="x",plan_sha256="p",
                         windows=[dict(key="k183",contact=183,occurrence=2,offsets=[-1,0,1],event="water",target="water")]*2)
        with patch.object(proxy,"local",return_value=result),patch.object(proxy,"call",return_value=candidate):
            follow, params = layers.retest(proxy,args)
            self.assertEqual(params["focus"]["offsets"],[-1,0,1])
            self.assertEqual(follow["plan_sha256"],"p")
            self.assertEqual(layers.retest(proxy,dict(args,key="missing"))[1],None)
            for key,v in [("input_sha256",["x","z"]),("revision","new"),
                          ("windows",[dict(candidate["windows"][0],key="k255")]*2)]:
                with patch.object(proxy,"call",return_value=dict(candidate,**{key:v})),self.assertRaises(ValueError):
                    layers.retest(proxy,args)
            result["blocked"].append("vanilla:source_changed")
            with self.assertRaises(ValueError):
                layers.retest(proxy,args)
        self.assertIn("observer_layer_retest",proxy.extra)
        self.assertNotIn("observer_enqueue",proxy.extra)

    def test_gallery_binds_every_exposure_and_inline_analysis(self):
        from examples import layers851 as lab
        from observer_receipts import digest
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            ledger = dict(format="mcfx-observer-layers-v1", ticks=lab.SHOTS, views=list(lab.VIEWS),
                          passes=39, modes={})
            for mode in ["vanilla","shader"]:
                groups = {}
                ledger["modes"][mode] = dict(archives=groups)
                for group in ["full","water","spray"]:
                    files = {}
                    groups[group] = dict(images=files)
                    for view in lab.VIEWS if group == "full" else ["detail"]:
                        for t in lab.SHOTS:
                            for slot in "ABC":
                                name = f"{mode}-{group}-{view}-{t}-{slot}.png"
                                (folder/name).write_bytes(name.encode())
                                files[name] = digest(name.encode())
            lab.publish(ledger,folder)
            self.assertTrue(lab.validate_gallery(folder,ledger))
            with self.assertRaisesRegex(ValueError, "索引"):
                lab.validate_gallery(folder,dict(ledger,blocked=[]))
            (folder/name).write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "原始帧"):
                lab.validate_gallery(folder,ledger)
            del files[name]
            with self.assertRaisesRegex(ValueError, "时刻"):
                lab.validate_gallery(folder,ledger)

    def test_isolation_tracks_command_identity_and_rejects_resampling(self):
        doc = dict(emitters=[dict(id=k) for k in ("scene","pin","works","third")])
        split = json.loads(layers.isolated_source(json.dumps(doc),"works",["pin"]))
        self.assertEqual([r.get("enabled", True) for r in split["emitters"]],[False,True,True,False])
        with self.assertRaises(ValueError):
            layers.isolated_source(json.dumps(doc),"works",["works"])
        args = [["a","b","b","d"]], [["a","b","d"]], [["a","d"]], [[[2]]]
        layers.check_isolation(*args)
        with self.assertRaises(ValueError):
            layers.check_isolation([["x","y","x"]], [["y","x"]], [["y"]], [[[0]]])
        # A greedy scan may spend the first x as a retained point. This row
        # needs to preserve it as a duplicate and consume the *last* x.
        layers.check_isolation([["x","x","y","x"]], [["x","y","x"]], [["x"]], [[[1,2]]])
        for observed in [["b","a","d"],["a","b","b","d"],["a","c","d"]]:
            with self.assertRaises(ValueError):
                layers.check_isolation(args[0],[observed],args[2],args[3])


if __name__ == "__main__":
    unittest.main()
