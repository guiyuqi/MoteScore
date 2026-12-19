"""Measure retained heap on the isolated 1.21.8 workspace server. Run serially."""
from pathlib import Path
from threading import Thread, Event
from time import monotonic, sleep
import json
import os
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT.parent / "servers"))
import server_test as server


def measure(path, limit):
    server.configure("1.21.8")
    server.ensure_server_jar()
    server.prepare(str(path.resolve()))
    counts = {"commands": 0, "particles": 0, "functions": 0, "function_bytes": 0}

    def count(body):
        counts["functions"] += 1
        counts["function_bytes"] += len(body)
        for line in body.splitlines():
            if line and not line.startswith(b"#"):
                counts["commands"] += 1
                counts["particles"] += int(line.startswith(b"particle "))

    if path.is_dir():
        for file in path.rglob("*.mcfunction"):
            count(file.read_bytes())
    else:
        with zipfile.ZipFile(path) as z:
            for name in z.namelist():
                if name.endswith(".mcfunction"):
                    count(z.read(name))

    lines, ready = [], Event()
    start = monotonic()
    with subprocess.Popen([server.JAVA, "-Xms512M", f"-Xmx{limit}M", "-jar", server.SERVER_JAR, "--nogui"],
                          cwd=server.TESTDIR, text=True, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as p:
        def collect():
            for line in p.stdout:
                lines.append(line.strip())
                if "Done (" in line and "For help" in line:
                    ready.set()
        reader = Thread(target=collect, daemon=True)
        reader.start()
        try:
            for _ in range(180):
                if ready.wait(.5):
                    break
                if p.poll() is not None:
                    break
            if not ready.is_set():
                raise RuntimeError(f"Startup failed: {lines[-6:]}")
            counts["boot_seconds"] = round(monotonic()-start, 2)
            print("datapack list", file=p.stdin, flush=True)
            sleep(1)
            subprocess.run(["jcmd", str(p.pid), "GC.run"], check=True, capture_output=True, timeout=30)
            sample = subprocess.check_output(["jstat", "-gc", str(p.pid)], text=True, timeout=10).splitlines()
            fields = dict(zip(sample[0].split(), sample[1].split()))
            counts["heap_mib"] = round(sum(float(fields[k]) for k in ("S0U", "S1U", "EU", "OU")
                                           if fields[k] != "-") / 1024, 1)
            assert any("file/" + path.name in line and "enabled" in line for line in lines), lines[-4:]
            errors = [line for line in lines if "/ERROR" in line or "Failed to load" in line]
            assert not errors, errors[:2]
            print(json.dumps({"pack": path.name, "xmx_mib": limit, **counts}), flush=True)
        finally:
            if p.poll() is None:
                print("stop", file=p.stdin, flush=True)
                try:
                    p.wait(timeout=45)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait()
            reader.join(timeout=5)


if __name__ == "__main__":
    os.environ.pop("DSH_KEEP_WORLD", None)
    limit = int(os.environ.get("MCFX_TEST_HEAP", 3072))
    with tempfile.TemporaryDirectory(dir=ROOT.parent / ".research") as temp:
        blank = Path(temp)/"empty"
        blank.mkdir()
        (blank/"pack.mcmeta").write_text('{"pack":{"pack_format":81,"description":"control"}}')
        for arg in sys.argv[1:]:
            measure(blank if arg == "empty" else Path(arg), limit)
