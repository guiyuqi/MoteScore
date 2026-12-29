"""Verify both the checked-in receipts and the optional installed diagnostic archive."""
from hashlib import sha256
import json
import os
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
STUDY = os.environ.get("MCFX_ISOLATION_STUDY")
CONTROL = "953eec4dc57ff31ed4791cf86f513234b18d52176bc1445d68e33ce8cb50213c"


def counts(runs):
    return dict(runs=len(runs), network=sum(r["network"] for r in runs),
                gaps=sum(a["kind"] == "gap" for r in runs for a in r["alerts"]),
                longFrames=sum(a["kind"] == "frame" for r in runs for a in r["alerts"]),
                affected=sum(bool(r["alerts"]) for r in runs))


class Isolation771(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = json.loads((ROOT / "docs/playback-0771.json").read_bytes())

    def test_generation_order_clocks_and_exposure(self):
        d = self.data
        self.assertEqual((d["version"],d["protocol"],d["minecraft"],d["view"]),
                         ("0.77.1","isolation-1","1.21.8","side"))
        self.assertEqual((d["length"],d["tail"]), (400,80))
        self.assertEqual(d["sources"][1]["sha256"], CONTROL)
        self.assertEqual(d["sources"][0]["costs"]["particle_commands"],0)
        self.assertEqual(d["sources"][1]["costs"],dict(particle_commands=9138,peak_sites=45))
        g = d["groups"]
        expected = ["base","server","client","shader"]
        self.assertEqual([x["profile"] for x in g], expected+expected[::-1])
        self.assertEqual(len({x["referenceSha256"] for x in g}), 1)
        self.assertEqual(len({x["sealSha256"] for x in g}), 8)
        formal = [r for x in g for r in x["runs"]]
        warmup = [x["warmup"] for x in g]
        self.assertEqual(counts(formal),d["counts"])
        self.assertEqual(counts(warmup),d["warmup"])
        self.assertEqual((len(formal),d["counts"]["network"]), (80,64))
        self.assertEqual(len({r["rawSha256"] for r in formal+warmup}),88)
        for i,x in enumerate(g):
            self.assertEqual(x["index"],i)
            self.assertEqual(x["repetition"],i//4)
            self.assertEqual(x["renderer"], "complementary" if x["profile"] == "shader" else "vanilla")
            self.assertEqual(x["server"], "generational" if x["profile"] == "server" else "default")
            self.assertEqual(x["client"], "defer" if x["profile"] == "client" else "default")
            blocks = [["idle-record","idle"],["blank"],["receive"],["play"],["record","local"],
                      ["play"],["receive"],["blank"]]
            if i >= 4:
                blocks.reverse()
            self.assertEqual([r["mode"] for r in x["runs"]], [mode for b in blocks for mode in b])
            for r in x["runs"]+[x["warmup"]]:
                self.assertEqual(r["network"],r["mode"] not in ("local","idle"))
                self.assertEqual(r["network"],r["maxGap"] is not None)
                empty = r["mode"] in ("blank","idle-record","idle")
                self.assertEqual(r["packets"], 0 if empty else 9138)
                self.assertEqual(r["alive"]==0, empty or r["mode"]=="receive")
                self.assertTrue(0 < r["p99"] <= r["maxFrame"])
                for a in r["alerts"]:
                    self.assertGreaterEqual(a["ms"],d["thresholdsMs"][a["kind"]])
                    if a["kind"] == "gap":
                        self.assertTrue(r["network"])
        excluded = [r for x in d["excluded"] for r in x["verifiedRuns"]]
        self.assertTrue({r["rawSha256"] for r in excluded}.isdisjoint(
            r["rawSha256"] for r in formal+warmup))
        self.assertTrue(any(r["alerts"] for r in excluded))

    @unittest.skipUnless(STUDY,"set MCFX_ISOLATION_STUDY to verify local files")
    def test_report_retains_all_warnings(self):
        path = Path(STUDY)
        d = self.data
        for name in ["index.html","isolation.json"]:
            self.assertEqual(sha256((path/name).read_bytes()).hexdigest(),d["sourceSha256"][name])
        source = json.loads((path/"isolation.json").read_bytes())
        for key in ("sources","counts","warmup","excluded","matrix","resident"):
            self.assertEqual(d[key],source[key])
        for a,b in zip(d["groups"],source["groups"],strict=True):
            for k in ("warnings","preflight","referenceSha256","sealSha256","jfrSha256"):
                self.assertEqual(a[k],b[k])
            for r,full in zip([a["warmup"], *a["runs"]],[b["warmup"], *b["runs"]],strict=True):
                self.assertEqual(r,{k:full[k] for k in r})


if __name__ == "__main__":
    unittest.main()
