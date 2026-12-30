"""Check the shipped summary everywhere, rejoin all four viewers with the local evidence."""
import json
from hashlib import sha256
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
STUDY = os.environ.get("MCFX_VANILLA_STUDY")
LEDGER = ROOT/"docs/playback-0781.json"


def read(path):
    return json.loads(path.read_bytes())


class Archive(unittest.TestCase):
    def test_counts_and_byte_stream_references(self):
        record = read(LEDGER)
        self.assertEqual((record["trials"], record["ticks"],record["rounds"]),(48,15360,2))
        self.assertEqual(len(record["builds"]),8)
        self.assertEqual(record["policy"],read(ROOT/"examples/profiles/viewers781.budget.json"))
        self.assertEqual(len(record["graphics"]),12)
        self.assertEqual(len(set(row["run"] for row in record["graphics"])),12)
        for field, total in record["graphicsAlerts"].items():
            self.assertEqual(total,sum(row[field] for row in record["graphics"]))
        for row in record["graphics"]:
            self.assertEqual(row["bytes"],row["packets"] * 58)
            self.assertEqual(row["missingTicks"],0)
            self.assertGreater(row["clientMs"],0)
            self.assertGreater(row["serverMs"],0)
        for name,variants in record["builds"].items():
            legacy = variants["linear"]
            self.assertEqual(legacy["source"],sha256((ROOT/"examples"/(name+".mcfx.json")).read_bytes()).hexdigest())
            self.assertEqual(variants["routed"]["source"],legacy["source"])
            self.assertEqual(variants["routed"]["commands"],legacy["commands"])
            self.assertLess(variants["routed"]["dispatch"]["checks_per_cycle"],legacy["dispatch"]["checks_per_cycle"])
        for key, observed in [("snow78",[9138,6086,3471,0]),("ear78",[2022,1428,929,0])]:
            for n in (1,4,8,16):
                trials = [t for t in record["matrix"] if t["name"]==key and t["instances"]==n]
                self.assertEqual([r["mode"] for r in trials],["linear","routed","split"])
                self.assertEqual([r["packets"] for r in trials],[[observed[0]*n]*4]*2+[[c*n for c in observed]])
                self.assertEqual(len({t["nearSha256"] for t in trials}),1)
                self.assertEqual(len({t["bytes"][0] for t in trials}),1)
                self.assertEqual(trials[2]["bytes"][3],0)
                self.assertTrue(all(len(t["ids"])==2 for t in trials))

    @unittest.skipUnless(STUDY,"需要 0.78.1 实机原始存档")
    def test_reconstruct_measurements(self):
        sys.path.insert(0,str(HERE))
        import audience_report as report
        src=Path(STUDY)
        ledger=read(LEDGER)
        for name,digest in ledger["sourceSha256"].items():
            self.assertEqual(report.sha(src/name),digest)
        self.assertEqual((src/"summary.json").read_bytes(),LEDGER.read_bytes())
        self.assertEqual(report.sha(src/"server-clock/mcfx-clock.tsv"),ledger["serverClockSha256"])
        self.assertEqual(report.sha(src/"matrix.zip"), ledger["archiveSha256"])
        with TemporaryDirectory() as tmp, ZipFile(src/"matrix.zip") as z:
            self.assertFalse(z.testzip())
            self.assertEqual(len(z.namelist()),len(set(z.namelist())))
            self.assertLess(sum(i.file_size for i in z.infolist()),128 << 20)
            z.extractall(tmp)
            doc=report.diagnose(Path(tmp),2)
            for key in doc:
                self.assertEqual(ledger[key],doc[key],key)
            for key in report.BASE:
                profile=src/key/"profile.zip"
                self.assertEqual(report.sha(profile), ledger["profiles"][key])
                rows=list(report.transport_report.receipts(profile))
                self.assertEqual(len(rows),6)
                for row in rows:
                    ref, = [r for r in ledger["graphics"] if r["run"]==row["runId"]]
                    for k,value in row["delivery"].items():
                        self.assertEqual(ref[k],value)
