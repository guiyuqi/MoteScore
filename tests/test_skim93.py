"""Check release schedules without launching Minecraft, then bind real recordings on request."""
from copy import deepcopy
from pathlib import Path
import os
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "examples"), str(HERE.parent)]
import skim93_report as report
import bell86_report as prior
import choreo_recheck
import wings_film
from test_snow78 import ScreenArchiveChecks, VIEWS
from test_autumn80 import ColourReceipts


class Plans(unittest.TestCase):
    def test_equal_duration_groups_and_blank_shot(self):
        self.assertEqual(choreo_recheck.ARCHIVED["skim93"], report.SKIM)
        self.assertEqual(wings_film.DUAL_FILMS["skim93"], "skim93")
        self.assertEqual(len(set(report.SERIES.names)), 8)
        for renderer, total in (("vanilla", 924), ("complementary", 192)):
            plan = report.profile_plan(renderer)
            self.assertEqual(sum(row["images"] for row in plan["jobs"]), total)
            extra = plan["supplement"]
            self.assertEqual(extra["ids"], ("sy92_b","sy921"))
            self.assertEqual(extra["images"],28)
            command = extra["argv"]
            self.assertEqual(command[command.index("--views")+1],"side")
            self.assertEqual(command[command.index("--runs")+1],"0")
            for flag in ("MCFX_MEMORY_GUARD", "MCFX_CLIENT_CLOCK", "MCFX_ISOLATED"):
                self.assertEqual(plan["environment"][flag], "1")
            for job, (group, ids) in zip(plan["jobs"], report.SKIM, strict=True):
                self.assertEqual((job["group"], job["ids"]), (group, ids))
                self.assertEqual(report.SERIES.length(group), 320)
                argv = job["argv"]
                self.assertEqual(tuple(argv[argv.index("--views")+1].split(",")), VIEWS)
                self.assertEqual(argv[argv.index("--tail")+1], "80")
                self.assertEqual(argv[argv.index("--runs")+1], str(int(renderer == "vanilla")))
                ticks = list(map(int, argv[argv.index("--ticks")+1].split(",")))
                self.assertEqual(ticks, sorted(set(ticks)))
                self.assertTrue(set(report.MOMENTS[group]) <= set(ticks) <= set(report.TICKS[group]))
            self.assertTrue(all(shots[0] == 1 for shots in report.MOMENTS.values()))
            self.assertTrue({66,87,113,122,204} <= set(report.MOMENTS["rush"]))

    def test_sources_only_add_nudges_then_wakes(self):
        old = report.read(report.source("wing92"))
        a,b,c = [report.read(report.source(k)) for k in report.SKIM[2][1]]
        self.assertEqual(set(report.compare_sources(old, [a,b,c])), {"nudges","wakes"})
        for doc in (a,b,c):
            altered = deepcopy(doc)
            altered["components"][0]["layers"].append("new")
            candidates = [altered if k is doc else k for k in (a,b,c)]
            with self.assertRaises(ValueError):
                report.compare_sources(old, candidates)

    def test_one_denominator_four_disjoint_bins(self):
        import trails921 as trail
        import numpy as np
        cool, warm = trail.pair.MEMBERS
        visible = np.array([True]*6+[False])
        full = {cool:np.array([0,1,2,3,4,6]), warm:np.array([0,1,2,3,5,6])}
        recent = {cool:np.array([0,1,6]), warm:np.array([0,2,6])}
        row = trail.partition(recent,full,visible)
        self.assertEqual((row["visible"],row["recentVisible"]),(6,3))
        self.assertEqual(list(row["counts"].values()),[1]*4)
        self.assertEqual(list(row["shares"].values()),[round(1/6,6)]*4)
        self.assertEqual(row["shortRatio"],round(1/3,6))

    def test_old_ledger_retains_side_examples(self):
        data = report.read(report.LEDGER)
        self.assertEqual(data["previousSha256"], report.digest(report.LEDGER.with_name("playback-0920.json")))
        self.assertEqual(len(data["rows"]), 54)
        criteria = [("sy92_b","vanilla",33,517,[175,187,5,0]),
                    ("sy92_c","vanilla",171,393,[24,7,5,6]),
                    ("sy92_c","shader",171,541,[33,9,2,1])]
        for key,mode,tick,n,bins in criteria:
            row, = (r for r in data["rows"] if (r["id"],r["mode"],r["tick"]) == (key,mode,tick))
            self.assertEqual((row["visible"],list(row["counts"].values())),(n,bins))
            self.assertEqual(round(sum(bins)/n,6),row["longRatio"])

    def test_equal_budgets_do_not_hide_out_of_scope_edits(self):
        point = b"particle minecraft:dust{color:[1,1,1],scale:1} ~ ~ ~ 0 0 0 0 1 normal"
        a = [[point] * (45 if i < 203 else 3 if i == 203 else 0) for i in range(320)]
        b,c = deepcopy(a),deepcopy(a)
        c[20][-1] = point.replace(b"~ ~ ~", b"~ ~ ~1").replace(b"scale:1",b"scale:2")
        b[20][-1] = point.replace(b"~ ~ ~", b"~ ~2 ~")
        event = dict(frames=[dict(tick=20,indices=[44])], hits=[dict(points=1)], requested=1, emitted=1)
        changes = report.verify_editions(a, a, b, c, event)
        self.assertEqual(set(changes), {"ab","ac","bc"})
        for delta in changes.values():
            self.assertEqual((delta["changed"], delta["moved"], delta["timeline"][20]), (1, 1, 1))
        with self.assertRaisesRegex(ValueError, "外观"):
            report.verify_editions(a, a, c, b, event)
        for indices in [[42],[44,44], [45],[-1],list(range(16))]:
            with self.assertRaises(ValueError):
                report.verify_editions(a,a,b,c,dict(event,frames=[dict(tick=20,indices=indices)]))
        c[280].append(c[203].pop())
        with self.assertRaises(ValueError):
            report.verify_editions(a, a, b, c, event)


