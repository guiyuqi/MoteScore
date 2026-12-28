"""Keep the predeclared speed windows, rotated trials, and projection counts reproducible."""
import csv
import gzip
import hashlib
import json
import os
from pathlib import Path
import sys
import unittest
from zipfile import ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"examples"))
import swift_pixels as sp
import temporal_pixels as tp


class Counts(unittest.TestCase):
    def test_weight_by_sites_and_ignore_camera_cuts(self):
        def row(sites, gaps):
            return dict(tailSites=sites, tailMissing=gaps, tailDistanceSum=sites,
                        samples=sites, pixels=sites, misses=gaps,
                        crowded=0, distant=0, changes=0, changeSum=0)
        merged = sp.summary([row(6,1),row(2,2)])
        self.assertEqual(merged["gap"],3/8)
        self.assertEqual(merged["tailGap"],3/8)
        self.assertIsNone(merged["variation"])
        self.assertEqual(sp.coverage_roughness((161,.30),(182,.11))["changes"],0)
        self.assertEqual(sp.coverage_roughness((157,.30),(158,.11))["changeSum"],.19)
        self.assertEqual(sp.coverage_roughness(None,(158,.11))["changes"],0)
        self.assertEqual(len(sp.FAST),25)
        self.assertEqual(len(sp.SHOTS),27)
        self.assertTrue(set(sp.LEGACY).issubset(sp.SHOTS))
        self.assertNotIn(273,sp.FAST)

    def test_faint_pixels_and_causes_are_not_inferred_from_positions(self):
        # An unoccluded tail centre exactly on the disc boundary counts.
        sites=np.array([[200,200],[300,300]])
        pixels=np.array([[206,200],[307,300],[330,300]])
        counts=tp.counts(pixels,sites,sites)
        self.assertEqual(counts["misses"],1)
        self.assertEqual(counts["distant"],1)
        self.assertEqual(counts["crowded"],0)

    def test_no_silent_fallback_to_a_sparse_speed_window(self):
        self.assertEqual(sum(sp.coverage_roughness((a,0.),(b,.1))["changes"]
                             for a,b in zip(sp.FAST,sp.FAST[1:])),22)
        records=[dict(id=name,tick=t,counts=dict(tailSites=1,samples=1,changes=1,changeSum=.5))
                 for name in sp.FISH for t in sp.LEGACY]
        self.assertIsNone(sp.aggregation(records,sp.LEGACY)["swift_c"]["variation"])
        with self.assertRaisesRegex(ValueError,"速度峰"):
            sp.measure(Path("."),[],{}, {}, {"tail_high":[254,268,279],"tail_low":[254,184,156]})


