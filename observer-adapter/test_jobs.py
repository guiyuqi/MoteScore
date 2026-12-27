"""Offline job lifecycle tests. The real child process here runs a fake study."""
import contextlib
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch
import zipfile

import checkpoint
import client_study as study
import jobs
import lab
import memory_lab as server
import residency


def pack(base, name, count):
    files = {"pack.mcmeta": b'{"pack":{"pack_format":81}}',
             f"data/{name}/function/spawn.mcfunction": b"return 1",
             residency.TICK: residency.encode(dict(values=[name+":dispatch"])),
             residency.LOAD: residency.encode(dict(values=[name+":load"]))}
    doc = dict(generator="mcfx/baked-v1", backend="baked", id=name, namespace=name,
               minecraft_version=lab.VERSION, pack_format=81, duration_ticks=240, loop=False,
               stats=dict(particle_commands=count, peak_sites=count),
               outputs={k: hashlib.sha256(v).hexdigest() for k,v in files.items()})
    path = base/(name+".zip")
    with zipfile.ZipFile(path, "w") as z:
        for k,v in files.items():
            z.writestr(k,v)
        z.writestr("mcfx-manifest.json", json.dumps(doc))
    return str(path)


def fake_session(root, plan, check_stop):
    """One unsealed run followed by a full, independent run using fresh receipts."""
    assert os.getsid(0) == os.getpid()
    assert not sys.stdin.read()
    check_stop()
    folder = root/f"session-{len(list(root.glob('session-*'))):03}"
    out = folder/"client-00"
    for n in range(len(plan["sequence"])+1):
        dest = out/f"live-{n:03}"
        dest.mkdir(parents=True)
        checkpoint.save(dest/"checked.json", dict(stats=dict(worst=56, over=[1,0,0])))
        if n == 1 and folder.name == "session-000":
            for _ in range(120):
                check_stop()
                time.sleep(.04)
            raise TimeoutError("模拟采集未收到暂停")
        check_stop()
    (out/"client-jvm").mkdir()
    checkpoint.save(out/"client-jvm/manifest.json", dict(vm=dict(generation="test")))
    checkpoint.save(folder/"archive.json", {})
    checkpoint.save(root/"ok-00.json", dict(session=folder.name, generation="test",
                                          plan=checkpoint.sha(root/"plan.json")))


def fake_child():
    base = Path(sys.argv[1])
    lab.ROOT = lab.HOME_LAB = base
    jobs.ROOT = base/"jobs"
    study.ROOT = base/"client-studies"
    study.session = fake_session
    server.exclusive = contextlib.nullcontext
    sys.exit(jobs.worker(sys.argv[2], sys.argv[3], int(sys.argv[4])))