@unittest.skipUnless(os.getenv("MCFX_SKIM93_STUDY"), "需要 0.93 Observer 实机采集")
class Captures(ColourReceipts, ScreenArchiveChecks, unittest.TestCase):
    study = "MCFX_SKIM93_STUDY"
    report = report
    groups_plan = report.SKIM
    budgets = report.CAPS

    def test_clocks_keep_five_markers_per_observer_tick(self):
        from collections import Counter
        clocks = self.root / "server-clock"
        records = report.read(clocks / "runs.json")["records"]
        ledger = report.read(report.DIST.parent / report.SERIES.ledger)
        for file,sha in report.check_supplement(self.root, records).items():
            self.assertEqual(ledger["sourceSha256"][file],sha)
        measured = Counter()
        for source in clocks.rglob("mcfx-clock.tsv"):
            owner = report.read(source.with_name("jvm.json"))["pid"]
            with source.open() as stream:
                self.assertEqual(next(stream).strip(), "clock 2")
                self.assertEqual(next(stream).strip(), f"proc {owner} main1")
                for line in stream:
                    if "|" in line:
                        trial, tail = line.split("|", 1)
                        measured[(owner, trial, tail.split()[1])] += 1
        expected = Counter({(row["pid"], trial, marker): row["ticks"]
                            for trial, row in records.items()
                            for marker in ("main", "stages", "write", "end", "complete")})
        self.assertEqual(measured, expected)
        if "interruption" in ledger:
            self.assertEqual(ledger["interruption"], report.read(clocks / "interruption.json"))
            self.assertEqual(ledger["interruption"]["sameServer"],
                             len({r["pid"] for r in records.values()}) == 1)

    def test_three_controls_bind_to_the_archived_study(self):
        baseline = self.data["baseline"]
        self.assertEqual(baseline["equivalent"], ["yz93_a"])
        self.assertEqual(baseline["compared"], 9138)
        self.assertEqual(self.data["waterResponse"], prior.water_regions(
            self.root, self.groups[2], report.SKIM, report.MOMENTS["rush"]))
        self.assertEqual(baseline, report.baseline(self.root, self.groups[2], None))
        for change in baseline["changes"].values():
            self.assertEqual(sum(change["timeline"]), change["moved"])
            self.assertEqual(sum(n > 0 for n in change["timeline"]), change["changed"])
            self.assertEqual(len(change["timeline"]), 320)
            self.assertGreater(change["changed"], 0)

    def test_profile_readbacks_and_additional_side_samples(self):
        controls = report.retest(self.root)
        self.assertEqual(controls, self.data["calibration"])
        self.assertEqual(len(controls["rows"]),54)
        self.assertEqual(len(controls["retest"]["rows"]),52)
        change = controls["retest"]["changes"]
        self.assertEqual((change["changed"],change["moved"]), (19,278))
        self.assertFalse(any(change["timeline"][34:]))
        side = {(r["id"],r["tick"]): r for r in controls["retest"]["rows"] if r["mode"] == "shader"}
        first,second = (side[key,33] for key in report.TRAIL)
        self.assertLess(second["longRatio"],first["longRatio"])
        self.assertEqual([sum(r["counts"].values()) for r in (first,second)],[416,443])
        self.assertEqual([r["visible"] for r in (first,second)],[639,759])
        first,second = (side[key,41] for key in report.TRAIL)
        self.assertGreater(second["longRatio"],first["longRatio"])
        self.assertEqual([r["counts"]["bothOlder"] for r in (first,second)],[19,60])
        tracks = {k:report.ordered(report.pack_path(self.root/group,k)) for group,ids in report.SKIM for k in ids}
        events = report.read(self.root/"events.json")
        self.assertEqual(events,self.data["motionEvents"])
        result = report.response_pixels(self.root,events,tracks)
        self.assertEqual(result,self.data["response"])
        self.assertEqual({(r["id"],r["mode"],r["view"]) for r in result["rows"]},
                         {(key,mode,v) for key,e in events.items() if e["emitted"]
                          for mode in ("vanilla","shader") for v in VIEWS})
        for r in result["rows"]:
            for w in r["windows"].values():
                self.assertGreater(w["emissions"],0)
                self.assertLessEqual(w["isolated"],w["visible"])
                self.assertLessEqual(w["isolated"],w["freeArea"])
                self.assertLessEqual(w["visible"],w["area"])
                if r["id"]=="yz93_c":
                    self.assertLessEqual(w["beforeIsolated"],w["before"])

    def test_reviews_preserve_all_trials(self):
        prior.budget_reviews(self.data["livePeaks"], report.SKIM)
        self.assertEqual(prior.overrun_details(self.root, self.data["livePeaks"], report.SKIM),
                         self.data["overruns"])
        self.assertEqual(prior.clock_coverage(self.data["anomaly"]), self.data["clientCoverage"])
        for name, _ in report.SKIM:
            cameras = report.review_views(self.root/name, "recheck", report.SKIM, report.CAPS)
            self.assertEqual(set(cameras), {r["view"] for r in self.data["runs"]
                                            if r["group"] == name and r["series"] == "recheck"})
