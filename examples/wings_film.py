"""Assemble a silent, one-frame-per-tick Observer study from consecutive exact passes."""
from contextlib import contextmanager
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT.parent / "servers/observer"))
import lab
import sampling


@contextmanager
def timed_study():
    """Hold the CLI's shared lab lease for non-CLI captures, including rollback."""
    import fcntl
    import os
    import signal

    def interrupt(signum, frame):
        signal.signal(signum, signal.SIG_DFL)
        raise SystemExit("已中止录制，恢复实验部署")

    with (lab.HOME_LAB / "lock").open("a+b") as lease:
        fcntl.flock(lease, fcntl.LOCK_EX | fcntl.LOCK_NB)
        lab.ensure_owner()
        if not lab.running() or os.getenv("MCFX_TIMING") != "1":
            raise RuntimeError("请先用 --timing 启动专用实验服，采集时设置 MCFX_TIMING=1")
        previous = signal.signal(signal.SIGTERM, interrupt)
        try:
            with sampling.quiet_builds(True):
                yield
        finally:
            signal.signal(signal.SIGTERM, previous)


def main(name="wing", folder="wings"):
    pack = ROOT / f"dist/{name}-1.21.8.zip"
    target = ROOT / "dist/studies" / folder
    if folder in {"pearl84","pearl84-shader","skiff83","skiff83-shader","ferry82","ferry82-shader","lamp81","lamp81-shader","autumn80","autumn80-shader","frost79","frost79-shader","snow78","snow78-shader","reed77","reed77-shader","willow76","willow76-shader","kite75","kite75-shader","leap74","leap74-shader","edge73","edge73-shader"}:
        import shaders
        if shaders.active() != folder.endswith("-shader"):
            raise ValueError("录制模式与当前光影配置不符")
        target = ROOT / "dist/studies" / folder.removesuffix("-shader")
        if shaders.active():
            target /= "shader"
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("需要 ffmpeg 与 libx264")
    target.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=lab.ROOT) as temp:
        work = Path(temp)
        src = work / "study.zip"
        shutil.copyfile(pack, src)
        info = lab.pack_info(src, name)
        long_studies = {"pose", "twins65", "lantern66", "stream67", "blossom", "lotus", "bamboo", "eaves", "contact", "mirror", "wind",
                        "fall", "feather", "plume", "retarget"}
        duration = {"choreo": 260, "ink68": 300, "brush69": 300, "pen70": 320, "cloud71": 320, "swift72": 320, "edge73": 320, "edge73-shader": 320, "pearl84":320, "pearl84-shader":320, "skiff83":320, "skiff83-shader":320, "ferry82":320, "ferry82-shader":320, "lamp81":320, "lamp81-shader":320, "autumn80":320, "autumn80-shader":320, "frost79": 320, "frost79-shader": 320, "snow78": 320, "snow78-shader": 320,"reed77": 320,"reed77-shader":320,"willow76": 320, "willow76-shader": 320, "kite75": 320, "kite75-shader":320, "leap74": 320, "leap74-shader":320}.get(folder, 240 if folder in long_studies else 184)
        if info["duration"] != duration or info["loop"]:
            raise ValueError(f"{name} 需要 {duration} 刻的一次性播放")
        view = "detail" if duration == 184 or folder in {"lotus", "blossom", "twins65", "lantern66", "stream67", "ink68", "brush69", "pen70", "cloud71", "swift72", "edge73", "edge73-shader", "pearl84", "pearl84-shader", "skiff83", "skiff83-shader", "ferry82", "ferry82-shader", "lamp81", "lamp81-shader", "autumn80", "autumn80-shader", "frost79", "frost79-shader", "snow78", "snow78-shader", "reed77", "reed77-shader", "willow76", "willow76-shader", "kite75", "kite75-shader", "leap74", "leap74-shader"} else "front"
        aim = 4.86 if folder == "wind" else 3.15
        length = {184: 192, 240: 256, 260: 288, 300: 320, 320: 320}[duration]
        meta = dict(sha256=info["sha256"], view=view, aim=aim, fps=20, passes=[])
        main_timing = folder in {"blossom", "twins65", "lantern66", "stream67", "ink68", "brush69", "pen70", "cloud71", "swift72", "edge73", "edge73-shader", "pearl84", "pearl84-shader", "skiff83", "skiff83-shader", "ferry82", "ferry82-shader", "lamp81", "lamp81-shader", "autumn80", "autumn80-shader", "frost79", "frost79-shader", "snow78", "snow78-shader", "reed77", "reed77-shader", "willow76", "willow76-shader", "kite75", "kite75-shader", "leap74", "leap74-shader"}
        trace = None
        with sampling.session(dict(views=[view], lighting="studio", aim=aim), work):
            if main_timing:
                import residency
                deployment = residency.Deployment("auto", [(src, info)], work)
            else:
                lab.select(lab.deploy(src, info["id"]))
            for first in range(0, length, 32):
                dest = work / str(first)
                shots = list(range(first, first + 32))
                if main_timing:
                    receipt = deployment.select(src, info)
                data = sampling.capture_pass(view, aim, info, shots, length, dest, False)
                current = [(f["packets"], f["requested"]) for f in data["fences"]]
                if trace is not None and trace != current:
                    raise RuntimeError("同一数据包逐刻发射数不一致，放弃合成")
                trace = current
                meta["passes"].append(dict(plan=data["plan"], camera=json.loads((dest/"camera.json").read_text())))
                if main_timing:
                    from choreo_report import blossom_probe, lotus_probe
                    residency.annotate(data, receipt, dest)
                    lotus_probe(data)
                    blossom_probe(data, info)
                    if (len(data["fences"]) != length or any(f["tick"] != i for i, f in enumerate(data["fences"]))
                            or any(r["evicted"] for r in data["samples"])):
                        raise RuntimeError("录制序列缺少逐刻凭证或有粒子被驱逐")
                    meta["passes"][-1].update(deployment=data["deployment"], markers=len(current),
                        maxTickMs=max(f["main"]["tickMs"] for f in data["fences"]),
                        maxCpuMs=max(f["main"]["cpuMs"] for f in data["fences"]),
                        maxParticleMs=max(f["main"]["particleMs"] for f in data["fences"]),
                        traceSha256=hashlib.sha256(json.dumps(current).encode()).hexdigest())
                for t in shots:
                    (dest / f"{t:04}.png").rename(work / f"{t:04}.png")
                print(f"{first+32}/{length}", flush=True)
        meta["ticks"] = trace
        subprocess.run([ffmpeg,"-v","error","-framerate","20","-i",str(work/"%04d.png"),
                        "-an","-c:v","libx264","-threads","2","-crf","15","-pix_fmt","yuv420p",
                        "-movflags","+faststart",str(work/"wings.mp4")], check=True)
        if main_timing:
            meta["mp4Sha256"] = hashlib.sha256((work/"wings.mp4").read_bytes()).hexdigest()
        (work/"wings.mp4").replace(target/f"{folder}.mp4")
        (target/"film.json").write_text(json.dumps(meta, indent=2) + "\n")


