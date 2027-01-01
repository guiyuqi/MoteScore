"""Reproduce the 0.85.1 exposure manifest and verify the archived observations."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from observer_receipts import check, digest, read, VIEWS
import observer_event as event
from observer_grade import helpers, raw_check
import observer_layers as layers

HOME = ROOT / "dist/studies/layers851"
LEDGER = ROOT / "docs/grading-0851.json"
SHOTS = [183, 192, 213, 219, 223, 224, 225, 226, 227, 228, 234, 243]
WORKS = ("dew85_b", "dew85_c")
LAYERS = {"water": "splash", "spray": "foam"}
# The exact 0.85.0 artifacts deployed in this study. Today's rebuilt versions
# share the same human-readable filenames but have a different compiler stamp.
ORIGINAL_PACKS = {
    "dew85_b": "32137188ca4eaa37577ab9f42e1980f2957ec3e71a2fc76fc0b61b0b9620d294",
    "dew85_c": "a1b2d81ef6a9090eb6b0b0fcba0fdfb7ae2895e6a83539c7a095175ef3d56bdd",
}


def full_pack(root, name):
    path = root / (name + "-1.21.8.zip")
    check(path.is_file() and not path.is_symlink() and sha(path) == ORIGINAL_PACKS[name],
          f"缺少已实拍的原始 0.85.0 包或摘要不同 {path}")
    return path


def source(name):
    return ROOT / "examples" / (name + ".mcfx.json")


def encode(obj):
    return (json.dumps(obj, ensure_ascii=False, allow_nan=False, indent=2) + "\n").encode()


def seal(path, data):
    if path.exists():
        check(path.read_bytes() == data, f"已有封存不同，请勿覆盖 {path}")
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as f:
        f.write(data)


def isolate(name, keep):
    return layers.isolated_source(source(name).read_bytes(), keep, ("dew", "light"))


def exposure_pack(compiler, folder, name, keep):
    return layers.isolate_pack(compiler, folder, isolate(name, keep), policy(folder, name))


def policy(root, name):
    with ZipFile(full_pack(root, name)) as z:
        return json.loads(z.read("mcfx-manifest.json"))["stats"]["deployment"]


ordered = layers.commands


def prepare(compiler, folder, dest):
    """The only write path for the diagnostic packs. Never edit the source examples."""
    folder.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=folder) as tmp:
        root = Path(tmp)
        for name in WORKS:
            archived = dest if (dest / (name + "-1.21.8.zip")).exists() else ROOT / "dist"
            packed = full_pack(archived, name)
            seal(root / packed.name, packed.read_bytes())
            seal(root / "content/mcfx" / source(name).name, source(name).read_bytes())
        with ZipFile(ROOT / "dist/demo-project.zip") as z:
            for k in ("project.json", "src/constellation/pack.mcmeta"):
                seal(root / k, z.read(k))
        plans = {}
        with subprocess.Popen([compiler, "mcp", "--project", root], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
            def call(method, params, notify=False):
                row = dict(jsonrpc="2.0", method=method, params=params)
                if not notify:
                    row["id"] = 1
                process.stdin.write(json.dumps(row).encode() + b"\n")
                process.stdin.flush()
                if not notify:
                    result = json.loads(process.stdout.readline())["result"]
                    check(not result.get("isError"), str(result)[:400])
                    return result
            try:
                call("initialize", dict(protocolVersion="2025-06-18", clientInfo=dict(name="layers", version="1"), capabilities={}))
                call("notifications/initialized", {}, True)
                for name in WORKS:
                    plans[name] = {}
                    for layer, trigger in LAYERS.items():
                        req = dict(id=name, sequence=dict(event=trigger, offsets=[0, 2, 9, 30]))
                        plan = call("tools/call", dict(name="ride_retest", arguments=req))["structuredContent"]
                        event.verify(plan)
                        check(plan["compiler"] == "0.85.0", "请使用冻结的 0.85.0 CLI")
                        plans[name][layer] = plan
            finally:
                process.stdin.close()
        blank = exposure_pack(compiler, root, WORKS[0], None)
        for layer in LAYERS:
            for slot, name in zip("AB", WORKS, strict=True):
                seal(root / layer / f"{slot}.zip", exposure_pack(compiler, root, name, layer))
            seal(root / layer / "C.zip", blank)
        seal(root / "owners.json", encode(plans))
        verify_packs(root)
        for name in WORKS:
            packed = full_pack(root, name)
            seal(dest / packed.name, packed.read_bytes())
        for layer in LAYERS:
            for slot in "ABC":
                f = Path(layer) / f"{slot}.zip"
                seal(dest / f, (root / f).read_bytes())
        seal(dest / "owners.json", encode(plans))


def verify_packs(root):
    plans = read(root / "owners.json")
    for slot, name in zip("AB", WORKS, strict=True):
        track = ordered(full_pack(root, name))
        owners = {}
        for layer, trigger in LAYERS.items():
            p = plans[name][layer]
            event.verify(p)
            check(p["compiler"] == "0.85.0" and p["id"] == name and p["emitters"] == [layer]
                  and p["input_sha256"] == [digest(source(name).read_bytes())]*2
                  and p["windows"][0] == p["windows"][1] and p["target_ordinals"][0] == p["target_ordinals"][1]
                  and p["packets"] == [list(map(len, track))]*2
                  and [(w["event"], w["key"], w["contact"]) for w in p["windows"][0]]
                  == [(trigger, f"k{t}", t) for t in [123, 183, 225]], "逐层发射索引与真源不符")
            for j, rows in enumerate(p["target_ordinals"][0]):
                for t, indices in enumerate(rows):
                    for index in indices:
                        check((t, index) not in owners, "一个粒子被重复计数")
                        owners[t, index] = layer
        for layer in LAYERS:
            for k, keep in [(slot, layer), ("C", None)]:
                path = root / layer / (k+".zip")
                filtered = [[cmd for i, cmd in enumerate(row) if (t,i) not in owners or owners[t,i] == keep]
                             for t,row in enumerate(track)]
                blank = ordered(root / layer / "C.zip")
                check(all((not r or r == f[-len(r):]) for r, f in zip(blank,filtered,strict=True) if keep is None),
                      "背景粒子发生变化")
                filtered = [row + [cmd for i,cmd in enumerate(track[t]) if owners.get((t,i),"-") == keep]
                            for t,row in enumerate(blank)]
                check(ordered(path) == filtered, f"隔离改变了非目标发射 {path}")
                print(name, layer, k, sum(map(len, filtered)), max(map(len,filtered)), flush=True)
    return plans


def sha(path):
    from hashlib import file_digest
    with path.open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


def item(root, path, name, original):
    from observer_receipts import pack_meta
    packets = list(map(len, ordered(path)))
    costs = dict(particle_commands=sum(packets), peak_sites=max(packets),
                 requested_particles=sum(packets), peak_requested=max(packets))
    plan = dict(id=name, compiler="0.85.0", policy=policy(root, name), duration=320)
    check(plan["policy"]["mode"] == "report_only", "复拍需要保留发布档位")
    result = pack_meta(path, dict(id=name, input_sha256=digest(original), packets=packets, near=costs), plan)
    check(max(packets) <= 45 and sum(packets) <= 9138, "实机包超限")
    return result


def items(root):
    main = [item(root, full_pack(root, name), name, source(name).read_bytes()) for name in WORKS]
    groups = dict(full=[*main,main[0]])
    for layer in LAYERS:
        groups[layer] = [
            item(root, root / layer / (slot+".zip"), name, isolate(name, None if slot=="C" else layer))
            for slot,name in zip("ABC",(*WORKS,WORKS[0]),strict=True)]
    check(main[0]["packets"] == main[1]["packets"] and sum(main[0]["packets"]) == 9138,
          "两版逐刻发射预算不同")
    check(groups["water"][2]["sha256"] == groups["spray"][2]["sha256"], "两次底噪的参照包不同")
    return groups


def clocks(root, plans, group, layer):
    """Split all repeated water contacts, including rings still present under the next splash."""
    from collections import Counter
    out = []
    for name in WORKS:
        p = plans[name][layer]
        ordinals = p["target_ordinals"][0]
        track = ordered(full_pack(root, name))
        by = {(t,i):k for k,rows in enumerate(ordinals) for t,ids in enumerate(rows) for i in ids}
        forms = []
        for k in range(3):
            # In a diagnostic capture the two dew-only references remove the
            # carrier; other contacts on this layer are still neighbours.
            pools = [Counter(),Counter()]
            for t, commands in enumerate(track):
                for i, cmd in enumerate(commands):
                    index = by.get((t,i))
                    if index is not None or group == "full":
                        pools[int(index == k)][t,cmd] += 1
            forms.append(tuple(helpers()[0].emissions(c)[0] for c in pools))
        out.append(forms)
    return out


def check_plan(z, renderer, expected, views, live=False):
    check(len(z.namelist()) == len(set(z.namelist())), "档案存在重复文件")
    report = json.loads(z.read("plan.json"))
    check(report["version"] == "1.21.8" and report["views"] == views and report["runs"] == int(live)
          and report["length"] == 400 and report["shots"] == SHOTS and report["lighting"] == "studio"
          and report["deployment"] == "reload" and report["aim"] == 3.15
          and report.get("renderer", "vanilla") == renderer, "复测曝光条件不一致")
    for a, b in zip(report["packs"], expected, strict=True):
        check(a["id"] == b["id"] and a["sha256"] == b["sha256"] and a["duration"] == 320
              and a["loop"] is False and a["score"] == b["namespace"] and a["function"] == b["namespace"]+":spawn"
              and a["costs"] == {k:b["near"][k] for k in ("particle_commands", "peak_sites")},
              "采集包次序、修订或成本变化")


def camera(z, prefix, view):
    from observer_receipts import CAMERAS
    cam = json.loads(z.read(prefix+"camera.json"))
    check(tuple(cam[k] for k in ("x","y","z","yaw","pitch")) == CAMERAS[VIEWS.index(view)]
          and cam["dimension"] == "minecraft:overworld" and cam["gamemode"] == "SPECTATOR", "机位与标定不符")
    return cam


def archive_path(root, mode, group):
    return (root if group == "full" else root / group) / mode / "profile.zip"


def check_archive(root, mode, group, info, seen):
    path = archive_path(root, mode, group)
    views = list(VIEWS) if group == "full" else ["detail"]
    report = dict(profile=sha(path), passes=[], alerts=[])
    with ZipFile(path) as z:
        check_plan(z,"vanilla" if mode=="vanilla" else "complementary", info, views)
        for view in views:
            for slot, pack in zip("ABC",info,strict=True):
                prefix = f"{slot}/{view}/exact/"
                camera(z,prefix,view)
                data = z.read(prefix+"raw.json")
                raw = json.loads(data)
                raw_check(raw,pack,dict(packets=pack["packets"],ticks=SHOTS,duration=320,tail=80))
                run = raw["plan"]["id"]
                check(run and run not in seen, "轮次重复")
                seen.add(run)
                peak = max(s["alive"] for s in raw["samples"])
                report["passes"].append(dict(slot=slot,view=view,run=run,peak=peak,pack=pack["sha256"],raw=digest(data)))
                check(not raw["serverProbe"]["dropped"], "服务器刻记录有缺失")
                if peak > 488:
                    report["alerts"].append(dict(run=run,peak=peak))
                check({n for n in z.namelist() if n.startswith(prefix) and n.endswith(".png")} ==
                      {prefix+f"{t:04}.png" for t in SHOTS}, "定格时间不完整")
    return report


def folders(root, mode, plans, info, seen, dest):
    """A/B/A on four lenses; foreground A/B and two independent carrier-only controls on detail."""
    from contextlib import ExitStack
    archives = {g: check_archive(root,mode,g,packs,seen) for g,packs in info.items()}
    frames, isolated, references = [], [], []
    pairs = {layer: [p[layer]["windows"][0] for p in (plans[w] for w in WORKS)] for layer in LAYERS}
    positions = {(g, layer):clocks(root,plans,g,layer) for g in info for layer in LAYERS if g in ("full",layer)}
    with ExitStack() as stack:
        sources = {g:stack.enter_context(ZipFile(archive_path(root,mode,g))) for g in info}
        for view in VIEWS:
            cams = {g:camera(z, f"A/{view}/exact/", view) for g,z in sources.items()
                    if g=="full" or view=="detail"}
            for t in SHOTS:
                pics = {}
                for g,cam in cams.items():
                    z = sources[g]
                    group = []
                    for slot in "ABC":
                        data = z.read(f"{slot}/{view}/exact/{t:04}.png")
                        name = f"{mode}-{g}-{view}-{t}-{slot}.png"
                        if dest:
                            seal(dest/name, data)
                        archives[g].setdefault("images",{})[name] = digest(data)
                        group.append(layers.rgb(data))
                    pics[g] = group
                if view == "detail":
                    import numpy as np
                    controls = [pics[g][2] for g in LAYERS]
                    difference = np.max(np.abs(controls[0].astype(np.int16)-controls[1]),axis=2)
                    references.append(dict(tick=t,changed=int((difference>32).sum()),
                                           mean=round(float(difference.mean()),6)))
                for layer in LAYERS:
                    for index in ([1,2] if t >= 219 else [1]):
                        windows = [w[index] for w in pairs[layer]]
                        offset = t - windows[0]["contact"]
                        for g in ("full",layer) if view=="detail" else ("full",):
                            entry = layers.measure(windows,[p[index] for p in positions[g,layer]],
                                                   cams[g],view,offset,pics[g] if g=="full" else pics[g][:2],
                                                   None if g=="full" else controls)
                            (frames if g=="full" else isolated).append(entry)
    check(len(frames)==168 and len(isolated)==42 and sum(len(a["images"]) for a in archives.values())==216,
          "需完整的定格网格")
    return dict(archives=archives, production=layers.breakdown(frames),
                isolation=layers.breakdown(isolated),reference_noise=references)


def live_record(root, packs, seen):
    from observer_receipts import telemetry
    report = root / "live"
    path = report / "timing.zip"
    runs = []
    with ZipFile(path) as z:
        check_plan(z,"vanilla",packs,["detail"],True)
        for slot, p in zip("ABC",packs,strict=True):
            prefix = f"{slot}/detail/live-1/"
            camera(z,prefix,"detail")
            data = z.read(prefix+"raw.json")
            raw = json.loads(data)
            key = raw["plan"]["id"]
            check(key and key not in seen and not raw["serverProbe"]["dropped"], "实时轮次重复或采样缺失")
            seen.add(key)
            live = telemetry(raw,"live",dict(length=400),p)
            runs.append(dict(slot=slot,run=key,raw=digest(data),peak=max(s["alive"] for s in raw["samples"]),**live))
    return dict(profile=sha(path), anomaly=sha(report/"anomaly.json"), runs=runs,
                alerts=sum(r["stalls"]+r["client_incidents"] for r in runs))


def analyze(root, dest=None):
    plans = verify_packs(root)
    info = items(root)
    seen = set()
    sides = {key:folders(root,key,plans,info,seen,dest) for key in ("vanilla","shader")}
    live = live_record(root,info["full"],seen)
    server = root / "server-clock"
    clock = read(server / "index.json")
    check(seen == set(clock["tracked"]) and len(seen) == 39 and
          set(clock["alignment"]) == {r["run"] for r in live["runs"]}, "缺少时钟或重复计数")
    exact = [r for side in sides.values() for g in side["archives"].values() for r in g["passes"]]
    for row in exact + live["runs"]:
        record = clock["tracked"][row["run"]]
        check(record["ticks"] == 400 and record["rawSha256"] == row["raw"], "服务器索引和实拍数据不同")
    live.update(alignment=clock["alignment"], clock_index=sha(server / "index.json"),
                clock_sums=sha(server / "SHA256SUMS"))
    pair = layers.paired({"vanilla":sides["vanilla"]["production"],"complementary":sides["shader"]["production"]})
    blocked = list(pair["blocked"])
    if live["alerts"] or any(r["peak"]>488 for r in live["runs"]) or any(
            g["alerts"] for mode in sides.values() for g in mode["archives"].values()):
        blocked.append("performance")
    return dict(format="mcfx-observer-layers-v1", originals={w:sha(source(w)) for w in WORKS},
                owners=sha(root/"owners.json"), ticks=SHOTS, views=list(VIEWS), live=live,
                modes=sides, blocked=blocked, recommendation=None if blocked else "review_candidate",
                followup=pair["followup"], passes=len(seen))


def page_bytes(report):
    template = Path(__file__).with_name("layers851.html").read_text(encoding="utf8")
    payload = json.dumps(report, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
    page = template.replace("__LAYERS__",payload.replace("</","<\\/"))
    return page.encode("utf8")


def validate_gallery(folder: Path, ledger: dict):
    """Verify the packaged offline reader and every independent exposure."""
    check(ledger["format"] == "mcfx-observer-layers-v1" and ledger["ticks"] == SHOTS
          and ledger["views"] == list(VIEWS) and ledger["passes"] == 39
          and set(ledger["modes"]) == {"vanilla", "shader"}, "实拍记录格式或曝光条件错误")
    expected = set()
    check(folder.is_dir() and not folder.is_symlink(), "缺少分层画廊")
    for mode, side in ledger["modes"].items():
        check(set(side["archives"]) == {"full", *LAYERS}, "缺少合成或隔离组")
        for group, archive in side["archives"].items():
            views = VIEWS if group == "full" else ("detail",)
            names = {f"{mode}-{group}-{view}-{t}-{slot}.png"
                     for view in views for t in SHOTS for slot in "ABC"}
            check(set(archive["images"]) == names, "图层、机位或时刻缺失")
            for name, value in archive["images"].items():
                path = folder / name
                check(path.is_file() and not path.is_symlink() and sha(path) == value,
                      f"缺失或不同的原始帧 {name}")
            expected.update(names)
    check(len(expected) == 432 and {p.name for p in folder.iterdir()} == expected | {"index.html"},
          "画廊不是完整的 432 张实拍与索引")
    index = folder / "index.html"
    check(index.is_file() and not index.is_symlink() and index.read_bytes() == page_bytes(ledger),
          "画廊索引与原始记录不同")
    return True


def publish(report, dest):
    (dest / "index.html").write_bytes(page_bytes(report))
    validate_gallery(dest, report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", action="store_true")
    mode.add_argument("--preflight", action="store_true")
    mode.add_argument("--publish", action="store_true")
    parser.add_argument("--compiler", type=Path)
    parser.add_argument("--scratch", type=Path, default=ROOT.parent / ".research/bell86/mcp")
    args = parser.parse_args()
    if args.prepare:
        check(args.compiler, "请传入冻结的 0.85.0 CLI")
        prepare(args.compiler, args.scratch, HOME)
    elif args.preflight:
        verify_packs(HOME)
        items(HOME)
        print("两版真源和隔离包校验通过")
    else:
        dest = HOME / "gallery" if args.publish else None
        report = analyze(HOME,dest)
        if dest:
            seal(LEDGER,encode(report))
            publish(report,dest)
        check(report == read(LEDGER), "实拍与封存报告有差异")
        print(report["passes"], report["blocked"], report["followup"])
