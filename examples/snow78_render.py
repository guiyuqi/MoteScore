"""Same-camera shader stills. Timing and lifetime distributions stay separate."""
from hashlib import sha256
import json
from zipfile import ZipFile

from choreo_report import VIEWS, pen_camera
from edge73_report import check_receipts
from swift72_report import digest, read
from temporal_pixels import rgb

# Every pose must also exist in the full vanilla take.
MOMENTS = {
    "leap": [49, 81, 124, 135, 142, 199],
    "practice": [45, 92, 102, 124, 151, 217],
    "rush": [94, 135, 142, 164, 177, 210],
}


def plan_check(plan, original, name, moments=MOMENTS):
    keys = ("version", "views", "lighting", "length", "packs", "aim", "deployment")
    shots = moments[name]
    if (any(plan.get(k) != original.get(k) for k in keys)
            or plan["version"] != "1.21.8" or tuple(plan["views"]) != tuple(VIEWS)
            or plan["runs"] != 0 or original["runs"] != 1
            or original.get("renderer") or plan.get("renderer") != "complementary"
            or plan["shots"] != shots or not set(shots) <= set(original["shots"])):
        raise ValueError(f"{name} 光影组和原版的机位、包或采集计划不符")


def trace(raw, item, shots):
    plan = raw["plan"]
    source = raw["deployment"]["sourceSha256"]
    expected = item["packets"]
    length = len(expected)
    if (source != item["sha"] or plan["mode"] != "exact" or plan["length"] != length
            or sorted(plan["shots"]) != shots
            or [raw[k] for k in ("width","height","maxFps","particles","vsync")] != [1280,720,120,"ALL",False]
            or raw["serverProbe"]["dropped"]
            or any([f["tick"] for f in raw[k]] != list(range(length)) for k in ("fences","samples"))
            or any([f[k] for f in raw["fences"]] != expected for k in ("packets","requested"))
            or any(s["evicted"] for s in raw["samples"])
            or raw["samples"][-1]["alive"] or raw["samples"][-1]["pending"]):
        raise ValueError("光影组的原包、画面设置、逐刻命令、请求、驱逐或消散不符")
    return dict(run=plan["id"], alive=[s["alive"] for s in raw["samples"]])


def compare(folder, groups, cameras, moments=MOMENTS):
    """Verify exact images independently. Never pair two different random lifetimes."""
    images, samples, seen, receipts = {}, {}, set(), {}
    for group in groups:
        name = group["name"]
        shots = moments[name]
        ids = [item["id"] for item in group["ids"]]
        plain, shade = folder/name, folder/"shader"/name
        plan_check(read(shade/"plan.json"), read(plain/"plan.json"), name, moments)
        check_receipts(shade, ids, shots, exact_only=True)
        receipts[name] = digest(shade/"checkpoint.json")
        with ZipFile(shade/"profile.zip") as z:
            for slot, item in zip("ABC", group["ids"]):
                key = item["id"]
                samples[key] = {}
                for view in VIEWS:
                    at = f"{slot}/{view}/exact"
                    camera = json.loads(z.read(f"{at}/camera.json"))
                    pen_camera(camera, cameras[view], f"shader/{name}/{at}")
                    raw = z.read(f"{at}/raw.json")
                    row = trace(json.loads(raw), item, shots)
                    if row["run"] in seen:
                        raise ValueError("光影组出现重复逐刻收据")
                    seen.add(row["run"])
                    samples[key][view] = dict(row, rawSha256=sha256(raw).hexdigest())
                    for t in shots:
                        rel = f"shaded/{key}/{view}/{t:04}.png"
                        data = z.read(f"{at}/{t:04}.png")
                        path = folder/"gallery"/rel
                        if data == (folder/"gallery"/group["folder"]/key/view/path.name).read_bytes():
                            raise ValueError(f"{rel} 与原版画面完全相同，检查光影")
                        path.parent.mkdir(parents=True, exist_ok=True)
                        path.write_bytes(data)
                        rgb(path).close()
                        images[rel] = sha256(data).hexdigest()
    h = sha256()
    for file, checksum in sorted(images.items()):
        h.update(f"{file}/{checksum}\n".encode())
    return dict(renderer="complementary", shots=moments, images=len(images), sha256=h.hexdigest(),
                samples=samples, receipts=receipts, exactRuns=len(seen))
