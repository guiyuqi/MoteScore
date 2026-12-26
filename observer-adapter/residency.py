"""Deployment policies for trusted, isolated Observer profile runs."""
import hashlib
import json
from pathlib import Path
import tempfile
import time
import zipfile

import lab

LOAD = "data/minecraft/tags/function/load.json"
TICK = "data/minecraft/tags/function/tick.json"


def encode(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True).encode()


def combine(builds, out):
    """Co-reside namespaced baked packs, preserving every function byte."""
    if not 2 <= len(builds) <= 3:
        raise ValueError("多包常驻需要两个或三个独立效果")
    tags = {LOAD: "load", TICK: "dispatch"}
    members, namespaces, ids, outputs = [], set(), set(), {}
    size = 0

    # A canonical archive can be reconstructed to verify a rollback after a crash.
    with zipfile.ZipFile(out, "w") as dest:
        def add(name, data):
            nonlocal size
            size += len(data)
            if size > 512 << 20 or name in outputs:
                raise ValueError("常驻包过大或资源冲突")
            outputs[name] = hashlib.sha256(data).hexdigest()
            dest.writestr(zipfile.ZipInfo(name), data, compress_type=zipfile.ZIP_DEFLATED)

        for source, info in builds:
            with zipfile.ZipFile(source) as z:
                m = json.loads(z.read("mcfx-manifest.json"))
                if (m["backend"] != "baked" or info.get("battle")
                        or lab.pack_info(source, info["id"])["sha256"] != info["sha256"]):
                    raise ValueError("常驻实验只支持已校验的独立效果")
                key, namespace = m["id"], m["namespace"]
                if (key in ids or namespace in namespaces or namespace in {"minecraft", "mcfx_lab"}
                        or namespace != info["score"]):
                    raise ValueError("常驻包作品 ID 或命名空间冲突")
                ids.add(key)
                namespaces.add(namespace)
                for name, entry in tags.items():
                    if name not in m["outputs"] or json.loads(z.read(name)) != {"values": [namespace+":"+entry]}:
                        raise ValueError("常驻包入口标签与独立效果不一致")
                for name in sorted(m["outputs"]):
                    if name == "pack.mcmeta" or name in tags:
                        continue
                    if (not name.startswith("data/"+namespace+"/function/")
                            or not name.endswith(".mcfunction") or ".." in name or "\\" in name):
                        raise ValueError("常驻包只允许本作品命名空间的函数")
                    data = z.read(name)
                    if hashlib.sha256(data).hexdigest() != m["outputs"][name]:
                        raise ValueError("常驻包组装期间源文件发生变化")
                    add(name, data)
                members.append(dict(id=key, namespace=namespace, stats=m.get("stats", {}),
                                    duration_ticks=m.get("duration_ticks"), loop=m.get("loop"),
                                    sourceSha256=info["sha256"]))
        for name, entry in tags.items():
            add(name, encode({"values": [v["namespace"]+":"+entry for v in members]}))
        fmt = lab.versions.profile(lab.VERSION)["data_format"]
        add("pack.mcmeta", encode({"pack": {"pack_format": fmt, "description": "MCFX resident lab"}}))
        manifest = dict(backend="lab-resident", members=members, outputs=outputs,
                        minecraft_version=lab.VERSION, pack_format=fmt, generator="mcfx/baked-v1")
        dest.writestr(zipfile.ZipInfo("mcfx-manifest.json"), encode(manifest))
    return lab.pack_info(out, members[0]["id"])["sha256"]


def digest(builds):
    with tempfile.TemporaryDirectory() as td:
        return combine(builds, Path(td)/"resident.zip")


class Deployment:
    """Remember the actual reload boundary across views, not just the deploy call."""
    def __init__(self, policy, builds, root, expected=None):
        if policy not in ("auto", "resident", "reload"):
            raise ValueError("未知部署策略")
        self.policy = policy
        self.resident = None
        self.last_ready = None
        self.last_receipt = None
        if policy == "resident":
            self.resident = root / "resident.zip"
            self.sha = combine(builds, self.resident)
            if expected is not None and expected != self.sha:
                raise ValueError("常驻包与采集计划不一致")

    def select(self, path, info):
        # Holding the lab lock makes consecutive views of the same effect
        # cheap. Do not re-copy large ZIPs or repeat selection between views.
        if (self.policy != "reload" and self.last_receipt
                and self.last_receipt["sourceSha256"] == info["sha256"]
                and self.last_receipt["id"] == info["id"]):
            return dict(self.last_receipt, startedServer=False, changed=False, reloaded=False,
                        reloadMs=None, reloadStartNs=None, readyNs=time.monotonic_ns())
        receipt = {}
        selected = lab.deploy(self.resident or path, info["id"], force=self.policy == "reload",
                              receipt=receipt)
        if self.resident and (selected["sha256"] != self.sha or selected["sourceSha256"] != info["sha256"]):
            raise ValueError("实验服常驻内容与采集计划不一致")
        if receipt:
            if not self.resident and selected["sha256"] != info["sha256"]:
                raise ValueError("部署后的数据包与采集计划不一致")
            if receipt["reloaded"]:
                self.last_ready = receipt["readyNs"]
            receipt.update(id=info["id"], policy=self.policy, sourceSha256=info["sha256"], lastReloadNs=self.last_ready)
            self.last_receipt = receipt
        lab.select(selected)
        return receipt


def annotate(data, receipt, dest):
    if not receipt:
        return
    origin = data.get("serverProbe", {}).get("originNs")
    last = receipt["lastReloadNs"]
    since = round((origin-last)/1e6, 3) if origin and last else None
    if since is not None and since < 0:
        raise RuntimeError("播放时间早于重载完成时间，请检查实验室时钟")
    data["deployment"] = dict(receipt, sinceReloadMs=since)
    (dest/"raw.json").write_text(json.dumps(data, separators=(",", ":")))
