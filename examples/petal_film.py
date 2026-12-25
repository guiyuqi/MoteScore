"""Assemble a silent, one-frame-per-tick Observer study from five exact passes."""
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


def main():
    pack = ROOT / "dist/petal-1.21.8.zip"
    target = ROOT / "dist/studies/petal"
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("需要 ffmpeg 与 libx264")
    target.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=lab.ROOT) as temp:
        work = Path(temp)
        src = work / "study.zip"
        shutil.copyfile(pack, src)
        info = lab.pack_info(src, "petal")
        if info["duration"] != 152 or info["loop"]:
            raise ValueError("需要非循环的 152 刻花信样例")
        view, aim, length = "detail", 2.9, 160
        meta = dict(sha256=info["sha256"], view=view, aim=aim, fps=20, passes=[])
        trace = None
        with sampling.session(dict(views=[view], lighting="studio", aim=aim), work):
            lab.select(lab.deploy(src, info["id"]))
            for first in range(0, length, 32):
                dest = work / str(first)
                shots = list(range(first, first + 32))
                data = sampling.capture_pass(view, aim, info, shots, length, dest, False)
                current = [(f["packets"], f["requested"]) for f in data["fences"]]
                if trace is not None and trace != current:
                    raise RuntimeError("同一数据包逐刻发射数不一致，放弃合成")
                trace = current
                meta["passes"].append(dict(plan=data["plan"], camera=json.loads((dest/"camera.json").read_text())))
                for t in shots:
                    (dest / f"{t:04}.png").rename(work / f"{t:04}.png")
                print(f"{first+32}/{length}", flush=True)
        meta["ticks"] = trace
        subprocess.run([ffmpeg,"-v","error","-framerate","20","-i",str(work/"%04d.png"),
                        "-an","-c:v","libx264","-threads","2","-crf","15","-pix_fmt","yuv420p",
                        "-movflags","+faststart",str(work/"petal.mp4")], check=True)
        (work/"petal.mp4").replace(target/"petal.mp4")
        (target/"film.json").write_text(json.dumps(meta, indent=2) + "\n")


if __name__ == "__main__":
    main()
