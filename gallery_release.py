"""Media-only downloads for the portable edition. No game or Studio dependencies."""
import hashlib
import html
import json
from pathlib import Path
import posixpath
import re
import tempfile
import zipfile

GALLERIES = {
    "skim93": "剪水 · 轻沾 · 燕阵三版",
    "wing92": "燕阵 · 分飞 · 双燕三版",
    "swallow91": "双燕 · 擦肩 · 归雁三版",
    "flock90": "归雁 · 孤鸿 · 花潮三版",
    "bloom89": "花潮 · 初蕾 · 蒲风三版",
    "puff88": "蒲风 · 一絮 · 风过长廊三版",
    "hall87": "风过长廊 · 一阵风 · 风铃三版",
    "bell86": "风铃 · 一声 · 听雨三版",
    "rain85": "听雨 · 一响 · 跳珠三版",
    "pearl84": "跳珠 · 三涟 · 蜓戏三版",
    "skiff83": "蜓戏 · 轻点 · 渡萤三版",
    "ferry82": "渡萤 · 一萤 · 枫灯三版",
    "lamp81": "枫灯 · 一盏 · 染秋三版",
    "autumn80": "染秋 · 初红 · 霜菊三版",
    "frost79": "霜菊 · 一瓣 · 芦雪三版",
    "snow78": "芦雪 · 一穗 · 风竹三版",
    "reed77": "风竹 · 一枝 · 风柳三版",
    "willow76": "风柳 · 柳梢",
    "kite75": "纸鸢 · 牵丝",
    "leap74": "跃鲤 · 一跃",
    "edge73": "回锋 · 一划",
    "swift72": "燕回 · 一掠",
    "classic": "早期实录与预览 · 至 0.71",
}
CLASSIC = ("rig", "choreo", "pose", "retarget", "plume", "feather", "fall", "wind", "mirror",
           "contact", "eaves", "bamboo", "lotus", "blossom", "twins65", "lantern66", "stream67",
           "ink68", "brush69", "pen70", "cloud71")
DIAGNOSTICS = ("clock", "frames", "memory", "stability", "io691", "pages681", "allocation68",
               "client67", "transport731", "pulse751", "isolation771", "vanilla781", "pacing801")
PULSE = "observation/willow76/pulse.json"
IDENTITY = "mcfx-gallery.json"


def media_group(path):
    if path.startswith("previews/"):
        return "classic"
    if path.startswith("observation/") and path != PULSE:
        key = path.split("/")[1]
        if key in CLASSIC:
            return "classic"
        if key in GALLERIES:
            return key
    return None


def core_links(name, text, paths):
    """Send optional film/frame links to the relevant card, never to an absent file."""
    folder = posixpath.dirname(name)
    index = posixpath.relpath("gallery.html", folder or ".")

    def replace(m):
        label, path = m.groups()
        dest = posixpath.normpath(posixpath.join(folder, path.split("#")[0]))
        if dest in paths:
            return m[0]
        key = media_group(dest)
        if key:
            return f"[{label} · 选装]({index}#{key})"
        if (dest == PULSE or any(dest.startswith(f"observation/{key}/") for key in DIAGNOSTICS)):
            return f"{label}（开发环境中的诊断资料）"
        return m[0]

    return re.sub(r"!?\[([^\]\n]*)\]\(([^)]+)\)", replace, text)


def filename(key):
    if key not in GALLERIES:
        raise ValueError(f"未知画廊 {key}")
    return f"MCFX-Gallery-{key}.zip"


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def read_checksum(path):
    sidecar = path.with_suffix(".zip.sha256")
    if not path.is_file() or not sidecar.is_file() or path.is_symlink() or sidecar.is_symlink():
        raise ValueError(f"缺少画廊或可信校验文件 {sidecar.name}")
    value = sidecar.read_text(encoding="ascii").strip()
    if not re.fullmatch(r"[0-9a-f]{64}  " + re.escape(path.name), value) or digest(path) != value[:64]:
        raise ValueError(f"画廊校验失败 {path.name}")
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        if IDENTITY not in names or "index.html" not in names or archive.getinfo(IDENTITY).file_size > 1024:
            raise ValueError(f"画廊身份文件缺失或异常 {path.name}")
        identity = json.loads(archive.read(IDENTITY))
        if (identity.get("format") != "mcfx-gallery-pack-v1" or filename(identity.get("id")) != path.name
                or identity.get("files") != len(names) - 1 or len(set(names)) != len(names)):
            raise ValueError(f"画廊身份与文件不符 {path.name}")
    return value[:64]


def swift_page(path):
    text = path.read_text(encoding="utf-8")
    for item in ("cadence.json", "gaps.json", "schedules.json.gz", "film.json", "playback.csv",
                 "guard/swift_d.mcfx.json", "guard/legacy/swift_d-1.21.8.zip"):
        text = text.replace(f'href="../{item}"', f'href="{item}"')
    return text


def movie_page(group, movie):
    return (f'<!doctype html><html lang="zh-CN"><meta charset="utf-8">'
            f'<title>星尘谱 · {group}</title><body style="background:#101721;color:#e4edf8;'
            f'max-width:980px;margin:5vh auto;padding:1rem;font:16px/1.7 sans-serif">'
            f'<video controls style="width:100%" src="{movie}"></video>'
            f'<p>工具包保留了往期实机短片。多机位原始记录保存在开发工作区 '
            f'<code>dist/studies/{group}/gallery/</code>。</p></body></html>')


