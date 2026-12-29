"""Observer joins intervals in the client clock. Legacy receipts stay reproducible."""
from copy import deepcopy
import unittest

import clocktrace
import pulse
import pulse_baseline as aa


class PulseTests(unittest.TestCase):
    def test_late_tag_and_strict_intersection(self):
        data = dict(plan=dict(mode="live"),
                    fences=[dict(tick=i, elapsedMs=ms) for i, ms in enumerate([150, 355, 355.1, 355.3, 355.5])],
                    frames=[dict(tick=0, intervalMs=145, elapsedMs=150),
                            dict(tick=4, intervalMs=187, elapsedMs=362),
                            dict(tick=4, intervalMs=50, elapsedMs=405)])
        actual = clocktrace.analyze(data, 8)["stalls"][0]
        self.assertEqual((actual["longestFrameMs"], actual["frames"]), (187, 1))
        self.assertEqual(clocktrace.replay(data, 8)["stalls"][0]["longestFrameMs"], 145)
        self.assertEqual(clocktrace.replay(dict(data, frameJoin=2), 8)["stalls"][0], actual)

    def test_transitive_window_keeps_all_edges(self):
        def event(tick, a, b):
            return dict(tick=tick, kind="receive", startMs=a, endMs=b, intervals=dict(elapsedMs=b-a),
                        queueDeltaMs=75, serverGc=[], stage="客户端积压")
        f = dict(kind="frame", tick=4, tag=4, startMs=80, endMs=230,
                 ms=150, swapMs=140, clientPauses=[], index=3)
        rows = list(pulse.windows([event(1,0,120), event(2,120,250), f, event(3,250,380)]))
        self.assertEqual([len(w["events"]) for w in rows], [3, 1])
        self.assertEqual(rows[0]["overlapMs"], 150)
        self.assertEqual([p["ms"] for p in rows[0]["links"]], [40, 110])

    def test_recovery_and_independent_clocks(self):
        fs = [dict(tick=i, packets=0, elapsedMs=elapsed, completeMs=i*50+5000, queueMs=q)
              for i,(elapsed,q) in enumerate([(0,0), (160,110), (161,65), (162,12)])]
        data = dict(fences=fs, serverProbe=dict(gc=[dict(endMs=40, ms=20), dict(endMs=5020, ms=2)]))
        e = pulse.receive_event(data, dict(tick=1), {})
        self.assertEqual((e["recoveryTick"], e["recoveryMs"], e["queueDeltaMs"]), (3, 2, 110))
        self.assertEqual([p["ms"] for p in e["serverGc"]], [2])

    def test_matched_grid_and_weighted_tails(self):
        rows = dict(rush=dict(side={1:(1,10,3), 2:(2,2,8)}),
                    echo=dict(side={1:(5,20,4), 3:(1,2,9)}))
        stats = aa.summarize(rows, [1,2,3])
        self.assertEqual((stats["ticks"], stats["excluded"], stats["mean"]), ([1],[2,3],.2))
        self.assertEqual(stats["spread"], .15)
        self.assertIsNone(aa.summarize(rows, [2,3]))

    def test_copied_round_and_changed_camera_cannot_expand_baseline(self):
        frames, captures, blanks = [], {}, {}
        for g in ("rush", "echo"):
            frames.append(dict(group=g, id="a", view="v", tick=2, slot="A", counts=dict(tailMissing=1,tailSites=2),
                               arcs=dict(tail_high=dict(longestPx=10))))
            captures[g,"a","v"] = dict(slot="A", ticks=[1,2], first=1, blank="x", condition=1, sha="p", run=g)
            blanks[f"{g}/a/v"] = "x"
        pixels = dict(method=dict(blank=dict(tick=1,sha256=blanks), slow=[2],fast=[]), frames=frames)
        self.assertEqual(len(aa.baseline(pixels,captures)[0]), 2)
        for k, v in (("run","rush"),("sha","q")):
            changed = deepcopy(captures)
            changed["echo","a","v"][k] = v
            with self.assertRaises(ValueError):
                aa.baseline(pixels,changed)
        captures["echo","a","v"]["condition"] = 2
        self.assertFalse(aa.baseline(pixels,captures)[0])


if __name__ == "__main__":
    unittest.main()
