"""Exercise the real MCP stdio process on throwaway copies of the authored works."""
from copy import deepcopy
import json
import unittest
import mcp_ride as ride

FOCUS = dict(event="splash", occurrence=2)


@unittest.skipUnless(ride.CLI.is_file(), "set MCFX_TEST_CLI to the compiled engine")
class RepeatedEvents(unittest.TestCase):
    session = ride.Ride.session

    def setUp(self):
        ride.Ride.setUp(self)
        self.fx.unlink()
        for name in ("win84_c", "fly83_c"):
            self.fx = self.fx.with_name(name + ".mcfx.json")
            self.fx.write_bytes((ride.ROOT / "examples" / self.fx.name).read_bytes())
        self.fx = self.fx.with_name("win84_c.mcfx.json")
        self.original = self.fx.read_bytes()

    def test_only_second_splash_is_recolored_and_recaptured(self):
        with self.session() as c:
            r = c.call("ride_read", id="win84_c", ticks=[123, 183, 225])
            self.assertEqual([i["key"] for i in r["instances"]], ["k123", "k183", "k225"])
            self.assertEqual(r["unmatched"], [])
            self.assertEqual(len(r["sockets"][0]["points"]), 3)
            splash = next(row for row in r["responses"] if row["id"] == "splash")
            edit = deepcopy(next(x for x in splash["repeat"]["edits"] if x["key"] == "k183"))
            self.assertEqual(edit["transform"]["scale"], 1.12)
            self.assertTrue(edit["locked"])
            edit["transform"]["tint"] = [0.8, 0.9, 1.0]
            expected = [dict(x, tint=edit["transform"]["tint"]) if x["key"] == edit["key"] else x
                        for x in r["instances"]]
            q = c.call("ride_edit", id=r["id"], revision=r["revision"],
                       edits=[dict(op="instance", id="splash", edit=edit)])
            self.assertTrue(q["eligible"], q["blocked"])
            rows = q["review"]["instances"]
            self.assertEqual(rows, expected)
            self.assertNotEqual(rows[1]["tint"], r["instances"][1]["tint"])
            token = q["proposal"]
            with self.assertRaisesRegex(ValueError, "preview"):
                c.call("ride_retest", proposal=token, focus=FOCUS)
            c.call("ride_preview", proposal=token)
            for renderer in ("vanilla", "complementary"):
                p = c.call("ride_retest", proposal=token, focus=FOCUS, renderer=renderer,
                           views=["side", "top"])
                self.assertEqual(p["ticks"], [177, 183, 186, 192, 201, 213])
                self.assertEqual([w["key"] for w in p["windows"]], ["k183"] * 2)
                self.assertEqual(p["packets"][0], p["packets"][1])
                self.assertEqual(p["passes"], 6)
                self.assertNotIn("texts", p)
                for hits in p["target_ordinals"]:
                    self.assertEqual(sum(map(len, hits)), 196)
                    self.assertTrue(hits[183] and not hits[123] and not hits[225])
            self.assertEqual(self.fx.read_bytes(), self.original)
            s = c.call("ride_apply", proposal=token, revision=r["revision"], approve=True)
            self.assertNotEqual(self.fx.read_bytes(), self.original)
            self.assertEqual(c.call("ride_read", id=r["id"])["instances"], expected)
            c.call("ride_undo", undo=s["undo"], revision=s["revision"])
            self.assertEqual(self.fx.read_bytes(), self.original)

    def test_observer_omits_zero_without_losing_later_phases(self):
        with self.session(False) as c:
            focus = dict(FOCUS, offsets=[-183, -1, 0, 1])
            plan = c.call("ride_retest", id="win84_c", focus=focus)
            self.assertEqual(plan["ticks"], [182, 183, 184])
            for win in plan["windows"]:
                self.assertEqual(win["omitted"], [-183])
                self.assertEqual(win["offsets"], [-1, 0, 1])

    def test_deleted_contact_cannot_be_substituted_by_ordinal(self):
        with self.session(False) as c:
            r = c.call("ride_read", id="win84_c")
            key = next(k for k in r["rides"][0]["keys"] if k["tick"] == 123)
            key["value"][1] = 3.0
            q = c.call("ride_edit", id=r["id"], revision=r["revision"],
                       edits=[dict(op="key", track="flight", key=key)])
            self.assertTrue(q["eligible"])
            c.call("ride_preview", proposal=q["proposal"])
            with self.assertRaisesRegex(ValueError, "contact key"):
                c.call("ride_retest", proposal=q["proposal"], focus=FOCUS)

    def test_read_only_optimizer_and_observer_plan(self):
        with self.session(False) as c:
            self.assertNotIn("ride_apply", c.tools)
            name = "fly83_c"
            r = c.call("ride_read", id=name)
            f = dict(event=r["responses"][0]["id"], occurrence=1)
            q = c.call("ride_optimize", id=name, focus=f)
            self.assertTrue(q["eligible"] and q["proposal"])
            self.assertEqual(q["visual"]["chosen"], "spread")
            c.call("ride_preview", proposal=q["proposal"])
            p = c.call("ride_retest", proposal=q["proposal"], focus=f, include_inputs=True)
            self.assertEqual(json.loads(p["texts"][0])["id"], name)
            self.assertNotEqual(*p["input_sha256"])
            self.assertEqual(p["passes"], 12)
            self.assertEqual(sum(p["packets"][0]), 9138)
            self.assertEqual(sum(map(len, p["target_ordinals"][1])), 490)
            for args in (dict(views=["front", "front"]), dict(focus=dict(occurrence=0)),
                         dict(focus=dict(event="bogus")), dict(renderer="unknown")):
                with self.assertRaises(ValueError):
                    c.call("ride_retest", id=name, **args)


if __name__ == "__main__":
    unittest.main()
