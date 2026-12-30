"""Clock joins, missing coverage and probe gating without Windows or a game."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import sampling
import transport_report as t


def take(stage=4, offset=0):
    fences = []
    for i in range(8):
        f = {k: j + i*50 + (110 if j >= stage and i >= 4 else 0) + (offset if j < 4 else 0)
             for j, k in enumerate(t.CLOCKS)}
        f.update(tick=i, requested=2, packets=2, queueMs=f["elapsedMs"]-f["networkMs"], gcMs=0)
        fences.append(f)
    return dict(plan=dict(id="1234567812345678", mode="live", length=8, shots=[]),
                frames=[dict(tick=r["tick"], elapsedMs=r["elapsedMs"]+1, intervalMs=8, watchdogMs=5)
                        for r in fences], fences=fences,
                transport=dict(version=1, changed=False, dropped=0, periodMs=25, endMs=470,
                               pulses=[[i*1000, i*3, 2] for i in range(0, 471, 25)], power=[[-5, 1]]))


class Transport(unittest.TestCase):
    def test_no_bytes_imputed_across_missing_markers(self):
        data = take()
        self.assertIsNone(t.diagnose(data)["delivery"])
        for f in data["fences"]:
            f.update(particleMs=0.5, delivery=dict(bytes=116, handlers=2, spawnMs=0.125))
        metrics = t.diagnose(data)["delivery"]
        self.assertEqual((928,116,4,1),tuple(metrics[k] for k in ("bytes","peakBytes","serverMs","clientMs")))
        del data["fences"][1]["delivery"]["bytes"]
        metrics = t.diagnose(data)["delivery"]
        self.assertIsNone(metrics["bytes"])
        self.assertEqual(metrics["missingTicks"],1)
        data["fences"][2]["delivery"]["handlers"]=1
        with self.assertRaises(ValueError):
            t.diagnose(data)

    def test_six_stages_never_compare_server_epoch_with_client(self):
        for stage, text in enumerate(t.STAGES):
            with self.subTest(stage=stage):
                r = t.diagnose(take(stage, 86400_000))
                self.assertEqual(1, r["stalls"])
                event, = r["incidents"]
                self.assertEqual(text, event["stage"])
                self.assertEqual(4, event["tick"])
                self.assertEqual(160, event["handleMs"])
                self.assertEqual(list(range(1,8)), [w["tick"] for w in event["window"]])
                self.assertEqual(r, t.diagnose(take(stage)))

    def test_long_frame_and_late_callback_share_one_tick(self):
        d = take()
        d["frames"][4].update(intervalMs=77)
        d["diagnostics"] = dict(host=[[274, 75], [701, 84]])
        d["transport"]["pulses"] = [row for row in d["transport"]["pulses"] if not 175000 <= row[0] <= 250000]
        event, = t.diagnose(d)["incidents"]
        self.assertEqual((True, 1, 77, 125, 75, 2), tuple(event[k] for k in
                         ("stall","longFrames","frameMs","loopMs","hostMs","nettyTasks")))
        self.assertEqual(event["power"], "ac")
        self.assertTrue(event["loopCovered"])

    def test_render_only_and_power_transition(self):
        d = take(6)
        d["frames"][3]["intervalMs"] = 55
        d["transport"]["power"].append([100, 0])
        r = t.diagnose(d)
        self.assertEqual((r["stalls"],r["longFrames"],r["power"]), (0,1,"mixed"))
        self.assertEqual(r["incidents"][0]["stage"], "客户端呈现")

    def test_delayed_delivery_and_render_catchup_are_distinct(self):
        d = take()
        for f in d["fences"][4:]:
            f.update(networkMs=314+f["tick"]*.1, elapsedMs=315+f["tick"]*.1)
        d["frames"] = d["frames"][:4] + [dict(tick=7, elapsedMs=319, intervalMs=8)]
        r = t.diagnose(d)
        self.assertEqual(r["maxPendingMarkers"],4)
        self.assertEqual(r["maxTicksPerFrame"],4)
        self.assertEqual(r["incidents"][0]["ticksInFrame"],4)
        self.assertEqual(r["incidents"][0]["pendingMarkers"],1)

    def test_partial_or_missing_data_never_implies_zero(self):
        d = take()
        del d["transport"]
        d["fences"][3].update(networkMs=-1, queueMs=-1)
        r = t.diagnose(d)
        self.assertFalse(r["probe"])
        self.assertEqual(r["power"], "unknown")
        self.assertIsNone(r["maxLoopMs"])
        self.assertIsNone(r["maxCallbackMs"])
        self.assertIsNone(r["maxPendingMarkers"])
        self.assertEqual(r["incidents"][0]["stage"], "证据不足")
        d = take()
        d["transport"]["changed"] = True
        d["serverProbe"] = dict(dropped=1)
        self.assertEqual(t.diagnose(d)["incidents"][0]["stage"], "证据不足")
        self.assertIsNone(t.diagnose(d)["maxLoopMs"])

    def test_missing_cpu_and_last_pulse(self):
        d = take()
        d["transport"]["pulses"] = [[t0,-1,-1] for t0,c,p in d["transport"]["pulses"][:10]]
        r = t.diagnose(d)
        e, = r["incidents"]
        self.assertIsNone(e["loopCpuMs"])
        self.assertIsNone(e["nettyTasks"])
        self.assertFalse(e["loopCovered"])

    def test_tick_order_queue_and_coverage_guards(self):
        for key, value in (("networkMs",0), ("queueMs",5), ("completeMs",25), ("serverMs",float("nan")),
                           ("tick",9), ("commands",0)):
            d = take()
            d["fences"][3][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                t.diagnose(d)
        d = take()
        d["transport"]["pulses"][3][0] = 0
        with self.assertRaises(ValueError):
            t.diagnose(d)

    def test_varying_origins_and_escape(self):
        with TemporaryDirectory() as folder:
            folder = Path(folder)
            path = folder / "wsl/live-2/raw.json"
            path.parent.mkdir(parents=True)
            d = take()
            d.update(transportHost="windows", effect="<script>", view="side")
            path.write_text(json.dumps(d))
            with self.assertRaisesRegex(ValueError,"环境"):
                t.report([path])
            d["transportHost"]="wsl"
            path.write_text(json.dumps(d))
            with self.assertRaisesRegex(ValueError,"重复"):
                t.report([path,path])
            t.main([str(folder/"report"), str(path)])
            report = json.loads((folder/"report/transport.json").read_text())
            self.assertEqual(report["summary"]["runs"],1)
            self.assertEqual(report["runs"][0]["source"],"wsl")
            self.assertEqual(report["runs"][0]["trial"],2)
            html = (folder/"report/index.html").read_text()
            self.assertIn("&lt;script&gt;", html)
            self.assertNotIn("<script>", html)

    def test_resume_must_keep_probe_setting(self):
        for original in (True, False):
            plan = dict(runs=1, transport=int(original))
            args = SimpleNamespace(resume=Path("here"), action="profile")
            with (patch("sampling.checkpoint.local_root", return_value=args.resume),
                  patch("sampling.checkpoint.load", return_value=({}, plan, [])),
                  patch("sampling.checkpoint.Progress", return_value=SimpleNamespace(reused=1,todo=["A"])),
                  patch.dict("os.environ", MCFX_TRANSPORT=str(int(not original)), MCFX_SHADER=""),
                  self.assertRaisesRegex(ValueError, "MCFX_TRANSPORT")):
                sampling.run(args)


if __name__ == "__main__":
    unittest.main()
