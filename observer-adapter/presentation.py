"""Passive Windows observer sampling. No window activation, no injection in the game."""
import base64
from contextlib import contextmanager
import subprocess
import threading

import checkpoint
import client_jvm


# One helper per dedicated client, guarded by the same PID, start time and generation
# as the JVM archiver. The foreground PID or title of other windows is never logged.
_WATCH = r"""
Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.Threading;
using System.Runtime.InteropServices;
public static class ObserverPresentation {
    [StructLayout(LayoutKind.Sequential)]
    struct IO { public ulong reads, writes, other, readBytes, writeBytes, otherBytes; }
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int x, y, right, bottom; }
    [DllImport("kernel32.dll")] static extern bool GetProcessIoCounters(IntPtr p, out IO io);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    public static void Run(Process p) {
        var stop = new ManualResetEvent(false);
        {
            var input = Console.OpenStandardInput();
            var reader = new Thread(delegate() {
                try { input.ReadByte(); }
                finally { stop.Set(); }
            });
            reader.IsBackground = true;
            reader.Start();
            var clock = Stopwatch.StartNew();
            Console.WriteLine("window 1 {0} {1}", p.Id, p.StartTime.ToUniversalTime().Ticks);
            // Independently bound the life of an orphaned helper.
            while (!p.HasExited && clock.Elapsed.TotalHours < 24) {
                p.Refresh();
                var h = p.MainWindowHandle;
                IO io;
                Rect r;
                int state = 0, width = 0, height = 0;
                if (h != IntPtr.Zero && GetClientRect(h, out r)) {
                    state = !IsWindowVisible(h) ? 1 : IsIconic(h) ? 2 : h == GetForegroundWindow() ? 4 : 3;
                    width = r.right - r.x; height = r.bottom - r.y;
                }
                bool ok = GetProcessIoCounters(p.Handle, out io);
                Console.WriteLine("{0} {1} {2} {3} {4} {5} {6}",
                    DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(), clock.ElapsedMilliseconds,
                    state, width, height, ok ? (long)io.readBytes : -1, ok ? (long)io.writeBytes : -1);
                if (stop.WaitOne(125)) break;
            }
        }
    }
}
'@
[ObserverPresentation]::Run($p)
"""


def launch(vm):
    script = client_jvm.shaders.directory(client_jvm._HEADER) + client_jvm._guard(vm) + _WATCH
    encoded = base64.b64encode(script.encode("utf-16-le")).decode("ascii")
    return subprocess.Popen(["powershell.exe", "-NoProfile", "-NonInteractive", "-EncodedCommand", encoded],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)


def drain(stream, file, vm, ready, result):
    header = f'window 1 {vm["pid"]} {vm["start"]}'
    try:
        with file.open("xb", buffering=65536) as out:
            first = stream.readline(256)
            if first.strip() != header.encode():
                raise ValueError("窗口探针未就绪或进程凭证不匹配")
            out.write(first)
            for line in iter(lambda: stream.readline(256), b""):
                if len(line) >= 256 or len(line.split()) != 7:
                    raise ValueError("窗口探针数据截断")
                out.write(line)
                result["count"] += 1
                if result["count"] == 1:
                    ready.set()
                if result["count"] % 64 == 0:
                    out.flush()
    except (ValueError, OSError) as e:
        result["error"] = str(e)
    finally:
        ready.set()


@contextmanager
def monitor(vm, folder, log):
    """Only observe client-study. Unsupported hosts remain usable with explicit missing evidence."""
    path = folder/"presentation.tsv"
    ready = threading.Event()
    record = dict(generation=vm["generation"], count=0)
    try:
        proc = launch(vm)
    except OSError as e:
        record["error"] = f"启动窗口采样失败 {e}"
        log(record["error"])
        yield record
        return
    reader = threading.Thread(target=drain, args=(proc.stdout, path, vm, ready, record), daemon=True)
    reader.start()
    try:
        if not ready.wait(25):
            record["error"] = "窗口采样启动超时"
        log(record.get("error", "独立窗口与进程 I/O 采样已就绪"))
        yield record
    finally:
        # Closing the pipe also terminates the helper when the Python process exits.
        proc.stdin.close()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.terminate()
            proc.wait(timeout=5)
            record["error"] = "窗口采样未正常结束"
        reader.join(timeout=3)
        proc.stdout.close()
        if reader.is_alive() or proc.returncode or record["count"] < 2:
            record.setdefault("error", "窗口采样不完整")
        if path.is_file():
            record["sha256"] = checkpoint.sha(path)
        log(f'窗口记录 {record["count"]} 条 ' + record.get("error", ""))