if __name__ == "__main__":
    if sys.argv[1:] in (["pearl84"], ["pearl84-shader"]):
        with timed_study():
            main("pearl84", sys.argv[1])
    elif sys.argv[1:] in (["skiff83"], ["skiff83-shader"]):
        with timed_study():
            main("skiff83", sys.argv[1])
    elif sys.argv[1:] in (["ferry82"], ["ferry82-shader"]):
        with timed_study():
            main("ferry82", sys.argv[1])
    elif sys.argv[1:] in (["lamp81"], ["lamp81-shader"]):
        with timed_study():
            main("lamp81", sys.argv[1])
    elif sys.argv[1:] in (["autumn80"], ["autumn80-shader"]):
        with timed_study():
            main("maple80", sys.argv[1])
    elif sys.argv[1:] in (["frost79"], ["frost79-shader"]):
        with timed_study():
            main("frost79", sys.argv[1])
    elif sys.argv[1:] in (["snow78"], ["snow78-shader"]):
        with timed_study():
            main("snow78", sys.argv[1])
    elif sys.argv[1:] in (["reed77"], ["reed77-shader"]):
        with timed_study():
            main("reed77", sys.argv[1])
    elif sys.argv[1:] in (["willow76"], ["willow76-shader"]):
        with timed_study():
            main("willow", sys.argv[1])
    elif sys.argv[1:] in (["kite75"], ["kite75-shader"]):
        with timed_study():
            main("kite75", sys.argv[1])
    elif sys.argv[1:] in (["leap74"], ["leap74-shader"]):
        with timed_study():
            main("yue74", sys.argv[1])
    elif sys.argv[1:] in (["edge73"], ["edge73-shader"]):
        with timed_study():
            main("hui73", sys.argv[1])
    elif sys.argv[1:] in (["swift72"], ["--swift72"]):
        with timed_study():
            main("yan72", "swift72")
    elif sys.argv[1:] in (["cloud71"], ["--cloud71"]):
        with timed_study():
            main("xing71", "cloud71")
    elif sys.argv[1:] in (["pen70"], ["--pen70"]):
        with timed_study():
            main("lan70", "pen70")
    elif sys.argv[1:] in (["brush69"], ["--brush69"]):
        with timed_study():
            main("dian69", "brush69")
    elif sys.argv[1:] in (["ink68"], ["--ink68"]):
        with timed_study():
            main("koi68", "ink68")
    elif sys.argv[1:] in (["stream67"], ["--stream67"]):
        with timed_study():
            main("flow67", "stream67")
    elif sys.argv[1:] == ["lantern66"]:
        with timed_study():
            main("deng66", "lantern66")
    elif sys.argv[1:] == ["twins65"]:
        with timed_study():
            main("bin65", "twins65")
    elif sys.argv[1:] == ["blossom"]:
        with sampling.quiet_builds(True):
            main("hua64", "blossom")
    elif sys.argv[1:] == ["lotus"]:
        with sampling.quiet_builds(True):
            main("slian", "lotus")
    elif sys.argv[1:] == ["bamboo"]:
        main("tingzhu", "bamboo")
    elif sys.argv[1:] == ["eaves"]:
        main("yanyu", "eaves")
    elif sys.argv[1:] == ["contact"]:
        main("dianbo", "contact")
    elif sys.argv[1:] == ["mirror"]:
        main("xianyue", "mirror")
    elif sys.argv[1:]==["wind"]:
        main("huifeng","wind")
    elif sys.argv[1:] == ["fall"]:
        main("yuyu","fall")
    elif sys.argv[1:] == ["feather"]:
        main("luoyu","feather")
    elif sys.argv[1:] == ["plume"]:
        main("liuyu","plume")
    elif sys.argv[1:] == ["retarget"]:
        main("luan","retarget")
    elif sys.argv[1:] == ["pose"]:
        main("crane","pose")
    elif sys.argv[1:] == ["choreo"]:
        main("coil","choreo")
    elif sys.argv[1:] == ["rig"]:
        main("dragon","rig")
    elif sys.argv[1:] == ["fin"]:
        main("jin","fin")
    elif sys.argv[1:] == ["shoal"]:
        main("shoal","shoal")
    elif sys.argv[1:] == ["ripple"]:
        main("starlet","ripple")
    elif sys.argv[1:] == ["rain"]:
        main("rain","rain")
    elif sys.argv[1:] == ["meteor"]:
        main("meteor","meteor")
    elif sys.argv[1:] == ["ever"]:
        main("ever","ever")
    elif sys.argv[1:] == ["aster"]:
        main("aster","aster")
    elif sys.argv[1:] == ["crown"]:
        main("crown","crown")
    elif sys.argv[1:] == ["tempo"]:
        main("tempo","tempo")
    elif sys.argv[1:] == ["river"]:
        main("river","river")
    elif sys.argv[1:] == ["firefly"]:
        main("firefly","firefly")
    elif sys.argv[1:] == ["gilt"]:
        main("gilt","gilt")
    elif sys.argv[1:] == ["fan"]:
        main("fan","fan")
    elif sys.argv[1:] == ["glow"]:
        main("glow", "glow")
    elif len(sys.argv) == 1:
        main()
    else:
        raise SystemExit("python3 examples/wings_film.py [glow|fan|gilt|firefly|river|tempo|crown|aster|ever|meteor|rain|ripple|shoal|fin|rig|choreo|pose|retarget|plume|feather|fall|wind|mirror|contact|eaves|bamboo|lotus|blossom|twins65|lantern66|stream67|ink68|brush69|pen70|cloud71|swift72]")