def members(key, files):
    """Regular-file allowlist. Never send raw experiments, worlds, JVM logs or server mods."""
    assets = {}
    for name, path in files.items():
        if media_group(name) != key and not (key == "willow76" and name == PULSE):
            continue
        short = name.removeprefix(f"observation/{key}/")
        if (short == IDENTITY or not re.fullmatch(
                r"(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+(?:[.][A-Za-z0-9_-]+)*", short)
                or not (short.endswith((".html", ".json", ".png", ".mp4", ".zip", ".gz", ".csv", "/SHA256SUMS")))):
            raise ValueError(f"画廊路径不合法 {name}")
        if path.is_symlink() or not path.is_file() or path.resolve() != path.absolute():
            raise ValueError(f"找不到画廊原件或路径为链接 {path}")
        assets[short] = swift_page(path).encode() if name == "observation/swift72/index.html" else path
    if key == "classic":
        movies = sorted(path for path in assets if path.endswith(".mp4"))
        if not movies:
            raise ValueError("找不到早期短片")
        links = "".join(f'<li><a href="{path}">{path}</a></li>' for path in movies)
        assets["index.html"] = ('<!doctype html><html lang="zh-CN"><meta charset="utf-8">'
                                f'<title>星尘谱 · 往期短片</title><ul>{links}</ul></html>').encode()
    if "index.html" not in assets:
        raise ValueError(f"{key} 缺少画廊首页")
    return assets


def build(dist, key, files):
    """Stream one selected gallery into a deterministic ZIP, then verify before publishing."""
    out = dist / filename(key)
    assets = members(key, files)
    if out.is_symlink() or out.with_suffix(".zip.sha256").is_symlink():
        raise ValueError("画廊发行路径不能是链接")
    with tempfile.TemporaryDirectory(dir=dist) as tmp:
        staged = Path(tmp) / out.name
        with zipfile.ZipFile(staged, "w") as z:
            entry = zipfile.ZipInfo(IDENTITY)
            entry.create_system = 3
            z.writestr(entry, json.dumps({"format": "mcfx-gallery-pack-v1", "id": key, "files": len(assets)}))
            for name, source in sorted(assets.items()):
                chunk = source if isinstance(source, bytes) else source.read_bytes()
                method = zipfile.ZIP_STORED if name.endswith((".mp4", ".png", ".zip", ".gz")) else zipfile.ZIP_DEFLATED
                entry = zipfile.ZipInfo(name)
                entry.create_system = 3
                z.writestr(entry, chunk, compress_type=method)
        with zipfile.ZipFile(staged) as z:
            damaged = z.testzip()
            if damaged or len(assets) + 1 != len(z.namelist()):
                raise ValueError(f"画廊 ZIP 校验失败 {damaged}")
        checksum = digest(staged)
        if out.exists() and digest(out) != checksum:
            raise ValueError(f"已存在不同的 {out.name}，请先另行归档")
        sidecar = staged.with_suffix(".zip.sha256")
        sidecar.write_text(f"{checksum}  {out.name}\n", encoding="ascii")
        if not out.exists():
            staged.replace(out)
        sidecar.replace(out.with_suffix(".zip.sha256"))
    return out, checksum


def catalog(z, dist, version, offline):
    """Pin only packs actually present at build time. A checkout with no studies still builds."""
    cards = []
    groups = {}
    for key, label in GALLERIES.items():
        path = dist / filename(key)
        info = {"title": label, "file": path.name}
        if not offline and path.is_file():
            info.update(sha256=read_checksum(path), bytes=path.stat().st_size)
        groups[key] = info
        if offline:
            target = f"observation/{key}/index.html" if key != "classic" else "previews/index.html"
            body = f'<a href="{target}">打开离线画廊 →</a>'
        else:
            if "sha256" in info:
                size = f"{info['bytes'] / 2**20:.1f} MiB"
                proof = f"{size} · 已内置校验值"
                extra = ""
            else:
                proof = "独立下载 · 需要发布方提供的校验值"
                extra = " -Sha256 &lt;发布方的 SHA256&gt;"
            body = (f'<p>{path.name}<br>{proof}</p>'
                    f'<code>.\\Install-Gallery.ps1 {key}{extra}</code>'
                    f'<p><a href="gallery/{key}/index.html">安装后打开 →</a></p>')
        cards.append(f'<article id="{key}"><small>{key}</small><h2>{html.escape(label)}</h2>{body}</article>')
    data = {"format": "mcfx-gallery-v1", "version": version, "offline": offline, "groups": groups}
    z.writestr("galleries.json", json.dumps(data, ensure_ascii=False, indent=2))
    intro = ("已包含往期短片和各组画廊。" if offline else
             "将所需画廊 ZIP 放在本页旁，在此目录打开 PowerShell，运行对应命令。"
             "用发布方提供的 64 位校验值替换占位符，或参阅本地安装指南。")
    z.writestr("gallery.html", f"""<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>星尘谱 · 实机画廊</title>
<style>body{{font:16px/1.7 system-ui,sans-serif;background:#111d22;color:#eaf3e5;max-width:960px;margin:auto;padding:4vw}}
main{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,370px),1fr));gap:1em}}
article{{border:1px solid #3a5863;padding:1.2em;border-radius:16px;background:#192a32;overflow-wrap:anywhere}}
article:target{{outline:3px solid #e6b964}}small,a{{color:#8de4ca}}code{{color:#f9d59f}}
h2{{margin:.15em 0}}p{{margin:.7em 0}}</style>
<h1>星尘谱 · 实机画廊</h1><p>{intro}</p>
<p><a href="docs/DISTRIBUTION.md">安装指南</a> · <a href="https://github.com/guiyuqi/MoteScore/releases">查看已发布的下载</a> · Studio {version}</p>
<main>{''.join(cards)}</main></html>""")