@unittest.skipUnless(os.environ.get("MCFX_SWIFT_STUDY"), "需要 0.72 的 Observer 档案")
class Captures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.root=Path(os.environ["MCFX_SWIFT_STUDY"])
        cls.load=staticmethod(lambda name:json.loads((cls.root/name).read_bytes()))
        cls.groups=cls.load("art.json")+cls.load("repeats.json")
        cls.metrics=cls.load("cadence.json")
        cls.pixels=cls.metrics["pixels"]

    def test_bind_raw_images_to_every_shot_and_camera(self):
        for group in self.groups:
            with ZipFile(self.root/group["name"]/"profile.zip") as z:
                plan=json.loads(z.read("plan.json"))
                self.assertEqual(group["shots"],plan["shots"])
                for slot,item,pack in zip("ABC",group["ids"],plan["packs"]):
                    self.assertEqual(item["sha"],pack["sha256"])
                    for view,v in item["views"].items():
                        base=f"{slot}/{view}/exact"
                        raw=json.loads(z.read(base+"/raw.json"))
                        self.assertEqual(item["packets"],[f["packets"] for f in raw["fences"]])
                        self.assertEqual(v["alive"],[s["alive"] for s in raw["samples"]])
                        for tick in group["shots"]:
                            name=f"{tick:04}.png"
                            path=self.root/"gallery"/group["folder"]/item["id"]/view/name
                            self.assertEqual(path.read_bytes(),z.read(base+"/"+name))

    def test_duplicate_ids_keep_independent_incident_history(self):
        rows=self.load("diagnosis.json")
        self.assertEqual(len(rows),80)
        self.assertEqual(self.load("gaps.json")["runs"][:80],rows)
        self.assertEqual([r["group"] for r in rows[56:]],["guard"]*12+["reverse"]*12)
        with (self.root/"diagnosis.csv").open(encoding="utf-8-sig", newline="") as f:
            first,*data=csv.reader(f)
        self.assertEqual(first[:6],["采集组","测试","作品","机位","轮次","包数"])
        self.assertEqual([line[:6] for line in data],
                         [[str(r[k]) for k in ("group","test","id","view","trial","packets")] for r in rows])
        with (self.root/"playback.csv").open(encoding="utf-8-sig", newline="") as f:
            header,*combined=csv.reader(f)
        self.assertEqual(first, header)
        self.assertEqual(combined[:len(rows)], data)
        for line, run in zip(combined, self.load("gaps.json")["runs"], strict=True):
            self.assertEqual(len(header), len(line))
            self.assertEqual(int(line[-3]), len(run["clientFrames"]["incidents"]))
            self.assertEqual(line[-1], run["deployment"]["sourceSha256"])
        for key in sp.FISH:
            for view in ("front","side","top","detail"):
                self.assertEqual([r["group"] for r in rows[:56] if r["id"]==key and r["view"]==view],
                                 list(sp.ROUNDS))
        slots={key:set() for key in sp.FISH}
        for g in self.groups[2:]:
            self.assertEqual(g["shots"],sp.SHOTS)
            for i,r in enumerate(g["ids"]):
                slots[r["id"]].add(i)
                self.assertEqual((r["peak_sites"],r["particle_commands"]),(42,4546))
        self.assertTrue(all(s=={0,1,2} for s in slots.values()))

    def test_contour_follow_up_accounts_for_both_the_donors_and_the_turns(self):
        g=self.metrics["guard"]
        self.assertEqual(g["donorTicks"],[139,165,173,191,233,245])
        self.assertEqual(g["names"],["swift_a","swift_c","swift_d"])
        self.assertEqual(len(g["calibration"]),24)
        self.assertTrue(all(x["count"] and x["p90"]<=2 for x in g["calibration"].values()))
        parent=Path(__file__).resolve().parents[1]/"examples/swift_c.mcfx.json"
        source=json.loads(parent.read_bytes())
        source.update(id="swift_d",label="点睛 · 四点保底")
        for layer in source["emitters"]:
            if layer["id"] in sp.TAILS:
                layer["cadence"]["minimum"]=4
        self.assertEqual(source,self.load("guard/swift_d.mcfx.json"))
        self.assertEqual(g["schedule"]["borrowed"],60)
        self.assertEqual(g["schedule"]["after"]["total"],4546)
        self.assertEqual(set(g["donorTicks"]).intersection(sp.FAST),set())
        for key in g["names"]:
            for field,ticks in (("fast",sp.FAST),("donors",g["donorTicks"])):
                active=[r for r in g["frames"] if r["tick"] in ticks and r["id"]==key]
                self.assertEqual(len(active),2*4*len(ticks))
                self.assertEqual({r["group"] for r in active},{"guard","reverse"})
                ratio=sum(r["counts"]["tailMissing"] for r in active)/sum(r["counts"]["tailSites"] for r in active)
                self.assertEqual(g["totals"][field][key]["tailGap"],round(ratio,6))
        for cohort in self.load("contour.json"):
            name=cohort["name"]
            want=g["names"] if name=="guard" else g["names"][::-1]
            with ZipFile(self.root/name/"profile.zip") as z:
                self.assertEqual([r["id"] for r in cohort["ids"]], want)
                self.assertEqual(cohort["shots"],sorted([1,*sp.FAST,*g["donorTicks"]]))
                for slot,key in zip("ABC",want):
                    for view in ("front","side","detail","top"):
                        for n in ("0139.png","0254.png"):
                            self.assertEqual((self.root/"gallery"/name/key/view/n).read_bytes(),
                                             z.read(f"{slot}/{view}/exact/{n}"))

    def test_primary_sums_cannot_include_the_afterglow_control_or_skip_a_rotation(self):
        p=self.pixels
        self.assertEqual(len(p["calibration"]),36)
        self.assertTrue(all(c["count"]>0 and c["p90"]<=tp.ALIGNMENT_LIMIT for c in p["calibration"].values()))
        self.assertEqual(p["method"]["fast"],sp.FAST)
        for k in sp.FISH:
            rows=[f for f in p["frames"] if f["id"]==k and f["tick"] in sp.FAST]
            self.assertEqual(len(rows),300)
            self.assertEqual(len({(r["group"],r["view"],r["tick"]) for r in rows}),300)
            summary=p["fast"][k]
            self.assertEqual(summary["changes"],3*4*22)
            for num,den,out in [("tailMissing","tailSites","tailGap"),("misses","samples","gap"),
                                ("distant","pixels","outside")]:
                n,d=(sum(r["counts"][a] for r in rows) for a in (num,den))
                self.assertAlmostEqual(n/d,summary[out],delta=0.00000051)

    def test_tail_measurements_against_independent_pixel_distances(self):
        # No KD-tree, stored overlay or cached measurements for this check.
        ref=json.loads(tp.load_centers(self.root))["dian_c"]
        for gi,group in enumerate(self.groups[2:]):
            t=sp.WINDOWS[gi][0]+2
            with ZipFile(self.root/group["name"]/"profile.zip") as z:
                for slot,item in zip("ABC",group["ids"]):
                    for view in ["front","side","detail","top"]:
                        camera=json.loads(z.read(f"{slot}/{view}/exact/camera.json"))
                        lines=tp.curves(ref,t)
                        _,sites=tp.samples([tp.project(lines[key],camera) for key in sp.TAILS])
                        folder=self.root/"gallery"/group["folder"]/item["id"]/view
                        fg=tp.foreground(tp.rgb(folder/f"{t:04}.png"),tp.rgb(folder/"0001.png"))
                        ds=np.concatenate([np.sqrt(((fg[None,:,:]-part[:,None,:])**2).sum(axis=2).min(axis=1))
                                           for part in np.array_split(sites,8)])
                        row,=[r for r in self.pixels["frames"] if r["id"]==item["id"]
                              and r["view"]==view and r["group"]==group["name"] and r["tick"]==t]
                        self.assertEqual(row["counts"]["tailSites"],len(ds))
                        self.assertEqual(row["counts"]["tailMissing"],int((ds>6).sum()))
                        self.assertAlmostEqual(row["counts"]["tailDistanceSum"],float(ds.sum()),places=5)

    def test_forecast_and_source_hashes(self):
        frozen=(self.root/"schedules.json.gz").read_bytes()
        self.assertEqual(hashlib.sha256(frozen).hexdigest(),self.metrics["schedulesSha256"])
        reports=json.loads(gzip.decompress(frozen))
        for name,item in reports.items():
            content=Path(__file__).resolve().parents[1]/f"examples/{name}.mcfx.json"
            self.assertEqual(hashlib.sha256(content.read_bytes()).hexdigest(),item["input"])
            self.assertEqual(self.metrics["schedules"][name]["after"],item["after"])
        for layer in reports["swift_c"]["layers"]:
            self.assertEqual(layer["peaks"][0],254)
            self.assertLess(layer["frames"][254]["lag_after"],layer["frames"][254]["lag_before"])
            for lo,hi in sp.WINDOWS:
                self.assertTrue(any(lo<=p<=hi for p in layer["peaks"][:3]))


if __name__ == "__main__":
    unittest.main()
