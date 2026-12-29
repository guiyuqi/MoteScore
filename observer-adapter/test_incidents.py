import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import incidents


def example():
    return dict(fences=[dict(tick=i, elapsedMs=i*50+(80 if i>=64 else 0), networkMs=50*i,
                             gcMs=10, unrelated="not archived") for i in range(200)],
                samples=[dict(tick=i, alive=30) for i in range(200)],
                frames=[dict(tick=t, intervalMs=ms) for t, ms in [(1, 50), (65, 53), (182, 81)]],
                diagnostics=dict(host=[[3500, 12], [6500, 10]], load=[dict(elapsedMs=3456, heapBytes=2)]))


class Incidents(unittest.TestCase):
    def test_disjoint_windows_and_host_samples(self):
        data = incidents.extract(example())
        self.assertEqual(data["ranges"], [[24, 106], [142, 200]])
        self.assertEqual([e["tick"] for e in data["events"]], [64, 65, 182])
        self.assertEqual(data["events"][0]["intervals"], {"elapsedMs":130, "networkMs":50})
        self.assertEqual(data["host"], [[3500, 12]])
        self.assertEqual(len(data["samples"]), 140)
        self.assertNotIn("unrelated", json.dumps(data))

    def test_local_replay_has_no_receive_clock(self):
        events = incidents.extract(example(), "local")["events"]
        self.assertEqual([r["kind"] for r in events], ["frame", "frame"])

    def test_boundaries_and_bad_clock(self):
        d = dict(fences=[dict(tick=0, elapsedMs=0), dict(tick=1, elapsedMs=100)],
                 frames=[dict(tick=0, intervalMs=50)])
        self.assertIsNone(incidents.extract(d))
        d["fences"][1]["elapsedMs"] = -1
        with self.assertRaises(ValueError):
            incidents.extract(d)

    def test_immutable_resume_and_tampering(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            job = root/"job"
            dest = root/"out"/"live-001"
            dest.mkdir(parents=True)
            job.mkdir()
            (dest/"raw.json").write_text(json.dumps(example()))
            for generation in ["first","first","next"]:
                row = dict(generation=generation, kind="memory")
                with incidents.collecting(job, row, root/"out"):
                    incidents.record(dest, example(), "reload", "sample")
                self.assertEqual(row["incidents"][0]["receive"], 1)
            rows = incidents.catalog(job)
            self.assertEqual(len(rows), 2)
            self.assertEqual(rows[0]["frames"], 2)
            (job/rows[0]["file"]).write_text("{}")
            with self.assertRaises(ValueError):
                incidents.catalog(job)

    def test_links_refused(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            (root/"incidents").symlink_to(root)
            with self.assertRaises(ValueError):
                incidents.catalog(root)