class BackgroundJobs(unittest.TestCase):
    def setUp(self):
        stack = contextlib.ExitStack()
        self.addCleanup(stack.close)
        stack.callback(os.umask, os.umask(0o077))
        self.base = Path(stack.enter_context(tempfile.TemporaryDirectory())).resolve()
        for obj, name, value in [(lab,"HOME_LAB",self.base), (lab,"ROOT",self.base),
                                 (jobs,"ROOT",self.base/"jobs"), (study,"ROOT",self.base/"client-studies")]:
            stack.enter_context(patch.object(obj,name,value))
        blank = pack(self.base, "empty", 0)
        self.art = pack(self.base, "art", 1)
        self.start = ["start","client-study","--pack",self.art,"--blank",blank,"--minutes","1",
                      "--matrix","warm-light","--server-jvm","fixed","--full"]
        self.popen = stack.enter_context(patch.object(jobs.subprocess, "Popen"))
        stack.enter_context(patch.object(lab, "start", side_effect=AssertionError("No real lab")))

    def test_worker_detaches_holds_lock_pauses_and_restarts(self):
        children = []

        def fake_popen(cmd, **options):
            self.assertTrue(options["start_new_session"])
            self.assertEqual(options["pass_fds"], (int(cmd[-1]),))
            child = REAL_POPEN([sys.executable, "-B", "-c", "import test_jobs; test_jobs.fake_child()",
                                str(self.base), *cmd[-3:]],
                               cwd=Path(__file__).parent, **options)
            self.addCleanup(child.wait, 10)
            children.append(child)
            return child

        self.popen.side_effect = fake_popen
        first = jobs.main(self.start)
        key = first["job"]
        self.assertEqual(first["progress"]["total"], 4)
        self.assertEqual(first["etaSeconds"], 64)
        for _ in range(100):
            running = jobs.main(["status",key])
            if running["progress"]["completed"] or running["state"] not in jobs.ACTIVE:
                break
            time.sleep(.04)
        self.assertEqual(running["state"],"running",running.get("error"))
        self.assertEqual(running["progress"]["completed"],1)
        self.assertEqual(running["groups"][0]["server"],"fixed")
        self.assertEqual(running["groups"][0]["attempts"][0]["lastOver50"],1)
        with self.assertRaises(BlockingIOError):
            jobs.main(["resume",key])
        with patch("os.kill", side_effect=AssertionError("No signals")):
            self.assertIn(jobs.main(["pause",key])["state"], ("pausing","paused"))
        self.assertEqual(children[-1].wait(10), 0)
        paused = jobs.main(["status",key])
        self.assertEqual(paused["state"], "paused")
        self.assertEqual(paused["progress"]["completed"], 0)
        self.assertEqual(paused["groups"][0]["attempts"][0]["completed"], 1)
        self.assertIn("暂停",jobs.main(["log",key,"--lines","1"])["lines"][0])
        second = jobs.main(["resume",key])
        self.assertNotEqual(first["log"],second["log"])
        self.assertEqual(children[-1].wait(10),0)
        final = jobs.main(["status",key])
        self.assertEqual(final["state"],"completed")
        self.assertEqual([i["completed"] for i in final["groups"][0]["attempts"]],[1,4])
        self.assertEqual(final["progress"],dict(total=4,completed=4,sealed=1,groups=1))
        self.assertEqual([item["state"] for item in final["history"]],["paused","completed"])
        self.assertEqual(jobs.main(["list"])[0]["job"],key)
        self.assertIn('"state": "completed"',Path(final["page"]).read_text())
        with self.assertRaises(ValueError):
            jobs.main(["resume",key])

    def test_stale_worker_recovery_and_plan_identity(self):
        root, _ = study.create(study.arguments(self.start[2:]))
        first = jobs.main(["start","client-study","--resume",root.name])
        self.assertEqual(first["job"],root.name)
        recovered = jobs.main(["status",root.name])
        self.assertEqual(recovered["state"],"interrupted")
        self.assertIn("后台进程退出", recovered["error"])
        with self.assertRaisesRegex(ValueError,"批次已登记"):
            jobs.main(["start","client-study","--resume",root.name])
        (root/"plan.json").write_text("{}")
        with self.assertRaisesRegex(ValueError,"计划已变化"):
            jobs.main(["resume",root.name])
        self.popen.assert_called_once()

    def test_paths_locks_log_and_generation_are_bound_to_job(self):
        for name in ["../../", "../20261227-123456-123456", "invalid", "1"]:
            with self.assertRaises(ValueError):
                jobs.main(["pause",name])
        row = jobs.main(self.start)
        key = row["job"]
        job = jobs.ROOT/key
        with jobs.lock(job) as fd:
            with self.assertRaisesRegex(RuntimeError,"代次"):
                jobs.worker(key, "invalid", fd.fileno())
        with open(self.art, "rb") as wrong:
            with self.assertRaisesRegex(RuntimeError,"任务锁"):
                jobs.worker(key, row["generation"], wrong.fileno())
        alias = jobs.ROOT/"20260101-000000-000000"
        alias.symlink_to(job)
        with self.assertRaisesRegex(ValueError,"链接"):
            jobs.main(["status",alias.name])
        log = Path(row["log"])
        log.unlink()
        log.symlink_to(self.art)
        with self.assertRaises(OSError):
            jobs.main(["log",key])
        saved = jobs.read(job)
        saved["generation"] = "../other"
        checkpoint.save(job/"state.json",saved)
        with self.assertRaisesRegex(ValueError,"任务身份"):
            jobs.main(["pause",key])

    def test_error_history_is_inert_in_standalone_page(self):
        self.popen.side_effect = OSError("</script><script>alert(1)</script>")
        with self.assertRaises(OSError):
            jobs.main(self.start)
        row, = jobs.main(["list"])
        self.assertEqual(row["state"], "failed")
        self.assertIn("alert(1)",row["error"])
        page = Path(row["page"]).read_text()
        self.assertNotIn("</script><script>",page)
        self.assertNotIn("__DATA__",page)
        self.assertNotIn("innerHTML",page)

    def test_memory_attempts_exclude_partial_and_missing_rounds(self):
        first = jobs.main(["start","memory", self.art, "--matrix","clean:fixed,clean:default",
                           "--minutes","1"])
        root = jobs.batch(first)
        plans, _ = server.matrix_load(root)
        self.assertEqual(first["progress"]["total"],8)
        for idx in (0, 1):
            out, _ = server.attempt(root, 0, plans[0])
            out.mkdir(parents=True)
            checkpoint.save(out/"plan.json",plans[0])
            for n in ((0, 1, 2) if idx == 0 else (0, 1, 3)):
                live = out/f"live-{n:03}"
                live.mkdir()
                check = live/"checked.json"
                checkpoint.save(check,dict(clientFrames=dict(worst=38, over=[0,0,0]),
                                           longest=dict(elapsedMs=152),stalls=[{}]))
                os.utime(check,(2000+18*n,2000+18*n))
        data = {}
        jobs.progress(data,jobs.memory_groups(root,plans,["attempt-001","attempt-000"]))
        self.assertEqual(data["progress"]["completed"],2)
        self.assertEqual(data["etaSeconds"],2*18+4*16)
        self.assertEqual([a["completed"] for a in data["groups"][0]["attempts"]],[3,2])
        self.assertEqual(data["groups"][0]["attempts"][1]["lastStalls"],1)
        checkpoint.save(out/"completed.json",dict(plays=4))
        with self.assertRaisesRegex(ValueError,"封存"):
            jobs.progress(data, jobs.memory_groups(root, plans, None))

    def test_memory_uses_boundary_callback_before_each_pending_group(self):
        plan = dict(mode="clean",jvm="fixed")
        with patch.object(server,"run") as run:
            def stop():
                raise study.StopRequested
            with self.assertRaises(study.StopRequested):
                server.measure(self.base,[plan],[],stop)
            run.assert_not_called()


REAL_POPEN = subprocess.Popen
if __name__ == "__main__":
    unittest.main()
