"""Optional workspace adapter. The standalone mcfx binary has no Python dependency."""
from contextlib import ExitStack
import json
import hashlib
import os
from pathlib import Path
import re
import posixpath
import shutil
import subprocess
import sys
import tempfile
import zipfile
import build_cache
import release_cache
import gallery_release

ROOT = Path(__file__).resolve().parent
TOOLS = ROOT.parent
CACHE = TOOLS / ".research"
SKIM93 = ("skim93","touch93","tap93","pair93","chime93","yz93_a","yz93_b","yz93_c")
WING92 = ("wing92","split92","arc92","fork92","join92","sy92_a","sy92_b","sy92_c")
SWALLOW91 = ("swal91","pass91","yield91","ring91","meet91","gy91_a","gy91_b","gy91_c")
FLOCK90 = ("flock90","solo90","boat90","line90","gust90","hc90_a","hc90_b","hc90_c")
BLOOM89 = ("bloom89","bud89","light89","open89","wave89","pf89_a","pf89_b","pf89_c")
PUFF88 = ('puff88','tuft88','ink88','lamp88','bend88','hl88_a','hl88_b','hl88_c')
HALL87 = ('hall87','gust87','air87','fade87','relay87','chm87_a','chm87_b','chm87_c')
BELL86 = ('bell86', 'tone86', 'drive86', 'tempo86', 'share86', 'shw86_a', 'shw86_b', 'shw86_c')
RAIN85 = ('rain85', 'drop85', 'chime85', 'trio85', 'pace85', 'dew85_a', 'dew85_b', 'dew85_c')
PEARL84 = ('pearl84', 'skip84', 'tip84', 'three84', 'heft84', 'win84_a', 'win84_b', 'win84_c')
SKIFF83 = ('skiff83', 'dip83', 'join83', 'flap83', 'pond83', 'fly83_a', 'fly83_b', 'fly83_c')
FERRY82 = ('ferry82', 'mote82', 'glow82', 'warm82', 'touch82', 'den82_a', 'den82_b', 'den82_c')
LAMP81 = ('lamp81', 'wick81', 'pool81', 'hues81', 'gaze81', 'qiu81_a', 'qiu81_b', 'qiu81_c')
AUTUMN80 = ('maple80', 'red80', 'link80', 'vein80', 'relay80', 'ju80_a', 'ju80_b', 'ju80_c')
FROST79 = ('frost79', 'petal79', 'pin79', 'touch79', 'tint79', 'lu79_a', 'lu79_b', 'lu79_c')
SNOW78 = ('snow78', 'ear78', 'sync78', 'wave78', 'shed78', 'zhu78_a', 'zhu78_b', 'zhu78_c')
REED77 = ('reed77', 'sprig77', 'bend77', 'trio77', 'drift77', 'liu77_a', 'liu77_b', 'liu77_c')
WILLOW76 = ('willow', 'twig76', 'slow76', 'turn76', 'lend76', 'liu_a', 'liu_b', 'liu_c')
KITE75 = ('kite75', 'silk75', 'line75', 'pair75', 'blank75', 'fin_a', 'fin_b', 'fin_c')
LEAP74 = ('yue74', 'yi74', 'line74', 'dash74', 'share74', 'fish_a', 'fish_b', 'fish_c')
EDGE73 = ("hui73", "hua73", "thin73", "tip73", "loan73", "edge_a", "edge_b", "edge_c")
SWIFT72 = ("yan72", "lue72", "dash72", "flick72", "pace72", "swift_a", "swift_b", "swift_c")
NEW71 = ("xing71", "lv71", "lan_a", "lan_b", "lan_c", "join71", "gap71", "edge71", "rush_b", "rush_c")
CLOUD71 = (*NEW71[:8], "dian_c", *NEW71[8:])
PEN70 = ("lan70", "ye70", "dian_a", "dian_b", "dian_c", "line70", "press70", "light70")
BRUSH69 = ("dian69", "bai69", "koi_a", "koi_b", "koi_c", "red69", "tri69", "mist69", "moon69")
BRUSH_STUDY = (*BRUSH69[:8], "flow_a", "flow_c", "moon69")
INK68 = ("koi68", "solo68", "flow_a", "flow_b", "flow_c", "ember68", "trace68", "cross68")
STREAMS = ("flow67", "pass67", "deng_a", "deng_b", "deng_c", "line67", "queue67", "meet67")
LANTERNS = ("deng66", "dual66", "bin_a", "bin_b", "bin_c", "bank66", "ring66", "depth66")
BINDI = ("bin65", "duo65", "hua_a", "hua_b", "hua_c", "late65", "pair65", "space65")
BLOSSOM = ("hua64", "chu64", "lot_a", "lot_b", "lot_c", "ripple6", "star64", "petal64")
LOTUS = ("slian", "yiban", "pour_a", "pour_b", "pour_c", "ring63", "mark63", "silk63")
BAMBOO = ("tingzhu", "yiqing", "slip_a", "slip_b", "slip_c", "edge62", "spin62", "flow62")
EAVES = ("yanyu", "yudi", "pond_a", "pond_b", "pond_c", "wall61", "slip61", "leaf61")
CONTACT = ("dianbo", "yidi", "xy_a", "xy_b", "xy_c", "spark60", "rain60", "veil60")
MIRROR = ("xianyue", "yuebai", "mz_a", "mz_b", "mingzhu", "lamp59", "stars59", "bird59")
EXAMPLES = (*SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73, *SWIFT72, *NEW71, *PEN70, *BRUSH69, *INK68, *STREAMS, *LANTERNS, *BINDI, *BLOSSOM, *LOTUS, *BAMBOO, *EAVES, *CONTACT, *MIRROR, "ring", "orbit", "nova", "wisp", "arc", "sigil", "crystal", "bloom", "glyph", "orrery", "burst", "rise", "abyss", "fall", "petal", "petal_s", "wing", "airwing", "flora", "glow", "glint", "pollen", "huifeng","breeze","orbs_a","orbs_b","orbs","wind58","leaf58","pull58","yuyu","shuyu","beads_a","beads_b","beads","pop57","ember57","edge57","luoyu","yiling","tuzhu_a","tuzhu_b","tuzhu","liuyu","yihen","orb_a","orb_b","orb","luan","suling","whelp_a","whelp_b","whelp","crane","egret","glanceb","glance","coil","brush","dragon","inkline","tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","wake","wake_p","nectar","starlet", "eddy", "aroma", "rain", "twinkle", "scent", "meteor", "vesper", "zephyr", "ever", "six", "gleam", "aster", "bow", "pearl", "crown", "lune", "dew", "tempo", "line", "even", "chime", "river", "reed", "home", "drift", "firefly", "ember", "stars", "gilt", "fleck", "scales", "fan", "silk", "halo")
EXAMPLE = ROOT / "examples/ring.mcfx.json"
ASTRAL_PATTERNS = ("dial", "plume", "facet")
TWINS = {"twins": "fxtwins", "twins_shift": "fxshift", "twins_smart": "fxsmart"}
SKYFALL = EXAMPLE.with_name("skyfall.scene.json")
ABYSS_POLICY = EXAMPLE.parent / "profiles/abyss.budget.json"
sys.path.insert(0, str(TOOLS / "servers"))
import server_test
import versions


def cargo(*args, desktop=False, offline=False, cross_lib=None, capture=False):
    env = os.environ.copy()
    env.setdefault("CARGO_INCREMENTAL", "0")
    env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    local = CACHE / "rust/bin"
    if (local / "cargo").is_file():
        env["PATH"] = str(local) + os.pathsep + env["PATH"]
        env["CARGO_HOME"] = str(CACHE / "cargo-home")
    if not shutil.which("cargo", path=env["PATH"]):
        sys.exit("需要 Rust 工具链，或直接运行独立的 mcfx 可执行文件。")
    env["CARGO_TARGET_DIR"] = str(build_cache.target_root(CACHE) / "particle-target")
    if cross_lib is not None:
        mingw = CACHE / "mingw/usr"
        linker = CACHE / "rust/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
        if not linker.is_file() or not (cross_lib / "libmsvcrt.a").is_file():
            sys.exit("需要本地 rust-lld 和 Windows Rust GNU 工具链的 lib/self-contained 目录")
        env["PATH"] = str(mingw / "bin") + os.pathsep + env["PATH"]
        # Rust's crt2.o calls _onexit. The other MinGW runtime redirects it
        # back to atexit, causing recursion before the window opens.
        flags = ["-C", "linker-flavor=ld.lld", "-C", f"linker={linker}",
                 "-C", "link-self-contained=yes", "-L", f"native={cross_lib}",
                 "-L", f"native={mingw / 'x86_64-w64-mingw32/lib'}"]
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    if desktop and args[0] == "test":
        env["CARGO_TARGET_DIR"] = str(build_cache.target_root(CACHE) / "studio-test")
        env["CARGO_PROFILE_DEV_DEBUG"] = "0"
    manifest = (ROOT / "desktop" if desktop else ROOT) / "Cargo.toml"
    if offline:
        env["CARGO_NET_OFFLINE"] = "true"
    command = ["cargo", args[0], "--locked", "--manifest-path", manifest, *args[1:]]
    if capture:
        return subprocess.check_output(command, env=env)
    subprocess.run(command, env=env, check=True)


