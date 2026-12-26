"""Assemble a silent, one-frame-per-tick Observer study from consecutive exact passes."""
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


def main(name="wing", folder="wings"):
    pack = ROOT / f"dist/{name}-1.21.8.zip"
    target = ROOT / "dist/studies" / folder
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("需要 ffmpeg 与 libx264")
    target.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=lab.ROOT) as temp:
        work = Path(temp)
        src = work / "study.zip"
        shutil.copyfile(pack, src)
        info = lab.pack_info(src, name)
        if info["duration"] != {"choreo":260,"pose":240,"eaves":240,"contact":240,"mirror":240,"wind":240,"fall":240,"feather":240,"plume":240,"retarget":240}.get(folder,184) or info["loop"]:
            raise ValueError("需要符合时长的非循环样例")
        view, aim, length = {"choreo":("front",3.15,288),"pose":("front",3.15,256),"eaves":("front",3.15,256),"contact":("front",3.15,256),"mirror":("front",3.15,256),"wind":("front",4.86,256),"fall":("front",3.15,256),"feather":("front",3.15,256),"plume":("front",3.15,256),"retarget":("front",3.15,256)}.get(folder,("detail",3.15,192))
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
                        "-movflags","+faststart",str(work/"wings.mp4")], check=True)
        (work/"wings.mp4").replace(target/f"{folder}.mp4")
        (target/"film.json").write_text(json.dumps(meta, indent=2) + "\n")


if __name__ == "__main__":
    if sys.argv[1:] == ["eaves"]:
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
        raise SystemExit("python3 examples/wings_film.py [glow|fan|gilt|firefly|river|tempo|crown|aster|ever|meteor|rain|ripple|shoal|fin|rig|choreo|pose|retarget|plume|feather|fall|wind|mirror|contact|eaves]")