def archive_pack(pack):
    archive = pack.with_name(pack.name + ".zip")
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for p in sorted(pack.rglob("*")):
            if p.is_file():
                if pack.name in ("sy921-1.21.8", *(f"{id}-1.21.8" for id in (*SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73, *SWIFT72, *NEW71, *PEN70, *BRUSH69, *INK68, *STREAMS, *LANTERNS, *BINDI, *BLOSSOM, *LOTUS, *BAMBOO, *EAVES, *CONTACT, *MIRROR)), "huifeng-1.21.8","breeze-1.21.8","orbs_a-1.21.8","orbs_b-1.21.8","orbs-1.21.8","wind58-1.21.8","leaf58-1.21.8","pull58-1.21.8","yuyu-1.21.8","shuyu-1.21.8","beads_a-1.21.8","beads_b-1.21.8","beads-1.21.8","pop57-1.21.8","ember57-1.21.8","edge57-1.21.8","luoyu-1.21.8","yiling-1.21.8","tuzhu_a-1.21.8","tuzhu_b-1.21.8","tuzhu-1.21.8","liuyu-1.21.8","yihen-1.21.8","orb_a-1.21.8","orb_b-1.21.8","orb-1.21.8","luan-1.21.8","suling-1.21.8","whelp_a-1.21.8","whelp_b-1.21.8","whelp-1.21.8","crane-1.21.8","egret-1.21.8","glanceb-1.21.8","glance-1.21.8","coil-1.21.8","brush-1.21.8","tide_r-1.21.8","tide-1.21.8","dragon-1.21.8","inkline-1.21.8","carp_n-1.21.8","carp-1.21.8","petal-1.21.8", "petal_s-1.21.8","wing-1.21.8","airwing-1.21.8","flora-1.21.8","glow-1.21.8","glint-1.21.8","pollen-1.21.8","jin_p-1.21.8","bai_p-1.21.8","wake_p-1.21.8","jin-1.21.8","bai-1.21.8","wake-1.21.8","shoal-1.21.8","koi-1.21.8","nectar-1.21.8","starlet-1.21.8","eddy-1.21.8","aroma-1.21.8","rain-1.21.8","twinkle-1.21.8","scent-1.21.8","meteor-1.21.8","vesper-1.21.8","zephyr-1.21.8","ever-1.21.8","six-1.21.8","gleam-1.21.8","aster-1.21.8","bow-1.21.8","pearl-1.21.8","crown-1.21.8","lune-1.21.8","dew-1.21.8","tempo-1.21.8","even-1.21.8","line-1.21.8","chime-1.21.8","river-1.21.8","reed-1.21.8","home-1.21.8","drift-1.21.8","firefly-1.21.8","ember-1.21.8","stars-1.21.8","gilt-1.21.8","fleck-1.21.8","scales-1.21.8","fan-1.21.8","silk-1.21.8","halo-1.21.8"):
                    # Keep the byte identity used by the Observer captures on rebuild.
                    entry = zipfile.ZipInfo(p.relative_to(pack).as_posix())
                    entry.create_system = 3
                    z.writestr(entry, p.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
                else:
                    z.write(p, p.relative_to(pack))
    return archive


def retain_screen_capture(target, name, replacement_sha):
    """An unpacked study has its measured ZIP in dist until the first rebuild."""
    series = next((key for key, names in (
        ("leap74", LEAP74), ("kite75", KITE75), ("willow76", WILLOW76), ("reed77", REED77), ("snow78", SNOW78), ("frost79", FROST79), ("autumn80", AUTUMN80), ("lamp81", LAMP81), ("ferry82", FERRY82), ("skiff83", SKIFF83), ("pearl84", PEARL84), ("rain85", RAIN85), ("bell86", BELL86), ("hall87", HALL87), ("puff88", PUFF88), ("bloom89", BLOOM89), ("flock90", FLOCK90), ("swallow91", SWALLOW91), ("wing92", WING92), ("skim93", SKIM93)
    ) if name in names), None)
    if not series or not target.is_file():
        return
    study = target.parent / "studies" / series
    if not study.is_dir():
        return
    raw = target.read_bytes()
    previous = hashlib.sha256(raw).hexdigest()
    if previous == replacement_sha:
        return
    for plan in sorted(study.glob("*/plan.json")):
        if not plan.is_file():
            continue
        if not any(p["id"] == name and p["sha256"] == previous
                   for p in json.loads(plan.read_bytes())["packs"]):
            continue
        folder = plan.parent / "legacy"
        saved = folder / target.name
        if folder.resolve() != folder.absolute() or saved.is_symlink():
            raise ValueError(f"实测档案目录不能包含链接 {saved}")
        folder.mkdir(exist_ok=True)
        if saved.exists():
            if saved.read_bytes() != raw:
                raise ValueError(f"实测档案与待替换的原包不符 {saved}")
        else:
            with saved.open("xb") as stream:
                stream.write(raw)


def build_examples(exe, names, dist, force=False):
    """One small receipt per example. Never trust a marker without rehashing the ZIP."""
    names = tuple(dict.fromkeys(names))
    for name in names:
        if name not in EXAMPLES:
            sys.exit(f"未知作品 {name}，请选择 {' '.join(EXAMPLES)}")
        if not re.fullmatch(r"[a-z0-9_]{1,7}", name):
            raise ValueError(f"独立样例的命名空间 fx{name} 无效，作品编号限 7 个小写字母、数字或下划线")
    marker_dir = CACHE / "mcfx-example-keys"
    marker_dir.mkdir(exist_ok=True)
    compiler = hashlib.sha256(exe.read_bytes()).digest()
    for name in names:
        src = EXAMPLE.with_name(f"{name}.mcfx.json")
        data = src.read_bytes()
        version = versions.normalize(json.loads(data)["minecraft_version"])
        stem = f"{name}-{version}"
        target = dist / f"{stem}.zip"
        marker = marker_dir / f"{stem}.txt"
        key = hashlib.sha256(b"mcfx-archive-v1" + compiler + stem.encode() + data).hexdigest()
        if not force and marker.is_file() and target.is_file():
            expected = key.encode() + b" " + hashlib.sha256(target.read_bytes()).hexdigest().encode()
            if marker.read_bytes() == expected:
                print(f"复用 {target}")
                continue
        with tempfile.TemporaryDirectory(dir=dist) as tmp:
            pack = Path(tmp) / stem
            cmd = [exe, "build", src, "--namespace", f"fx{name}", "--out", pack]
            subprocess.run(cmd, check=True)
            subprocess.run([*cmd, "--check"], check=True)
            archive = archive_pack(pack)
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            if data != src.read_bytes():
                sys.exit(f"作品在编译时发生变更，请重试 {name}")
            retain_screen_capture(target, name, digest)
            archive.replace(target)
            marker.write_bytes(f"{key} {digest}".encode())
            print(target)


def portable_start(text):
    """Keep quick-start links usable in the checkout and in the two portable editions."""
    def relocate(match):
        path = match[1]
        if path in ("MCP.md", "PUBLISH.md") or path.startswith(("#", "https:", "http:")):
            return match[0]
        if path == "../observer-adapter/MEMORY.md":
            path = "docs/MEMORY.md"
        elif path.startswith("../examples/"):
            path = path.removeprefix("../")
        elif path.startswith("../dist/studies/"):
            group, _, target = path.removeprefix("../dist/studies/").partition("/")
            path = "observation/" + group + "/" + target.removeprefix("gallery/")
            if group in ("fidelity871","risk861","layers851","rhythm841","visibility831","adaptive821", "inspect811"):
                owner = {"fidelity871":"puff88","risk861":"hall87","layers851":"bell86","rhythm841":"rain85","visibility831":"pearl84","adaptive821":"skiff83","inspect811":"ferry82"}[group]
                path = f"observation/{owner}/previous/" + target.removeprefix("gallery/")
            if path == "observation/clock/save/index.html":
                path = "observation/clock/save.html"
        elif path.startswith("images/"):
            path = "workflow/" + path.removeprefix("images/")
        elif "/" not in path:
            path = "docs/" + path
        return "](" + path + ")"

    return re.sub(r"\]\(([^)]+)\)", relocate, text)


def portable_mcp(text):
    """The portable edition moves the MCP guide one level above docs."""
    text = text.replace("](../examples/", "](examples/")
    text = text.replace("](../dist/studies/skim93/gallery/", "](observation/skim93/")
    text = text.replace("](../dist/studies/wing92/gallery/", "](observation/wing92/")
    text = text.replace("](../dist/studies/swallow91/gallery/", "](observation/swallow91/")
    text = text.replace("](../dist/studies/flock90/gallery/", "](observation/flock90/")
    text = text.replace("](../dist/studies/bloom89/gallery/", "](observation/bloom89/")
    text = text.replace("](../dist/studies/puff88/gallery/", "](observation/puff88/")
    text = text.replace("](../dist/studies/hall87/gallery/", "](observation/hall87/")
    text = text.replace("](../dist/studies/fidelity871/gallery/", "](observation/puff88/previous/")
    text = text.replace("](../dist/studies/risk861/gallery/", "](observation/hall87/previous/")
    text = text.replace("](../dist/studies/bell86/gallery/", "](observation/bell86/")
    text = text.replace("](../dist/studies/rain85/gallery/", "](observation/rain85/")
    text = text.replace("](../dist/studies/layers851/gallery/", "](observation/bell86/previous/")
    text = text.replace("](../dist/studies/rhythm841/gallery/", "](observation/rain85/previous/")
    text = text.replace("](../dist/studies/pearl84/gallery/", "](observation/pearl84/")
    text = text.replace("](../dist/studies/visibility831/gallery/", "](observation/pearl84/previous/")
    text = text.replace("](../dist/studies/skiff83/gallery/", "](observation/skiff83/")
    text = text.replace("](../dist/studies/adaptive821/gallery/", "](observation/skiff83/previous/")
    text = text.replace("](../dist/studies/ferry82/gallery/", "](observation/ferry82/")
    text = text.replace("](../dist/studies/inspect811/gallery/", "](observation/ferry82/previous/")
    text = text.replace("](../dist/studies/lamp81/gallery/", "](observation/lamp81/")
    for doc in ("WAKE93.md","TRAIL921.md","OBSERVER93.md","playback-0930.json","trails-0921.json","SWARM92.md","FRAMING.md","OBSERVER92.md","framing-0911.json","playback-0920.json","ENCOUNTER91.md", "OCCLUSION.md", "OBSERVER91.md", "occlusion-0901.json", "playback-0910.json", "FLIGHT90.md", "ISOLATION.md", "OBSERVER90.md", "isolation-0891.json", "playback-0900.json", "TIMELINE.md", "PHASE.md", "OBSERVER89.md", "stems-0890.json", "grading-0881.json", "playback-0890.json", "COMPONENTS.md", "FIDELITY.md", "CACHE.md", "grading-0871.json", "playback-0880.json", "MODULATION.md", "RISK.md", "grading-0861.json", "playback-0870.json", "PARAMETERS.md", "LAYERS.md", "grading-0851.json", "playback-0860.json", "RESPONSE-CLIPS.md", "RHYTHM.md", "grading-0841.json", "playback-0850.json", "REPLAY.md", "VISIBILITY.md", "grading-0831.json", "playback-0840.json", "RIDE.md", "ADAPTIVE.md", "grading-0821.json", "playback-0830.json", "VANILLA.md", "REFINE.md", "COLOR.md", "ANOMALY.md", "grading-0810.json", "grading-0811.json", "grading-0820.json", "INSPECTION.md", "UNIFIED.md"):
        text = text.replace(f"]({doc})", f"](docs/{doc})").replace(f"]({doc}#", f"](docs/{doc}#")
    return text


def portable_observer(text):
    notes = text.replace("../../particle-engine/examples/", "../examples/")
    # The MCP entry point sits at the root, unlike other manuals.
    notes = notes.replace("../../particle-engine/docs/MCP.md", "../MCP.md")
    notes = notes.replace("../../particle-engine/docs/", "")
    notes = notes.replace("[shaders.py](shaders.py)", "`mc-tools/servers/observer/shaders.py`")
    notes = ("[剪水与轻沾](../observation/skim93/index.html) · [运动事件](WAKE93.md) · [局部余辉修正](TRAIL921.md)\n\n"
             "[燕阵与分飞](../observation/wing92/index.html) · [群体分合](SWARM92.md) · [多视角留白](FRAMING.md)\n\n"
             "[双燕与擦肩](../observation/swallow91/index.html) · [群体交会](ENCOUNTER91.md) · [多视角遮挡](OCCLUSION.md)\n\n"
             "[归雁与孤鸿](../observation/flock90/index.html) · [群体空间动画](FLIGHT90.md) · [采样保护](ISOLATION.md)\n\n"
             "[花潮与初蕾](../observation/bloom89/index.html) · [组件时间轴](TIMELINE.md) · [同阶段复测](PHASE.md)\n\n"
             "[蒲风与一絮](../observation/puff88/index.html) · [组件编排](COMPONENTS.md) · [双环境保真](FIDELITY.md) · [磁盘与缓存](CACHE.md)\n\n"
             "[风过长廊与一阵风](../observation/hall87/index.html) · [共享调制](MODULATION.md) · [寿命风险](RISK.md)\n\n"
             "[风铃原版与光影对照](../observation/bell86/index.html) · [事件参数与节奏](PARAMETERS.md) · [分层复测](LAYERS.md)\n\n"
             "[听雨原版与光影对照](../observation/rain85/index.html) · [多图层事件片段](RESPONSE-CLIPS.md) · [三次触水复测](RHYTHM.md)\n\n"
             "[跳珠原版与光影对照](../observation/pearl84/index.html) · [运动挂点与多次触发](REPLAY.md) · [事件定向复测](VISIBILITY.md)\n\n"
             "[蜓戏原版与光影对照](../observation/skiff83/index.html) · [共享轨迹](RIDE.md) · [双环境调色复测](ADAPTIVE.md)\n\n"
             "[渡萤原版与光影对照](../observation/ferry82/index.html) · [局部复测](INSPECTION.md) · [统一光色](UNIFIED.md)\n\n"
             "[枫灯原版与光影对照](../observation/lamp81/index.html) · [呈现与帧同步](PACING.md)\n\n"
             "[染秋原版与光影对照](../observation/autumn80/index.html) · [外观与异常诊断](ANOMALY.md)\n\n"
             "[霜菊原版与光影对照](../observation/frost79/index.html) · [多人投递基线](VANILLA.md)\n\n"
             "[芦雪原版与光影对照](../observation/snow78/index.html) · [运行环境隔离](ISOLATION.md)\n\n"
             "[风柳原版与光影对照](../observation/willow76/index.html) · [同包复测和停顿诊断](../observation/pulse751/index.html)\n\n"
             "[直接观看纸鸢原版与光影对照](../observation/kite75/index.html)\n\n"
             "可从实机画廊打开各版实录。下列采集命令需另备完整 Observer 开发工作区。\n\n" + notes)
    notes = notes.replace("[mod](mod)", "`mc-tools/servers/observer/mod`")
    notes = notes.replace("[实机对照](../../particle-engine/dist/studies/practice/index.html)",
                          "工作区实机对照 `dist/studies/practice/index.html`")
    notes = notes.replace("[工作区对照](../../particle-engine/dist/studies/melee/index.html)",
                          "工作区对照 `dist/studies/melee/index.html`")
    return notes


def windows_guide(path):
    """Adapt workspace-only paths for the portable Windows edition."""
    observer = "../docs/OBSERVER.md" if path.parent == EXAMPLE.parent else "OBSERVER.md"
    text = path.read_text(encoding="utf-8").replace("../../servers/observer/README.md", observer)
    if path.name in {"CLOUD71.md", "TEMPORAL.md", "TEMPORAL-ENGINE.md", "PEN.md", "PEN70.md", "BRUSH69.md", "BRUSH.md", "VISION.md", "INK68.md", "RIG.md", "CHOREO.md", "POSE.md", "RETARGET.md", "PLUME.md", "FEATHER.md",
                     "FALL.md", "WIND.md", "MIRROR.md", "CONTACT.md", "EAVES.md", "INDEPENDENT.md", "BAMBOO.md", "SURFACE.md", "BLOSSOM.md", "LOTUS.md", "EVENT-ANIMATION.md", "TWINS65.md", "GROUP-EDIT.md", "EVENT-GROUPS.md", "LANTERN66.md", "SPATIAL.md", "GUIDANCE.md", "STREAM67.md"}:
        text = ("> 本文记录原版本的制作流程。多机位逐帧操作适用于开发工作区中的完整画廊。"
                "往期短片可通过画廊获取，所有作品均可在 Studio 里编辑。\n\n" + text)
    for group in ("rig", "choreo", "retarget", "pose", "plume", "feather", "fall","wind","mirror","contact","eaves","bamboo","lotus","blossom","twins65","lantern66","stream67","ink68","brush69","pen70","cloud71","swift72","edge73","leap74","kite75","willow76"):
        text = text.replace(f"../dist/studies/{group}/gallery/", f"../observation/{group}/")
    text = text.replace("../dist/studies/pacing801/", "../observation/pacing801/")
    text = text.replace("../dist/studies/skim93/gallery/", "../observation/skim93/")
    text = text.replace("../dist/studies/wing92/gallery/", "../observation/wing92/")
    text = text.replace("../dist/studies/swallow91/gallery/", "../observation/swallow91/")
    text = text.replace("../dist/studies/flock90/gallery/", "../observation/flock90/")
    text = text.replace("../dist/studies/bloom89/gallery/", "../observation/bloom89/")
    text = text.replace("../dist/studies/puff88/gallery/", "../observation/puff88/")
    text = text.replace("../dist/studies/hall87/gallery/", "../observation/hall87/")
    text = text.replace("../dist/studies/fidelity871/gallery/", "../observation/puff88/previous/")
    text = text.replace("../dist/studies/risk861/gallery/", "../observation/hall87/previous/")
    text = text.replace("../dist/studies/bell86/gallery/", "../observation/bell86/")
    text = text.replace("../dist/studies/rain85/gallery/", "../observation/rain85/")
    text = text.replace("../dist/studies/layers851/gallery/", "../observation/bell86/previous/")
    text = text.replace("../dist/studies/rhythm841/gallery/", "../observation/rain85/previous/")
    text = text.replace("../dist/studies/pearl84/gallery/", "../observation/pearl84/")
    text = text.replace("../dist/studies/visibility831/gallery/", "../observation/pearl84/previous/")
    text = text.replace("../dist/studies/skiff83/gallery/", "../observation/skiff83/")
    text = text.replace("../dist/studies/adaptive821/gallery/", "../observation/skiff83/previous/")
    text = text.replace("../dist/studies/ferry82/gallery/", "../observation/ferry82/")
    text = text.replace("../dist/studies/inspect811/gallery/", "../observation/ferry82/previous/")
    text = text.replace("../dist/studies/lamp81/gallery/", "../observation/lamp81/")
    text = text.replace("../dist/studies/lamp81/", "../observation/lamp81/")
    text = text.replace("../dist/studies/autumn80/gallery/", "../observation/autumn80/")
    text = text.replace("../dist/studies/autumn80/", "../observation/autumn80/")
    text = text.replace("../dist/studies/frost79/gallery/", "../observation/frost79/")
    text = text.replace("../dist/studies/frost79/", "../observation/frost79/")
    text = text.replace("../dist/studies/vanilla781/", "../observation/vanilla781/")
    text = text.replace("../dist/studies/snow78/gallery/", "../observation/snow78/")
    text = text.replace("../dist/studies/snow78/", "../observation/snow78/")
    text = text.replace("../dist/studies/reed77/gallery/", "../observation/reed77/")
    text = text.replace("../dist/studies/reed77/", "../observation/reed77/")
    text = text.replace("../dist/studies/willow76/", "../observation/willow76/")
    text = text.replace("../dist/studies/isolation771/", "../observation/isolation771/")
    text = text.replace("../dist/studies/pulse751/", "../observation/pulse751/")
    text = text.replace("../dist/studies/kite75/", "../observation/kite75/")
    text = text.replace("../dist/studies/leap74/", "../observation/leap74/")
    text = text.replace("../dist/studies/transport731/", "../observation/transport731/")
    text = text.replace("../dist/studies/edge73/", "../observation/edge73/")
    text = text.replace("](MCP.md)", "](../MCP.md)")
    text = text.replace("](../docs/MCP.md)", "](../MCP.md)")
    text = text.replace("../dist/studies/swift72/", "../observation/swift72/")
    text = text.replace("../dist/studies/stability/", "../observation/stability/")
    text = text.replace("../dist/studies/io691/", "../observation/io691/")
    text = text.replace("../dist/studies/pages681/", "../observation/pages681/")
    text = text.replace("../dist/studies/allocation68/", "../observation/allocation68/")
    text = text.replace("../dist/studies/client67/", "../observation/client67/")
    text = text.replace("../dist/studies/memory/", "../observation/memory/").replace("../observer-adapter/DEPLOYMENT.md", "DEPLOYMENT.md")
    text = text.replace("../observer-adapter/MEMORY.md", "MEMORY.md")
    text = text.replace("](PUBLISH.md)", "](../PUBLISH.md)")
    return text.replace("../dist/studies/frames/", "../observation/frames/")


def check_sample_versions(files, version):
    """Refuse stale scenes even if the current independent effects are fresh."""
    stale = []
    for name, path in files.items():
        # The versioned observation matrix contains the original and optimized
        # ZIPs inside a run archive. add_diagnostics pins its complete digest.
        if not name.endswith(".zip") or name == "observation/vanilla781/matrix.zip":
            continue
        with zipfile.ZipFile(path) as pack:
            manifest = json.loads(pack.read("mcfx-manifest.json"))
            # This unshipped 0.72 control is part of the signed-off study, not an editable sample.
            expected = "0.72.0" if name == "observation/swift72/guard/legacy/swift_d-1.21.8.zip" else version
            if manifest.get("compiler_version") != expected or manifest.get("minecraft_version") != "1.21.8":
                stale.append(name)
    if stale:
        raise ValueError(f"{len(stale)} 个内置数据包版本不符，首个为 {stale[0]}。"
                         "请先执行 python3 ../mc.py engine examples 完整重建")


def check_capture_sources(demo, files, names):
    """The exact sources measured by Observer must also ship in the project."""
    with zipfile.ZipFile(demo) as project:
        preview = json.loads(project.read("mcfx-preview.json"))
        if preview.get("effect") != names[0]:
            raise ValueError("共享工程预览过期，请完整重建 examples")
        for name in names:
            disk = files[f"examples/{name}.mcfx.json"].read_bytes()
            with zipfile.ZipFile(files[f"samples/{name}-1.21.8.zip"]) as sample:
                digest = json.loads(sample.read("mcfx-manifest.json"))["input_sha256"]
            if (hashlib.sha256(disk).hexdigest() != digest or
                    project.read(f"content/mcfx/{name}.mcfx.json") != disk):
                raise ValueError(f"{name} 实测包、工程与示例源文件不一致，请重新核对")


def check_space(folder, minimum_mib):
    """Report the host as well as the virtual volume on WSL."""
    build_cache.check_space(folder, minimum_mib, cache=CACHE)


def check_guide_links(bundle):
    """Resolve portable guide links against the staged archive, before replacing a release."""
    paths = set(bundle.namelist())
    for name in paths:
        if not name.lower().endswith(".md"):
            continue
        for link in re.findall(r"\]\(([^)]+)\)", bundle.read(name).decode()):
            if link.startswith(("https:", "http:", "#")):
                continue
            target = posixpath.normpath(posixpath.join(posixpath.dirname(name), link.split("#")[0]))
            if target not in paths:
                raise ValueError(f"离线手册缺少链接目标 {name} → {target}")


def add_grading_study(files, gallery, prefix, reference, key='autumn80'):
    """The optional colour trial has its own ledger. Never count it as a live run."""
    ledger, kind, marks, shots = {
        "autumn80": ("0800", "mcfx-colour-a-b-a-v1", (9138, 2140, 75), [57, 95, 134, 167, 195, 232]),
        "lamp81": ("0810", "mcfx-light-a-b-a-v1", (9138, 1328, 54), [95, 134, 167, 171, 195, 232]),
    }[key]
    study = json.loads((ROOT / f"docs/grading-{ledger}.json").read_bytes())
    if (study["format"] != kind or study["packs"][::2] != [reference] * 2
            or len(study["packs"]) != 3 or study["packs"][1] == reference
            or (study["compared"], study["recolored"], study["first"]) != marks
            or study["views"] != ["front", "side", "detail", "top"]
            or study["shots"] != shots):
        raise ValueError("染秋自动调色对照与原稿或机位不符")
    folder = gallery / "grade"
    template = (ROOT / f"examples/{key}_grade.html").read_text(encoding="utf-8")
    payload = json.dumps(study, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    page = template.replace("__GRADE_DATA__", payload.replace("<", "\\u003c"))
    if template.count("__GRADE_DATA__") != 1 or page != (folder/"index.html").read_text(encoding="utf-8"):
        raise ValueError("调色对照页与实机数据不符")
    files[prefix + "grade/index.html"] = folder / "index.html"
    expected = [(v, t) for v in study["views"] for t in study["shots"]]
    for mode in ("vanilla", "shader"):
        rows = study[mode]["frames"]
        if [(r["view"], r["tick"]) for r in rows] != expected:
            raise ValueError("染秋调色复测时刻缺失或重复")
        for r in rows:
            for slot in "ABC":
                name = f"{mode}-{r['view']}-{r['tick']}-{slot}.png"
                if gallery_release.digest(folder / name) != r[f"{slot}Sha"]:
                    raise ValueError(f"调色复测定格与记录不符 {name}")
                files[prefix + "grade/" + name] = folder / name


def add_retest(files, folder, prefix, edition, references):
    """Keep full A/B/A originals next to the crop map, including inconclusive measurements."""
    ledger = json.loads((ROOT / f"docs/grading-{edition}.json").read_bytes())
    previous = edition in ("0811", "0821", "0831", "0841")
    sequence = edition == "0841"
    kind = "mcfx-visual-retest-v1" if previous else "mcfx-unified-retest-v1"
    if sequence:
        kind = "mcfx-event-rhythm-v1"
    elif edition == "0831":
        kind = "mcfx-event-visibility-v1"
    packs = ledger["vanilla"]["packs"] if previous else ledger["packs"]
    if (ledger["format"] != kind or ledger["recommended"] is not None or
            ledger["views"] != ["front", "side", "detail", "top"] or
            ledger["shots"] != sorted(set(ledger["shots"])) or len(ledger["shots"]) != (12 if sequence else 6) or
            len(packs) != 3 or references[ledger["id"]] != (ledger["original"] if previous else packs[0]) or
            packs[0] != packs[2] or packs[1] == packs[0] or
            (previous and ledger["shader"]["packs"] != packs)):
        raise ValueError(f"{edition} 局部复测的来源、顺序或时刻与原稿不符")
    page = (folder / "index.html").read_text(encoding="utf-8")
    template = (ROOT / ("examples/rhythm841.html" if sequence else "examples/visibility831.html" if edition=="0831" else "examples/inspect811.html")).read_text(encoding="utf-8")
    before, after = template.split("__EXPOSURES__")
    if not page.startswith(before) or not page.endswith(after):
        raise ValueError(f"{edition} 局部复测页面模板不符")
    data = json.loads(page[len(before):-len(after)])
    expected = [(v, t) for v in ledger["views"] for t in ledger["shots"]]
    names = {f"{m}-{v}-{t}" for m in ("vanilla", "shader") for v, t in expected}
    if data["report"] != ledger or data["unit"] != 24 or data["cells"].keys() != names:
        raise ValueError(f"{edition} 局部复测页面与记录不符")
    files[prefix + "index.html"] = folder / "index.html"
    for mode in ("vanilla", "shader"):
        rows = ledger[mode]["frames"]
        if [(r["view"], r["tick"]) for r in rows] != expected:
            raise ValueError(f"{edition} 复测机位缺失或重复")
        for row in rows:
            key = f"{mode}-{row['view']}-{row['tick']}"
            if sum(cell[2] for cell in data["cells"][key]) != row["pixels"]:
                raise ValueError(f"{key} 局部像素数量不一致")
            for slot in "ABC":
                name = f"{key}-{slot}.png"
                if gallery_release.digest(folder / name) != row[slot + "Sha"]:
                    raise ValueError(f"{edition} 局部复测原图与记录不符 {name}")
                files[prefix + name] = folder / name


def add_screen_study(files, dist, key):
    """Verify full galleries only for the selected download or an offline build."""
    samples = {"edge73": EDGE73, "leap74": LEAP74, "kite75": KITE75,
               "willow76": WILLOW76, "reed77": REED77, "snow78": SNOW78, "frost79": FROST79, "autumn80": AUTUMN80, "lamp81": LAMP81, "ferry82": FERRY82, "skiff83": SKIFF83, "pearl84": PEARL84, "rain85": RAIN85, "bell86": BELL86, "hall87": HALL87, "puff88": PUFF88, "bloom89": BLOOM89, "flock90": FLOCK90, "swallow91": SWALLOW91, "wing92": WING92,"skim93": SKIM93}[key]
    version = f"0.{key[-2:]}"
    study = dist/"studies"/key
    gallery = study / "gallery"
    prefix = f"observation/{key}/"
    proof = json.loads((ROOT / f"docs/playback-0{key[-2:]}0.json").read_bytes())
    if proof["version"] != f"{version}.0" or proof["minecraft"] != "1.21.8":
        raise ValueError(f"{key} 实测版本不一致")
    source = proof["sourceSha256"]
    required = {"art.json", "film.json", "shader/film.json", "playback.csv", "diagnosis.json",
                "server-clock/SHA256SUMS", "gallery/report.json", "repeats.json", "schedules.json.gz", "gaps.json"}
    if key in ("kite75", "willow76", "reed77", "snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85","bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93"):
        required.add("incidents.json")
    if key == "willow76":
        required.add("pulse.json")
    if key in ("snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85","bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93"):
        required.add("server-clock/host.json")
        stages = json.loads((study/"server-clock/host.json").read_bytes())
        if not stages or stages != proof.get("environmentSamples"):
            raise ValueError(f"{version} 实机批次的环境记录缺失或与告警清单不符")
    if key in ("bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93") and "resourceSamples" in proof:
        required.add("server-clock/resources.json")
        resources = json.loads((study / "server-clock/resources.json").read_bytes())
        if not resources or proof["resourceSamples"] != resources:
            raise ValueError("定格期间的主机资源采样与播放清单不一致")
    if "interruption" in proof:
        required.add("server-clock/interruption.json")
        if json.loads((study / "server-clock/interruption.json").read_bytes()) != proof["interruption"]:
            raise ValueError(f"{version} 中断记录与播放清单不一致")
    if key == "skim93":
        required.update({"events.json", "trail/profile.zip", "shader/trail/profile.zip"})
    if required != source.keys():
        raise ValueError(f"{key} 证据清单有差异 {sorted(required ^ source.keys())}")
    for name, expected in source.items():
        path = study / name
        if gallery_release.digest(path) != expected:
            raise ValueError(f"{name} 与 {version} 实测记录不一致")
        files[prefix + name.removeprefix("gallery/")] = path
    report = json.loads((gallery / "report.json").read_bytes())
    page = (gallery / "index.html").read_text(encoding="utf-8")
    template = (ROOT / f"examples/{key}_gallery.html").read_text(encoding="utf-8")
    if key in ("autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85","bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93"):
        fields = ["alertContext", "livePeaks", "anomaly", "stillColor"]
        if key in ("lamp81", "ferry82"):
            fields.append("branchColors")
        elif key in ("skiff83","pearl84","rain85","bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93"):
            fields.extend(("waterResponse", "baseline"))
        if key in ("bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93"):
            fields.extend(("overruns", "clientCoverage"))
        if key == "skim93":
            fields.extend(("motionEvents","response","calibration"))
            baseline = proof["baseline"]
            calibration = proof["calibration"]
            if (baseline["equivalent"] != ["yz93_a"] or set(proof["motionEvents"]) != set(SKIM93)
                    or len(calibration["rows"]) != 54 or len(calibration["retest"]["rows"]) != 52
                    or calibration["sha256"] != gallery_release.digest(ROOT / "docs/trails-0921.json")
                    or any(len(baseline["changes"][pair]["timeline"]) != 320 for pair in ("ab","ac","bc"))):
                raise ValueError("0.93 实拍缺少同预算燕阵、运动事件或双燕余辉复测")
        if key == "wing92":
            fields.extend(("formationClips", "framing", "calibration"))
            baseline = proof["baseline"]
            if (baseline["equivalent"] != ["sy92_a"] or len(proof["framing"]["rows"]) != 156 or
                    len(proof["calibration"]["trailAlerts"]) != 2 or
                    proof["calibration"]["sha256"] != gallery_release.digest(ROOT / "docs/framing-0911.json") or
                    any(len(baseline["changes"][pair]["timeline"]) != 320 for pair in ("ab","ac","bc"))):
                raise ValueError("0.92 编队实拍缺少留白校准或双燕等预算对照")
        if key == "swallow91":
            fields.extend(("motionKeys", "occlusion", "calibration"))
            baseline = proof["baseline"]
            if (baseline["equivalent"] != ["gy91_a"] or len(proof["occlusion"]["rows"]) != 156 or
                    len(proof["calibration"]["flowerAlerts"]) != 6 or
                    proof["calibration"]["sha256"] != gallery_release.digest(ROOT / "docs/occlusion-0901.json") or
                    any(len(baseline["changes"][pair]["timeline"]) != 320 for pair in ("ab","ac","bc"))):
                raise ValueError("0.91 交会实拍缺少多视角校准或归雁等预算对照")
        if key == "flock90":
            fields.extend(("formationKeys", "localReviews"))
        for field in fields:
            if field not in proof or report.get(field) != proof[field]:
                raise ValueError(f"{version} 画廊与播放清单的 {field} 不一致")
        overview = proof["anomaly"]
        if (overview["receipts"] != proof["liveRuns"] or
                overview["stageTicks"] != sum(proof["liveTicksPerRun"][r["group"]] for r in proof["runs"]) or
                overview["events"] != len(proof["alertContext"])):
            raise ValueError(f"{version} 播放诊断未覆盖所有轮次")
    payload = json.dumps(report, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    marker = "__EDGE_REPORT__" if key == "edge73" else "__LEAP_REPORT__"
    if template.count(marker) != 1 or page != template.replace(marker, payload.replace("<", "\\u003c")):
        raise ValueError(f"{version} 离线画廊与当前报告或模板不一致")
    files[prefix + "index.html"] = gallery / "index.html"
    for mode, name in (("vanilla", f"{key}.mp4"), ("shader", f"{key}-shader.mp4")):
        film = report["films"][mode]
        if (film["file"] != name or film["frames"] != 320 or
                hashlib.sha256((gallery / name).read_bytes()).hexdigest() != film["mp4Sha256"]):
            raise ValueError(f"{name} 与主作品实录不一致")
        files[prefix + name] = gallery / name
    groups = report["groups"]
    controls = samples[-3:]
    expected = ["edge" if key == "edge73" else "leap", "practice", "rush"]
    if key not in ("reed77", "snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85","bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93"):
        expected.extend(("echo", "reprise"))
    if [g["name"] for g in groups] != expected:
        raise ValueError(f"缺少 {version} 作品、练习或三版对照实测")
    images = []
    for index, group in enumerate(groups):
        folder = "frames" if index < 3 else group["name"]
        order = (samples[:2], samples[2:5], controls, controls[1:] + controls[:1],
                 controls[2:] + controls[:2])[index]
        if (group["folder"] != folder or len(set(group["shots"])) != (27 if index < 2 else 32)
                or tuple(row["id"] for row in group["ids"]) != order):
            raise ValueError(f"{version} 实测时刻或轮换顺序不一致")
        for item in group["ids"]:
            sample = item["id"]
            pack = dist / f"{sample}-1.21.8.zip"
            saved = study / group["name"] / "legacy" / pack.name
            if key == "edge73" or saved.is_file():
                pack = saved
            if hashlib.sha256(pack.read_bytes()).hexdigest() != item["sha"]:
                raise ValueError(f"{sample} 数据包与 {version} 实测版本不一致")
            for view in ("front", "side", "detail", "top"):
                images.extend(f"{folder}/{sample}/{view}/{tick:04}.png" for tick in group["shots"])
    checksum = hashlib.sha256()
    for name in sorted(images):
        frame = gallery / name
        digest = hashlib.sha256(frame.read_bytes()).hexdigest()
        checksum.update(f"{name}/{digest}\n".encode())
        files[prefix + name] = frame
    if len(images) != (924 if key in ("reed77", "snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85","bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93") else 1692) or checksum.hexdigest() != proof["gallerySha256"]:
        raise ValueError(f"{version} 逐刻截图与实测记录不一致")
    if key in ("snow78", "frost79", "autumn80", "lamp81", "ferry82", "skiff83", "pearl84", "rain85","bell86","hall87","puff88","bloom89","flock90","swallow91","wing92","skim93"):
        shader = report["shaderStills"]
        selected = []
        for group in groups:
            shots = shader["shots"][group["name"]]
            if len(set(shots)) != 6 or not set(shots) <= set(group["shots"]):
                raise ValueError("光影与原版定格时刻不对应")
            selected.extend(f"shaded/{item['id']}/{view}/{t:04}.png"
                            for item in group["ids"] for view in ("front","side","detail","top") for t in shots)
        checksum = hashlib.sha256()
        for name in sorted(selected):
            frame = gallery / name
            checksum.update(f"{name}/{gallery_release.digest(frame)}\n".encode())
            files[prefix + name] = frame
        if (len(selected) != 192 or shader["images"] != len(selected) or proof["shaderImages"] != len(selected)
                or checksum.hexdigest() != proof["shaderGallerySha256"] or shader["sha256"] != checksum.hexdigest()):
            raise ValueError("光影定格与实测记录不一致")
    if key in ("autumn80", "lamp81"):
        target = "maple80" if key == "autumn80" else "qiu81_c"
        reference, = (row["sha"] for group in groups for row in group["ids"] if row["id"] == target)
        add_grading_study(files, gallery, prefix, reference, key)
    if key == "ferry82":
        references = {row["id"]: row["sha"] for g in groups for row in g["ids"]}
        add_retest(files, gallery / "grade", prefix + "grade/", "0820", references)
        add_followup(files, dist / "studies/inspect811", prefix, "0811")
    if key == "puff88":
        from examples.fidelity871 import validate_gallery
        folder = dist / "studies/fidelity871/gallery"
        ledger = json.loads((ROOT / "docs/grading-0871.json").read_bytes())
        validate_gallery(folder, ledger)
        for asset in folder.rglob("*"):
            if asset.is_file():
                files[prefix + "previous/" + asset.relative_to(folder).as_posix()] = asset
    if key == "hall87":
        from examples.risk861 import validate_gallery
        folder = dist / "studies/risk861/gallery"
        ledger = json.loads((ROOT / "docs/grading-0861.json").read_bytes())
        validate_gallery(folder, ledger)
        for asset in folder.rglob("*"):
            if asset.is_file():
                files[prefix + "previous/" + asset.relative_to(folder).as_posix()] = asset
    if key == "bell86":
        from examples.layers851 import validate_gallery
        folder = dist / "studies/layers851/gallery"
        ledger = json.loads((ROOT / "docs/grading-0851.json").read_bytes())
        validate_gallery(folder, ledger)
        for asset in folder.iterdir():
            files[prefix + "previous/" + asset.name] = asset
    if key == "rain85":
        folder = dist / "studies/rhythm841"
        record = json.loads((ROOT / "docs/grading-0841.json").read_bytes())
        if (record["id"] != "win84_c" or record["contacts"] != [123, 183, 225] or
                record["shots"] != [t + off for t in record["contacts"] for off in (-6, 0, 9, 30)] or
                [gallery_release.digest(folder / f"{k}.zip") for k in "ABA"] != record["vanilla"]["packs"] or
                record["candidate"] != gallery_release.digest(folder / "candidate.mcfx.json") or
                record["plan"] != gallery_release.digest(folder / "event-plan.json")):
            raise ValueError("三次触水的原稿、候选或定向复测计划不一致")
        add_retest(files, folder / "gallery", prefix + "previous/", "0841",
                   {"win84_c": gallery_release.digest(ROOT / "examples/win84_c.mcfx.json")})
    if key == "pearl84":
        folder=dist/"studies/visibility831"
        record=json.loads((ROOT/"docs/grading-0831.json").read_bytes())
        if (record["id"]!="fly83_c" or record["contact"]!=207 or
                record["shots"]!=[201,207,210,216,225,237] or
                [gallery_release.digest(folder/f"{k}.zip") for k in "ABA"]!=record["vanilla"]["packs"] or
                record["candidate"]!=gallery_release.digest(folder/"candidate.mcfx.json") or
                record["plan"]!=gallery_release.digest(folder/"event-plan.json")):
            raise ValueError("事件定向复测的输入或观察时刻不一致")
        add_retest(files,folder/"gallery",prefix+"previous/","0831",{"fly83_c":gallery_release.digest(ROOT/"examples/fly83_c.mcfx.json")})
    if key == "skiff83":
        add_followup(files, dist / "studies/adaptive821", prefix, "0821")


def add_followup(files, study, prefix, edition):
    """The original source stays fixed while the capture compiler can change."""
    old = json.loads((ROOT / f"docs/grading-{edition[:-1]}0.json").read_bytes())
    second = json.loads((ROOT / f"docs/grading-{edition}.json").read_bytes())
    if (second["first"] != old["candidate"] or second["shots"] != old["shots"]
            or second["candidate"] in (old["original"], old["candidate"])
            or any(second[m]["previous"] != old[m]["profile"] for m in ("vanilla", "shader"))
            or [gallery_release.digest(study / f"{s}.zip") for s in "ABA"] != second["vanilla"]["packs"]):
        raise ValueError("局部复测与上一轮记录不符")
    if edition == "0821":
        held = set(second["holdout_ticks"])
        corrected = set(second["corrected"])
        if (second["strategy"] != "balanced" or old["holdout"] != second["holdout"]
                or second["holdout"] not in held or not held <= set(second["shots"])
                or held & corrected or second["corrected"] != second["adjustment"]["protected"]):
            raise ValueError("双环境调色复测的独立抽检刻不符")
    key = old["id"] if "id" in old else old["evaluation"]["query"]["id"]
    add_retest(files, study / "gallery", prefix + "previous/", edition, {key: old["original"]})


STUDY_SOURCES = {
    "skim93": ("examples/practice/free93.mcfx.json","examples/practice/free93.txt","tests/art93.rs",
               "tests/wake93.rs", "tests/trail921.rs", "tests/test_mcp_wake.py",
               "docs/WAKE93.md", "docs/TRAIL921.md", "docs/OBSERVER93.md", "docs/playback-0930.json",
               "examples/SKIM93.md","examples/trails921.py","examples/practice/sy921.mcfx.json",
               "docs/trails-0921.json","examples/site_trace.rs"),
    "wing92": ("examples/practice/free92.mcfx.json", "examples/practice/free92.txt", "tests/art92.rs",
               "tests/formation92.rs", "tests/framing911.rs", "tests/test_mcp_formation.py", "docs/SWARM92.md",
               "docs/FRAMING.md", "docs/OBSERVER92.md", "docs/playback-0920.json", "docs/framing-0911.json",
               "examples/SWARM92.md", "examples/framing911.py", "examples/encounter91.rs", "examples/site_trace.rs"),
    "swallow91": ("examples/practice/free91.mcfx.json", "examples/practice/free91.txt", "tests/art91.rs",
                  "tests/encounter91.rs", "tests/test_mcp_encounter.py", "docs/ENCOUNTER91.md",
                  "docs/OCCLUSION.md", "docs/OBSERVER91.md", "docs/playback-0910.json", "docs/occlusion-0901.json",
                  "examples/SWALLOW91.md", "examples/occlusion901.py", "examples/encounter91.rs", "examples/site_trace.rs"),
    "flock90": ("examples/practice/free90.mcfx.json", "examples/practice/free90.txt", "tests/art90.rs", "tests/flight90.rs",
               "tests/isolation891.rs", "docs/FLIGHT90.md", "examples/FLOCK90.md", "docs/ISOLATION.md", "docs/OBSERVER90.md",
               "docs/playback-0900.json", "docs/isolation-0891.json"),
    "bloom89": ("examples/practice/free89.mcfx.json", "examples/practice/free89.txt", "tests/art89.rs", "tests/timeline89.rs",
               "tests/clock89.rs", "tests/projection881.rs", "docs/OBSERVER89.md",
               "docs/TIMELINE.md", "examples/BLOOM89.md", "docs/PHASE.md", "docs/playback-0890.json", "docs/grading-0881.json", "docs/stems-0890.json"),
    "puff88": ("examples/practice/free88.mcfx.json", "examples/practice/free88.txt", "tests/art88.rs", "tests/components88.rs", "tests/fidelity871.rs", "docs/COMPONENTS.md", "examples/PUFF88.md",
               "docs/FIDELITY.md", "docs/CACHE.md", "docs/playback-0880.json", "docs/grading-0871.json", "docs/images/puff88.png"),
    "hall87": ("tests/art87.rs", "tests/modulation87.rs", "tests/risk861.rs", "docs/MODULATION.md", "examples/HALL87.md",
               "docs/RISK.md", "docs/playback-0870.json", "docs/grading-0861.json", "docs/images/hall87.png"),
    "bell86": ("tests/art86.rs", "tests/params86.rs", "tests/layers851.rs", "docs/PARAMETERS.md", "examples/BELL86.md",
               "docs/LAYERS.md", "docs/playback-0860.json", "docs/grading-0851.json", "docs/images/bell86.png"),
    "rain85": ("tests/art85.rs", "tests/clips85.rs", "tests/rhythm841.rs", "docs/RESPONSE-CLIPS.md", "examples/RAIN85.md",
               "docs/RHYTHM.md", "docs/playback-0850.json", "docs/grading-0841.json", "docs/images/rain85.png"),
    "pearl84": ("tests/art84.rs", "tests/ride84.rs", "tests/visibility831.rs", "docs/REPLAY.md", "examples/PEARL84.md",
                "docs/VISIBILITY.md", "docs/playback-0840.json", "docs/grading-0831.json", "docs/images/pearl84.png"),
    "skiff83": ("tests/art83.rs", "tests/ride83.rs", "docs/RIDE.md", "examples/SKIFF83.md",
                "docs/ADAPTIVE.md", "docs/playback-0830.json", "docs/grading-0821.json", "docs/images/skiff83.png"),
    "ferry82": ("tests/art82.rs", "tests/light82.rs", "docs/UNIFIED.md", "examples/FERRY82.md",
                "docs/INSPECTION.md", "docs/playback-0820.json", "docs/grading-0811.json",
                "docs/grading-0820.json", "docs/images/ferry82.png"),
    "swift72": ("tests/cadence72.rs", "tests/art72.rs", "docs/CADENCE.md", "docs/CADENCE-ENGINE.md",
                "docs/images/swift72.png", "examples/SWIFT72.md", "docs/playback-0720.json"),
    "edge73": ("tests/contour73.rs", "tests/agent73.rs", "docs/CONTOUR.md", "docs/CONTOUR-ENGINE.md",
               "docs/images/edge73.png", "examples/EDGE73.md", "docs/playback-0730.json"),
    "leap74": ("tests/screen74.rs", "tests/art74.rs", "docs/SCREEN.md", "docs/SCREEN-ENGINE.md",
               "docs/images/leap74.png", "examples/LEAP74.md", "docs/playback-0740.json"),
    "kite75": ("tests/screen75.rs", "tests/art75.rs", "docs/CONTINUITY.md", "docs/images/kite75.png",
               "examples/KITE75.md", "docs/playback-0750.json"),
    "willow76": ("tests/screen76.rs", "tests/art76.rs", "docs/SEGMENTS.md", "docs/images/willow76.png",
                 "examples/WILLOW76.md", "docs/playback-0760.json"),
    "lamp81": ("tests/art81.rs", "tests/light81.rs", "tests/support/ink_budget.rs", "docs/LIGHT.md", "examples/LAMP81.md",
               "docs/PACING.md", "docs/playback-0801.json", "docs/playback-0810.json", "docs/grading-0810.json",
               "docs/images/lamp81.png"),
    "autumn80": ("tests/art80.rs", "tests/color80.rs", "docs/COLOR.md", "examples/AUTUMN80.md",
                 "docs/ANOMALY.md", "docs/playback-0791.json", "docs/playback-0800.json", "docs/grading-0800.json",
                 "examples/autumn80/leaf.look.json", "docs/images/autumn80.png"),
    "frost79": ("tests/art79.rs", "tests/refine79.rs", "docs/REFINE.md", "examples/FROST79.md",
                "docs/playback-0790.json", "docs/images/frost79.png"),
    "snow78": ("tests/art78.rs", "tests/motion78.rs", "docs/MOTION.md", "examples/SNOW78.md",
               "docs/playback-0780.json", "docs/images/snow78.png"),
    "reed77": ("tests/art77.rs", "tests/flex77.rs", "docs/FLEX.md", "examples/REED77.md"),
}

# Include each new gallery's guides automatically. Older releases and
# standalone diagnostic manuals predate the per-gallery source lists.
PORTABLE_GUIDES = {
    name for files in STUDY_SOURCES.values() for name in files if name.endswith(".md")
} | {
    "docs/ALLOCATION.md", "docs/BRUSH-ENGINE.md", "docs/BRUSH.md",
    "docs/CLIENT-JVM.md", "docs/CLIP-EDIT.md", "docs/COMPACT.md",
    "docs/CONTACT.md", "docs/EVENT-ANIMATION.md", "docs/EVENT-GROUPS.md",
    "docs/EVENT-PATTERN.md", "docs/FRAMES.md", "docs/GROUP-EDIT.md",
    "docs/GUIDANCE.md", "docs/INDEPENDENT.md", "docs/IO.md",
    "docs/ISOLATION.md", "docs/JOBS.md", "docs/PAGES.md",
    "docs/PEN.md", "docs/PULSE.md", "docs/SPATIAL.md",
    "docs/STABILITY.md", "docs/STROKE-ENGINE.md", "docs/SURFACE.md",
    "docs/TEMPORAL-ENGINE.md", "docs/TEMPORAL.md", "docs/TRANSPORT.md",
    "docs/VANILLA.md", "docs/VISION.md", "examples/BAMBOO.md",
    "examples/BLOSSOM.md", "examples/BRUSH69.md", "examples/CHOREO.md",
    "examples/CLOUD71.md", "examples/CONTACT.md", "examples/EAVES.md",
    "examples/FALL.md", "examples/FEATHER.md", "examples/INK68.md",
    "examples/LANTERN66.md", "examples/LOTUS.md", "examples/MIRROR.md",
    "examples/PEN70.md", "examples/PLUME.md", "examples/POSE.md",
    "examples/RETARGET.md", "examples/RIG.md", "examples/STREAM67.md",
    "examples/TWINS65.md", "examples/WIND.md",
}



def add_swift_study(files, dist):
    for name in STUDY_SOURCES["swift72"]:
        files[name] = ROOT/name
    gallery_dir = dist / "studies/swift72/gallery"
    proof = json.loads(files["docs/playback-0720.json"].read_bytes())
    for name in ("cadence.json","gaps.json","art.json","repeats.json","film.json","schedules.json.gz","playback.csv",
                 "contour.json","guard/guard.json.gz","guard/swift_d.mcfx.json","guard/legacy/swift_d-1.21.8.zip"):
        report = gallery_dir.parent / name
        if hashlib.sha256(report.read_bytes()).hexdigest() != proof["sourceSha256"][name]:
            raise ValueError(f"{name} 与 0.72 观测记录的校验值不符")
        files["observation/swift72/" + name] = report
    for name in ("index.html","swift72.mp4"):
        files["observation/swift72/" + name] = gallery_dir / name
    captures = json.loads((gallery_dir.parent / "art.json").read_bytes())
    repeats = json.loads((gallery_dir.parent / "repeats.json").read_bytes())
    if (len(captures) != 3 or len(repeats) != 2 or
            tuple(item["id"] for group in captures for item in group["ids"]) != SWIFT72 or
            [g["name"] for g in captures+repeats] != ["swift","practice","rush","echo","reprise"]):
        raise ValueError("实机采集清单与当前示例不一致")
    for i,group in enumerate(captures+repeats):
        folder = "frames" if i < 3 else group["name"]
        if len(set(group["shots"])) != 27 or group["folder"] != folder:
            raise ValueError("机位采集时刻或路径有误")
        if i >= 2:
            ids = SWIFT72[-3:]
            if (tuple(row["id"] for row in group["ids"]) != ids[i-2:]+ids[:i-2] or
                    group["shots"] != [1,*range(154,162),*range(182,190),*range(250,259),273]):
                raise ValueError("点睛缺少连续窗口或顺序轮换")
        for item in group["ids"]:
            sample = item["id"]
            pack = gallery_dir.parent / group["name"] / "legacy" / f"{sample}-1.21.8.zip"
            if hashlib.sha256(pack.read_bytes()).hexdigest() != item["sha"]:
                raise ValueError(f"{sample} 数据包与 0.72 原始实测版本不一致")
            for view in ("front", "side", "detail", "top"):
                for tick in group["shots"]:
                    name = f"{folder}/{sample}/{view}/{tick:04}.png"
                    files[f"observation/swift72/{name}"] = gallery_dir / name
    follows = json.loads((gallery_dir.parent / "contour.json").read_bytes())
    for cohort, (tag, ids) in zip(follows, (("guard", ("swift_a","swift_c","swift_d")),
                                          ("reverse", ("swift_d","swift_c","swift_a"))), strict=True):
        if (cohort["name"] != tag or tuple(i["id"] for i in cohort["ids"]) != ids or
                cohort["shots"] != sorted([1,139,165,173,191,233,245,*range(154,162),*range(182,190),*range(250,259)])):
            raise ValueError(f"{tag} 补测顺序或时刻不符")
        for row in cohort["ids"]:
            sample = row["id"]
            src = gallery_dir.parent/tag/"legacy"
            if hashlib.sha256((src/f"{sample}-1.21.8.zip").read_bytes()).hexdigest() != row["sha"]:
                raise ValueError(f"{sample} 数据包与补测不符")
            for view in ("front","side","detail","top"):
                for t in (139,254):
                    name = f"{tag}/{sample}/{view}/{t:04}.png"
                    files["observation/swift72/"+name] = gallery_dir/name
    film = json.loads((gallery_dir.parent / "film.json").read_bytes())
    if hashlib.sha256((gallery_dir/"swift72.mp4").read_bytes()).hexdigest() != film["mp4Sha256"]:
        raise ValueError("燕回影片摘要不符")


def add_classic_study(files, dist):
    for key in gallery_release.CLASSIC:
        base = dist / "studies" / key
        movie = base / f"{key}.mp4"
        if not movie.is_file():
            movie = base / "gallery" / movie.name
        files[f"observation/{key}/{movie.name}"] = movie
    files["observation/pen70/dian69.json"] = dist / "studies/pen70/dian69.json"
    for name in ("lan70.json", "gaps.json"):
        files[f"observation/cloud71/{name}"] = dist / "studies/cloud71" / name
    lesson = EXAMPLE.with_name("MIRROR.md").read_text(encoding="utf-8")
    for name in set(re.findall(r"mirror/gallery/(frames/[a-z_]+/[a-z]+/[0-9]{4}\.png)", lesson)):
        files[f"observation/mirror/{name}"] = dist / "studies/mirror/gallery" / name
    for key in ("fin", "shoal", "ripple", "rain", "meteor", "ever", "aster", "crown", "tempo",
                "river", "firefly", "gilt", "fan", "glow", "wings", "petal"):
        files[f"previews/{key}.mp4"] = dist / "studies" / key / f"{key}.mp4"
    for version, movies in (
        ("0.11", ("compare", "orrery", "bloom", "glyph", "burst", "rise", "abyss")),
        ("0.12", ("skyfall",)), ("0.13", ("twinraw", "twinshift", "twinsmart", "twincompare")),
        ("0.17", ("verdict-normal", "verdict-long", "verdict-break")),
        ("0.18", ("eclipse-full", "eclipse-static", "eclipse-dynamic", "landing")),
    ):
        for key in movies:
            name = "comparison" if key == "compare" else key
            path = dist / f"studio-{key}-{version}.mp4"
            if version == "0.11" and key != "compare" and not path.is_file():
                continue
            files[f"previews/{name}.mp4"] = path


def add_diagnostics(output, dist, required):
    """Keep Studio's built-in diagnostic readers working even without the screenshots."""
    files = {}
    for name in ("index.html", "README.md", "summary.json"):
        files["observation/memory/" + name] = dist / "studies/memory" / name
    for name in ("index.html","summary.json"):
        files["observation/stability/" + name] = dist / "studies/stability" / name
        files["observation/io691/" + name] = dist / "studies/io691" / name
        files["observation/pages681/" + name] = dist / "studies/pages681" / name
        files["observation/pages681/client/" + name] = dist / "studies/pages681/client" / name
        files["observation/allocation68/" + name] = dist / "studies/allocation68" / name
        files["observation/allocation68/client/" + name] = dist / "studies/allocation68/client" / name
        files["observation/client67/" + name] = dist / "studies/client67" / name
    for name in ("index.html","frames.csv","summary.json","steady/summary.json"):
        files["observation/frames/"+name] = dist / "studies/frames" / name
    for name in ("probe.html", "quiet.html", "load.html", "recovery.html", "positive.html", "diagnosis.csv", "diagnosis.json"):
        files[f"observation/clock/{name}"] = dist / "studies/clock" / name
    files["observation/clock/save.html"] = dist / "studies/clock/save/index.html"

    pinned = {
        **{f"vanilla781/{name}": ("0781", "sourceSha256")
           for name in ("matrix.zip", "index.html", "transport.html", "transport.json")},
        "isolation771/isolation.json": ("0771", "sourceSha256"),
        "isolation771/index.html": ("0771", "sourceSha256"),
        "transport731/transport.json": ("0731", "transportSha256"),
        "pulse751/pulse.json": ("0751", "pulseSha256"),
        "willow76/pulse.json": ("0760", "sourceSha256"),
    }
    for name, (tag, field) in pinned.items():
        path = dist / "studies" / name
        if required or path.exists():
            expected = json.loads((ROOT/f"docs/playback-{tag}.json").read_bytes())[field]
            if isinstance(expected, dict):
                expected = expected[path.name]
            if gallery_release.digest(path) != expected:
                raise ValueError(f"{name} 与实测摘要不一致")
            files["observation/" + name] = path
    summary = dist / "studies/vanilla781/summary.json"
    if required or summary.exists():
        if summary.read_bytes() != (ROOT/"docs/playback-0781.json").read_bytes():
            raise ValueError("多人传输摘要不匹配")
        files["observation/vanilla781/summary.json"] = summary
    pacing = dist / "studies/pacing801"
    if required or (pacing / "pacing.json").is_file():
        if (pacing / "pacing.json").read_bytes() != (ROOT / "docs/playback-0801.json").read_bytes():
            raise ValueError("帧同步对照与内置记录不匹配")
        files["observation/pacing801/pacing.json"] = pacing / "pacing.json"
        files["observation/pacing801/index.html"] = pacing / "index.html"
    for name in ("transport731/index.html", "pulse751/index.html"):
        files["observation/" + name] = dist / "studies" / name
    output.update((name, path) for name, path in files.items() if required or path.is_file())


def add_gallery(files, dist, key):
    if key == "swift72":
        add_swift_study(files, dist)
    elif key == "classic":
        add_classic_study(files, dist)
    else:
        add_screen_study(files, dist, key)


def gallery_command(args):
    dist = ROOT / "dist"
    if args in ([], ["list"]):
        for key, label in gallery_release.GALLERIES.items():
            path = dist / gallery_release.filename(key)
            state = f"{path.stat().st_size / 2**20:.1f} MiB" if path.is_file() else "尚未打包"
            print(key, label, state)
        return
    if len(args) != 2 or args[0] not in ("build", "verify") or args[1] not in gallery_release.GALLERIES:
        sys.exit("mc.py engine gallery list | build <id> | verify <id>")
    action, key = args
    if action == "verify":
        path = dist / gallery_release.filename(key)
        print(path, gallery_release.read_checksum(path))
        return
    files = {}
    add_gallery(files, dist, key)
    check_space(dist, 64 + sum(path.stat().st_size for path in files.values()) // 2**20)
    path, checksum = gallery_release.build(dist, key, files)
    print(path, checksum)


def windows_bundle(args):
    import tomllib
    offline = "--offline" in args
    if offline:
        args = [a for a in args if a != "--offline"]
    if len(args) != (0 if os.name == "nt" else 1):
        sys.exit("mc.py engine windows [--offline] [WSL 下提供 Windows Rust GNU 的 lib/self-contained 路径]")
    cross_lib = Path(args[0]).resolve() if args else None
    target = "x86_64-pc-windows-gnu"
    build = ["build", "--release"]
    binaries = build_cache.target_root(CACHE) / "particle-target"
    if cross_lib:
        build.extend(["--target", target])
        binaries /= target
    for desktop in (False, True):
        cargo(*build, desktop=desktop, cross_lib=cross_lib)
    dist = ROOT / "dist"
    studio = binaries / "release/mcfx-studio.exe"
    if cross_lib:
        dump = CACHE / "mingw/usr/bin/x86_64-w64-mingw32-objdump"
        imports = subprocess.check_output([dump, "-p", studio])
        if not re.search(rb"\s_onexit\s", imports):
            sys.exit("未找到预期的 _onexit 动态导入，请核对 Windows CRT 链接顺序")
    version = tomllib.loads((ROOT / "desktop/Cargo.toml").read_text())["package"]["version"]
    series = version.rsplit(".", 1)[0]
    gallery = "0.11"  # Keep the original single-effect gallery with its release.
    files = {"mcfx-studio.exe": studio, "mcfx.exe": studio.with_name("mcfx.exe"),
             "START-HERE.md": ROOT / "docs/START-HERE.md", "studio.png": dist / f"studio-welcome-{version}.png"}
    for panel in ("lesson", "library", "time", "place", "review", "publish", "skyfall"):
        files[f"workflow/{panel}.png"] = dist / f"studio-{panel}-0.12.png"
    files["MCP.md"] = ROOT / "docs/MCP.md"
    files["docs/GAME-RUNTIME.md"] = ROOT / "docs/GAME-RUNTIME.md"
    files["PUBLISH.md"] = ROOT / "docs/PUBLISH.md"
    files["workflow/arrangement.png"] = ROOT / "docs/images/arrangement.png"
    files["workflow/release.png"] = ROOT / "docs/images/publication.png"
    files["publication/constellation-twins-smart-1.21.8.zip"] = dist / "constellation-twins-smart-1.21.8.zip"
    files["publication/report.json"] = dist / "publication-0.30.json"
    for name in ("eclipse.battle.json", "landing.battle.json", "sentinel.scene.json", "landing.scene.json",
                 "warning.mcfx.json", "ECLIPSE.md"):
        files[f"examples/{name}"] = EXAMPLE.with_name(name)
    for name in ("eclipse-full", "eclipse-static", "eclipse-dynamic", "landing"):
        filename = f"{name}-1.21.8.zip"
        files[f"samples/{filename}"] = dist / filename
    for name in ("battle", "battle-budget", "landing"):
        files[f"workflow/{name}.png"] = ROOT / f"docs/images/{name}.png"
    for name in ("field16", "field16_before"):
        files[f"examples/{name}.battle.json"] = EXAMPLE.with_name(f"{name}.battle.json")
    files["examples/VOLLEY.md"] = EXAMPLE.with_name("VOLLEY.md")
    files["workflow/flight.png"] = ROOT / "docs/images/flight.png"
    files["samples/volley/estimates.json"] = dist / "volley/estimates.json"
    for name in VOLLEY:
        src = f"{name}.flight.json"
        files[f"examples/volley/{src}"] = EXAMPLE.parent / "volley" / src
        filename = f"{name}-1.21.8.zip"
        files[f"samples/volley/{filename}"] = dist / "volley" / filename
    files["examples/VEIL.md"] = EXAMPLE.with_name("VEIL.md")
    files["examples/ACCORD.md"] = EXAMPLE.with_name("ACCORD.md")
    files["samples/accord/estimates.json"] = dist / "accord/estimates.json"
    for name in ACCORD:
        files[f"examples/accord/{name}.accord.json"] = EXAMPLE.parent / f"accord/{name}.accord.json"
        files[f"samples/accord/{name}-1.21.8.zip"] = dist / f"accord/{name}-1.21.8.zip"
    files["examples/MELEE.md"] = EXAMPLE.with_name("MELEE.md")
    files["samples/melee/estimates.json"] = dist / "melee/estimates.json"
    for name in MELEE:
        files[f"examples/melee/{name}.melee.json"] = EXAMPLE.parent / f"melee/{name}.melee.json"
        for suffix in ("-1.21.8.zip", ".replay.json"):
            files[f"samples/melee/{name}{suffix}"] = dist / f"melee/{name}{suffix}"
    files["examples/TRIAL.md"] = EXAMPLE.with_name("TRIAL.md")
    files["samples/trial/estimates.json"] = dist / "trial/estimates.json"
    for name in TRIAL:
        files[f"examples/trial/{name}.trial.json"] = EXAMPLE.parent / f"trial/{name}.trial.json"
    for name in (*TRIAL,*TRIAL_PROBES,"tduelf-game"):
        files[f"samples/trial/{name}-1.21.8.zip"] = dist / f"trial/{name}-1.21.8.zip"
    files["examples/CLASH.md"] = EXAMPLE.with_name("CLASH.md")
    files["samples/clash/estimates.json"] = dist/"clash/estimates.json"
    for name in (*CLASH,"cfref"):
        files[f"examples/clash/{name}.trial.json"] = EXAMPLE.parent/f"clash/{name}.trial.json"
    for name in CLASH:
        files[f"samples/clash/{name}.replay.json"] = dist/f"clash/{name}.replay.json"
    for name in CLASH_PACKS:
        files[f"samples/clash/{name}-1.21.8.zip"] = dist/f"clash/{name}-1.21.8.zip"
    files["examples/EVADE.md"] = EXAMPLE.with_name("EVADE.md")
    files["examples/evade/lab.terrain.json"] = EXAMPLE.parent/"evade/lab.terrain.json"
    files["samples/evade/estimates.json"] = dist/"evade/estimates.json"
    for name in (*EVADE,"eref","ecalf"):
        files[f"examples/evade/{name}.trial.json"] = EXAMPLE.parent/f"evade/{name}.trial.json"
    for name in EVADE:
        files[f"samples/evade/{name}.replay.json"] = dist/f"evade/{name}.replay.json"
    for name in EVADE_PACKS:
        files[f"samples/evade/{name}-1.21.8.zip"] = dist/f"evade/{name}-1.21.8.zip"
    files["examples/BOUNDS.md"] = EXAMPLE.with_name("BOUNDS.md")
    files["samples/bounds/estimates.json"] = dist/"bounds/estimates.json"
    for name in (*BOUNDS,"bref","bcalf"):
        files[f"examples/bounds/{name}.trial.json"] = EXAMPLE.parent/f"bounds/{name}.trial.json"
    for name in BOUNDS:
        files[f"samples/bounds/{name}.replay.json"] = dist/f"bounds/{name}.replay.json"
    for name in BOUNDS_PACKS:
        files[f"samples/bounds/{name}-1.21.8.zip"] = dist/f"bounds/{name}-1.21.8.zip"
    for name in ("examples/calibration.rs", "data/preview-1.21.8.json", "docs/BRUSH.md", "docs/BRUSH-ENGINE.md", "examples/BRUSH69.md", "examples/brush69.vision.json", "docs/images/brush69.png", "docs/VISION.md", "examples/INK68.md", "docs/images/ink68.png","docs/GUIDANCE.md","examples/STREAM67.md","docs/images/stream67.png","docs/SPATIAL.md","examples/LANTERN66.md","docs/images/lantern66.png",
                 "docs/EVENT-GROUPS.md", "docs/GROUP-EDIT.md", "docs/images/twins65.png", "examples/TWINS65.md",
                 "docs/COMPACT.md", "docs/playback-0631-0640.json", "docs/EVENT-ANIMATION.md", "docs/CLIP-EDIT.md", "docs/images/blossom.png", "examples/BLOSSOM.md"):
        files[name] = ROOT / name
    files["docs/EVENT-PATTERN.md"] = ROOT / "docs/EVENT-PATTERN.md"
    files["docs/images/lotus.png"] = ROOT / "docs/images/lotus.png"
    files["examples/LOTUS.md"] = EXAMPLE.with_name("LOTUS.md")
    files["docs/SURFACE.md"] = ROOT / "docs/SURFACE.md"
    files["docs/images/bamboo.png"] = ROOT / "docs/images/bamboo.png"
    files["examples/BAMBOO.md"] = EXAMPLE.with_name("BAMBOO.md")
    files["docs/INDEPENDENT.md"] = ROOT / "docs/INDEPENDENT.md"
    files["docs/images/eaves.png"] = ROOT / "docs/images/eaves.png"
    files["examples/EAVES.md"] = EXAMPLE.with_name("EAVES.md")
    files["docs/RECOVERY.md"] = ROOT / "docs/RECOVERY.md"
    files["docs/CONTACT.md"] = ROOT / "docs/CONTACT.md"
    files["docs/images/contact.png"] = ROOT / "docs/images/contact.png"
    files["examples/CONTACT.md"] = EXAMPLE.with_name("CONTACT.md")
    files["docs/FOCUS.md"] = ROOT / "docs/FOCUS.md"
    for image in ("mirror.png", "mirror-space.png"):
        files[f"docs/images/{image}"] = ROOT / "docs/images" / image
    files["examples/MIRROR.md"] = EXAMPLE.with_name("MIRROR.md")
    files["examples/WIND.md"]=EXAMPLE.with_name("WIND.md")
    for name in ("IO.md", "playback-0691.json", "PAGES.md", "playback-0681.json", "playback-0690.json", "ALLOCATION.md", "JOBS.md", "playback-0671.json"):
        files["docs/" + name] = ROOT / "docs" / name
    files["docs/CLIENT-JVM.md"] = ROOT / "docs/CLIENT-JVM.md"
    files["docs/playback-0661.json"] = ROOT / "docs/playback-0661.json"
    for name in ("playback-0650.json", "playback-0651.json", "playback-0651-interrupted.json", "playback-0660.json"):
        files["docs/" + name] = ROOT / "docs" / name
    files["docs/STABILITY.md"] = ROOT / "docs/STABILITY.md"
    files["docs/playback-0680.json"] = ROOT / "docs/playback-0680.json"
    for name in ("schema/effect-v1.schema.json", "tests/brush.rs"):
        files[name] = ROOT / name
    for name in ("tests/stroke70.rs","tests/art70.rs","docs/PEN.md","docs/STROKE-ENGINE.md","docs/images/pen70.png","docs/playback-0700.json","examples/PEN70.md"):
        files[name] = ROOT / name
    for name in ("tests/temporal71.rs","tests/art71.rs","docs/TEMPORAL.md","docs/TEMPORAL-ENGINE.md",
                 "docs/images/cloud71.png","docs/playback-0710.json","examples/CLOUD71.md"):
        files[name] = ROOT / name
    for path in ("docs/TRANSPORT.md","docs/playback-0731.json"):
        files[path] = ROOT/path
    files["docs/playback-0670.json"] = ROOT / "docs/playback-0670.json"
    files["workflow/wind.png"]=ROOT/"docs/images/wind.png"
    files["examples/FALL.md"]=EXAMPLE.with_name("FALL.md")
    files["workflow/fall.png"]=ROOT/"docs/images/fall.png"
    files["examples/FEATHER.md"]=EXAMPLE.with_name("FEATHER.md")
    files["workflow/feather.png"]=ROOT/"docs/images/feather.png"
    files["examples/PLUME.md"]=EXAMPLE.with_name("PLUME.md")
    files["workflow/plume.png"]=ROOT/"docs/images/plume.png"
    files["examples/RETARGET.md"]=EXAMPLE.with_name("RETARGET.md")
    files["workflow/retarget.png"]=ROOT/"docs/images/retarget.png"
    files["examples/POSE.md"]=EXAMPLE.with_name("POSE.md")
    files["workflow/pose.png"]=ROOT/"docs/images/pose.png"
    files["examples/CHOREO.md"] = EXAMPLE.with_name("CHOREO.md")
    files["workflow/choreo.png"] = ROOT / "docs/images/choreo.png"
    files["docs/FRAMES.md"] = ROOT / "docs/FRAMES.md"
    files["examples/RIG.md"] = EXAMPLE.with_name("RIG.md")
    files["docs/CLOCK.md"] = ROOT / "docs/CLOCK.md"
    files["workflow/rig.png"] = ROOT / "docs/images/rig.png"
    files["docs/OBSERVER.md"] = ROOT.parent / "servers/observer/README.md"
    files["docs/MEMORY.md"] = ROOT.parent / "servers/observer/MEMORY.md"
    files["docs/DEPLOYMENT.md"] = ROOT.parent / "servers/observer/DEPLOYMENT.md"
    files["examples/FIN.md"] = EXAMPLE.with_name("FIN.md")
    files["workflow/fin.png"] = ROOT / "docs/images/fin.png"
    files["workflow/fin-focus.png"] = ROOT / "docs/images/fin-focus.png"
    files["examples/SHOAL.md"] = EXAMPLE.with_name("SHOAL.md")
    files["workflow/shoal.png"] = ROOT / "docs/images/shoal.png"
    files["examples/RIPPLE.md"] = EXAMPLE.with_name("RIPPLE.md")
    for name in ("tidelet", "moonlet", "petalpair", "minnow", "moth"):
        files[f"examples/{name}.mcfx.json"] = EXAMPLE.with_name(f"{name}.mcfx.json")
    files["workflow/ripple.png"] = ROOT / "docs/images/ripple.png"
    files["examples/RAIN.md"] = EXAMPLE.with_name("RAIN.md")
    files["workflow/rain.png"] = ROOT / "docs/images/rain.png"
    files["examples/METEOR.md"] = EXAMPLE.with_name("METEOR.md")
    files["workflow/meteor.png"] = ROOT / "docs/images/meteor.png"
    files["examples/EVER.md"] = EXAMPLE.with_name("EVER.md")
    files["workflow/ever.png"] = ROOT / "docs/images/ever.png"
    files["examples/ASTER.md"] = EXAMPLE.with_name("ASTER.md")
    files["workflow/aster.png"] = ROOT / "docs/images/aster.png"
    files["examples/CROWN.md"] = EXAMPLE.with_name("CROWN.md")
    files["workflow/crown.png"] = ROOT / "docs/images/crown.png"
    files["examples/TEMPO.md"] = EXAMPLE.with_name("TEMPO.md")
    files["workflow/tempo.png"] = ROOT / "docs/images/tempo.png"
    files["examples/RIVER.md"] = EXAMPLE.with_name("RIVER.md")
    files["workflow/river.png"] = ROOT / "docs/images/river.png"
    files["examples/FIREFLY.md"] = EXAMPLE.with_name("FIREFLY.md")
    files["workflow/firefly.png"] = ROOT / "docs/images/firefly.png"
    files["examples/GILT.md"] = EXAMPLE.with_name("GILT.md")
    files["workflow/gilt.png"] = ROOT / "docs/images/gilt.png"
    files["examples/FAN.md"] = EXAMPLE.with_name("FAN.md")
    files["examples/GLOW.md"] = EXAMPLE.with_name("GLOW.md")
    files["examples/WINGS.md"] = EXAMPLE.with_name("WINGS.md")
    files["examples/PETAL.md"] = EXAMPLE.with_name("PETAL.md")
    files["examples/SLIP.md"] = EXAMPLE.with_name("SLIP.md")
    files["examples/slip/gate.terrain.json"] = EXAMPLE.parent/"slip/gate.terrain.json"
    files["samples/slip/estimates.json"] = dist/"slip/estimates.json"
    for name in (*SLIP,"sref","scalf"):
        files[f"examples/slip/{name}.trial.json"] = EXAMPLE.parent/f"slip/{name}.trial.json"
    for name in SLIP:
        files[f"samples/slip/{name}.replay.json"] = dist/f"slip/{name}.replay.json"
    for name in SLIP_PACKS:
        files[f"samples/slip/{name}-1.21.8.zip"] = dist/f"slip/{name}-1.21.8.zip"
    for name in ("qualitybench", "veil", "accord", "melee","trial","clash","clash-rules","evade","evade-debug","bounds","bounds-debug","slip","slip-debug","petal","wings","weights","morph","ink","glow","fan","halo"):
        files[f"workflow/{name}.png"] = ROOT / f"docs/images/{name}.png"
    for path in sorted((EXAMPLE.parent / "veil").glob("*.json")):
        files[f"examples/veil/{path.name}"] = path
    files["samples/veil/fxteam-1.21.8.zip"] = dist / "veil/fxteam-1.21.8.zip"
    files["samples/veil/estimates.json"] = dist / "veil/estimates.json"
    for name in VEIL:
        filename = f"{name}-1.21.8.zip"
        files[f"samples/veil/{filename}"] = dist / "veil" / filename
    files["examples/SHADE.md"] = EXAMPLE.with_name("SHADE.md")
    for name in ("trajectory", "shade", "shadetrack"):
        files[f"workflow/{name}.png"] = ROOT / f"docs/images/{name}.png"
    for path in sorted((EXAMPLE.parent / "shade").glob("*.json")):
        files[f"examples/shade/{path.name}"] = path
    files["samples/shade/estimates.json"] = dist / "shade/estimates.json"
    for name in SHADE:
        filename = f"{name}-1.21.8.zip"
        files[f"samples/shade/{filename}"] = dist / "shade" / filename
    files["examples/TEMPER.md"] = EXAMPLE.with_name("TEMPER.md")
    for name in ("palette", "temper"):
        files[f"workflow/{name}.png"] = ROOT / f"docs/images/{name}.png"
    files["examples/temper/txarc.mcfx.json"] = EXAMPLE.parent / "temper/txarc.mcfx.json"
    files["samples/temper/estimates.json"] = dist / "temper/estimates.json"
    for name in TEMPER:
        src = f"{name}.skill.json"
        files[f"examples/temper/{src}"] = EXAMPLE.parent / "temper" / src
        filename = f"{name}-1.21.8.zip"
        files[f"samples/temper/{filename}"] = dist / "temper" / filename
    files["examples/BREACH.md"] = EXAMPLE.with_name("BREACH.md")
    files["workflow/debug.png"] = ROOT / "docs/images/debug.png"
    files["workflow/targets.png"] = ROOT / "docs/images/targets.png"
    files["samples/breach/estimates.json"] = dist / "breach/estimates.json"
    for name in BREACH:
        src = f"{name}.skill.json"
        files[f"examples/breach/{src}"] = EXAMPLE.parent / "breach" / src
        filename = f"{name}-1.21.8.zip"
        files[f"samples/breach/{filename}"] = dist / "breach" / filename
    files["examples/SEAL.md"] = EXAMPLE.with_name("SEAL.md")
    files["workflow/skill.png"] = ROOT / "docs/images/skill.png"
    files["samples/seal/estimates.json"] = dist / "seal/estimates.json"
    for name in SEAL:
        src = f"{name}.skill.json"
        files[f"examples/seal/{src}"] = EXAMPLE.parent / "seal" / src
        filename = f"{name}-1.21.8.zip"
        files[f"samples/seal/{filename}"] = dist / "seal" / filename
    files["examples/CHAIN.md"] = EXAMPLE.with_name("CHAIN.md")
    files["workflow/chain.png"] = ROOT / "docs/images/chain.png"
    files["samples/chain/estimates.json"] = dist / "chain/estimates.json"
    for name in CHAIN:
        src = f"{name}.flight.json"
        files[f"examples/chain/{src}"] = EXAMPLE.parent / "chain" / src
        filename = f"{name}-1.21.8.zip"
        files[f"samples/chain/{filename}"] = dist / "chain" / filename
    files["examples/HUNT.md"] = EXAMPLE.with_name("HUNT.md")
    files["workflow/hunt.png"] = ROOT / "docs/images/hunt.png"
    for path in (EXAMPLE.parent / "hunt").glob("*.json"):
        files[f"examples/hunt/{path.name}"] = path
    for name in HUNT:
        filename = f"{name}-1.21.8.zip"
        files[f"samples/hunt/{filename}"] = dist / "hunt" / filename
    for path in (EXAMPLE.parent / "practice").glob("*.json"):
        files[f"examples/practice/{path.name}"] = path
    files["examples/PRACTICE.md"] = EXAMPLE.with_name("PRACTICE.md")
    for name in PRACTICE:
        filename = f"{name}-1.21.8.zip"
        files[f"samples/practice/{filename}"] = dist / "practice" / filename
    files["samples/practice/comparison.json"] = dist / "practice/comparison.json"
    for panel in ("practice", "practice-check", "practice-guard", "practice-home"):
        files[f"workflow/{panel}.png"] = ROOT / f"docs/images/{panel}.png"
    files["examples/eclipse-comparison.json"] = dist / "eclipse-comparison.json"
    for schema in ("effect", "pen", "gesture", "look", "rig", "map", "motion", "action", "behavior", "scene", "budget", "battle", "flight", "skill", "style", "accord", "melee", "trial"):
        filename = f"{schema}-v1.schema.json"
        files[f"schema/{filename}"] = ROOT / "schema" / filename
    for panel in ("patterns", "twinreview", "twinviews", "twincompare", "twinraw", "twinshift", "twinsmart"):
        files[f"workflow/{panel}.png"] = dist / f"studio-{panel}-0.13.png"
    for name in (*TWINS, "resonance", "astral"):
        files[f"examples/{name}.scene.json"] = EXAMPLE.with_name(name + ".scene.json")
        files[f"samples/{name}-1.21.8.zip"] = dist / f"{name}-1.21.8.zip"
    for name in ("normal", "long", "break", "manual"):
        filename = f"verdict-{name}-1.21.8.zip"
        files[f"samples/{filename}"] = dist / filename
    for name in ("verdict.scene.json", "VERDICT.md"):
        files[f"examples/{name}"] = EXAMPLE.with_name(name)
    for panel in ("verdict", "stage-editor"):
        files[f"workflow/{panel}.png"] = ROOT / f"docs/images/{panel}.png"
    files["examples/ASTRAL.md"] = EXAMPLE.with_name("ASTRAL.md")
    for name in ASTRAL_PATTERNS:
        files[f"examples/{name}.mcfx.json"] = EXAMPLE.with_name(f"{name}.mcfx.json")
    for panel in ("astral", "pattern-source"):
        files[f"workflow/{panel}.png"] = ROOT / f"docs/images/{panel}.png"
    files["examples/RESONANCE.md"] = EXAMPLE.with_name("RESONANCE.md")
    for panel in ("resonance", "segments"):
        files[f"workflow/{panel}.png"] = ROOT / f"docs/images/{panel}.png"
    files["examples/TWINS.md"] = EXAMPLE.with_name("TWINS.md")
    files["examples/twins-load.json"] = dist / "twins-load.json"
    files["examples/skyfall.scene.json"] = SKYFALL
    files["examples/SCENES.md"] = SKYFALL.with_name("SCENES.md")
    files["examples/skyfall-load.json"] = dist / "skyfall-load.json"
    for sample in ("skyfall", "skyfall-auto"):
        filename = f"{sample}-1.21.8.zip"
        files[f"samples/{filename}"] = dist / filename
    files["examples/profiles/abyss.budget.json"] = ABYSS_POLICY
    files["examples/profiles/viewers781.budget.json"] = EXAMPLE.parent / "profiles/viewers781.budget.json"
    files["samples/abyss-budget-1.21.8.zip"] = dist / "abyss-budget-1.21.8.zip"
    files["examples/QUALITY.md"] = EXAMPLE.with_name("QUALITY.md")
    files["examples/budget-report.json"] = dist / f"abyss-budget-{series}.json"
    files["examples/comparison.png"] = dist / f"studio-compare-{gallery}.png"
    for panel in ("middle", "far", "shock", "stagger"):
        files[f"examples/{panel}.png"] = dist / f"studio-{panel}-{gallery}.png"
    files["examples/SHOWCASE.md"] = EXAMPLE.with_name("SHOWCASE.md")
    files["examples/rune.svg"] = EXAMPLE.with_name("rune.svg")
    files["examples/boss_ring.json"] = TOOLS / "examples/fx/boss_ring.json"
    files["SVG-LICENSES.txt"] = ROOT / "docs/SVG-LICENSES.txt"
    files["LIBM-LICENSE.txt"] = ROOT / "docs/LIBM-LICENSE.txt"
    files["clips.png"] = dist / f"studio-clips-{gallery}.png"
    for license_name in ("ZIP", "PNG"):
        files[f"{license_name}-LICENSE.txt"] = ROOT / f"docs/{license_name}-LICENSE.txt"
    for panel in ("load", "burst", "rise", "abyss", "life", "layers", "budget"):
        files[f"{panel}.png"] = dist / f"studio-{panel}-{gallery}.png"
    for name in EXAMPLES:
        src = EXAMPLE.with_name(name + ".mcfx.json")
        pack = dist / f"{name}-1.21.8.zip"
        files["examples/" + src.name] = src
        files["samples/" + pack.name] = pack
    demo = dist / "demo-project.zip"
    suffix = "-offline" if offline else ""
    bundle = dist / f"MCFX-Studio-{version}-windows-x64{suffix}.zip"
    for sources in STUDY_SOURCES.values():
        for name in sources:
            files[name] = ROOT / name
    for name in ("docs/playback-0770.json", "docs/images/reed77.png"):
        if (ROOT / name).is_file():
            files[name] = ROOT / name
    for name in ("docs/VANILLA.md", "docs/playback-0781.json", "tests/audience781.rs",
                 "tests/support/dispatch_archive.rs",
                 "docs/ISOLATION.md", "docs/playback-0771.json", "docs/PULSE.md", "docs/playback-0751.json", "docs/DISTRIBUTION.md", "Install-Gallery.ps1"):
        files[name] = ROOT / name
    add_diagnostics(files, dist, offline)
    if offline:
        for key in gallery_release.GALLERIES:
            add_gallery(files, dist, key)
    missing = [str(path) for path in (*files.values(), demo) if not path.is_file()]
    if missing:
        raise FileNotFoundError("Windows 发行包缺少以下文件\n" + "\n".join(missing))
    check_sample_versions(files, version)
    check_capture_sources(demo, files, (*SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73, *SWIFT72, *NEW71, *PEN70, *BRUSH_STUDY))
    # The old installer stays in place until CRC verification succeeds.
    check_space(dist, 256 + sum(path.stat().st_size for path in (*files.values(), demo)) // 2**20)
    with tempfile.TemporaryDirectory(dir=dist) as tmp:
        staged = Path(tmp) / bundle.name
        with zipfile.ZipFile(staged, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            gallery_release.catalog(z, dist, version, offline)
            if offline:
                movies = sorted(key for key in files if key.endswith(".mp4") and gallery_release.media_group(key) == "classic")
                links = "".join(f'<li><a href="../{path}">{path}</a></li>' for path in movies)
                z.writestr("previews/index.html", '<!doctype html><meta charset="utf-8"><ul>' + links + '</ul>')

            def guide(name, text):
                if not offline:
                    text = gallery_release.core_links(name, text, files)
                z.writestr(name, text)

            for name, path in files.items():
                if name.startswith("observation/") and name.endswith(".mp4") and name.split("/")[1] in gallery_release.CLASSIC:
                    group = name.split("/")[1]
                    z.writestr(f"observation/{group}/index.html", gallery_release.movie_page(group, path.name))
                if name == "START-HERE.md":
                    intro = "[实机画廊与下载](gallery.html) · [发行与安装](docs/DISTRIBUTION.md)\n\n"
                    guide(name, intro + portable_start(path.read_text(encoding="utf-8")))
                elif name == "MCP.md":
                    guide(name, portable_mcp(path.read_text(encoding="utf-8")))
                elif name in PORTABLE_GUIDES:
                    guide(name, windows_guide(path))
                elif name == "docs/GAME-RUNTIME.md":
                    notes = path.read_text(encoding="utf-8")
                    z.writestr(name, re.sub(r"\[([^]]+)\]\(\.\./src/([^)]+)\)", r"\1（源码 `src/\2`）", notes))
                elif name == "observation/swift72/index.html":
                    z.writestr(name, gallery_release.swift_page(path))
                elif name == "docs/OBSERVER.md":
                    guide(name, portable_observer(path.read_text(encoding="utf-8")))
                elif name == "docs/CLOCK.md":
                    notes = path.read_text(encoding="utf-8").replace("../../servers/observer/README.md","OBSERVER.md")
                    notes = notes.replace("../dist/studies/memory/", "../observation/memory/").replace("../observer-adapter/MEMORY.md", "MEMORY.md")
                    notes = notes.replace("../dist/studies/clock/save/index.html","../observation/clock/save.html")
                    notes = notes.replace("../dist/studies/clock/","../observation/clock/")
                    guide(name, notes.replace("../dist/studies/rig/gallery/index.html","../observation/rig/index.html"))
                elif name.endswith(".md"):
                    guide(name, path.read_text(encoding="utf-8"))
                else:
                    z.write(path, name)
            with zipfile.ZipFile(demo) as project:
                for name in project.namelist():
                    z.writestr("demo-project/" + name, project.read(name))
        # Only retire an earlier installer after the new archive is complete.
        with zipfile.ZipFile(staged) as check:
            check_guide_links(check)
            if check.testzip() is not None:
                raise ValueError("新发行包校验失败，已保留原版本")
        staged.replace(bundle)
    print(bundle)
    if not offline:
        release_cache.retire(dist, bundle)


def demo_project(exe, *, dist=None):
    """Create a portable example. Validation can use a disposable output directory."""
    if dist is None:
        dist = ROOT / "dist"
    with tempfile.TemporaryDirectory(dir=dist) as tmp:
        root = Path(tmp) / "demo-project"
        sources = root / "content/mcfx"
        pack = root / "src/constellation"
        sources.mkdir(parents=True)
        pack.mkdir(parents=True)
        config = {"id": "constellation", "label": "星图工坊", "namespace": "constellation",
                  "datapack": "src/constellation", "minecraft_version": "1.21.8"}
        (root / "project.json").write_text(json.dumps(config, indent=2, ensure_ascii=False), encoding="utf-8")
        meta = {"pack": {"description": "MCFX Studio / Constellation", "pack_format": versions.profile("1.21.8")["data_format"]}}
        (pack / "pack.mcmeta").write_text(json.dumps(meta, indent=2), encoding="utf-8")
        def write(path, value):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

        write(root / "src/resourcepack/pack.mcmeta", {"pack": {
            "pack_format": versions.profile("1.21.8")["resource_format"], "description": "Constellation"}})
        write(root / "content/items/star_chart.json", {
            "id": "star_chart", "base_item": "minecraft:paper",
            "name": {"text": "星图", "italic": False, "color": "gold"},
            "lore": [{"text": "巡星环绕观星者。", "color": "aqua"}],
            "custom_data": {"constellation": {"star_chart": 1}}})
        (root / "content/poses").mkdir()
        shutil.copy2(EXAMPLE.with_name("watcher.json"), root / "content/poses")
        for tool in ("items", "poses"):
            subprocess.run([sys.executable, TOOLS / "mc.py", "build", tool, "--project", root],
                           check=True, stdout=subprocess.DEVNULL)
        for tag, func in (("load", "init"), ("tick", "dispatch")):
            write(pack / f"data/minecraft/tags/function/{tag}.json",
                  {"values": [f"constellation:pose/{func}"]})
        for name in (*ASTRAL_PATTERNS, *SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73, *SWIFT72, *NEW71, *PEN70, *BRUSH69, *INK68, *STREAMS, *LANTERNS, *BINDI, *BLOSSOM, *LOTUS, *BAMBOO, *EAVES, *CONTACT, *MIRROR, "huifeng","breeze","orbs_a","orbs_b","orbs","wind58","leaf58","pull58","yuyu","shuyu","beads_a","beads_b","beads","pop57","ember57","edge57","luoyu","yiling","tuzhu_a","tuzhu_b","tuzhu","liuyu","yihen","orb_a","orb_b","orb","luan","suling","whelp_a","whelp_b","whelp","crane","egret","glanceb","glance","coil","brush","dragon","inkline","tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","wake","wake_p","nectar","starlet", "eddy", "aroma", "minnow", "moth", "tidelet", "moonlet", "petalpair", "rain", "twinkle", "scent", "meteor", "vesper", "zephyr", "ever", "six", "gleam", "aster", "bow", "pearl", "crown", "lune", "dew", "tempo", "even", "line", "chime", "river", "reed", "home", "drift", "firefly", "ember", "stars", "gilt", "fleck", "scales", "fan", "silk", "halo", "glow", "glint", "pollen", "wing", "airwing", "flora", "petal", "petal_s", "wisp", "nova", "arc", "sigil", "crystal", "bloom", "glyph", "orrery", "burst", "rise", "abyss"):
            shutil.copy2(EXAMPLE.with_name(f"{name}.mcfx.json"), sources)
        looks = root / "content/mcfx-looks"
        looks.mkdir()
        shutil.copy2(EXAMPLE.parent / "autumn80/leaf.look.json", looks)
        # Reusable snapshots carry neither a project path nor a live dependency.
        # An imported action may be edited without altering these or the source pattern.
        for name in ("snow78", "sync78", "zhu78_c"):
            clip, = json.loads((sources / f"{name}.mcfx.json").read_bytes())["stroke_motions"]
            write(root / f"content/mcfx-gestures/{clip['id']}.gesture.json",
                  {"format":"mcfx-gesture-v1", "motion":clip})
        # Brushes are portable styles, without points, bindings or a playback clock.
        for pen, sample in (("orchid", "lan70"), ("leaf", "ye70"), ("light", "light70")):
            layers = json.loads((sources / f"{sample}.mcfx.json").read_bytes())["emitters"]
            settings = next(layer["source"]["settings"] for layer in layers
                            if layer["source"]["kind"] == "ink_stroke")
            write(root / f"content/mcfx-pens/{pen}.pen.json",
                  {"format": "mcfx-pen-v1", "id": pen, "style": settings["style"]})
        # Resolve shared patterns in the project, keeping the standalone
        # examples portable. Never let two different snapshots claim one ID.
        for name in ("mz_a","mz_b","mingzhu","huifeng","breeze","orbs_a","orbs_b","orbs","leaf58","yuyu","shuyu","beads_a","beads_b","beads","luoyu", "yiling", "tuzhu_b", "tuzhu"):
            path = sources / f"{name}.mcfx.json"
            effect = json.loads(path.read_bytes())
            for track in effect["emitters"][0]["source"]["settings"]["plume"]["tracks"]:
                if pattern := (track.get("instance") or {}).get("pattern"):
                    child = pattern["source"]
                    dest = sources / (child["id"] + ".mcfx.json")
                    if dest.exists() and json.loads(dest.read_bytes()) != child:
                        raise ValueError(f"conflicting mount source {dest}")
                    write(dest, child)
                    pattern["linked"] = True
            write(path, effect)
        shutil.copytree(EXAMPLE.with_name("rigs"),root/"content/mcfx-rigs")
        for name, template in (("mingzhu","whelp"),("huifeng","luan"),("breeze","suling"),("orbs","whelp"),("yuyu","luan"),("shuyu","suling"),("beads","whelp"),("luoyu", "luan"), ("yiling", "suling"), ("tuzhu", "whelp")):
            effect = json.loads((sources / f"{name}.mcfx.json").read_bytes())
            rig = json.loads((EXAMPLE.parent / f"rigs/{template}.rig.json").read_bytes())["rig"]
            rig["plume"] = effect["emitters"][0]["source"]["settings"]["plume"]
            write(root / f"content/mcfx-rigs/{name}.mount.json",
                  dict(format="mcfx-mount-v1", id=name, label=effect["label"], rig=rig,
                       duration=effect["timeline"]["duration_ticks"]))
        actions = root / "content/mcfx-actions"
        actions.mkdir()
        for effect, key, title in [("crane","takeoff","云汀 · 起飞"),("glance","turn","云海 · 回眸")]:
            document=json.loads((sources/(effect+".mcfx.json")).read_bytes())
            skeleton=document["emitters"][0]["source"]["settings"]
            animation=skeleton["animation"]
            motion=dict(ids=[b["id"] for b in animation["parts"]], parents=[b["parent"] for b in skeleton["joints"]],
                        duration=document["timeline"]["duration_ticks"],take=animation["take"],
                        reference=[dict(id=b["id"], name=b["name"], mirror=b.get("mirror"),
                                        parent=j["parent"], pivot=j["pivot"],bias=j.get("bias",[0,0,0]))
                                   for b,j in zip(animation["parts"],skeleton["joints"],strict=True)])
            write(actions / (key+".motion.json"),dict(format="mcfx-motion-v1",id=key,label=title,motion=motion))
        def clip(effect, key, label):
            layers = effect["emitters"][0]["source"]["settings"]["actions"]
            write(actions / (key + ".action.json"), dict(
                format="mcfx-action-v1", id=key, label=label, actions=layers))
        clip(json.loads((sources / "dragon.mcfx.json").read_bytes()), "cloud", "游龙 · 云中摆尾")
        motion = json.loads((sources / "coil.mcfx.json").read_bytes())["emitters"][0]["source"]["settings"]["performance"]
        write(actions / "circling.action.json",dict(format="mcfx-action-v1",id="circling",label="盘龙 · 六段动作",
              actions=[dict(c["action"],start=c["start"],end=c["end"]) for c in motion["clips"]]))
        for key in ("carp", "carp_n", "tide", "tide_r"):
            host = json.loads((sources / f"{key}.mcfx.json").read_bytes())
            layer = host["emitters"][0]
            child = layer["emission"]["events"]["rules"][0]["pattern"]["source"]
            if key.startswith("tide"):
                child["id"] = "tide_b" if key=="tide_r" else "tide_c"
                child["label"] = "洄游 · 整移骨架" if key=="tide_r" else "洄游 · 逐节骨架"
                write(sources / (key + ".mcfx.json"),host)
            write(sources / (child["id"] + ".mcfx.json"), child)
            if key == "carp":
                clip(child, "swim", "灵鲤 · 快摆")
        # Exercise shared motion in the example project. Standalone works
        # retain their independent snapshots for portable editing.
        motions = root / "content/mcfx-behaviors"
        motions.mkdir()
        for key, label, ids, layer in (("pulse","灯河合拍",("tempo","line","even","crown","lune","tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","starlet","eddy","rain","twinkle","meteor","vesper","ever","six","aster","bow"),0),
                                       ("echo","萤点同步",("chime","dew","pearl","gleam","zephyr","scent","aroma","wake","wake_p","nectar"),-1),
                                       ("current", "暖金长河", ("river", "reed"), 0),
                                       ("return", "萤点归心", ("home",), -1)):
            for name in ids:
                file = sources / (name + ".mcfx.json")
                effect = json.loads(file.read_bytes())
                stream = effect["emitters"][layer]["emission"]
                for n, row in enumerate(stream["behaviors"],1):
                    row["uid"] = f"op_{n}"
                if name == ids[0]:
                    base = stream["behaviors"]
                    write(motions / (key + ".behavior.json"), dict(
                        format="mcfx-behavior-v1", id=key, label=label, behaviors=base))
                assert key in ("pulse","echo") or stream["behaviors"] == base
                stream["behavior_link"] = dict(id=key, base=base)
                if name in ("tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","wake","wake_p","nectar","starlet","eddy","aroma"):
                    for rule in stream["events"]["rules"]:
                        rule["pattern"]["linked"] = True
                write(file, effect)
        shutil.copy2(EXAMPLE.with_name("fall.mcfx.json"), sources)
        scenes = root / "content/mcfx-scenes"
        scenes.mkdir()
        shutil.copy2(SKYFALL, scenes)
        shutil.copy2(EXAMPLE.with_name("warning.mcfx.json"), sources)
        battles = root / "content/mcfx-battles"
        battles.mkdir()
        flights = root / "content/mcfx-flights"
        flights.mkdir()
        for name in ("seeker", "volley", "range16"):
            shutil.copy2(EXAMPLE.parent / "volley" / f"{name}.flight.json", flights)
        shutil.copy2(EXAMPLE.parent / "chain/chain.flight.json", flights)
        for name in SEAL + BREACH + TEMPER + SHADE + VEIL:
            folder_name = "seal" if name in SEAL else "breach" if name in BREACH else "temper" if name in TEMPER else "shade" if name in SHADE else "veil"
            doc = json.loads((EXAMPLE.parent / f"{folder_name}/{name}.skill.json").read_text(encoding="utf-8"))
            for item in doc["assets"].values():
                data = item.pop("snapshot")
                folder, ext = {"pattern": (sources, "mcfx"), "flight": (flights, "flight"),
                               "scene": (scenes, "scene")}[item["kind"]]
                write(folder / f"{item['id']}.{ext}.json", data["document"])
                for key, pattern in data.get("patterns", {}).items():
                    write(sources / f"{key}.mcfx.json", pattern)
                item["mode"] = "reference"
            if name in SHADE + VEIL:
                styles = root / "content/mcfx-styles"
                styles.mkdir(exist_ok=True)
                for track in doc["tracks"]:
                    if track.get("looks"):
                        for style in track["looks"]:
                            write(styles / f"{style['id']}.style.json", style)
                        track["looks"] = [s["id"] for s in track["looks"]]
            path = root / f"content/mcfx-skills/{name}.skill.json"
            write(path, doc)
            run = json.loads(subprocess.check_output([exe, "skill", path, "--project", root]))
            assert run["hits"] == (96 if name == "ice12" else int(name in ("icecast", "icemove")))
        # A linked loadout exercises the project browser down to project
        # styles and patterns. Keep the standalone snapshots independent.
        trial = json.loads((EXAMPLE.parent/"trial/tduelf.trial.json").read_text())
        for slot in trial["slots"]:
            data=slot.pop("snapshot")
            if slot["id"]=="iceblade":
                ice=json.loads((root/"content/mcfx-skills/icecast.skill.json").read_text())
                data["assets"]=ice["assets"]
                write(root/"content/mcfx-skills/iceblade.skill.json",data)
            slot["mode"]="reference"
        linked=root/"content/mcfx-trials/tduelf.trial.json"
        write(linked,trial)
        res=json.loads(subprocess.check_output([exe,"trial",linked,"--project",root]))
        assert res["area_tests"]==16 and res["area_hits"]==12
        for name in ("csplitf","craidf"):
            file=root/f"content/mcfx-trials/{name}.trial.json"
            shutil.copy2(EXAMPLE.parent/f"clash/{name}.trial.json",file)
            result=json.loads(subprocess.check_output([exe,"trial",file,"--project",root,"--timeline"]))
            assert result["timeline"]["battle"]["peak"]==(2 if name=="csplitf" else 8)
        for name in ("edashf","ewallf","ehuntf"):
            file=root/f"content/mcfx-trials/{name}.trial.json"
            shutil.copy2(EXAMPLE.parent/f"evade/{name}.trial.json",file)
            result=json.loads(subprocess.check_output([exe,"trial",file,"--project",root,"--timeline"]))
            assert result["timeline"]["spatial"]
        for name in ("bseekf","bwallf","braidf"):
            file=root/f"content/mcfx-trials/{name}.trial.json"
            shutil.copy2(EXAMPLE.parent/f"bounds/{name}.trial.json",file)
            result=json.loads(subprocess.check_output([exe,"trial",file,"--project",root,"--timeline"]))
            checks=result["timeline"]["warning_checks"]
            assert checks and all(c["status"]=="同步" for c in checks)
        for name in ("scrossf","sgapf","sraidf"):
            file=root/f"content/mcfx-trials/{name}.trial.json"
            shutil.copy2(EXAMPLE.parent/f"slip/{name}.trial.json",file)
            result=json.loads(subprocess.check_output([exe,"trial",file,"--project",root,"--timeline"]))
            assert result["timeline"]["collisions"]["budget"]["peak"] > 0
        lessons = EXAMPLE.parent / "hunt"
        for name in HUNT[:-1]:
            shutil.copy2(lessons / f"{name}.mcfx.json", sources)
            shutil.copy2(lessons / f"{name}.scene.json", scenes)
        shutil.copy2(lessons / "hunt.battle.json", battles)
        for name in ("eclipse","landing"):
            shutil.copy2(EXAMPLE.with_name(name + ".battle.json"), battles)
        for name in (*TWINS, "resonance", "astral", "verdict", "sentinel", "landing"):
            shutil.copy2(EXAMPLE.with_name(name + ".scene.json"), scenes)
        alternate = json.loads((sources / "abyss.mcfx.json").read_text(encoding="utf-8"))
        alternate.update(id="abyss_lod", label="归墟 · 预算对照")
        write(sources / "abyss_lod.mcfx.json", alternate)
        shutil.copy2(ABYSS_POLICY, sources / "abyss_lod.budget.json")
        write(root / "mcfx-preview.json", {"format": "mcfx-preview-v1", "effect": SKIM93[0]})
        cmd = [exe, "project", "--project", root]
        subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
        subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
        # Keep the game ZIP and its author-only report outside the project.
        bundle = Path(tmp) / "constellation-twins-smart-1.21.8.zip"
        publish = [exe, "publish", "--project", root, "--scene", "twins_smart", "--out", bundle]
        report = json.loads(subprocess.check_output([*publish, "--compare"]))
        subprocess.run([*publish, "--check", "--revision", report["revision"]],
                       check=True, stdout=subprocess.DEVNULL)
        assert len(report["patterns"]) == 6 and report["load"]["particle_commands"] == 299168
        assert report["full_load"]["risk"] == "over" and report["load"]["risk"] == "within"
        report["output"] = bundle.name
        write(dist / "publication-0.30.json", report)
        bundle.replace(dist / bundle.name)
        archive_pack(root).replace(dist / "demo-project.zip")


def smoke(exe, temp, name, looping=True):
    source = EXAMPLE.with_name(f"{name}.mcfx.json")
    doc = json.loads(source.read_text(encoding="utf-8"))
    version = doc["minecraft_version"]
    if looping:
        src = source
    else:
        doc["timeline"]["loop"] = False
        src = temp / "test.json"
        src.write_text(json.dumps(doc), encoding="utf-8")
    pack = temp / (name if name != "ring" else "ring_loop" if looping else "ring_once")
    ns = f"fx{name}"
    cmd = [exe, "build", src, "--namespace", ns, "--out", pack]
    subprocess.run(cmd, check=True)
    subprocess.run([*cmd, "--check"], check=True)
    meta = json.loads((pack / "pack.mcmeta").read_text())
    if meta["pack"]["pack_format"] != versions.profile(version)["data_format"]:
        sys.exit("pack format differs from workspace profile")
    if name in (*PEN70, *NEW71, *SWIFT72, *SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73):
        # Frame files are deduplicated. Only the dispatch table maps ticks to frame ids.
        from observer import dispatch_table
        folder = pack / "data" / ns / "function"
        active = {t for t, _, _ in dispatch_table.calls(
            lambda name: (folder / name).read_bytes(), ns, doc["timeline"]["duration_ticks"])}
        if not active:
            raise ValueError(f"{name} 没有发射记录")
    if looping:
        pack = archive_pack(pack)
    commands = ["tick freeze", "forceload add 0 0"]
    expected = []

    def expect(condition, label):
        expected.append("MCFX_OK_" + label)
        commands.append(f"execute {condition} run say {expected[-1]}.")

    def score(who, tick, frames, label):
        expect(f"if entity @e[tag=fxring.instance,scores={{fxring.id={who},fxring.t={tick},fxring.frames={frames}}}]", label)

    spawn = "execute positioned 1 70 1 run function fxring:spawn"
    step = "function fxring:dispatch"
    commands.append(spawn)
    score(1, 0, 0, "init")
    if name in ("wisp", "arc"):
        commands.extend([step, "function fxring:kill {id:1}"])
    elif name == "abyss":
        for tick, hits, label in [(0, 0, "dark"), (1, 1, "mist"), (62, 2, "swirl"),
                                  (98, 3, "collapse"), (105, 4, "burst"), (115, 5, "wave"),
                                  (133, 6, "embers"), (139, 6, "rest"), (159, 6, "wrap")]:
            commands.extend([f"scoreboard players set @e[scores={{fxring.id=1}}] fxring.t {tick}", step])
            score(1, (tick + 1) % 160, hits, label)
        commands.append("function fxring:kill {id:1}")
    elif name in (*SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73, *SWIFT72, *NEW71, *PEN70, *BRUSH69, *INK68, *STREAMS, *LANTERNS, *BINDI, *BLOSSOM, *LOTUS, *BAMBOO, *EAVES, *CONTACT, *MIRROR, "petal", "petal_s","wing","airwing","flora","glow","glint","pollen","fan","silk","halo","gilt","fleck","scales","firefly","ember","stars","huifeng","breeze","orbs_a","orbs_b","orbs","wind58","leaf58","pull58","yuyu","shuyu","beads_a","beads_b","beads","pop57","ember57","edge57","luoyu","yiling","tuzhu_a","tuzhu_b","tuzhu","liuyu","yihen","orb_a","orb_b","orb","luan","suling","whelp_a","whelp_b","whelp","crane","egret","glanceb","glance","coil","brush","dragon","inkline","tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","wake","wake_p","nectar","starlet","eddy","aroma","rain","twinkle","scent","meteor","vesper","zephyr","ever","six","gleam","aster","bow","pearl","crown","lune","dew","tempo","chime","line","even","river","reed","home","drift"):
        # Before the moon grows large enough for its first sample the clock
        # advances but the frame counter stays at zero.
        moon_start = {"xianyue": 5, "yuebai": 8, **dict.fromkeys(("dianbo", "xy_a", "xy_b", "xy_c"), 5)}
        if name in moon_start:
            first = moon_start[name]
            commands.extend([f"scoreboard players set @e[scores={{fxring.id=1}}] fxring.t {first - 1}", step])
            score(1, first, 0, "before_moon")
        ticks = {**{key: (tick, 44, 88, 130, 186) for key, tick in moon_start.items()},
                 **dict.fromkeys(("dianbo", "xy_a", "xy_b", "xy_c"), (5, 44, 88, 130, 150)),
                 **dict.fromkeys(BRUSH69[:5], (0, 1, 2, 21, 42, 43, 55, 65, 90, 114, 122, 127, 132, 141, 151, 152, 180, 211, 250, 273, 289, 296)),
                 **dict.fromkeys(BRUSH69[5:], (0, 1, 21, 42, 55, 65, 90, 114, 122, 127, 132, 180, 211, 216, 223)),
                 **dict.fromkeys(INK68[2:5], (0, 21, 42, 55, 65, 90, 114, 122, 127, 132, 180, 211)),
                 **dict.fromkeys(INK68[5:], (0, 21, 42, 55, 65, 90, 114, 122, 127, 132, 180, 211, 223)),
                 **dict.fromkeys(("koi68", "solo68"), (0, 1, 21, 42, 55, 65, 90, 114, 122, 127, 132, 180, 211, 250, 273, 289, 296)),
                 **dict.fromkeys(STREAMS, (0, 41, 120, 131, 174, 187, 199, 205, 211, 216, 219, 231)),
                 **dict.fromkeys(LANTERNS, (0, 41, 120, 131, 174, 187, 199, 205, 211, 219, 231)),
                 **dict.fromkeys(BINDI, (0, 41, 110, 120, 138, 199, 204, 207, 211, 219, 225)),
                 **dict.fromkeys(BLOSSOM[:5], (0, 41, 110, 120, 138, 145, 150, 154, 207)),
                 "chu64": (0,117,120,138,146,154,162),
                 **dict.fromkeys(BLOSSOM[5:], (0, 22, 33, 43, 56, 63, 76, 109, 117)),
                 "slian": (0, 41, 110, 120, 138, 145, 207),
                 "yiban": (0, 117, 120, 138, 154),
                 **dict.fromkeys(("pour_a", "pour_b", "pour_c"), (0, 117, 120, 138, 144, 181)),
                 "ring63": (0, 33, 43, 76, 109),
                 "mark63": (0, 30, 56, 64, 103),
                 "silk63": (0, 22, 55, 63, 117),
                 "tingzhu": (0, 39, 87, 110, 155, 207, 233),
                 "yiqing": (0, 41, 95, 138, 199, 218),
                 **dict.fromkeys(("slip_a", "slip_b"), (0, 16, 51, 57, 73, 123)),
                 "slip_c": (0, 16, 53, 59, 75, 123),
                 "edge62": (0, 13, 44, 75, 115, 156),
                 "spin62": (0, 12, 56, 83, 108, 129),
                 "flow62": (0, 30, 55, 83, 123, 156),
                 "yanyu": (0, 13, 39, 44, 66, 87, 202, 224),
                 "yudi": (0, 12, 37, 47, 71, 219),
                 **dict.fromkeys(("pond_a", "pond_b", "pond_c"), (0, 30, 33, 78, 114, 153)),
                 "wall61": (0, 20, 25, 77, 117), "slip61": (0, 16, 51, 57, 73, 123),
                 "leaf61": (0, 65, 86, 144, 175),
                 "yidi": (0, 44, 88, 130, 150),
                 **dict.fromkeys(("spark60", "rain60", "veil60"), (0, 45, 75, 98, 118)),
                 **dict.fromkeys(("mz_a", "mz_b", "mingzhu"), (0, 97, 114, 131, 141)),
                 **dict.fromkeys(("lamp59", "stars59", "bird59"), (0, 76, 92, 96, 121)),
                 "wind58":(1,28,54,90,121),"leaf58":(0,10,24,74,118),"pull58":(0,12,25,67,131),"pop57": (0, 4, 8, 12, 18), "ember57": (1, 28, 54, 90, 121),
                 "edge57": (2, 10, 14, 54, 101)}
        # A frozen tick always advances the clock. The emission counter
        # advances only on sending ticks, including the alternating fish.
        quiet = {**dict.fromkeys(BRUSH69[:2], {0, 1, 21, 90, 114, 122, 132, 152, 180, 250, 296}),
                 **dict.fromkeys((*BRUSH69[2:5], "koi68"), {0, 2, 21, 42, 296}),
                 "red69": {223},
                 "tri69": {1, 55, 65, 122, 127, 211, 223},
                 "mist69": {1, 55, 65, 122, 127, 211, 216, 223},
                 "solo68": {0, 21, 42, 90, 114, 122, 132, 180, 250, 296},
                 **dict.fromkeys(("ember68","trace68","cross68"), {223})}.get(name, set())
        if name in (*PEN70, *NEW71, *SWIFT72, *SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73):
            # Include both written and silent positions. Let the server check the
            # dispatch table against the compiled drawing instead of assuming all
            # marks are visible every tick.
            length = doc["timeline"]["duration_ticks"]
            ticks[name] = sorted({0, 1, 2, 6, 7, 14, 25, 30, 41, 43, 45, 53, 66, 79, 85, 90, 102, 117,
                                  128, 145, 164, 181, 200, 211, length - 2, min(active), max(active)} - {length-1})
            if name in (*SWIFT72, *SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73):
                ticks[name] = sorted(set(ticks[name]) | {t for t in (80, 101, 108, 133, 154, 156, 158, 160, 182, 184, 186, 188, 232, 250, 252, 254, 256, 258) if t < length - 1})
            if name in (*SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81):
                ticks[name] = sorted(set(ticks[name]) | {38, 57, 75, 77, 78, 95, 99, 102, 115, 119, 132, 134, 137, 142, 152, 167, 172, 186, 195, 212, 232})
            if name in (*SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84):
                # Observe each contact and the following delayed response.
                moments = (60, 72, 89, 90, 91, 105, 122, 123, 124, 125, 134, 135, 136, 150, 170, 171, 172, 182, 183, 184, 185, 186, 224, 225, 226, 227, 243, 267, 309)
                ticks[name] = sorted(set(ticks[name]) | {t for t in moments if t < length - 1})
            if name in (*SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88):
                # Each release, its delayed partner and the shifted rim contact.
                moments = (53, 93, 96, 110, 126, 140, 156, 170, 175, 204, 222, 230, 231, 232, 234, 252, 282)
                ticks[name] = sorted(set(ticks[name]) | {t for t in moments if t < length - 1})
            if name in SKIM93:
                moments = (3, 6, 24, 60, 66, 67, 72, 73, 75, 87, 99, 102, 113, 117, 120, 122, 126, 132, 150, 153, 166, 171, 191, 192, 197, 204, 222, 252, 309, 318)
                ticks[name] = sorted(set(ticks[name]) | {t for t in moments if t < length - 1})
            if name in WING92:
                moments = (3, 6, 24, 60, 61, 72, 73, 90, 105, 120, 126, 127, 153, 154, 171, 191, 192, 195, 222, 223, 231, 252, 282, 309, 318)
                ticks[name] = sorted(set(ticks[name]) | {t for t in moments if t < length - 1})
            if name in SWALLOW91:
                moments = (3, 6, 24, 60, 84, 90, 105, 118, 120, 135, 147, 150, 159, 171, 197, 224, 231, 249, 282, 309, 318)
                ticks[name] = sorted(set(ticks[name]) | {t for t in moments if t < length - 1})
            if name in FLOCK90:
                moments = (3, 6, 24, 60, 84, 94, 105, 118, 135, 146, 150, 171, 197, 224, 245, 249, 282, 309, 318)
                ticks[name] = sorted(set(ticks[name]) | {t for t in moments if t < length - 1})
            if name in BLOOM89:
                # Local entrances, joins, petal convergence and the final shifted seeds.
                ticks[name] = sorted(set(ticks[name]) | {3, 4, 10, 19, 21, 22, 24, 25, 28, 34, 39, 46, 48, 75,
                                                          84, 120, 147, 151, 195, 249, 255, 294, 312, 318})
            if name in SKIFF83:
                moments = (60, 93, 117, 135, 162, 165, 171, 180, 183, 186, 204, 207, 210, 213, 228, 237, 249, 305)
                ticks[name] = sorted(set(ticks[name]) | {t for t in moments if t < length - 1})
            if name in FERRY82:
                # Frame the wing crossing, delayed water reflection, and the
                # independent holdout used by the colour retest.
                ticks[name] = sorted(set(ticks[name]) | {t for t in (72, 110, 126, 129, 135, 138, 141, 163, 169, 187, 204, 207, 210, 225, 241, 275) if t < length - 1})
            if name in AUTUMN80:
                ticks[name] = sorted(set(ticks[name]) | {38, 73, 75, 78, 94, 102, 118, 119, 120, 135, 141, 167, 173, 184, 185, 187, 195, 204})
            if name in FROST79:
                ticks[name] = sorted(set(ticks[name]) | {38, 75, 95, 102, 130, 135, 141, 142, 143, 163, 164, 165, 181, 194, 204})
            if name in SNOW78:
                ticks[name] = sorted(set(ticks[name]) | {95, 102, 130, 131, 132, 141, 142, 143, 163, 164, 165})
            if name in REED77:
                ticks[name] = sorted(set(ticks[name]) | {132, 142, 143, 144, 151, 152, 153})
            quiet = set(ticks[name]) - active
        sent = 0
        for tick in ticks.get(name, (1 if name in ("tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","starlet","eddy","rain","twinkle","meteor","vesper","ever","six","aster","bow","crown","lune","tempo","even","line","river","reed","drift") else 0, 28, 54, 90, 121)):
            commands.extend([f"scoreboard players set @e[scores={{fxring.id=1}}] fxring.t {tick}", step])
            sent += tick not in quiet
            score(1, tick+1, sent, f"pose_{tick}")
        if name == "chu64":
            # This one-drop study has no late blooms. Its clock keeps running.
            commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t 207", step])
            score(1, 208, len(ticks[name]), "quiet_after_bloom")
        last=doc["timeline"]["duration_ticks"]-1
        commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t "+str(last), step])
    elif name == "fall":
        commands.extend([step, "scoreboard players set @e[scores={fxring.id=1}] fxring.t 23"])
        score(1, 23, 1, "dive")
        commands.append(step)
    elif name == "rise":
        for tick, hits, label in [(0,0,"delay"), (6,1,"unfold"), (28,2,"pulse"),
                                  (60,3,"column"), (61,4,"tail"), (130,5,"last_trail"), (136,5,"rest"), (139,5,"wrap")]:
            commands.extend([f"scoreboard players set @e[scores={{fxring.id=1}}] fxring.t {tick}", step])
            score(1, (tick + 1) % 140, hits, label)
        commands.append("function fxring:kill {id:1}")
    elif name == "burst":
        commands.append(step)
        score(1, 1, 1, "vectors")
        commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t 18", step])
        score(1, 19, 2, "spray")
        commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t 25", step])
        score(1, 26, 2, "decay")
        commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t 99", step])
        score(1, 0, 2, "wrap")
        commands.append("function fxring:kill {id:1}")
    elif name in ("bloom", "glyph", "orrery"):
        commands.extend([step, step])
        score(1, 2, 1, "first")
        commands.append(step)
        score(1, 3, 2, "second")
        commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t 54", step])
        score(1, 55, 3, "draw")
        commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t 98", step, step])
        score(1, 0, 4, "wrap")
        commands.append("function fxring:kill {id:1}")
    elif name in ("sigil", "crystal"):
        commands.extend([step, step, step, step])
        score(1, 4, 1, "held")
        commands.append(step)
        score(1, 5, 2, "array")
        commands.append("function fxring:kill {id:1}")
    elif name in ("orbit", "nova"):
        commands.extend([step,step,step])
        score(1,3,1,"interval")
        commands.append(step)
        score(1,4,2,"emit")
        commands.append("function fxring:kill {id:1}")
    elif looping:
        commands.extend([spawn, "function fxring:pause {id:1}", step])
        score(1, 0, 0, "paused")
        score(2, 1, 1, "other")
        commands.extend(["function fxring:resume {id:1}", step])
        score(1, 1, 1, "resume")
        score(2, 2, 1, "quiet")
        commands.extend(["function fxring:kill {id:1}", spawn, "function fxring:kill {id:1}"])
        expect("unless entity @e[scores={fxring.id=1}]", "removed")
        score(3, 0, 0, "stale")
        commands.append("execute store result score #observed fxring.frames run function fxring:stats {id:1}")
        expect("if score #observed fxring.frames matches -1", "stale_stats")
        commands.extend(["function fxring:kill {id:3}",
                         "scoreboard players set @e[scores={fxring.id=2}] fxring.t 39", step])
        score(2, 0, 1, "wrap")
        commands.append(step)
        score(2, 1, 2, "restart")
        commands.append("execute store result score #observed fxring.frames run function fxring:stats {id:2}")
        expect("if score #observed fxring.frames matches 2", "stats")
        commands.append("function fxring:kill {id:2}")
    else:
        commands.extend(["scoreboard players set @e[scores={fxring.id=1}] fxring.t 38", step])
        score(1, 39, 1, "last")
        commands.append(step)
    expect("unless entity @e[type=minecraft:marker,tag=fxring.instance]", "cleanup")
    commands.extend([spawn, "tick step 1"])
    delayed = (name in (*PEN70, *NEW71, *SWIFT72, *SKIM93, *WING92, *SWALLOW91, *FLOCK90, *BLOOM89, *PUFF88, *HALL87, *BELL86, *RAIN85, *PEARL84, *SKIFF83, *FERRY82, *LAMP81, *AUTUMN80, *FROST79, *SNOW78, *REED77, *WILLOW76, *KITE75, *LEAP74, *EDGE73) and 0 not in active) or name in (*BRUSH69[:5], "koi68", "solo68", "dianbo", "xy_a", "xy_b", "xy_c", "xianyue", "yuebai", "wind58","ember57","edge57","rise", "abyss", "tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","starlet", "eddy", "rain", "twinkle", "meteor", "vesper", "ever", "six", "aster", "bow", "crown", "lune", "tempo", "even", "line", "river", "reed", "drift")
    score(4 if looping and name == "ring" else 2, 1, 0 if delayed else 1, "tick_tag")
    if name in BRUSH69[:2]:
        commands.append("tick step 2")
        score(2, 3, 1, "first_launch")
    if name in (*BRUSH69[2:5],"koi68","solo68","tide","tide_r","carp_n","carp","jin_p","bai_p","jin","bai","shoal","koi","starlet", "eddy", "rain", "twinkle", "meteor", "vesper", "ever", "six", "aster", "bow", "crown", "lune", "tempo", "even", "line", "river", "reed", "drift"):
        commands.append("tick step 1")
        score(2, 2, 1, "first_launch")
    commands = [cmd.replace("fxring", ns) for cmd in commands]
    run_assertions(pack, commands, expected, version)


def budget_pack(exe, folder):
    pack = folder / "abyss-budget-1.21.8"
    cmd = [exe, "build", EXAMPLE.with_name("abyss.mcfx.json"), "--namespace", "fxabyssq", "--out", pack,
           "--budget", ABYSS_POLICY]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
    subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
    return archive_pack(pack)


def budget_report(exe, dist):
    """Reproducible one-viewer comparison from the actual source and compiled tiers."""
    import tomllib
    source = EXAMPLE.with_name("abyss.mcfx.json")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    manifest = json.loads((dist / "abyss-budget-1.21.8/mcfx-manifest.json").read_text())["stats"]

    def predict(profile, distance, n=1, gap=0):
        cmd = [exe, "analyze", source, "--budget", profile, "--distance", str(distance),
               "--instances", str(n), "--spacing", str(gap)]
        return json.loads(subprocess.check_output(cmd))

    distances = [predict(ABYSS_POLICY, d) for d in (8, 16, 24, 29)]
    for result in distances[:3]:
        stats = manifest["tiers"][result["band"]]
        for key in ("particle_commands", "peak_sites", "requested_particles", "peak_requested"):
            assert stats[key] == result["after"][key], (key, result["band"])
        assert stats["viewer_estimate"]["peak_expected_demand"] == result["after"]["peak_expected_demand"]
    assert distances[3]["after"]["particle_commands"] == 0
    settings = json.loads(ABYSS_POLICY.read_text())
    qualities = {}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        path = Path(tmp) / "tier.budget.json"
        for q in ("high", "balanced", "economy"):
            path.write_text(json.dumps(dict(settings, quality=q)), encoding="utf-8")
            qualities[q] = predict(path, 8)["after"]
    report = {
        "compiler_version": version, "minecraft_version": "1.21.8",
        "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
        "budget_sha256": hashlib.sha256(ABYSS_POLICY.read_bytes()).hexdigest(),
        "scope": "one viewer, all instances at the same distance, steady loop, simulation only",
        "policy": settings, "quality_at_8_blocks": qualities, "original": distances[0]["before"],
        "distance_bands": {str(r["distance"]): r["after"] for r in distances},
        "four_instances": {str(gap): predict(ABYSS_POLICY, 8, 4, gap) for gap in (0, "auto")},
        "max_timeline_tests": manifest["dispatch_checks_per_instance_tick"],
        "max_distance_tests": manifest["distance_checks_max"],
        "stored_particle_commands": manifest["stored_particle_commands"],
    }
    path = dist / ("abyss-budget-" + version.rsplit(".", 1)[0] + ".json")
    path.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def twin_packs(exe, folder):
    """The three saved scores must still match the deterministic planner."""
    source = EXAMPLE.with_name("twins.scene.json")
    result = json.loads(subprocess.check_output([exe, "scene", source, "--smart"]))
    plan = result["plan"]
    for (name, ns), key, mode in zip(TWINS.items(), (None, "staggered_scene", "scene"), ("before","staggered","after")):
        scene = source.with_name(name + ".scene.json")
        data = json.loads(scene.read_text(encoding="utf-8"))
        if key:
            assert data == dict(plan[key], id=name, label=data["label"]), name
        assert data["id"] == name
        out = folder / f"{name}-1.21.8"
        cmd = [exe, "scene", scene, "--namespace", ns, "--out", out]
        report = json.loads(subprocess.check_output(cmd))
        subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
        for metric in ("particle_commands", "peak_sites", "requested_particles", "peak_per_queue"):
            assert report["after"][metric] == plan[mode][metric]
        print(archive_pack(out))
    (folder / "twins-load.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def scene_pack(exe, folder, auto):
    suffix = "-auto" if auto else ""
    out = folder / f"skyfall{suffix}-1.21.8"
    ns = "fxskyauto" if auto else "fxsky"
    cmd = [exe, "scene", SKYFALL, "--namespace", ns, "--out", out]
    if auto:
        cmd.append("--auto")
    result = json.loads(subprocess.check_output(cmd))
    subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
    assert result["after"]["peak_sites"] == (1614 if auto else 2592)
    assert result["after"]["particle_commands"] == 113882
    assert result["starts"][-2:] == [147, 170]
    if auto:
        (folder / "skyfall-load.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return archive_pack(out)


def verdict_packs(exe, dest):
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in ("normal", "long", "break", "manual"):
            pack = Path(tmp) / f"verdict-{name}-1.21.8.zip"
            cmd = [exe, "scene", EXAMPLE.with_name("verdict.scene.json"), "--demo", name,
                   "--namespace", "fxverdict", "--out", pack]
            report = json.loads(subprocess.check_output(cmd))["runtime"]
            assert report["autoplay"] == (None if name == "manual" else name)
            subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
            pack.replace(dest / pack.name)


def battle_packs(exe, dest):
    report = {}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for mode in ("full", "static", "dynamic", "landing"):
            simple = mode == "landing"
            scene = "landing" if simple else "eclipse"
            name = scene if simple else scene + "-" + mode
            pack = Path(tmp) / f"{name}-1.21.8.zip"
            cmd = [exe, "battle", EXAMPLE.with_name(scene + ".battle.json"), "--mode",
                   "dynamic" if simple else mode, "--namespace", "fx" + scene, "--out", pack]
            metrics = json.loads(subprocess.check_output(cmd))
            subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
            if not simple:
                assert metrics["peak_instances"] == 5 and metrics["callbacks"] == report.get("full", metrics)["callbacks"]
            report[mode] = metrics
            pack.replace(dest / pack.name)
    (dest / "eclipse-comparison.json").write_text(json.dumps(report, indent=2), encoding="utf-8")


PRACTICE = ("circle", "sector", "lane", "spark", "mend", "dash", "wave", "training", "field16", "field16_before")


HUNT = ("bolt", "sweep", "thrust", "link", "aura", "hunt")


VOLLEY = ("arrow","seeker","ember","pierce","recall","ray","volley","range1","range4","range8","range16")


CHAIN = ("frost","split","jump","blade","seed","ripple","chain","link8","link16")


VEIL = tuple(f"{stem}{v}" for stem in ("vlight","vcurve","vbreak","vrain","veight") for v in "rsd") + ("vproof",)
SHADE = ("shcut","shrise","shspin","shcross","shfour")
TEMPER = ("txsteel","txember","txfrost","txstorm","txfour")
BREACH = ("brfront","brexit","bredge","brmulti","brcross")
SEAL = ("icecast", "icemove", "icewall", "icecut", "ice12")


ACCORD = tuple(stem+v for stem in ("acombo","aduel","ahunt","araid","astorm") for v in "rof")


MELEE = tuple(stem+v for stem in ("mchain","mchase","mice","mclash","mhunt") for v in "rof")


TRIAL = tuple(stem+v for stem in ("tcut","tice","tbreak","tcross","tduel") for v in "rof")
TRIAL_PROBES = tuple(k+v for k in ("tcutf","ticef","tbreakf") for v in "12")


CLASH = tuple(stem+v for stem in ("cprobe","cfrost","csplit","cbreak","craid") for v in "rof")
CLASH_PACKS=(*CLASH,"cfref","cfref1","cfref2","csplitf-game","craidf-game")

EVADE = tuple(stem+v for stem in ("eturn","efeint","edash","ewall","ehunt") for v in "rof")
EVADE_PACKS=(*EVADE,"eref","eref1","eref2","ecalf","ehuntf-game","ewallf-game","edashf-game")

SLIP = tuple(stem+v for stem in ("sgraze","scross","sblink","sgap","sraid") for v in "rof")
SLIP_PACKS=(*SLIP,"sref","sref1","sref2","scalf","sraidf-game","sgapf-game","scrossf-game","sblinkf-game")
BOUNDS = tuple(stem+v for stem in ("bseal","bseek","bturn","bwall","braid") for v in "rof")
BOUNDS_PACKS=(*BOUNDS,"bref","bref1","bref2","bcalf","braidf-game","bwallf-game","bseekf-game","bturnf-game")

def clash_packs(exe,dest,series="clash"):
    names,packs={"slip":(SLIP,SLIP_PACKS),"bounds":(BOUNDS,BOUNDS_PACKS),"evade":(EVADE,EVADE_PACKS),"clash":(CLASH,CLASH_PACKS)}[series]
    dest.mkdir(exist_ok=True)
    summary={}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in packs:
            mode={"1":"solo","2":"score","e":"game"}.get(name[-1],"practice")
            doc=name.removesuffix("-game").rstrip("12")
            pack=Path(tmp)/f"{name}-1.21.8.zip"
            ns="j"+doc if mode!="game" else "duel"
            cmd=[exe,"trial",EXAMPLE.parent/series/f"{doc}.trial.json","--mode",mode,
                 "--namespace",ns,"--out",pack]
            if name in names:
                tape=Path(tmp)/f"{name}.replay.json"
                cmd.extend(["--record",tape])
            info=json.loads(subprocess.check_output(cmd))
            assert info["environment"]==mode
            subprocess.run([*cmd,"--check"],check=True,stdout=subprocess.DEVNULL)
            if name in names:
                tape.replace(dest/tape.name)
            pack.replace(dest/pack.name)
            summary[name]=info
    (dest/"estimates.json").write_text(json.dumps(summary,ensure_ascii=False,indent=2)+"\n")

def trial_packs(exe,dest):
    dest.mkdir(exist_ok=True)
    summary={}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in (*TRIAL,*TRIAL_PROBES,"tduelf-game"):
            mode={"1":"solo","2":"score","e":"game"}.get(name[-1],"practice")
            doc=name.removesuffix("-game").rstrip("12")
            pack=Path(tmp)/f"{name}-1.21.8.zip"
            ns="z"+doc if mode!="game" else "sword"
            cmd=[exe,"trial",EXAMPLE.parent/"trial"/f"{doc}.trial.json","--mode",mode,
                 "--namespace",ns,"--out",pack]
            info=json.loads(subprocess.check_output(cmd))
            assert info["environment"]==mode
            subprocess.run([*cmd,"--check"],check=True,stdout=subprocess.DEVNULL)
            pack.replace(dest/pack.name)
            summary[name]=info
    (dest/"estimates.json").write_text(json.dumps(summary,ensure_ascii=False,indent=2)+"\n")


def melee_packs(exe, dest):
    dest.mkdir(exist_ok=True)
    summary = {}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in MELEE:
            pack = Path(tmp) / f"{name}-1.21.8.zip"
            tape = Path(tmp) / f"{name}.replay.json"
            cmd = [exe, "melee", EXAMPLE.parent / "melee" / f"{name}.melee.json",
                   "--namespace", "j"+name, "--out", pack, "--record", tape]
            report = json.loads(subprocess.check_output(cmd))
            assert report["battle"]["melee"] and not report["missing"] and report["casts"]==report["done"]
            subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
            pack.replace(dest / pack.name)
            tape.replace(dest / tape.name)
            summary[name] = report
    (dest / "estimates.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2)+"\n")


def accord_packs(exe, dest):
    dest.mkdir(exist_ok=True)
    summary = {}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in ACCORD:
            pack = Path(tmp) / f"{name}-1.21.8.zip"
            cmd = [exe, "accord", EXAMPLE.parent / "accord" / f"{name}.accord.json",
                   "--namespace", "g"+name, "--out", pack]
            report = json.loads(subprocess.check_output(cmd))
            assert report["battle"]["accord"] and report["dropped_sites"] == 0
            subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
            pack.replace(dest / pack.name)
            summary[name] = report
    (dest / "estimates.json").write_text(json.dumps(summary, ensure_ascii=False,indent=2)+"\n")


def flight_packs(exe, dest, collection="volley"):
    dest.mkdir(exist_ok=True)
    summary = {}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        kind = "skill" if collection in ("seal", "breach","temper","shade","veil") else "flight"
        for name in {"chain": CHAIN, "volley": VOLLEY, "seal": SEAL, "breach": BREACH,"temper": TEMPER, "shade": SHADE, "veil": VEIL}[collection]:
            pack = Path(tmp) / f"{name}-1.21.8.zip"
            cmd = [exe, kind, EXAMPLE.parent / collection / f"{name}.{kind}.json",
                   "--namespace", "fx"+name, "--out", pack]
            report = json.loads(subprocess.check_output(cmd))
            assert report["battle"]["flight"] and report["dropped_sites"] == 0
            subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
            pack.replace(dest / pack.name)
            summary[name] = report
        if collection == "veil":
            shared = Path(tmp) / "fxteam-1.21.8.zip"
            src = EXAMPLE.parent / collection
            subprocess.run([exe, "ensemble", "fxteam", "23", "30", shared,
                            src / "vcurved.skill.json", src / "vbreakd.skill.json"],
                           check=True, stdout=subprocess.DEVNULL)
            shared.replace(dest / shared.name)
    (dest/"estimates.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")


def hunt_packs(exe, dest):
    dest.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in HUNT:
            pack = Path(tmp) / f"{name}-1.21.8.zip"
            cmd = [exe, "battle", EXAMPLE.parent / "hunt" / f"{name}.battle.json",
                   "--namespace", "fx"+name, "--out", pack]
            report = json.loads(subprocess.check_output(cmd))
            assert report["battle"]["anchors"] and not report["guard_failed"]
            assert report["peak_instances"] == (10 if name == "hunt" else 1)
            subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
            pack.replace(dest / pack.name)


def practice_packs(exe, dest):
    dest.mkdir(exist_ok=True)
    report = {}
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in PRACTICE:
            parent = EXAMPLE.parent if name.startswith("field") else EXAMPLE.parent / "practice"
            ns = "fxfield" if name.startswith("field") else ("fxtrain" if name == "training" else "fx"+name)
            pack = Path(tmp) / f"{name}-1.21.8.zip"
            cmd = [exe, "battle", parent / f"{name}.battle.json", "--namespace", ns, "--out", pack]
            report[name] = json.loads(subprocess.check_output(cmd))
            subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
            pack.replace(dest / pack.name)
    assert report["field16"]["missed_frames"] == 0 and report["field16_before"]["missed_frames"] == 38
    assert report["training"]["peak_instances"] == 7 and not report["training"]["guard_failed"]
    (dest / "comparison.json").write_text(json.dumps(report, indent=2), encoding="utf-8")


def slip_smoke(exe, folder):
    """Cast the shipped game API against real slab/stair states in a disposable world."""
    pack = folder / "slip_live"
    source = EXAMPLE.parent/"slip/sgapf.trial.json"
    subprocess.run([exe,"trial",source,"--mode","game","--namespace","sp","--out",pack],
                   check=True,stdout=subprocess.DEVNULL)
    hooks=pack/"data/check/function"
    hooks.mkdir(parents=True)
    (pack/"data/sp/tags/function/on_physics_over.json").write_text('{"values":["check:over"]}')
    (hooks/"over.mcfunction").write_text("scoreboard players add #reported sp.b 1\n")
    (hooks/"step5.mcfunction").write_text("function sp:dispatch\n"*5)
    commands=["tick freeze","forceload add -24 -24 24 24","fill -7 90 -7 7 90 7 stone",
              'summon minecraft:marker 0.25 91 -6.0 {Tags:["sp.player"]}',
              'summon minecraft:marker 0.625 91 1.5 {Tags:["sp.target"]}',
              "scoreboard players set @e[tag=sp.player] sp.team 1",
              "scoreboard players set @e[tag=sp.target] sp.team 2",
              "scoreboard players set #physics_limit sp.b 1"]
    checks=[]
    def expect(test):
        checks.append(f"MCFX_OK_slip_{len(checks)}")
        commands.append(f"execute {test} run say {checks[-1]}.")
    for block,box,hit,wall in [
            ("stone_slab[type=bottom]",True,1,0),
            ("stone_slab[type=top]",True,0,1),
            ("stone_stairs[facing=south,half=bottom,shape=straight]",True,0,1),
            ("air",False,0,0)]:
        commands.extend([f"setblock 0 91 -2 {block}",
                         f"scoreboard players set @e[tag=sp.target] sp.hw {19 if box else 0}",
                         f"scoreboard players set @e[tag=sp.target] sp.hh {58 if box else 0}",
                         "execute as @e[tag=sp.player,limit=1] at @s run function sp:cast/iceblade"])
        expect("if score #answer sp.b matches 0")
        commands.extend(["function check:step5"]*4)
        commands.extend(["scoreboard players get #hits sp0.b","scoreboard players get #walls sp0.b"])
        expect(f"if score #hits sp0.b matches {hit} if score #walls sp0.b matches {wall}")
        commands.extend(["function check:step5"]*10)
        expect("unless entity @e[tag=sp.active] unless entity @e[tag=sp0.pending]")
    expect("if score #reported sp.b matches 1.. if score #reported sp.b = #physics_over sp.b if score #physics_peak sp.b matches 32")
    run_assertions(pack,commands,checks,"1.21.8")



def bounds_smoke(exe,folder):
    """Exercise live blocks, the exact voxel edge and a moving target in game mode."""
    pack=folder/"bounds_live"
    def demo(name):
        return json.loads((EXAMPLE.parent/f"bounds/{name}.trial.json").read_text())
    doc=demo("bwallf")
    other=demo("bseekf")
    chase=other["slots"][0]
    chase["id"]=chase["snapshot"]["id"]="chase"
    doc["slots"].append(chase)
    doc["field"]["space"]["bindings"]["chase"]=other["field"]["space"]["bindings"]["shcut"]
    source=folder/"bounds.trial.json"
    source.write_text(json.dumps(doc,ensure_ascii=False))
    subprocess.run([exe,"trial",source,"--mode","game","--namespace","bd","--out",pack],
                   check=True,stdout=subprocess.DEVNULL)
    hooks=pack/"data/check/function"
    hooks.mkdir(parents=True)
    (pack/"data/bd/tags/function/on_hit.json").write_text('{"values":["check:hit"]}')
    (hooks/"hit.mcfunction").write_text("scoreboard players add #struck bd.b 1\n")
    actor="@e[tag=bd.player,limit=1]"
    wall="fill 0 91 -1 3 93 -1 "
    commands=["tick freeze","forceload add -24 -24 24 24","fill -7 90 -7 7 90 7 stone",
              "fill -4 91 1 -3 91 3 stone",wall+"stone",
              'summon minecraft:marker 0.25 91 -3.25 {Tags:["bd.player"]}',
              'summon minecraft:marker 1.75 91 1.5 {Tags:["bd.target","back"]}',
              'summon minecraft:marker -1.75 91 1.5 {Tags:["bd.target","open"]}',
              "scoreboard players set @e[tag=bd.player] bd.team 1",
              "scoreboard players set @e[tag=bd.target] bd.team 2"]
    commands.extend(f"scoreboard players set #{key} bd.b 0" for key in ("struck","wedge","wsent","wclip","wspill"))
    checks=[]
    def expect(test):
        checks.append(f"MCFX_OK_bounds_{len(checks)}")
        commands.append(f"execute {test} run say {checks[-1]}.")
    def cast(skill):
        commands.append(f"execute as {actor} at @s run function bd:cast/{skill}")
        expect("if score #answer bd.b matches 0")
    def advance(n):
        while n:
            m=min(n,2)
            (hooks/f"step{m}.mcfunction").write_text("function bd:dispatch\n"*m)
            commands.append(f"function check:step{m}")
            n-=m
    cast("shcut")
    advance(1)
    expect("if score #wedge bd.b matches 22 if score #wclip bd.b matches 10")
    advance(15)
    expect("if score #struck bd.b matches 1 if score #wedge bd.b matches 198 if score #wclip bd.b matches 105")
    expect("if score #wsent bd.b matches 273 if score #wspill bd.b matches 0")
    commands.append(wall+"air")
    advance(2)
    cast("shcut")
    advance(16)
    expect("if score #struck bd.b matches 3")
    commands.extend(["kill @e[tag=open]","tp @e[tag=back] -2.6 91 0.0"])
    cast("chase")
    advance(8)
    commands.append("tp @e[tag=back] 0.0 91 0.0")
    advance(3)
    expect("if entity @e[tag=bd1.note0,x=0,y=91,z=0,distance=..0.02]")
    commands.append("tp @e[tag=back] 3.8 91 0.0")
    advance(4)
    expect("if entity @e[tag=bd1.note0,x=0,y=91,z=0,distance=..0.02]")
    advance(3)
    expect("if score #struck bd.b matches 3 if score #zout bd1.b matches 1")
    advance(46)
    expect("if score #struck bd.b matches 3 unless entity @e[tag=bd.active] unless entity @e[tag=bd0.worigin]")
    run_assertions(pack,commands,checks,"1.21.8")


def evade_smoke(exe,folder):
    """Move a real caster between startup and impact, then interpose real blocks."""
    pack=folder/"evade_live"
    def demo(k):
        return json.loads((EXAMPLE.parent/f"evade/{k}.trial.json").read_text())
    source=demo("edashf")
    source["slots"].extend(demo("ewallf")["slots"])
    field=source["field"]
    field["rules"]={"shcut":{"sight":True,"cover":True}}
    tracks=source["slots"][1]["snapshot"]["tracks"]
    halo=len(tracks)
    tracks.append(dict(next(t for t in tracks if t["id"]=="focus"),id="halo",after="arrow",delay=1))
    field["space"]["bindings"]["iceblade"]={"arrow":{"source":"caster"},"halo":{"source":"projectile"}}
    field["space"]["bindings"]["shcut"]["edge"]["ground"]=True
    doc=folder/"map.trial.json"
    doc.write_text(json.dumps(source,ensure_ascii=False))
    subprocess.run([exe,"trial",doc,"--mode","game","--namespace","ev","--out",pack],
                   check=True,stdout=subprocess.DEVNULL)
    hooks=pack/"data/check/function"
    hooks.mkdir(parents=True)
    (pack/"data/ev/tags/function/on_hit.json").write_text('{"values":["check:hit"]}')
    (hooks/"hit.mcfunction").write_text("scoreboard players add #struck ev.b 1\n")
    cmd=["tick freeze","forceload add -32 -32 32 32","fill -5 90 -6 5 90 8 stone",
         'summon minecraft:marker 0 91 0 {Tags:["ev.player"]}',
         'summon minecraft:marker 0 91 2.5 {Tags:["ev.target"]}',
         "scoreboard players set @e[tag=ev.player] ev.team 1",
         "scoreboard players set @e[tag=ev.target] ev.team 2",
         "scoreboard players set #struck ev.b 0"]
    checks=[]
    def expect(expr):
        checks.append(f"MCFX_OK_evade_{len(checks)}")
        cmd.append(f"execute {expr} run say {checks[-1]}.")
    def step(n):
        while n:
            m=min(n,4)
            (hooks/f"step{m}.mcfunction").write_text("function ev:dispatch\n"*m)
            cmd.append(f"function check:step{m}")
            n-=m
    actor="@e[tag=ev.player,limit=1]"
    def call(skill):
        cmd.append(f"execute as {actor} at @s run function ev:cast/{skill}")
    wall="fill -2 91 1 2 94 1 "
    cmd.append(wall+"stone")
    call("shcut")
    expect("if score #answer ev.b matches 3 unless entity @e[tag=ev.active]")
    cmd.append(wall+"air")
    call("shcut")
    expect("if score #answer ev.b matches 0")
    step(8)
    cmd.append(wall+"stone")
    step(9)
    expect("if score #struck ev.b matches 0 if score #zout ev0.b matches 1")
    step(30)
    cmd.extend([wall+"air",f"tp {actor} 0 91 -4 90 0"])
    call("shcut")
    step(12)
    cmd.append(f"tp {actor} 0.0 93 0.0 0 0")
    step(4)
    expect("if score #struck ev.b matches 1 if score #zhit ev0.b matches 1")
    expect("if entity @e[tag=ev.player,x=0,y=93,z=0,distance=..0.1]")
    step(30)
    cmd.extend([f"tp {actor} 0 91 0 0 0","tp @e[tag=ev.target] 0 91 7",
                "fill -3 91 3 3 93 3 stone"])
    call("iceblade")
    step(19)
    expect("if score #walls ev1.b matches 1 if score #struck ev.b matches 1")
    expect(f"at @e[tag=ev1.head,limit=1] if entity @e[tag=ev1.note{halo},distance=..0.02]")
    step(55)
    expect("unless entity @e[tag=ev.active] unless entity @e[tag=ev.prop] unless entity @e[tag=ev.role]")
    cmd.append("fill -3 91 3 3 93 3 air")
    call("iceblade")
    step(32)
    expect("if score #struck ev.b matches 3")
    run_assertions(pack,cmd,checks,"1.21.8")


def clash_smoke(exe,folder):
    """Check the actual release, without the Observer driver and its fixtures."""
    pack=folder/"clash_live"
    result=json.loads(subprocess.check_output([exe,"trial",EXAMPLE.parent/"clash/csplitf.trial.json",
        "--mode","game","--namespace","duel","--out",pack]))
    assert result["environment"]=="game" and not (pack/"data/duel/function/spawn.mcfunction").exists()
    hooks=pack/"data/check/function"
    hooks.mkdir(parents=True)
    for event in ("cast","hit","grant","spend","expire","interrupt"):
        (pack/f"data/duel/tags/function/on_{event}.json").write_text(json.dumps({"values":[f"check:{event}"]}))
        (hooks/f"{event}.mcfunction").write_text(f"scoreboard players add #{event} duel.b 1\n")
    cmd=["tick freeze","forceload add -32 -32 32 32"]
    checks=[]
    def expect(expr):
        checks.append(f"MCFX_OK_clash_{len(checks)}")
        cmd.append(f"execute {expr} run say {checks[-1]}.")
    def step(n):
        while n:
            size=min(n,4)
            (hooks/f"step{size}.mcfunction").write_text("function duel:dispatch\n"*size)
            cmd.append(f"function check:step{size}")
            n-=size
    def call(actor,fn):
        cmd.append(f"execute as @e[tag={actor},limit=1] at @s run function duel:{fn}")
    for name,team,x,z in (("mage",1,0,-6),("blade",1,0,-1.5),("boss",2,0,1),("ally",1,0,0)):
        cmd.append(f'summon minecraft:armor_stand {x} 91 {z} {{Tags:["{name}","duel.target"],NoGravity:1b}}')
        cmd.append(f"scoreboard players set @e[tag={name}] duel.team {team}")
    call("blade","cast/shatter")
    expect("if score #answer duel.b matches 4 unless entity @e[tag=duel.active]")
    call("mage","cast/iceblade")
    call("mage","cast/iceblade")
    expect("if score #answer duel.b matches 1 if score #cast duel.b matches 1")
    step(20)
    expect("unless score @e[tag=boss,limit=1] duel.m1 matches 1..")
    step(1)
    expect("if score @e[tag=boss,limit=1] duel.m1 matches 1 if score #grant duel.b matches 1")
    expect("unless score @e[tag=ally,limit=1] duel.m1 matches 1..")
    step(1)
    call("blade","cast/shatter")
    expect("if score #spend duel.b matches 1 if score @e[tag=boss,limit=1] duel.m1 matches 0")
    call("mage","cast/shatter")
    expect("if score #answer duel.b matches 4 if score #cast duel.b matches 2")
    step(16)
    expect("if score #hit duel.b matches 3 if score #zhit duel0.b matches 1 if score #zhit duel1.b matches 1")
    step(31)
    expect("unless entity @e[tag=duel.active]")
    call("mage","cast/iceblade")
    step(6)
    call("mage","interrupt")
    expect("if score #interrupt duel.b matches 1 unless entity @e[tag=duel.active]")
    call("boss","state/grant/1")
    step(24)
    expect("if score #expire duel.b matches 1 if score @e[tag=boss,limit=1] duel.m1 matches 0")
    call("mage","cast/iceblade")
    step(14)
    call("boss","leave")
    step(2)
    expect("if score #lost duel0.b matches 1 unless entity @e[tag=boss,tag=duel.target]")
    call("mage","interrupt")
    call("mage","leave")
    call("mage","cast/iceblade")
    expect("if score #answer duel.b matches 5")
    cmd.append("tag @e[tag=boss] remove duel.gone")
    cmd.append("tag @e[tag=boss] add duel.target")
    for j in range(13):
        cmd.append(f'summon minecraft:marker {j-6} 91 0 {{Tags:["group"]}}')
    cmd.extend(["scoreboard players set @e[tag=group] duel.team 1",
                "execute as @e[tag=group] at @s run function duel:cast/iceblade"])
    expect("if score #answer duel.b matches 2 if score #cast duel.b matches 16")
    cmd.append("execute as @e[tag=group] run function duel:interrupt")
    expect("unless entity @e[tag=duel.active] unless entity @e[tag=duel0.owned]")
    run_assertions(pack,cmd,checks,"1.21.8")


def trial_smoke(exe, folder):
    """Exercise the game library independently from the Observer clock."""
    pack=folder/"trial_live"
    source=json.loads((EXAMPLE.parent/"trial/tduelf.trial.json").read_text())
    for tr in source["slots"][1]["snapshot"]["tracks"]:
        if tr["id"]=="zone":
            tr["action"]["callback"]="check:hit"
    doc=folder/"real.trial.json"
    doc.write_text(json.dumps(source,ensure_ascii=False))
    result=json.loads(subprocess.check_output([exe,"trial",doc,"--mode","game","--namespace","ts","--out",pack]))
    assert len(result["entry_points"])==4 and result["dependencies"]["external_functions"]==["check:hit"]
    hooks=pack/"data/check/function"
    hooks.mkdir(parents=True)
    (hooks/"hit.mcfunction").write_text("execute if entity @s[tag=v] run scoreboard players add #called ts.b 1\n")
    cmd=["tick freeze","forceload add -32 -32 32 32",
         'summon minecraft:armor_stand 0 91 0 {Tags:["a"],NoGravity:1b}',
         'summon minecraft:armor_stand 0 91 7 {Tags:["v"],NoGravity:1b}']
    checks=[]
    def expect(expr):
        checks.append(f"MCFX_OK_trial_{len(checks)}")
        cmd.append(f"execute {expr} run say {checks[-1]}.")
    def step(n):
        while n:
            size=min(n,4)
            (hooks/f"step{size}.mcfunction").write_text("function ts:dispatch\n"*size)
            cmd.append(f"function check:step{size}")
            n-=size
    def call(name):
        cmd.append("execute as @e[tag=a,limit=1] at @s run function ts:"+name)
    call("cast/iceblade")
    call("use/shcut")
    expect("unless entity @e[tag=ts.active]")
    cmd.append("tag @e[tag=v] add ts.target")
    cmd.append('item replace entity @e[tag=a,limit=1] weapon.mainhand with minecraft:carrot_on_a_stick[minecraft:custom_data={mcfx_spell:"ts.shcut"}]')
    call("use/shcut")
    call("use/shcut")
    expect("if score #accepted ts.b matches 1 if entity @e[tag=ts0.cast]")
    call("cast/iceblade")
    call("cast/iceblade")
    expect("if score #accepted ts.b matches 2 if entity @e[tag=ts1.cast]")
    step(30)
    expect("if score #hits ts1.b matches 1 unless score #called ts.b matches 1..")
    step(1)
    expect("if score #called ts.b matches 1 if score #zhit ts1.b matches 1")
    call("start/brfront")
    cmd.append("scoreboard players set #time2 ts.b 59")
    step(1)
    call("stop/brfront")
    expect("if score #accepted ts.b matches 3 if entity @e[tag=ts2.cast]")
    step(46)
    expect("unless entity @e[tag=ts.active] if score #done ts1.b matches 1")
    for j in range(13):
        cmd.append(f'summon minecraft:marker {j-6} 91 0 {{Tags:["group"]}}')
    cmd.append("execute as @e[tag=group] at @s run function ts:cast/shrise")
    expect("if score #accepted ts.b matches 15")
    step(45)
    expect("unless entity @e[tag=ts.active] if score #done ts3.b matches 12")
    expect("unless entity @e[tag=ts3.owned] unless entity @e[tag=ts1.owned]")
    run_assertions(pack,cmd,checks,"1.21.8")


def melee_smoke(exe, folder):
    """Real cast entry points, no replay controller, one shared target."""
    pack = folder / "melee_live"
    subprocess.run([exe,"melee",EXAMPLE.parent/"melee/micef.melee.json","--namespace","jm","--out",pack],
                   check=True, stdout=subprocess.DEVNULL)
    hooks = pack / "data/check/function"
    hooks.mkdir(parents=True)
    (pack/"data/jm/tags/function/on_hits.json").write_text('{"values":["check:hit"]}')
    (hooks/"hit.mcfunction").write_text("execute if score @s jm.bind = #who jm.b run scoreboard players add #callback jm.b 1\n")
    cmd = ["tick freeze","forceload add -32 -32 32 32","function jm:reset",
           'summon minecraft:armor_stand 0 91 0 {Tags:["a"],NoGravity:1b}',
           'summon minecraft:armor_stand 2 91 5 {Tags:["b"],NoGravity:1b}',
           'summon minecraft:armor_stand 0 91 5 {Tags:["v","jm.target"],NoGravity:1b}']
    checks = []

    def expect(expr):
        checks.append(f"MCFX_OK_melee_{len(checks)}")
        cmd.append(f"execute {expr} run say {checks[-1]}.")

    def score(name,n):
        cmd.append(f"scoreboard players get #{name} jm.b")
        expect(f"if score #{name} jm.b matches {n}")

    def step(n):
        while n:
            block = min(4,n)
            (hooks/f"step{block}.mcfunction").write_text("function jm:dispatch\n"*block)
            cmd.append(f"function check:step{block}")
            n -= block

    def cast(who,skill):
        cmd.append(f"execute as @e[tag={who},limit=1] at @s store result storage check:id n.id int 1 run function jm:cast/{skill}")

    cast("a","ice")
    cast("a","ice")
    cmd.append("function jm:pause with storage check:id n")
    step(3)
    expect("if entity @e[tag=jm.cast,scores={jm.pause=1,jm.age=0}]")
    expect("if entity @e[tag=jm.cast,scores={jm.pause=0,jm.age=3}]")
    cmd.append("function jm:resume with storage check:id n")
    step(1)
    cmd.append("function jm:cancel with storage check:id n")
    step(8)
    score("cut",1)
    score("marks",1)
    cast("b","curve")
    cast("b","curve")
    step(16)
    score("combos",1)
    score("hits",3)
    score("callback",3)
    score("done",4)
    cmd.append("setblock 0 92 2 minecraft:stone")
    cast("a","ice")
    step(10)
    score("walls",1)
    cmd.append("setblock 0 92 2 minecraft:air")
    cast("a","ice")
    step(2)
    cmd.append("kill @e[tag=v]")
    step(2)
    score("lost",1)
    cmd.append('summon minecraft:armor_stand 0 91 5 {Tags:["v","jm.target"],NoGravity:1b}')
    for _ in range(13):
        cast("b","curve")
    step(16)
    score("rejected",1)
    score("max",12)
    score("starts",18)
    score("done",18)
    score("hits",15)
    score("peak","1..40")
    score("maxreq","1..48")
    score("missing","1..")
    expect("unless entity @e[tag=jm.cast]")
    expect("unless entity @e[tag=jm.instance]")
    run_assertions(pack,cmd,checks,"1.21.8")


def ensemble_smoke(exe, folder):
    pack = folder / "shared"
    source = EXAMPLE.parent / "veil"
    subprocess.run([exe, "ensemble", "vs", "23", "30", pack,
                    source / "vcurved.skill.json", source / "vbreakd.skill.json"],
                   check=True, stdout=subprocess.DEVNULL)
    hooks = pack / "data/check/function"
    hooks.mkdir(parents=True)
    (hooks / "step.mcfunction").write_text("function vs:dispatch\n" * 4, encoding="utf-8")
    cmd = ["tick freeze", "forceload add -32 -32 32 32",
           "execute positioned 0 70 0 run function vs:spawn"] + ["function check:step"] * 11
    checks = []
    def expect(expr, key):
        checks.append("MCFX_OK_shared_" + key)
        cmd.append(f"execute {expr} run say {checks[-1]}.")
    for ns in ("vs1", "vs2"):
        expect(f"unless entity @e[tag={ns}.actor]", ns + "done")
        for k, value in dict(zhit=1, ztests=1, short=0, dropped=0, protected="1..").items():
            expect(f"if score #{k} {ns}.b matches {value}", ns + k)
    for k, value in dict(peak="17..23", maxreq="19..30", lock=0).items():
        cmd.append(f"scoreboard players get #{k} vs.b")
        expect(f"if score #{k} vs.b matches {value}", k)
    expect("if score #trim vs1.b matches 1..", "reduced")
    run_assertions(pack, cmd, checks, "1.21.8")


def breach_smoke(exe, folder):
    # Real tagged entities, two independent live casts and a mock group.
    doc = json.loads((EXAMPLE.parent/"breach/brmulti.skill.json").read_text(encoding="utf-8"))
    doc["budget"] = 1
    doc["tracks"][1]["action"]["callback"] = "check:touch"
    source = folder / "breach.skill.json"
    source.write_text(json.dumps(doc), encoding="utf-8")
    pack = folder / "breach"
    subprocess.run([exe,"skill",source,"--namespace","br","--out",pack],check=True,stdout=subprocess.DEVNULL)
    hooks = pack/"data/check/function"
    hooks.mkdir(parents=True)
    (hooks/"touch.mcfunction").write_text("execute if score @s br.bind = #victim br.b run scoreboard players add @s test 1\n")
    cmd = ["tick freeze", "forceload add -32 -32 32 32", "scoreboard objectives add test dummy"]
    checks = []
    def step(n):
        while n:
            count = min(n,4)
            (hooks/f"step{count}.mcfunction").write_text("function br:dispatch\n"*count)
            cmd.append(f"function check:step{count}")
            n-=count
    def check(expr, label):
        checks.append("MCFX_OK_breach_" + label)
        cmd.append(f"execute {expr} run say {checks[-1]}.")
    def scores(**fields):
        for key,value in fields.items():
            cmd.append(f"scoreboard players get #{key} br.b")
            check(f"if score #{key} br.b matches {value}", f"{key}{len(checks)}")
    cmd.append("execute positioned 0.0 70.0 0.0 run function br:spawn")
    step(17)
    cmd.append("function br:pause {id:1}")
    step(4)
    scores(ztests=2, zhit=1)
    cmd.append("function br:resume {id:1}")
    step(27)
    scores(ztests=8, zhit=4, zrepeat=3, zout=1, zcall=0, dropped="1..")
    cmd.append("data get storage br:debug pages.p0")
    check("unless entity @e[tag=br.owned]", "clear")
    for name,x,y,z in [("caster",0,70,0),("rim",0,70,5),("out",0,70,5.015625),("high",1,71.515625,3),("side",-2,70,3)]:
        cmd.append(f'summon marker {x:.6f} {y:.6f} {z:.6f} {{Tags:["{name}","br.hurt"]}}')
    live = "execute as @e[tag=caster,limit=1] at @s run function br:live"
    cmd.extend([live,live])
    step(21)
    scores(zhit=4,zrepeat=4,zheight=4,zout=4,zcall=4)
    check("if score @e[tag=rim,limit=1] test matches 2 if score @e[tag=side,limit=1] test matches 2 unless score @e[tag=caster,limit=1] test matches 1..","identity")
    step(23)
    scores(zhit=8,zrepeat=8,zheight=8,zout=8,zcall=8)
    check("unless entity @e[tag=br.owned] if score @e[tag=rim,limit=1] test matches 4 unless entity @e[tag=out,scores={test=1..}]", "live")
    cmd.extend(["scoreboard players set #next br.b 500",live])
    step(17)
    check("if entity @e[tag=br.memory]","memory")
    cmd.append("function br:kill {id:501}")
    check("unless entity @e[tag=br.owned]","cancel")
    run_assertions(pack,cmd,checks,"1.21.8")


def skill_smoke(exe, folder):
    pack = folder / "seal"
    doc = json.loads((EXAMPLE.parent / "seal/icecast.skill.json").read_text(encoding="utf-8"))
    doc["budget"] = 1
    for track in doc["tracks"]:
        if track["id"] == "zone":
            track["action"]["callback"] = "check:area"
        if track["id"] == "mark":
            track["action"]["function"] = "check:impact"
    source = folder / "ice.skill.json"
    source.write_text(json.dumps(doc), encoding="utf-8")
    subprocess.run([exe,"skill",source,"--namespace","ice","--out",pack],check=True,stdout=subprocess.DEVNULL)
    hooks = pack / "data/check/function"
    hooks.mkdir(parents=True)
    (hooks / "area.mcfunction").write_text("execute if score #power ice.b matches 120 if score @s ice.bind = #victim ice.b run scoreboard players add @s test 1\n", encoding="utf-8")
    (hooks / "impact.mcfunction").write_text(
        "execute if score #index ice.b matches 1 if score #speed ice.b matches 800 if score #victim ice.b = @e[tag=target,limit=1] ice.bind if score #caster ice.b = @e[tag=caster,limit=1] ice.bind if score #parent ice.b matches 1.. if score #cast ice.b = #live test run scoreboard players add #touch test 1\n",
        encoding="utf-8")
    cmd = ["tick freeze", "forceload add -32 -32 32 32", "scoreboard objectives add test dummy"]
    checks = []

    def step(n):
        while n:
            amount = min(6, n)
            (hooks / f"step{amount}.mcfunction").write_text("function ice:dispatch\n" * amount, encoding="utf-8")
            cmd.append(f"function check:step{amount}")
            n -= amount

    def expect(test, key):
        checks.append("MCFX_OK_seal_" + key)
        cmd.append(f"execute {test} run say {checks[-1]}.")

    def score(key, value, label=""):
        cmd.append(f"scoreboard players get #{key} ice.b")
        expect(f"if score #{key} ice.b matches {value}", label + key)

    cmd.append("execute positioned 0.0 70.0 0.0 run function ice:spawn")
    step(15)
    cmd.append("function ice:pause {id:1}")
    step(4)
    expect("if entity @e[tag=ice.cast,scores={ice.t=15}] unless entity @e[tag=ice.unit,tag=!ice.pause]", "pause")
    cmd.append("function ice:resume {id:1}")
    step(6)
    score("hits", 1)
    score("zones", 0, "early")
    step(10)
    score("zones", 1)
    score("dropped", "1..")
    step(29)
    expect("unless entity @e[tag=ice.owned] unless score #touch test matches 1..", "mock")
    cmd += ['summon marker 0.0 70.0 0.0 {Tags:["caster","ice.hurt"]}',
            'summon marker 0.0 70.0 7.0 {Tags:["target","ice.target","ice.hurt"]}',
            'summon marker 1.0 70.0 7.0 {Tags:["other","ice.hurt"]}',
            "execute as @e[tag=caster,limit=1] at @s store result score #live test run function ice:live"]
    step(21)
    expect("if score #touch test matches 1", "ctx")
    step(9)
    expect("unless entity @e[scores={test=1..}]", "wait")
    step(1)
    expect("if score @e[tag=target,limit=1] test matches 1 if score @e[tag=other,limit=1] test matches 1", "area")
    step(29)
    expect("unless entity @e[tag=ice.owned]", "clean")
    cmd.append("scoreboard players set #next ice.b 200")
    ext = "execute as @e[tag=caster,limit=1] at @s run function ice:external"
    signal = "execute as @e[tag=target,limit=1] positioned 2.0 71.0 6.0 rotated 25 0 run function ice:signal/arrow/hit {id:201}"
    cmd += [ext, ext, signal]
    step(13)
    score("signals",0,"early")
    cmd += ["function ice:pause {id:201}",signal]
    score("signals",0,"paused")
    cmd += ["function ice:resume {id:201}",signal,signal]
    step(1)
    score("signals",1)
    expect("positioned 2.0 71.0 6.0 if entity @e[tag=ice.note5,scores={ice.ref=201},distance=..0.01] if entity @e[tag=ice.armed,scores={ice.ref=202}]", "isolated")
    cmd.append("function ice:kill {id:202}")
    step(10)
    for key, value in dict(shots=0,hooks=0,zones=0,cut=1,starts=2,done=1).items():
        score(key,value,"outside")
    expect("if score #touch test matches 1 if score @e[tag=target,limit=1] test matches 1", "external")
    step(49)
    expect("unless entity @e[tag=ice.owned]", "end")
    cmd += ["scoreboard players set #next ice.b 500","execute as @e[tag=caster,limit=1] at @s run function ice:live"]
    step(14)
    cmd += ["function ice:kill {id:501}"]
    score("canceled",1)
    expect("unless entity @e[tag=ice.owned]", "kill")
    run_assertions(pack, cmd, checks, "1.21.8")


def chain_smoke(exe, folder):
    pack = folder / "chain"
    doc = json.loads((EXAMPLE.parent / "chain/chain.flight.json").read_text(encoding="utf-8"))
    doc["chain"]["per_tick"] = 10
    doc["shots"][0]["callbacks"] = {"hit": "check:touch"}
    # Force the gate without consuming an admission. The real demos use 100%.
    doc["shots"][0]["links"].append(dict(doc["shots"][0]["links"][0], chance=0))
    source = folder / "links.flight.json"
    source.write_text(json.dumps(doc), encoding="utf-8")
    subprocess.run([exe, "flight", source, "--namespace", "fxchain", "--out", pack],
                   check=True, stdout=subprocess.DEVNULL)
    hooks = pack / "data/check/function"
    hooks.mkdir(parents=True)
    (hooks / "touch.mcfunction").write_text("scoreboard players add @s test 1\n", encoding="utf-8")
    cmd = ["tick freeze", "forceload add -32 -32 32 32", "scoreboard objectives add test dummy"]
    checks = []

    def step(n):
        while n:
            amount = min(10, n)
            (hooks / f"step{amount}.mcfunction").write_text("function fxchain:dispatch\n" * amount, encoding="utf-8")
            cmd.append(f"function check:step{amount}")
            n -= amount

    def expect(test, key):
        checks.append("MCFX_OK_chain_" + key)
        cmd.append(f"execute {test} run say {checks[-1]}.")

    def score(key, value, label=""):
        cmd.append(f"scoreboard players get #{key} fxchain.b")
        expect(f"if score #{key} fxchain.b matches {value}", label + key)

    spawn = "execute positioned 0.0 70.0 0.0 run function fxchain:spawn"
    cmd.append(spawn)
    step(9)
    score("children", 7, "first")
    expect("if entity @e[tag=fxchain.hold] if entity @e[tag=fxchain.fx,scores={fxchain.t=..-1}]", "delayed")
    cmd.append("function fxchain:pause {id:1}")
    step(3)
    expect("unless entity @e[tag=fxchain.fx,tag=!fxchain.pause] if entity @e[tag=fxchain.instance,scores={fxchain.t=9}]", "paused")
    cmd.append("function fxchain:resume {id:1}")
    step(51)
    for key, n in dict(starts=6, done=6, events=6, hits=4, walls=1, expired=1, children=17, ended=17,
                       blocked=0, skipped=1, born=7, chpeak=12, impacts=3, chlost=0, total=931, probes=383).items():
        score(key, n)
    expect("unless entity @e[tag=fxchain.owned] unless entity @e[scores={test=1..}]", "mock_clean")
    cmd.extend([spawn, spawn])
    step(9)
    score("born", 10, "cap")
    score("blocked", 4, "cap")
    cmd.append("function fxchain:kill {id:8}")
    expect("if entity @e[tag=fxchain.fx] unless entity @e[tag=fxchain.unit,scores={fxchain.ref=8}]", "other_cast")
    cmd.append("function fxchain:kill {id:9}")
    expect("unless entity @e[tag=fxchain.owned]", "cancel")
    cmd += ['summon marker 0.0 70.0 0.0 {Tags:["caster"]}',
            'summon marker 0.0 70.0 3.0 {Tags:["a","fxchain.hurt"]}',
            'summon marker 1.0 70.0 4.0 {Tags:["b","fxchain.hurt"]}',
            'summon marker -1.0 70.0 5.0 {Tags:["c","fxchain.hurt"]}']
    live = "execute as @e[tag=caster,limit=1] at @s run function fxchain:live/"
    cmd += [live+"1", live+"3", live+"4", live+"5"]
    step(4)
    expect("if score @e[tag=a,limit=1] test matches 1 unless entity @e[tag=fxchain.u1]", "callback")
    expect("if entity @e[tag=fxchain.fx] if entity @e[tag=fxchain.hold]", "survives")
    cmd += ["tp @e[tag=caster] 1.0 70.0 -1.0"]
    step(28)
    score("done", 4, "live")
    score("impacts", 3, "live")
    score("ended", 8, "live")
    expect("unless entity @e[tag=fxchain.owned] unless entity @e[tag=fxchain.goal] unless entity @e[tag=fxchain.pin]", "live_clean")
    cmd += ["tp @e[tag=caster] 0.0 70.0 0.0 0 0", live+"1"]
    step(4)
    cmd.append("kill @e[tag=a]")
    step(1)
    score("chlost", 1, "live")
    expect("unless entity @e[tag=fxchain.owned]", "lost_clean")
    run_assertions(pack, cmd, checks, "1.21.8")


def flight_smoke(exe, folder):
    pack = folder / "volley"
    doc = json.loads((EXAMPLE.parent / "volley/volley.flight.json").read_text(encoding="utf-8"))
    for shot in doc["shots"]:
        shot["callbacks"] = dict(hit="check:touch", block="check:wall", lost="check:lost", end="check:end")
    source=folder/"test.flight.json"
    source.write_text(json.dumps(doc),encoding="utf-8")
    subprocess.run([exe,"flight",source,"--namespace","fxvolley","--out",pack],check=True,stdout=subprocess.DEVNULL)
    hooks = pack/"data/check/function"
    hooks.mkdir(parents=True)
    for name in ("touch","wall","lost","end"):
        (hooks / f"{name}.mcfunction").write_text("scoreboard players add "+("@s" if name=="touch" else "#"+name)+" test 1\n",encoding="utf-8")
    cmd=["tick freeze","forceload add -32 -32 32 32","scoreboard objectives add test dummy"]
    checks=[]
    def expect(test,key):
        checks.append("MCFX_OK_flight_"+key)
        cmd.append(f"execute {test} run say {checks[-1]}.")
    def step(n):
        cmd.extend(["function fxvolley:dispatch"]*n)
    spawn="execute positioned 0.0 70.0 0.0 run function fxvolley:spawn"
    cmd += [spawn]
    step(1)
    expect("if score #max fxvolley.b matches 6 if score #walls fxvolley.b matches 1", "parallel")
    cmd += ["function fxvolley:pause {id:1}"]
    step(1)
    expect("if entity @e[tag=fxvolley.instance,scores={fxvolley.t=1}] unless entity @e[tag=fxvolley.unit,scores={fxvolley.t=2..}]", "pause")
    cmd += ["function fxvolley:resume {id:1}"]
    step(29)
    for name,expected in dict(hits=7,walls=2,starts=6,done=6,lost=0,expired=0,total=461,probes=570,dropped=0).items():
        cmd.append(f"scoreboard players get #{name} fxvolley.b")
        expect(f"if score #{name} fxvolley.b matches {expected}",name)
    expect("unless score #wall test matches 1.. unless entity @e[scores={test=1..}]", "safe")
    expect("unless entity @e[tag=fxvolley.owned]", "retire")
    expect("if score #work fxvolley.b matches 1000.. if score #peakops fxvolley.b matches 100.. if score #scans fxvolley.b matches 10..","cost")
    cmd += [spawn]
    step(1)
    cmd+=["function fxvolley:kill {id:8}"]
    expect("unless entity @e[tag=fxvolley.owned]", "cancel")
    cmd += ['summon marker 0.0 70.0 0.0 {Tags:["caster"]}',
            'summon marker 0.0 70.0 2.0 {Tags:["a","fxvolley.hurt"]}',
            'summon marker 0.0 70.0 3.0 {Tags:["b","fxvolley.hurt"]}',
            'summon marker 0.0 70.0 5.0 {Tags:["c","fxvolley.target","fxvolley.hurt"]}']
    live="execute as @e[tag=caster,limit=1] at @s run function fxvolley:live/"
    cmd += [live+"4",live+"4"]
    step(2)
    expect("if score #hits fxvolley.b matches 6 if score #done fxvolley.b matches 2","pierce")
    for tag in ("a","b","c"):
        expect(f"if score @e[tag={tag},limit=1] test matches 2","paired_"+tag)
    cmd += ["setblock 0 71 1 stone",live+"6"]
    step(1)
    expect("if score #wall test matches 1 if score #hits fxvolley.b matches 0","occlusion")
    cmd += ["setblock 0 71 1 air","tp @e[tag=caster] 0.0 70.0 0.0 -90 0",
            'summon marker 8.0 70.0 0.0 {Tags:["side","fxvolley.hurt"]}',live+"6"]
    step(1)
    expect("if score @e[tag=side,limit=1] test matches 1 if score #hits fxvolley.b matches 1","yaw")
    cmd += [live+"2","kill @e[tag=c]"]
    step(1)
    expect("if score #lost fxvolley.b matches 1 if score #lost test matches 1","loss")
    cmd += ["tp @e[tag=caster] 0.0 70.0 0.0 180 0",live+"6"]
    step(1)
    expect("if score #end test matches 1 if score #expired fxvolley.b matches 1","limit")
    expect("unless entity @e[tag=fxvolley.owned] unless entity @e[tag=fxvolley.tracked]","clean")
    run_assertions(pack,cmd,checks,"1.21.8")


def hunt_smoke(exe, folder):
    pack = folder / "hunt"
    src = EXAMPLE.parent / "hunt"
    for p in src.glob("*.json"):
        shutil.copy(p, folder)
    source = folder / "hunt.battle.json"
    data = json.loads(source.read_text(encoding="utf-8"))
    # A real external callback, with an independent per-victim counter.
    for slot in data["casts"][:6]:
        slot["anchor"]["impact"]["on_hit"] = "dummy:hit"
    data["casts"][1]["anchor"]["bind"]["lock"] = 0
    source.write_text(json.dumps(data), encoding="utf-8")
    subprocess.run([exe, "battle", source, "--namespace", "fxhunt", "--out", pack],
                   check=True, stdout=subprocess.DEVNULL)
    probe = pack / "data/dummy/function"
    probe.mkdir(parents=True)
    (probe / "hit.mcfunction").write_text("scoreboard players add @s contacted 1\n", encoding="utf-8")
    for ticks in (3, 5, 10):
        (probe / f"t{ticks}.mcfunction").write_text("function fxhunt:dispatch\n"*ticks, encoding="utf-8")
    cmd = ["tick freeze", "forceload add -48 -32 48 32", "scoreboard objectives add contacted dummy"]
    checks = []
    def expect(condition, key):
        checks.append("MCFX_OK_hunt_" + key)
        cmd.append(f"execute {condition} run say {checks[-1]}.")
    def step(n):
        for k in (10,5,3,1):
            cmd.extend(["function fxhunt:dispatch" if k==1 else f"function dummy:t{k}"]*(n//k))
            n %= k
    spawn = "execute positioned 0 70 0 run function fxhunt:spawn"
    cmd.append(spawn)
    step(1)
    expect("if score #max fxhunt.b matches 10 if score #locked fxhunt.b matches 1", "start")
    step(20)
    expect("if score #locked fxhunt.b matches 6", "lock")
    expect("positioned -15 70 -4 if entity @e[tag=fxhunt.u1,distance=..0.01]", "track")
    expect("if entity @e[tag=fxhunt.u3,y_rotation=-16..-14,x_rotation=-1..1]", "yaw")
    step(10)
    expect("if score #hits fxhunt.b matches 4 if score #dodged fxhunt.b matches 2", "evade")
    expect("unless entity @e[scores={contacted=1..}]", "safe")
    step(3)
    expect("if score #done fxhunt.b matches 10 if score #lost fxhunt.b matches 0 if score #miss fxhunt.b matches 0", "finish")
    expect("unless entity @e[tag=fxhunt.mock] unless entity @e[tag=fxhunt.actor]", "retire")
    cmd += [spawn, "execute positioned 0 70 0 run function fxhunt:kill {id:12}"]
    expect("unless entity @e[tag=fxhunt.actor]", "stop")
    def summon(tags,xyz):
        cmd.append(f"summon marker {xyz} "+json.dumps({"Tags":tags.split()}))
    summon("caster", "0 70 0")
    summon("victim fxhunt.target fxhunt.hurt", "0 70 4")
    summon("high fxhunt.hurt", "0 73 4")
    live = "execute as @e[tag=caster,limit=1] at @s run function fxhunt:live/"
    cmd += [live+"1", "tp @e[tag=victim] 2 70 4"]
    summon("bait fxhunt.target fxhunt.hurt", "0 70 1")
    step(1)
    expect("positioned 2 70 4 if entity @e[tag=fxhunt.u1,distance=..0.01]", "identity")
    cmd += [live+"2", "tp @e[tag=caster] 0 70 0 -90 70", live+"3"]
    step(1)
    expect("if entity @e[tag=fxhunt.u3,y_rotation=-91..-89,x_rotation=-1..1]", "pitch")
    cmd += ["tp @e[tag=bait] -3 70 1", "tp @e[tag=victim] 0 70 4"]
    step(20)
    expect("positioned 0 70 1 if entity @e[tag=fxhunt.u2,distance=..0.01]", "snapshot")
    expect("positioned 0 70 4 if entity @e[tag=fxhunt.u1,distance=..0.01]", "frozen")
    summon("front fxhunt.hurt", "3 70 0")
    summon("back fxhunt.hurt", "-3 70 0")
    summon("fixed fxhunt.hurt", "0 70 1")
    step(13)
    expect("if score @e[tag=front,limit=1] contacted matches 1 unless score @e[tag=back,limit=1] contacted matches 1..", "sector")
    expect("if score @e[tag=victim,limit=1] contacted matches 1 unless score @e[tag=high,limit=1] contacted matches 1..", "height")
    expect("if score @e[tag=fixed,limit=1] contacted matches 1", "callback")
    cmd += ["tag @e[tag=bait] remove fxhunt.target", live+"5"]
    step(21)
    cmd += ["kill @e[tag=victim]"]
    step(13)
    expect("if score @e[tag=fixed,limit=1] contacted matches 2 unless score @e[tag=front,limit=1] contacted matches 2..", "lane")
    cmd += ["tag @e[tag=bait] add fxhunt.target", live+"1", "tp @e[tag=bait] 0 70 40"]
    step(1)
    expect("if score #lost fxhunt.b matches 1 unless entity @e[tag=fxhunt.unit]", "lost")
    cmd += [live+"1"]
    expect("unless entity @e[tag=fxhunt.unit] unless entity @e[tag=fxhunt.from] unless entity @e[tag=fxhunt.aim]", "missing")
    # One-shot explicit targets cannot be stolen by a closer tagged entity.
    summon("second", "1 70 0")
    cmd += ["tp @e[tag=bait] -1 70 0",
            "execute as @e[tag=caster,limit=1] store result score @s fxhunt.pick as @e[tag=front,limit=1] run function fxhunt:identify",
            "execute as @e[tag=second,limit=1] store result score @s fxhunt.pick as @e[tag=back,limit=1] run function fxhunt:identify",
            live+"1", live.replace("tag=caster","tag=second")+"1"]
    step(1)
    expect("if score #max fxhunt.b matches 2 unless entity @e[scores={fxhunt.pick=0..}]", "consume")
    expect("positioned 3 70 0 if entity @e[tag=fxhunt.u1,distance=..0.01] positioned -3 70 0 if entity @e[tag=fxhunt.u1,distance=..0.01]", "paired")
    cmd += ["scoreboard players set @e[tag=caster] fxhunt.pick 99999", live+"1"]
    expect("if score #starts fxhunt.b matches 2", "invalid")
    cmd += ["kill @e[tag=front]"]
    step(1)
    expect("if score #lost fxhunt.b matches 1 positioned -3 70 0 if entity @e[tag=fxhunt.u1,distance=..0.01]", "isolated")
    step(32)
    expect("unless entity @e[tag=fxhunt.actor] unless entity @e[tag=fxhunt.mock]", "final")
    run_assertions(pack, cmd, checks, "1.21.8")


def guard_smoke(exe, folder):
    pack = folder / "guard"
    subprocess.run([exe, "battle", EXAMPLE.with_name("field16.battle.json"), "--namespace", "fxfield",
                    "--out", pack], check=True, stdout=subprocess.DEVNULL)
    cmd = ["tick freeze","forceload add -16 -16 16 16","execute positioned 0 70 0 run function fxfield:spawn"]
    checks = []
    def expect(condition, key):
        checks.append("MCFX_OK_guard_" + key)
        cmd.append(f"execute {condition} run say {checks[-1]}.")
    step = "function fxfield:dispatch"
    cmd.append(step)
    expect("if score #max fxfield.b matches 16 if score #warn fxfield.calls matches 16", "concurrent")
    cmd.extend([step] * 35)
    expect("if score #peak fxfield.b matches 96 if score #total fxfield.b matches 864", "density")
    expect("if score #need fxfield.b matches 144 if score #shown fxfield.b matches 144", "coverage")
    expect("if score #miss fxfield.b matches 0 if score #q0 fxfield.b matches 0", "zero")
    expect("if score #hit fxfield.calls matches 16 if score #done fxfield.b matches 16", "impact")
    expect("unless entity @e[tag=fxfield.actor]", "clean")
    cmd.extend(["execute positioned 0 70 0 run function fxfield:spawn"]*2 + [step])
    expect("if score #miss fxfield.b matches 16 if score #warn fxfield.calls matches 48", "extra")
    run_assertions(pack, cmd, checks, "1.21.8")


def battle_smoke(exe, folder):
    """Stress the shared bucket with two concurrent controllers and a late standalone cast."""
    doc = json.loads(EXAMPLE.with_name("landing.battle.json").read_text(encoding="utf-8"))
    doc.update(commands=24, requested=24, sustain=8)
    doc["casts"] *= 2
    src = folder / "landing.battle.json"
    src.write_text(json.dumps(doc), encoding="utf-8")
    pack = folder / "arena"
    subprocess.run([exe, "battle", src, "--library", EXAMPLE.parent, "--namespace", "fxarena",
                    "--out", pack], check=True, stdout=subprocess.DEVNULL)
    cmd = ["tick freeze","forceload add 0 0"]
    checks = []
    def expect(condition, key):
        checks.append("MCFX_OK_arena_" + key)
        cmd.append(f"execute {condition} run say {checks[-1]}.")
    start = "execute positioned 1 70 1 run function fxarena:spawn"
    step = "function fxarena:dispatch"
    cmd += [start, start, step]
    expect("if score #max fxarena.b matches 4 if score #starts fxarena.b matches 4", "concurrent")
    expect("if score #peak fxarena.b matches 24 if score #maxreq fxarena.b matches 24", "bounded")
    expect("if score #warn fxarena.calls matches 4 if score #q0 fxarena.b matches 1", "callback")
    cmd += ["function fxarena:pause {id:1}", step]
    expect("if entity @e[tag=fxarena.unit,scores={fxarena.owner=1,fxarena.t=1}] if entity @e[tag=fxarena.unit,scores={fxarena.owner=2,fxarena.t=2}]", "pause")
    cmd += ["function fxarena:kill {id:2}", "function fxarena:resume {id:1}", step]
    expect("unless entity @e[tag=fxarena.unit,scores={fxarena.owner=2}] if entity @e[tag=fxarena.unit,scores={fxarena.owner=1,fxarena.t=2}]", "resume")
    cmd += ["execute positioned 1 70 1 run function fxarena:cast/1", step]
    expect("if score #active fxarena.b matches 3 if score #warn fxarena.calls matches 5", "join")
    cmd += ["kill @e[tag=fxarena.instance]", step]
    expect("unless entity @e[tag=fxarena.unit,scores={fxarena.owner=1}] if entity @e[tag=fxarena.unit,scores={fxarena.owner=0}]", "orphan")
    cmd += ["function fxarena:kill {id:7}"]
    expect("unless entity @e[tag=fxarena.actor]", "cleanup")
    run_assertions(pack, cmd, checks, "1.21.8")


def verdict_smoke(exe, folder):
    """Run two independent live casts, including a real user-supplied callback."""
    src = folder / "verdict.scene.json"
    doc = json.loads(EXAMPLE.with_name(src.name).read_text(encoding="utf-8"))
    hook = next(h for h in doc["runtime"]["hooks"] if h["id"] == "impact")
    hook["function"] = "audit:hit"
    # Check callbacks without emissions, even for a scene with no viewers.
    doc["budget"] = {"distance_lod": True}
    src.write_text(json.dumps(doc), encoding="utf-8")
    pack = folder / "verdict"
    subprocess.run([exe, "scene", src, "--library", EXAMPLE.parent, "--namespace", "fxverdict",
                    "--out", pack], check=True, stdout=subprocess.DEVNULL)
    cb = pack / "data/audit/function/hit.mcfunction"
    cb.parent.mkdir(parents=True)
    cb.write_text("scoreboard players add @s audit 1\nscoreboard players operation #victor audit = @s fxverdict.id\n")
    cmds = ["tick freeze", "forceload add 0 0", "scoreboard objectives add audit dummy"]
    check = []
    def test(expr, label):
        check.append("MCFX_OK_verdict_" + label)
        cmds.append(f"execute {expr} run say {check[-1]}.")
    def at(i, **scores):
        values = ",".join(f"fxverdict.{k}={n}" for k, n in dict(id=i, **scores).items())
        return f"@e[tag=fxverdict.instance,scores={{{values}}},limit=1]"
    def setpos(i, t):
        cmds.append(f"scoreboard players set {at(i)} fxverdict.pos {t}")
    step = "function fxverdict:dispatch"
    cmds += ["execute positioned 1 70 1 run function fxverdict:manual"] * 2
    cmds += ["function fxverdict:pause {id:2}", "function fxverdict:set_param {id:1,param:power,value:3}",
             "function fxverdict:param/power {id:2,value:99}", step]
    test(f"if entity {at(1,p0=3,t=1,hits=1,frames=0)}", "first")
    test(f"if entity {at(2,p0=2,t=0,hits=0)}", "paused")
    setpos(1, 99)
    cmds += [step, step]
    test(f"if entity {at(1,t=3,pos=41,hits=2)}", "loop")
    cmds += ["function fxverdict:resume {id:2}", "function fxverdict:interrupt {id:2}",
             "function fxverdict:release {id:1}", step, "function fxverdict:release {id:1}"]
    test(f"if entity {at(1,pos=101,hits=3)} if entity {at(2,pos=241,hits=1)}", "branches")
    cmds += ['function fxverdict:play_section {id:1,section:"impact"}', step]
    test(f"if score {at(1)} audit matches 1 if score #victor audit matches 1", "external")
    test("if score #impact fxverdict.calls matches 1 if score #cancel fxverdict.calls matches 1", "single")
    cmds += ["execute store result score #query audit run function fxverdict:get/param/power {id:1}"]
    test("if score #query audit matches 3", "query")
    setpos(1, 239)
    setpos(2, 303)
    cmds += [step]
    test("unless entity @e[tag=fxverdict.instance] if score #finish fxverdict.calls matches 1 if score #clear fxverdict.calls matches 1", "cleanup")
    cmds += ["function fxverdict:demo/long", f"scoreboard players set {at(3)} fxverdict.t 280",step]
    test(f"if entity {at(3,p1=1)}", "demo_param")
    cmds += ["function fxverdict:kill {id:3}", "function fxverdict:demo/break",
             f"scoreboard players set {at(4)} fxverdict.t 78", step]
    test(f"if entity {at(4,pos=241,hits=1)} unless entity {at(3)}", "demo_cancel")
    cmds += ["function fxverdict:kill {id:4}", 'summon marker 1 70 1 {Tags:["guest"]}',
             "execute as @e[tag=guest] run function fxverdict:attach", "function fxverdict:kill {id:5}"]
    test("if entity @e[tag=guest,tag=!fxverdict.instance] unless score @e[tag=guest,limit=1] fxverdict.p0 matches 0..", "detach")
    run_assertions(pack, cmds, check, "1.21.8")


def astral_pack(exe, folder):
    pack = folder / "astral-1.21.8.zip"
    cmd = [exe, "scene", EXAMPLE.with_name("astral.scene.json"), "--namespace", "fxastral", "--out", pack]
    metrics = json.loads(subprocess.check_output(cmd))["after"]
    assert metrics["peak_sites"] == 1236 and metrics["particle_commands"] == 174274
    subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
    return pack


def astral_smoke(exe, folder):
    pack = astral_pack(exe, folder)
    commands = ["tick freeze", "forceload add 0 0", "execute positioned 1 70 1 run function fxastral:spawn"]
    expected = []
    target = "@e[tag=fxastral.instance,limit=1]"
    for tick, count in [(0, 1), (34, 2), (115, 3), (122, 4), (211, 5), (245, 5)]:
        ok = f"MCFX_OK_astral_{tick}"
        expected.append(ok)
        commands.extend([f"scoreboard players set {target} fxastral.t {tick}", "function fxastral:dispatch",
                         f"execute if entity @e[tag=fxastral.instance,scores={{fxastral.t={tick+1},fxastral.frames={count}}}] run say {ok}."])
    commands.extend([f"scoreboard players set {target} fxastral.t 259", "function fxastral:dispatch",
                     "execute unless entity @e[tag=fxastral.instance] run say MCFX_OK_astral_end."])
    run_assertions(pack, commands, [*expected, "MCFX_OK_astral_end"], "1.21.8")


def scene_smoke(exe, folder):
    pack = scene_pack(exe, folder, True)
    commands = ["tick freeze", "forceload add 0 0", "execute positioned 1 70 1 run function fxskyauto:spawn"]
    expected = []

    def check(condition, label):
        expected.append("MCFX_OK_" + label)
        commands.append(f"execute {condition} run say {expected[-1]}.")

    def score(tick, count, label):
        check(f"if entity @e[tag=fxskyauto.instance,scores={{fxskyauto.t={tick},fxskyauto.frames={count}}}]", label)

    target = "@e[tag=fxskyauto.instance,limit=1]"
    step = "function fxskyauto:dispatch"
    score(0, 0, "new")
    commands.append(step)
    score(1, 1, "first")
    commands.extend(["function fxskyauto:pause {id:1}", step])
    score(1, 1, "paused")
    commands.append("function fxskyauto:resume {id:1}")
    for tick, count in [(78, 2), (147, 3), (170, 4), (194, 5), (209, 5)]:
        commands.extend([f"scoreboard players set {target} fxskyauto.t {tick}", step])
        score(tick+1, count, f"frame_{tick}")
    commands.extend([f"scoreboard players set {target} fxskyauto.t 219", step])
    check("unless entity @e[tag=fxskyauto.instance]", "finished")
    commands.extend(["execute positioned 1 70 1 run function fxskyauto:spawn", "tick step 1"])
    score(1, 1, "tick_tag")
    commands.extend(["function fxskyauto:kill {id:2}", step])
    check("unless entity @e[tag=fxskyauto.instance]", "stopped")
    run_assertions(pack, commands, expected, "1.21.8")


def budget_smoke(exe, folder):
    pack = budget_pack(exe, folder)
    score = "@e[tag=fxabyssq.instance,limit=1]"
    commands = ["tick freeze", "forceload add 0 0", "execute positioned 1 70 1 run function fxabyssq:spawn"]
    expected = []

    def expect(key, value, label):
        expected.append("MCFX_OK_" + label)
        commands.append(f"execute if score {score} fxabyssq.{key} matches {value} run say {expected[-1]}.")

    for tick, n in [(0, 0), (1, 1), (62, 2), (105, 3), (133, 4), (139, 4), (159, 4)]:
        commands.extend([f"scoreboard players set {score} fxabyssq.t {tick}", "function fxabyssq:dispatch"])
        expect("none", n, f"no_viewer_{tick}")
        expect("t", (tick + 1) % 160, f"advance_{tick}")
    expect("frames", 0, "no_frame")
    expect("out", 0, "same_dimension")
    commands.extend(["function fxabyssq:pause {id:1}", "function fxabyssq:dispatch"])
    expect("t", 0, "pause")
    commands.extend(["function fxabyssq:resume {id:1}", "function fxabyssq:dispatch"])
    expect("t", 1, "resume")
    commands.append("function fxabyssq:kill {id:1}")
    run_assertions(pack, commands, expected, "1.21.8")


def project_smoke(exe, temp):
    # Private project copy, never build test effects into a real adventure pack.
    root = temp / "project"
    source = TOOLS.parent / "datapacks/white-scroll"
    root.mkdir()
    shutil.copy2(source / "project.json", root)
    pack = root / "src/white_scroll"
    shutil.copytree(source / "src/white_scroll", pack)
    assets = root / "content/mcfx"
    assets.mkdir(parents=True)
    for name in ("wisp", "nova"):
        shutil.copy2(EXAMPLE.with_name(f"{name}.mcfx.json"), assets)
    cmd = [exe, "project", "--project", root]
    subprocess.run(cmd, check=True)
    subprocess.run([*cmd, "--check"], check=True)
    generated = pack / "data/white_scroll/function/mcfx"
    effects = json.loads((generated / "mcfx-manifest.json").read_text())["effects"]
    ns, other = (effects[k]["scoreboard"] for k in ("wisp", "nova"))
    prefix = "white_scroll:mcfx/wisp"
    target = "@e[tag=mcfx_test,limit=1]"
    attach = f"execute as {target} run function {prefix}/attach"
    dispatch = "function white_scroll:mcfx/tick"
    commands = ["tick freeze", "forceload add 0 0",
                'summon minecraft:armor_stand 1 70 1 {NoGravity:1b,Tags:["mcfx_test"]}',
                attach, attach, f"execute as {target} run function white_scroll:mcfx/nova/attach"]
    expected = []

    def expect(condition, label):
        expected.append("MCFX_OK_" + label)
        commands.append(f"execute {condition} run say {expected[-1]}.")

    expect(f"if score #next {ns}.id matches 1", "idempotent")
    expect(f"if entity @e[tag=mcfx_test,tag={ns}.bound,tag={other}.bound]", "stack")
    commands.extend([dispatch, f"tp {target} 8 72 8", dispatch])
    expect(f"positioned 8 72 8 if entity @e[tag=mcfx_test,distance=..0.01,scores={{{ns}.frames=2,{other}.frames=1}}]", "move")
    commands.extend([f"function {prefix}/pause {{id:1}}", dispatch, dispatch])
    expect(f"if entity @e[tag=mcfx_test,scores={{{ns}.t=2,{other}.t=4}}]", "independent")
    commands.extend([f"function {prefix}/resume {{id:1}}",f"scoreboard players set {target} {ns}.t 79",dispatch])
    expect(f"if entity @e[tag=mcfx_test,scores={{{ns}.t=0,{ns}.frames=3}}]", "wrap")
    commands.extend([f"function {prefix}/kill {{id:1}}","tick step 1"])
    expect(f"if entity @e[tag=mcfx_test,tag=!{ns}.instance,tag=!{ns}.bound,scores={{{other}.t=6}}]", "safe_detach")
    commands.append(f"execute as {target} run function white_scroll:mcfx/nova/detach")
    expect(f"if entity @e[tag=mcfx_test,tag=!{other}.bound,tag=!{other}.instance]", "self_detach")
    commands.extend([
                     'summon minecraft:marker 1 70 1 {Tags:["guest"]}',
                     f"execute as @e[tag=guest] run function {prefix}/attach",f"function {prefix}/kill {{id:2}}"])
    expect(f"if entity @e[tag=guest,tag=!{ns}.instance]", "preserve_marker")
    expect("if score #init ws.sys matches 1", "original_load")
    run_assertions(pack, commands, expected, "1.21.8")


def run_assertions(pack, commands, expected, version):
    lines, started, _ = server_test.run_session(str(pack), commands, delay=0.22, version=version)
    log = "\n".join(lines)
    (CACHE / (pack.stem + ".log")).write_text(log, encoding="utf-8")
    missing = [key for key in expected if key+"." not in log]
    errors = [line for line in lines if "/ERROR]" in line or
              any(re.search(pattern, line, re.I) for pattern, _ in server_test.ERROR_PATTERNS)]
    if not started or errors or missing:
        sys.exit(f"{pack.name}: missing {missing}, errors {errors[:3]}\n{log[-3000:]}")
    print(f"{pack.name}: {len(expected)} server assertions passed")


def main():
    args = sys.argv[1:]
    if args[:2] == ["run", "archives"]:
        if args[2:] not in ([], ["status"], ["clean"]):
            sys.exit("mc.py engine archives [status|clean]")
        release_cache.retire(ROOT / "dist", clean=args[2:] == ["clean"])
        return
    if args[:2] == ["run","cache"]:
        if len(args) > 3:
            sys.exit("mc.py engine cache [status|trim|clean]")
        try:
            build_cache.manage(CACHE, args[2] if len(args)==3 else "status")
        except (OSError, ValueError) as exc:
            sys.exit(f"缓存正在使用或检查未通过。{exc}")
        return
    with ExitStack() as lock:
        try:
            lock.enter_context(build_cache.building(CACHE))
        except BlockingIOError:
            sys.exit("Observer 正在独占采样或缓存清理中，请稍后重试构建。")
        except (OSError, ValueError) as exc:
            sys.exit(f"构建缓存预检未通过。{exc}")
        if args[:2] == ["run", "cargo"]:
            if args[2:3] not in (["build"], ["test"], ["clippy"], ["check"]):
                sys.exit("mc.py engine cargo <build|test|clippy|check> ...")
            cargo(*args[2:])
            return
        if args[:2] == ["run", "gallery"]:
            try:
                gallery_command(args[2:])
            except (ValueError, OSError, zipfile.BadZipFile) as exc:
                sys.exit(f"实机画廊处理失败。{exc}")
            return
        run(lock.close)
    if args[:2] == ["run", "windows"] or args[:1] == ["test"]:
        build_cache.after_success(CACHE, release=args[0]=="run")


def desktop_tests(tmp, release_lock):
    if not all(key in os.environ for key in ("MCFX_LIVE_WORKSPACE", "MCFX_LIVE_OUTPUT")):
        cargo("test", "--", "--include-ignored", desktop=True)
        return
    # Keep ordinary tests isolated from captures. A second cargo test after
    # unlocking could rebuild, so run the exact artifact Cargo just produced.
    output = cargo("test", "--no-run", "--bin", "mcfx-studio", "--message-format=json",
                   desktop=True, capture=True)
    binaries = [Path(item["executable"]) for item in map(json.loads, output.splitlines())
                if item.get("reason") == "compiler-artifact" and item.get("executable")
                and item["target"]["name"] == "mcfx-studio" and item["profile"]["test"]]
    if len(binaries) != 1:
        sys.exit("无法定位 Studio 测试程序，未启动实机采样")
    test = "live_capture_when_requested"
    # Cache cleanup may run as soon as we release the shared build lock.
    exe = shutil.copy2(binaries[0], tmp / binaries[0].name)
    subprocess.run([exe, "--include-ignored", "--skip", test], cwd=ROOT / "desktop", check=True)
    release_lock()
    subprocess.run([exe, test], cwd=ROOT / "desktop", check=True)


def export_examples(exe, args):
    # Expanded legacy packs are scratch files. Publish only the checked
    # archives and reports, leaving existing user folders untouched.
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    names = [n for n in args if n != "--rebuild"]
    if any(n not in EXAMPLES for n in names):
        sys.exit(f"mc.py engine examples [--rebuild] [{' '.join(EXAMPLES)}]")
    build_examples(exe, names or EXAMPLES, dist, force="--rebuild" in args)
    if names:
        return
    with tempfile.TemporaryDirectory(dir=dist) as tmp:
        stage = Path(tmp)
        budget_pack(exe, stage)
        budget_report(exe, stage)
        for auto in (False, True):
            scene_pack(exe, stage, auto)
        twin_packs(exe, stage)
        for output in stage.iterdir():
            if output.is_file() and output.suffix in (".zip", ".json"):
                print(output.replace(dist / output.name))
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        pack = Path(tmp) / "resonance-1.21.8.zip"
        cmd = [exe, "scene", EXAMPLE.with_name("resonance.scene.json"), "--namespace", "fxres", "--out", pack]
        metrics = json.loads(subprocess.check_output(cmd))["after"]
        assert metrics["peak_sites"] == 2025 and metrics["particle_commands"] == 154638
        subprocess.run([*cmd, "--check"], check=True, stdout=subprocess.DEVNULL)
        pack.replace(ROOT / "dist" / pack.name)
        star = astral_pack(exe, Path(tmp))
        star.replace(ROOT / "dist" / star.name)
    verdict_packs(exe, ROOT / "dist")
    battle_packs(exe, ROOT / "dist")
    practice_packs(exe, ROOT / "dist/practice")
    hunt_packs(exe, ROOT / "dist/hunt")
    flight_packs(exe, ROOT / "dist/volley")
    flight_packs(exe, ROOT / "dist/chain", "chain")
    flight_packs(exe, ROOT / "dist/seal", "seal")
    flight_packs(exe, ROOT / "dist/breach", "breach")
    flight_packs(exe, ROOT / "dist/temper", "temper")
    flight_packs(exe, ROOT / "dist/shade", "shade")
    flight_packs(exe, ROOT / "dist/veil", "veil")
    accord_packs(exe, ROOT / "dist/accord")
    melee_packs(exe, ROOT / "dist/melee")
    trial_packs(exe, ROOT / "dist/trial")
    clash_packs(exe, ROOT / "dist/clash")
    clash_packs(exe, ROOT / "dist/evade","evade")
    clash_packs(exe,ROOT / "dist/bounds","bounds")
    clash_packs(exe,ROOT / "dist/slip","slip")
    demo_project(exe)


def run(release_lock):
    # Cargo embeds these shared tables and the legacy fixture from the standalone
    # repository. Detect drift when running the full Minecraft workspace.
    for src, dest in (("data/versions.json", "data/versions.json"),
                      ("data/particles-1.21.8.json", "data/particles-1.21.8.json"),
                      ("examples/fx/boss_ring.json", "examples/boss_ring.json")):
        if (TOOLS / src).read_bytes() != (ROOT / dest).read_bytes():
            sys.exit(f"共享数据已变化，请将 mc-tools/{src} 同步到粒子引擎的 {dest}")
    mode, *args = sys.argv[1:]
    if mode == "test" or mode == "run" and args[:1] in (["windows"], ["examples"]):
        check_space(CACHE, 512)
    if mode == "run" and args[:1] == ["windows"]:
        windows_bundle(args[1:])
        return
    if mode == "run" and args[:1] in (["studio"], ["observe"], ["mcp"]):
        # Studio and observe request an exclusive lock from their child
        # Observer process. A persistent MCP server must not pin the lock either.
        if args[0] == "studio":
            cargo("build", "--release", desktop=True)
            name, params = "mcfx-studio", args[1:]
        else:
            cargo("build", "--release", "--bin", "mcfx")
            name, params = "mcfx", args
        exe = build_cache.target_root(CACHE) / "particle-target/release" / (name + (".exe" if os.name == "nt" else ""))
        release_lock()
        subprocess.run([exe, *params], check=True)
        return
    if mode == "run" and args[:1] != ["examples"]:
        cargo("run", "--quiet", "--release", "--", *args)
        return
    if mode == "test":
        if args == ["--desktop"]:
            # Compare against the original builder without touching any real project.
            with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
                root = Path(tmp)
                pack = root / "src/golden"
                pack.mkdir(parents=True)
                (root / "content/fx").mkdir(parents=True)
                shutil.copy2(TOOLS / "examples/fx/boss_ring.json", root / "content/fx")
                (root / "project.json").write_text(json.dumps({
                    "id": "golden", "namespace": "golden", "datapack": "src/golden",
                    "minecraft_version": "1.21.8"}), encoding="utf-8")
                (pack / "pack.mcmeta").write_text(json.dumps({"pack": {
                    "description": "MCFX test", "pack_format": versions.profile("1.21.8")["data_format"]}}), encoding="utf-8")
                subprocess.run([sys.executable, TOOLS / "mc.py", "build", "fx", "--project", root],
                               check=True, stdout=subprocess.DEVNULL)
                os.environ["MCFX_LEGACY_TEST_DIR"] = str(pack / "data/golden/function/fx/frames")
                desktop_tests(root, release_lock)
            return
        if args not in ([], ["--offline-only"]):
            sys.exit("mc.py test engine [--offline-only|--desktop]")
        cargo("test", offline=bool(args))
        if args:
            return
    cargo("build", "--release")
    exe = build_cache.target_root(CACHE) / "particle-target/release" / ("mcfx.exe" if os.name == "nt" else "mcfx")
    if mode == "run":
        export_examples(exe, args[1:])
        return
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        for name in EXAMPLES:
            smoke(exe, Path(tmp), name)
        smoke(exe, Path(tmp), "ring", looping=False)
        budget_smoke(exe, Path(tmp))
        scene_smoke(exe, Path(tmp))
        astral_smoke(exe, Path(tmp))
        verdict_smoke(exe, Path(tmp))
        battle_smoke(exe, Path(tmp))
        guard_smoke(exe, Path(tmp))
        hunt_smoke(exe, Path(tmp))
        flight_smoke(exe, Path(tmp))
        chain_smoke(exe, Path(tmp))
        skill_smoke(exe, Path(tmp))
        breach_smoke(exe, Path(tmp))
        ensemble_smoke(exe, Path(tmp))
        melee_smoke(exe, Path(tmp))
        trial_smoke(exe, Path(tmp))
        clash_smoke(exe, Path(tmp))
        evade_smoke(exe, Path(tmp))
        bounds_smoke(exe, Path(tmp))
        slip_smoke(exe, Path(tmp))
        project_smoke(exe, Path(tmp))


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
