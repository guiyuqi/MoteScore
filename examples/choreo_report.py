"""Verify the motion and skeleton studies, keep first trials and optional alternating repeats."""
import argparse
import hashlib
import json
import re
import shutil
from collections import Counter
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
from rig_report import ROOT, DIST, VIEWS, corpus, timing_report

CHOREO = [('dragons',('coil','brush')),('koi',('carp','tide_r','tide'))]
OLD_TITLES = dict(coil='盘龙',brush='行墨',carp='灵鲤 · 原版',tide_r='洄游 · 整移',tide='洄游 · 逐节跟随')


POSE = [('birds',('crane','egret')),('dragons',('coil','glanceb','glance'))]
POSE_TITLES = dict(crane='惊鸿',egret='一羽',coil='盘龙 · 原版',glanceb='回眸 · 姿态',glance='回眸 · 动态约束')

RETARGET = [('birds',('luan','suling')),('dragons',('whelp_a','whelp_b','whelp'))]
RETARGET_TITLES = dict(luan='青鸾',suling='素翎',whelp_a='幼龙 · 基础映射',whelp_b='幼龙 · 比例适配',whelp='幼龙 · 接触保护')

PLUME = [('birds',('liuyu','yihen')),('dragons',('orb_a','orb_b','orb'))]
PLUME_TITLES = dict(liuyu='流羽', yihen='一痕', orb_a='衔光 · 原版', orb_b='衔光 · 固定配额', orb='衔光 · 智能调配')

FEATHER = [('birds',('luoyu','yiling')),('dragons',('tuzhu_a','tuzhu_b','tuzhu'))]
FEATHER_TITLES = dict(luoyu='落羽', yiling='一翎', tuzhu_a='吐珠 · 衔光', tuzhu_b='吐珠 · 固定配额', tuzhu='吐珠 · 智能调配')

FALL = [('birds', ('yuyu','shuyu')), ('dragons', ('beads_a','beads_b','beads')),
        ('practice', ('pop57','ember57','edge57'))]
FALL_TITLES = dict(yuyu='羽雨', shuyu='疏羽', beads_a='连珠 · 吐珠原版', beads_b='连珠 · 固定配额',
                   beads='连珠 · 智能调配', pop57='白色爆破', ember57='篝火余烬', edge57='剑锋火星')

WIND = [('birds', ('huifeng','breeze')), ('dragons', ('orbs_a','orbs_b','orbs')),
        ('practice', ('wind58','leaf58','pull58'))]
WIND_TITLES = dict(huifeng='回风',breeze='轻风',orbs_a='环珠 · 连珠原版',orbs_b='环珠 · 引力',orbs='环珠 · 智能调配',wind58='风吹余烬',leaf58='落叶回旋',pull58='灵气归心')

MIRROR = [('birds', ('xianyue', 'yuebai')),
          ('dragons', ('mz_a', 'mz_b', 'mingzhu')),
          ('practice', ('lamp59', 'stars59', 'bird59'))]
MIRROR_TITLES = dict(xianyue='衔月', yuebai='月白', mz_a='明珠 · 环珠原版',
                     mz_b='明珠 · 手工分层', mingzhu='明珠 · 动态留白',
                     lamp59='灯下浮尘', stars59='双星交错', bird59='飞鸟穿月')


CONTACT = [('water', ('dianbo', 'yidi')),
           ('swallow', ('xy_a', 'xy_b', 'xy_c')),
           ('practice', ('spark60', 'rain60', 'veil60'))]
CONTACT_TITLES = dict(dianbo='点波', yidi='一滴', xy_a='衔月 · 固定水纹',
                      xy_b='衔月 · 自动接触', xy_c='衔月 · 完整交互',
                      spark60='火星落地', rain60='雨落池塘', veil60='穿越光幕')


EAVES = [('roof', ('yanyu', 'yudi')),
         ('pond', ('pond_a', 'pond_b', 'pond_c')),
         ('practice', ('wall61', 'slip61', 'leaf61'))]
EAVES_TITLES = dict(yanyu='檐雨', yudi='余滴', pond_a='雨落池塘 · 原版',
                    pond_b='雨落池塘 · 独立发射', pond_c='雨落池塘 · 风与石',
                    wall61='火星撞墙', slip61='水珠滑落', leaf61='落叶归根')


BAMBOO = [('reed', ('tingzhu', 'yiqing')),
          ('ramp', ('slip_a', 'slip_b', 'slip_c')),
          ('practice', ('edge62', 'spin62', 'flow62'))]
BAMBOO_TITLES = dict(tingzhu='听竹', yiqing='一倾', slip_a='水珠滑落 · 原版',
                     slip_b='水珠滑落 · 绑定', slip_c='水珠滑落 · 倾转',
                     edge62='斜面描边', spin62='旋盾弹火', flow62='两段引流')


LOTUS = [('bloom', ('slian', 'yiban')),
         ('drop', ('pour_a', 'pour_b', 'pour_c')),
         ('practice', ('ring63', 'mark63', 'silk63'))]
LOTUS_TITLES = dict(slian='生莲', yiban='一瓣', pour_a='一倾 · 原版',
                    pour_b='一倾 · 预设', pour_c='一倾 · 自绘',
                    ring63='落水生纹', mark63='旋盾留印', silk63='光丝断落')


BLOSSOM = [('time', ('hua64', 'chu64')),
           ('petals', ('lot_a', 'lot_b', 'lot_c')),
           ('practice', ('ripple6', 'star64', 'petal64'))]
BLOSSOM_TITLES = dict(hua64='花时', chu64='初绽', lot_a='生莲 · 原版',
                       lot_b='生莲 · 等间隔', lot_c='生莲 · 智能',
                       ripple6='涟漪渐远', star64='星芒绽放', petal64='花瓣舒展')


BINDI = [('duel', ('bin65', 'duo65')),
         ('timing', ('hua_a', 'hua_b', 'hua_c')),
         ('practice', ('late65', 'pair65', 'space65'))]
BINDI_TITLES = dict(bin65='并蒂', duo65='双生', hua_a='花时 · 原版',
                    hua_b='花时 · 编排', hua_c='花时 · 联合预算',
                    late65='单朵晚开', pair65='双滴共环', space65='群花让位')


LANTERNS = [('lamps', ('deng66', 'dual66')),
            ('depth', ('bin_a', 'bin_b', 'bin_c')),
            ('practice', ('bank66', 'ring66', 'depth66'))]
LANTERN_TITLES = dict(deng66='流灯', dual66='双灯', bin_a='并蒂 · 原版',
                      bin_b='并蒂 · 空间构图', bin_c='并蒂 · 智能构图',
                      bank66='沿河排灯', ring66='聚散成环', depth66='前后错落')


STREAMS = [('flow', ('flow67', 'pass67')),
           ('lantern', ('deng_a', 'deng_b', 'deng_c')),
           ('practice', ('line67', 'queue67', 'meet67'))]
STREAM_TITLES = dict(flow67='逐流', pass67='借道', deng_a='流灯 · 原作',
                     deng_b='流灯 · 引导', deng_c='流灯 · 避让',
                     line67='循线而行', queue67='鱼贯而入', meet67='擦肩而过')


INK = [('fish', ('koi68', 'solo68')),
       ('wake', ('flow_a', 'flow_b', 'flow_c')),
       ('practice', ('ember68', 'trace68', 'cross68'))]
INK_TITLES = dict(koi68='墨境 · 游鱼', solo68='墨境 · 一尾', flow_a='逐流 · 原版',
                  flow_b='逐流 · 智能余辉', flow_c='逐流 · 多角度避让',
                  ember68='余烬渐熄', trace68='一笔留痕', cross68='双光交错')


BRUSH = [('stroke', ('dian69', 'bai69')),
         ('koi', ('koi_a', 'koi_b', 'koi_c')),
         ('practice', ('red69', 'tri69', 'mist69')),
         ('moon', ('flow_a', 'flow_c', 'moon69'))]
BRUSH_TITLES = dict(dian69='墨境 · 点睛', bai69='墨境 · 留白', koi_a='游鱼 · 原版',
                    koi_b='游鱼 · 局部收笔', koi_c='游鱼 · 轮廓保真',
                    red69='一点朱砂', tri69='一笔三色', mist69='墨散成烟',
                    flow_a=INK_TITLES['flow_a'], flow_c=INK_TITLES['flow_c'], moon69='逐流 · 护月')
PEN = [('orchid', ('lan70', 'ye70')),
       ('carp', ('dian_a', 'dian_b', 'dian_c')),
       ('practice', ('line70', 'press70', 'light70'))]
PEN_TITLES = dict(lan70='墨境 · 幽兰', ye70='墨境 · 一叶', dian_a='点睛 · 原版',
                  dian_b='点睛 · 笔触造型', dian_c='点睛 · 动态书写',
                  line70='一笔成线', press70='提按有致', light70='落笔生辉')
CLOUD = [('cloud', ('xing71', 'lv71')),
         ('orchid', ('lan_a', 'lan_b', 'lan_c')),
         ('practice', ('join71', 'gap71', 'edge71')),
         ('rush', ('dian_c', 'rush_b', 'rush_c'))]
CLOUD_TITLES = dict(xing71='墨境 · 行云', lv71='墨境 · 一缕',
                    lan_a='幽兰 · 原版', lan_b='幽兰 · 连笔', lan_c='幽兰 · 凝墨',
                    join71='连点成线', gap71='疏密有间', edge71='动中留锋',
                    dian_c=PEN_TITLES['dian_c'], rush_b='点睛 · 交错', rush_c='点睛 · 运动补偿')
# Repeat the fast turn three times. Rotate the order to avoid systematically
# putting one version into the first slot after a deployment.
SKIM = [('leap', ('skim93', 'touch93')), ('practice', ('tap93', 'pair93', 'chime93')),
        ('rush', ('yz93_a', 'yz93_b', 'yz93_c'))]
WING = [('leap', ('wing92', 'split92')), ('practice', ('arc92', 'fork92', 'join92')),
        ('rush', ('sy92_a', 'sy92_b', 'sy92_c'))]
SWALLOW = [('leap', ('swal91', 'pass91')), ('practice', ('yield91', 'ring91', 'meet91')),
           ('rush', ('gy91_a', 'gy91_b', 'gy91_c'))]
FLOCK = [('leap', ('flock90', 'solo90')), ('practice', ('boat90', 'line90', 'gust90')),
         ('rush', ('hc90_a', 'hc90_b', 'hc90_c'))]
BLOOM = [('leap', ('bloom89', 'bud89')), ('practice', ('light89', 'open89', 'wave89')),
         ('rush', ('pf89_a', 'pf89_b', 'pf89_c'))]
PUFF = [('leap', ('puff88', 'tuft88')), ('practice', ('ink88', 'lamp88', 'bend88')),
        ('rush', ('hl88_a', 'hl88_b', 'hl88_c'))]
HALL = [('leap', ('hall87', 'gust87')), ('practice', ('air87', 'fade87', 'relay87')),
        ('rush', ('chm87_a', 'chm87_b', 'chm87_c'))]
BELL = [('leap', ('bell86', 'tone86')), ('practice', ('drive86', 'tempo86', 'share86')),
        ('rush', ('shw86_a', 'shw86_b', 'shw86_c'))]
RAIN = [('leap', ('rain85', 'drop85')), ('practice', ('chime85', 'trio85', 'pace85')),
        ('rush', ('dew85_a', 'dew85_b', 'dew85_c'))]
PEARL = [('leap', ('pearl84', 'skip84')), ('practice', ('tip84', 'three84', 'heft84')), ('rush', ('win84_a', 'win84_b', 'win84_c'))]
SKIFF = [('leap', ('skiff83', 'dip83')), ('practice', ('join83', 'flap83', 'pond83')), ('rush', ('fly83_a', 'fly83_b', 'fly83_c'))]
FERRY = [('leap', ('ferry82', 'mote82')), ('practice', ('glow82', 'warm82', 'touch82')), ('rush', ('den82_a', 'den82_b', 'den82_c'))]
LAMP = [('leap', ('lamp81', 'wick81')), ('practice', ('pool81', 'hues81', 'gaze81')), ('rush', ('qiu81_a', 'qiu81_b', 'qiu81_c'))]
AUTUMN = [('leap', ('maple80', 'red80')), ('practice', ('link80', 'vein80', 'relay80')), ('rush', ('ju80_a', 'ju80_b', 'ju80_c'))]
FROST = [('leap', ('frost79', 'petal79')), ('practice', ('pin79', 'touch79', 'tint79')), ('rush', ('lu79_a', 'lu79_b', 'lu79_c'))]
SNOW = [('leap', ('snow78', 'ear78')), ('practice', ('sync78', 'wave78', 'shed78')), ('rush', ('zhu78_a', 'zhu78_b', 'zhu78_c'))]
REED = [('leap', ('reed77', 'sprig77')), ('practice', ('bend77', 'trio77', 'drift77')),
        ('rush', ('liu77_a', 'liu77_b', 'liu77_c'))]
WILLOW = [('leap', ('willow', 'twig76')), ('practice', ('slow76', 'turn76', 'lend76')),
        ('rush', ('liu_a', 'liu_b', 'liu_c')), ('echo', ('liu_b', 'liu_c', 'liu_a')),
        ('reprise', ('liu_c', 'liu_a', 'liu_b'))]
KITE = [('leap', ('kite75', 'silk75')), ('practice', ('line75', 'pair75', 'blank75')),
        ('rush', ('fin_a', 'fin_b', 'fin_c')), ('echo', ('fin_b', 'fin_c', 'fin_a')),
        ('reprise', ('fin_c', 'fin_a', 'fin_b'))]
LEAP = [('leap', ('yue74', 'yi74')), ('practice', ('line74', 'dash74', 'share74')),
        ('rush', ('fish_a', 'fish_b', 'fish_c')), ('echo', ('fish_b', 'fish_c', 'fish_a')),
        ('reprise', ('fish_c', 'fish_a', 'fish_b'))]
EDGE = [('edge', ('hui73', 'hua73')), ('practice', ('thin73', 'tip73', 'loan73')),
        ('rush', ('edge_a', 'edge_b', 'edge_c')), ('echo', ('edge_b', 'edge_c', 'edge_a')),
        ('reprise', ('edge_c', 'edge_a', 'edge_b'))]
SWIFT = [('swift', ('yan72', 'lue72')),
         ('practice', ('dash72', 'flick72', 'pace72')),
         ('rush', ('swift_a', 'swift_b', 'swift_c')),
         ('echo', ('swift_b', 'swift_c', 'swift_a')),
         ('reprise', ('swift_c', 'swift_a', 'swift_b'))]
# Secondary comparison prompted by the first rotation. Never mix it into
# the predeclared three-way study, even where the input hashes are identical.
CONTOUR = [('guard', ('swift_a','swift_c','swift_d')),
           ('reverse', ('swift_d','swift_c','swift_a'))]
TIMED_STUDIES = {"skim93", "wing92", "swallow91", "flock90", "bloom89", "puff88", "hall87", "bell86", "rain85", "pearl84", "skiff83", "ferry82", "lamp81", "autumn80", "frost79", "snow78", "reed77", "willow76", "kite75", "leap74", "edge73", "swift72", "cloud71", "pen70", "blossom", "twins65", "lantern66", "stream67", "ink68", "brush69"}


def contact_resume(directory, archive):
    """Verify the paused camera pass against the final archive, including images."""
    def read(file):
        return json.loads((directory / file).read_bytes())

    interrupted = (directory / "interrupted.json").is_file()
    start = read("interrupted.json" if interrupted else "pass-one.json")
    finish = read("checkpoint.json")
    pause = read("pause.json")
    resumed = read("resumed.json")
    confirmed = read("verified.json")
    kept = start["passes"]
    remaining = set(finish["passes"]) - set(kept)
    if (not kept or not remaining or len(finish["passes"]) != 24
            or (not interrupted and set(kept) != {"A/front/exact"})
            or any(finish["passes"].get(phase) != evidence for phase, evidence in kept.items())
            or start["plan"] != finish["plan"]
            or pause["verified"] != len(kept) or pause["pending"] != sorted(remaining)
            or pause["needsRollback"] != interrupted
            or resumed["verified"] != 24 or resumed["reused"] != len(kept)
            or confirmed["verified"] != 24
            or any(step["needsRollback"] or step["pending"] for step in (resumed, confirmed))):
        raise ValueError("续测前后已提交的轮次或采集计划不一致")
    with ZipFile(archive) as z:
        if hashlib.sha256(z.read("plan.json")).hexdigest() != start["plan"]:
            raise ValueError("首次采集计划与留档不符")
        for phase, evidence in finish["passes"].items():
            for name, digest in evidence["files"].items():
                if hashlib.sha256(z.read(f"{phase}/{name}")).hexdigest() != digest:
                    raise ValueError(f"{phase}/{name} 与已复核的采集记录不符")


def lotus_resume(directory, archive):
    """Check planned pauses and a possible interrupted continuation independently."""
    def read(name):
        return json.loads((directory / (name+".json")).read_bytes())

    first = read("pass-one" if (directory/"pass-one.json").is_file() else "part")
    pauses = [(first, read("pause"), False)]
    if (directory/"interrupted.json").is_file():
        pauses.append((read("interrupted"), read("prior"), True))
    finish = read("checkpoint")
    total = 16 if directory.name in {"bloom", "time", "duel", "flow", "fish", "stroke"} else 24
    if len(finish["passes"]) != total or not finish["quiet"] or not finish["timing"]:
        raise ValueError("正式采样轮数、构建锁或计时配置不符")
    if directory.name in {"drop", "petals", "timing"} and set(first["passes"]) != {"A/front/exact"}:
        raise ValueError("对照组首轮断点不符")
    previous = set()
    for stage, status, interrupted in pauses:
        kept = stage["passes"]
        pending = set(finish["passes"]) - set(kept)
        if (not kept or not pending or not previous.issubset(kept)
                or stage["plan"] != finish["plan"] or status["needsRollback"] != interrupted
                or status["verified"] != len(kept) or status["pending"] != sorted(pending)
                or any(finish["passes"].get(k) != v for k, v in kept.items())):
            raise ValueError("续测前的计划、已完成轮次或待采集列表不符")
        previous = set(kept)
    resumed, verified = read("resumed"), read("verified")
    if (resumed["reused"] != len(previous)
            or any(s["pending"] or s["needsRollback"] or s["verified"] != total for s in (resumed, verified))):
        raise ValueError("续测的复用轮数、回滚记录或终态不符")
    with ZipFile(archive) as z:
        if hashlib.sha256(z.read("plan.json")).hexdigest() != finish["plan"]:
            raise ValueError("对照组采集计划与归档不符")
        for phase, evidence in finish["passes"].items():
            for name, digest in evidence["files"].items():
                if hashlib.sha256(z.read(f"{phase}/{name}")).hexdigest() != digest:
                    raise ValueError(f"{phase}/{name} 与已复核的采集记录不符")


def lotus_probe(raw):
    """Require complete 0.62.1 timing without changing acceptance of older studies."""
    evidence = raw.get("serverProbe", {})
    if (evidence.get("version") != 2 or evidence.get("dropped") != 0
            or any(not evidence.get(key) for key in ("anchors", "heartbeats", "loops"))):
        raise ValueError("需要完整的服务端时钟锚点、心跳、事件循环和无丢弃记录")
    previous = 0
    for marker in raw["fences"]:
        end = marker.get("completeMs", -1)
        if (not end >= max(previous, marker["writeMs"])
                or marker["packets"] != marker.get("commands")):
            raise ValueError("Netty 回调或逐刻收包数量异常")
        previous = end


def blossom_probe(raw, pack):
    """Separate deployment cost from playback and validate all main thread markers."""
    deploy = raw["deployment"]
    if (deploy["policy"] != "auto" or deploy["id"] != pack["id"]
            or deploy["sourceSha256"] != pack["sha256"] or deploy["sha256"] != pack["sha256"]
            or deploy["reloaded"] != deploy["changed"] or deploy["force"]
            or deploy["reloaded"] != (deploy["reloadMs"] is not None)):
        raise ValueError("实验室部署指纹或重载记录与当前采集计划不符")
    if (deploy["lastReloadNs"] is None or
            deploy["sinceReloadMs"] != round((raw["serverProbe"]["originNs"]-deploy["lastReloadNs"])/1e6, 3)
            or deploy["sinceReloadMs"] < 0):
        raise ValueError("重载与首个标记间隔异常")
    for marker in raw["fences"]:
        main = marker["main"]
        if main["tickMs"] != marker["tickCostMs"] or main["commands"] != marker["packets"]:
            raise ValueError("主线程逐刻计时或命令计数与服务端标记不一致")


def contact_samples(archive, group, *, timeline=False, probe=False, shot_count=27):
    """Use the same exact pass as the gallery PNG for every displayed count."""
    with ZipFile(archive) as z:
        plan = json.loads(z.read("plan.json"))
        if plan["version"] != "1.21.8" or plan["lighting"] != "studio" or plan["aim"] != 3.15:
            raise ValueError("接触实测版本、灯光或瞄准高度不同")
        if timeline and (len(plan["shots"]) != shot_count or plan["shots"] != sorted(set(plan["shots"]))
                         or plan["shots"][0] < 0 or plan["shots"][-1] >= plan["length"]):
            raise ValueError(f"采样画面须有 {shot_count} 个按时间排列且不重复的刻")
        for key, item, pack in zip("ABC", group["ids"], plan["packs"]):
            expected = None
            for view in VIEWS:
                for phase in ("exact", "live-1"):
                    raw = json.loads(z.read(f"{key}/{view}/{phase}/raw.json"))
                    if probe:
                        lotus_probe(raw)
                    if probe in TIMED_STUDIES:
                        blossom_probe(raw, pack)
                    if (raw["width"], raw["height"], raw["maxFps"]) != (1280, 720, 120):
                        raise ValueError("实机画面尺寸或帧率设置不符")
                    if timeline and any(f["tick"] != i for i, f in enumerate(raw["fences"])):
                        raise ValueError(f"{item['id']} / {view} / {phase} 收包时间轴缺帧或错位")
                    counts = [(f["packets"], f["requested"]) for f in raw["fences"]]
                    if len(counts) != plan["length"] or (expected is not None and counts != expected):
                        raise ValueError(f"{item['id']} 不同机位逐刻发射不一致")
                    packets = [p for p, _ in counts]
                    if sum(packets) != item["particle_commands"] or max(packets) != item["peak_sites"]:
                        raise ValueError(f"{item['id']} 实收粒子包总量或峰值与编译清单不一致")
                    if any(p or n for p, n in counts[pack["duration"]:]):
                        raise ValueError("停发后尾段仍有发包")
                    expected = counts
                    if phase == "exact":
                        if timeline:
                            ticks = list(range(plan["length"]))
                            if [row["tick"] for row in raw["samples"]] != ticks:
                                raise ValueError(f"{item['id']} 逐刻回放的时间轴缺帧或错位")
                            item["packets"] = packets
                            item["views"][view]["alive"] = [sample["alive"] for sample in raw["samples"]]
                        item["views"][view]["at"] = [
                            [counts[t][0], raw["samples"][t]["alive"]] for t in plan["shots"]]


def emission_track(archive, run, *, probe=False):
    """Compare fenced emissions, not the random lifetime of client dust."""
    raw = json.loads(archive.read(f"{run}/raw.json"))
    if probe:
        lotus_probe(raw)
    if probe in TIMED_STUDIES:
        key = "ABC".index(run.split("/", 1)[0])
        blossom_probe(raw, json.loads(archive.read("plan.json"))["packs"][key])
    samples = raw["samples"]
    if (not samples or any(s["evicted"] for s in samples)
            or samples[-1]["alive"] or samples[-1]["pending"]):
        raise ValueError(f"{run} 发现粒子驱逐或尾段残留")
    fences = raw["fences"]
    if any(f["tick"] != i for i, f in enumerate(fences)):
        raise ValueError(f"{run} 逐刻记录缺帧或错位")
    return [(f["tick"], f["packets"], f["requested"]) for f in fences]


def slip_reference(reference, current):
    """The same effect changed from slot B in the 0.61 exercises to slot A."""
    with ZipFile(reference) as old, ZipFile(current) as new:
        a, b = [json.loads(z.read("plan.json")) for z in (old, new)]
        for field in ("version", "views", "shots", "length", "runs", "lighting", "aim"):
            if a[field] != b[field]:
                raise ValueError(f"水珠滑落两版的采集设置不同 · {field}")
        before, after = a["packs"][1], b["packs"][0]
        if (before["id"], after["id"]) != ("slip61", "slip_a") or before["costs"] != after["costs"]:
            raise ValueError("基准应为 0.61 练习组的水珠滑落，且命令预算应与原版相同")
        for view in VIEWS:
            for phase in ("exact", "live-1"):
                run = f"{view}/{phase}"
                if emission_track(old, f"B/{run}") != emission_track(new, f"A/{run}"):
                    raise ValueError(f"水珠滑落与 0.61 的逐刻发射不同 · {run}")
    print("水珠滑落与 0.61 四机位的逐刻、实时收包及发射数量一致")


def scheduled_particles(folder, item):
    name, packets = item["id"], item["packets"]
    rows = Counter()
    with ZipFile(pack_path(folder, name)) as pack:
        # Several ticks may share a compiled frame, including non-adjacent ticks.
        ns = json.loads(pack.read("mcfx-manifest.json"))["namespace"]
        import dispatch_table
        for tick, lines in enumerate(dispatch_table.schedule(pack, ns, len(packets))):
            rows.update((tick, line) for line in lines)
    counts = [0] * len(packets)
    for (tick, _), count in rows.items():
        counts[tick] += count
    if counts != packets:
        raise ValueError(f"{name} 逐刻调度与实收包数不同")
    return rows


def petal_focus(gallery, study, index, tick):
    """Find the pink petal cluster in the unmodified reference capture per camera."""
    from PIL import Image

    hero = study["ids"][index]["id"]
    if tick not in study["shots"]:
        return
    centers = {}
    for view in VIEWS:
        with Image.open(gallery/"frames"/hero/view/f"{tick:04}.png") as image:
            pixels = image.load()
            x_total = y_total = count = 0
            for y in range(image.height):
                for x in range(image.width):
                    r, g, b = pixels[x, y][:3]
                    if r > 52 and r > g * 1.35 and r > b > g * 1.1:
                        x_total += x
                        y_total += y
                        count += 1
            if count >= 12:
                centers[view] = [round(x_total/count/image.width, 6),
                                 round(y_total/count/image.height, 6)]
    study["petals"] = dict(tick=tick, key=index, centers=centers)


def baseline_reference(reference, current, variants, *, source_id, remade_id,
                       slot, title, version, same_shots):
    """Compare every camera, marker and scheduled command of a re-exported baseline."""
    with ZipFile(reference) as old, ZipFile(current) as new:
        a, b = [json.loads(z.read("plan.json")) for z in (old, new)]
        for field in ("version", "views", "length", "runs", "lighting", "aim"):
            if a[field] != b[field]:
                raise ValueError(f"{title}两版的采集设置不同 · {field}")
        common = sorted(set(a["shots"]) & set(b["shots"]))
        if len(common) < same_shots or len(a["shots"]) != 27:
            raise ValueError(f"{title}对照至少需要 {same_shots} 个两版同刻的实机画面")
        before, after = a["packs"]["ABC".index(slot)], b["packs"][0]
        if (before["id"], after["id"]) != (source_id, remade_id) or before["costs"] != after["costs"]:
            raise ValueError(f"{title}原版应与 {version} 的命令预算一致")
        for folder, asset in ((reference.parent, before), (current.parent, after)):
            original = pack_path(folder, asset["id"])
            if hashlib.sha256(original.read_bytes()).hexdigest() != asset["sha256"]:
                raise ValueError(f"{title}数据包与原始拍摄记录不符")
        summary = dict(reference=before, remake=after, shots=common, passes=[])
        if source_id in ("hua64", "bin65", "deng66", "flow67", "koi68", "dian69", "lan70", "dian_c"):
            cameras = {}
            for view in VIEWS:
                def camera(z, key, phase):
                    p = json.loads(z.read(f"{key}/{view}/{phase}/camera.json"))
                    return {k:p[k] for k in ("x", "y", "z", "yaw", "pitch", "dimension")}

                cameras[view] = camera(old, slot, "exact")
                for phase in ("exact", "live-1"):
                    if (camera(old, slot, phase) != cameras[view] or
                            any(camera(new, key, phase) != cameras[view] for key in "ABC")):
                        raise ValueError(f"{title}三版与 {version} 的 {view} 实录机位不同")
            summary["cameras"] = cameras
        for view in VIEWS:
            for phase in ("exact", "live-1"):
                run = f"{view}/{phase}"
                expected = emission_track(old, f"{slot}/{run}")
                if len(expected) != a["length"] or emission_track(new, f"A/{run}") != expected:
                    raise ValueError(f"{title}原版与 {version} 的逐刻发射不同 · {run}")
                summary["passes"].append(dict(stage=run, ticks=len(expected),
                    sha256=hashlib.sha256(json.dumps(expected).encode()).hexdigest()))
    source = scheduled_particles(reference.parent, dict(id=source_id, packets=variants[0]["packets"]))
    remake = scheduled_particles(current.parent, variants[0])
    if source != remake:
        raise ValueError(f"{title}原版与 {version} 的逐刻粒子指令不一致")
    summary["commands"] = sum(source.values())
    print(f"{title}原版与 {version} 四机位的逐刻、实时收包及粒子指令一致")
    return summary, remake


def yiqing_reference(reference, current, variants):
    summary, remake = baseline_reference(reference, current, variants, source_id="yiqing",
        remade_id="pour_a", slot="B", title="一倾", version="0.62", same_shots=24)
    preset = scheduled_particles(current.parent, variants[1])

    def placements(commands):
        # The baked dust commands have no spaces inside their SNBT options.
        points = Counter()
        for (tick, line), n in commands.items():
            points[tick, line.split(maxsplit=2)[2]] += n
        return points

    if placements(remake) != placements(preset) or preset == remake:
        raise ValueError("一倾预设版应改变外观，并保持原版逐刻坐标和粒子数量")
    summary["samePresetPlacements"] = sum(preset.values())
    return summary


def verify_smart_variant(variants):
    """Only the sampling policy may change between control B and treatment C."""
    def effect(item, smart):
        path = ROOT / f"examples/{item['id']}.mcfx.json"
        source = json.loads(path.read_bytes())
        source.pop("id")
        source.pop("label")
        clip = source["contacts"]["simulation"]["emitters"][0]["events"][2]["clip"]
        if clip.pop("smart") is not smart:
            raise ValueError("生莲 B/C 的智能采样开关与标题不同")
        return source

    _, regular, smart = variants
    if effect(regular, False) != effect(smart, True):
        raise ValueError("生莲 B/C 除采样策略外的内容不一致")
    if regular["packets"] == smart["packets"]:
        raise ValueError("生莲 B/C 实测的逐刻采样没有变化")


def near_pairs(commands, length, *, origins=False):
    """Count pairs in the export, before per-client random lifetimes and projection."""
    from collections import defaultdict
    from decimal import Decimal
    from itertools import combinations

    by_tick = defaultdict(list)
    for (tick, line), copies in commands.items():
        fields = line.decode().split()
        xyz = fields[2:5]
        if len(fields) != 11 or any(not pos.startswith("~") for pos in xyz) or fields[-1] not in ("normal", "force"):
            raise ValueError("需要相对世界坐标的原版粒子命令")
        if not origins and fields[5:] != ["0", "0", "0", "0", "1", "normal"]:
            raise ValueError("此组只比较相对世界坐标的单颗静止粒子")
        position = tuple(Decimal(pos[1:] or "0") for pos in xyz)
        by_tick[tick, fields[1]].extend([position] * copies)
    pairs = [0] * length
    cutoff2 = Decimal("0.01") ** 2
    for (tick, _), points in by_tick.items():
        for a, b in combinations(points, 2):
            if sum((x-y)**2 for x, y in zip(a, b)) < cutoff2:
                pairs[tick] += 1
    return pairs


def petal_spans(gallery, variants):
    """Measure central 90% width in original screen coordinates, including afterglow."""
    from PIL import Image

    rows = []
    for view in VIEWS:
        for tick in (199, 207, 211, 219):
            for item in variants:
                name = item["id"]
                path = gallery/"frames"/name/view/f"{tick:04}.png"
                with Image.open(path) as image:
                    if image.size != (1280, 720):
                        raise ValueError(f"{name} 第 {tick} 刻原始实拍尺寸不符")
                    pixels = image.load()
                    xs = []
                    for y in range(image.height):
                        for x in range(image.width):
                            r, g, b = pixels[x, y][:3]
                            if r > 52 and r > g * 1.35 and r > b > g * 1.1:
                                xs.append(x)
                xs.sort()
                # Use integer ranks to keep runs independent of any statistics library.
                width = None
                if len(xs) >= 20:
                    m = len(xs) - 1
                    width = xs[95*m//100] - xs[5*m//100] + 1
                item["views"][view].setdefault("pinkWidth", {})[tick] = width
                rows.append(dict(id=name, view=view, tick=tick, pixels=len(xs), width=width))
    return rows


def bindi_reference(folder, groups, source):
    """Cross-check the reference, compare single-variable B/C and count spatial pairs."""
    variants = groups[1]["ids"]
    reference, remake = baseline_reference(source, folder/"timing/profile.zip", variants,
        source_id="hua64", remade_id="hua_a", slot="A", title="花时", version="0.64", same_shots=20)

    def effect(item, expected):
        source = json.loads((ROOT/f"examples/{item['id']}.mcfx.json").read_bytes())
        source.pop("id")
        source.pop("label")
        rule = source["contacts"]["simulation"]["emitters"][0]["events"][2]
        if rule["score"].pop("smart") is not expected:
            raise ValueError("花时 B/C 联合预算开关与名称不符")
        return source

    if effect(variants[1], False) != effect(variants[2], True):
        raise ValueError("花时 B/C 除联合预算开关外的内容不一致")
    counts = {}
    for (group, _), study in zip(BINDI, groups):
        if not {199, 207, 211, 219}.issubset(study["shots"]):
            raise ValueError(f"{group} 缺少双花对照画面")
        for item in study["ids"]:
            rows = remake if item is variants[0] else scheduled_particles(folder/group, item)
            pairs = near_pairs(rows, len(item["packets"]))
            item["nearPairs"] = pairs
            counts[item["id"]] = sum(pairs[199:220])
    if counts["hua_a"] != 99:
        raise ValueError("花时原版第 199 至 219 刻应有 99 对近重合发射")
    reference["nearPairs"] = dict(start=199, end=219, exclusiveDistance="0.01", counts=counts)
    reference["pinkPixels"] = dict(
        method="r > 52, r > 1.35*g, r > b > 1.1*g; x[⌊.95(n-1)⌋] − x[⌊.05(n-1)⌋] + 1; n ≥ 20",
        rows=petal_spans(folder/"gallery", variants))
    (folder/"hua64.json").write_text(json.dumps(reference, indent=2, ensure_ascii=False))
    print("第 199 至 219 刻近重合发射对数", counts)


def lantern_reference(folder, groups):
    variants = groups[1]["ids"]
    reference, remake = baseline_reference(
        DIST/"studies/twins65/duel/profile.zip", folder/"depth/profile.zip", variants,
        source_id="bin65", remade_id="bin_a", slot="A", title="并蒂", version="0.65", same_shots=27)
    counts = {}
    for (group, _), study in zip(LANTERNS, groups, strict=True):
        if not {199,207,211,219}.issubset(study["shots"]):
            raise ValueError(f"{group} 缺少构图对照画面")
        for item in study["ids"]:
            rows = remake if item is variants[0] else scheduled_particles(folder/group, item)
            pairs = near_pairs(rows, len(item["packets"]))
            item["nearPairs"] = pairs
            counts[item["id"]] = sum(pairs[199:220])
            if item["peak_sites"] > reference["reference"]["costs"]["peak_sites"]:
                raise ValueError(f"{item['id']} 超过并蒂的逐刻预算")
    reference["nearPairs"] = dict(start=199,end=219,exclusiveDistance="0.01",counts=counts)
    reference["pinkPixels"] = petal_spans(folder/"gallery", variants)
    (folder/"bin65.json").write_text(json.dumps(reference,indent=2,ensure_ascii=False))


def stream_spans(gallery, groups):
    """Measure a fixed amber threshold on the unmodified PNGs, never the viewport."""
    from PIL import Image
    from struct import iter_unpack

    rows = []
    for study in groups[:2]:
        centers = {}
        for view in VIEWS:
            for tick in (199, 211, 216, 221):
                for item in study["ids"]:
                    name = item["id"]
                    path = gallery/"frames"/name/view/f"{tick:04}.png"
                    with Image.open(path) as image:
                        if image.size != (1280, 720):
                            raise ValueError(f"{name} 第 {tick} 刻原始实拍尺寸不符")
                        xs, ys = [], []
                        rgb = image.convert("RGB").tobytes()
                        for i, (r, g, b) in enumerate(iter_unpack("BBB", rgb)):
                            if r > 62 and 100*r > 107*g and 100*g > 35*r and 100*b < 82*g:
                                xs.append(i % image.width)
                                ys.append(i // image.width)
                    width = None
                    if len(xs) >= 20:
                        xs.sort()
                        m = len(xs) - 1
                        width = xs[95*m//100] - xs[5*m//100] + 1
                        if tick == 216 and item is study["ids"][0]:
                            centers[view] = [round(sum(xs)/len(xs)/1280, 6),
                                             round(sum(ys)/len(ys)/720, 6)]
                    item["views"][view].setdefault("amberWidth", {})[tick] = width
                    rows.append(dict(id=name, view=view, tick=tick, pixels=len(xs), width=width))
        study["lamps"] = dict(tick=216, key=0, centers=centers)
    return rows


def stream_reference(folder, groups):
    """Keep the old take visible. A new take has different random dust lifetimes."""
    archive = DIST/"studies/lantern66/lamps/profile.zip"
    gallery = folder/"gallery"
    comparison = groups[1]
    variants = comparison["ids"]
    reference, remake = baseline_reference(
        archive, folder/"lantern/profile.zip", variants,
        source_id="deng66", remade_id="deng_a", slot="A", title="流灯", version="0.66", same_shots=27)

    def source(name):
        doc = json.loads((ROOT/f"examples/{name}.mcfx.json").read_bytes())
        doc.pop("id")
        doc.pop("label")
        policy = doc["contacts"]["simulation"]["emitters"][0]["events"][2]["score"]["groups"][0]["guide"]
        return doc, policy.pop("avoid", "off")

    b, before = source("deng_b")
    c, after = source("deng_c")
    if before != "off" or after == "off" or b != c:
        raise ValueError("流灯 B 和 C 仅应切换群体避让")
    reference["avoidance"] = after
    motion = json.loads((ROOT/"examples/stream67.motion.json").read_bytes())
    if set(motion) != set(STREAM_TITLES):
        raise ValueError("灯群轨迹清单不完整")
    counts = {}
    for (group, _), study in zip(STREAMS, groups, strict=True):
        if study["shots"] != reference["shots"] or not {199, 211, 216, 221}.issubset(study["shots"]):
            raise ValueError(f"{group} 的 27 个采样刻与流灯留档不符")
        for item in study["ids"]:
            geometry = motion[item["id"]]
            raw = (ROOT/"examples"/(item["id"]+".mcfx.json")).read_bytes()
            if hashlib.sha256(raw).hexdigest() != geometry["sha256"]:
                raise ValueError("灯群轨迹与工程不匹配，请用 visual --guide 重新生成")
            item["geometry"] = geometry
            rows = remake if item is variants[0] else scheduled_particles(folder/group, item)
            pairs = near_pairs(rows, len(item["packets"]))
            item["nearPairs"] = pairs
            counts[item["id"]] = sum(pairs[199:220])
            if item["peak_sites"] > reference["reference"]["costs"]["peak_sites"]:
                raise ValueError(f"{item['id']} 超过流灯的逐刻预算")
    reference["nearPairs"] = dict(start=199, end=219, exclusiveDistance="0.01", counts=counts)
    reference["amberPixels"] = stream_spans(gallery, groups)
    paired_images(archive, comparison, reference, gallery)
    (folder/"deng66.json").write_text(json.dumps(reference, indent=2, ensure_ascii=False))


def paired_images(archive, comparison, reference, gallery):
    """Preserve both original PNG byte streams from the same camera and tick."""
    reference["pairedFrames"] = []
    comparison["reference"] = {}
    with ZipFile(archive) as old:
        for view in VIEWS:
            target = gallery/"reference"/view
            target.mkdir(parents=True, exist_ok=True)
            samples = json.loads(old.read(f"A/{view}/exact/raw.json"))["samples"]
            comparison["reference"][view] = [samples[t]["alive"] for t in reference["shots"]]
            for tick in reference["shots"]:
                name = f"{tick:04}.png"
                previous = old.read(f"A/{view}/exact/{name}")
                current = (gallery/"frames"/reference["remake"]["id"]/view/name).read_bytes()
                if previous[:8] != bytes.fromhex("89504e470d0a1a0a"):
                    raise ValueError(f"旧版留档 {view} 第 {tick} 刻缺少原图")
                (target/name).write_bytes(previous)
                reference["pairedFrames"].append(dict(
                    tick=tick, view=view, referenceSha256=hashlib.sha256(previous).hexdigest(),
                    remakeSha256=hashlib.sha256(current).hexdigest()))


def ink_pixels(gallery, study, ticks, anchor, *, region=None, background=None):
    """Measure captured pixels relative to a shared blank or the first frame."""
    from PIL import Image, ImageChops

    centers = {}
    for view in VIEWS:
        for item in study["ids"]:
            folder = gallery/"frames"/item["id"]/view
            def rgb(tick):
                with Image.open(folder/f"{tick:04}.png") as image:
                    if image.size != (1280, 720):
                        raise ValueError(f"{item['id']} 第 {tick} 刻实拍分辨率不符")
                    return image.convert("RGB")

            first = background[view] if background else rgb(study["shots"][0])
            values = {}
            for tick in ticks:
                r, g, b = ImageChops.difference(first, rgb(tick)).split()
                change = ImageChops.lighter(r, ImageChops.lighter(g, b))
                mask = change.point([0]*33 + [255]*223)
                if region and view == region["view"]:
                    count = mask.crop(region["rect"]).histogram()[255]
                    region["counts"].setdefault(item["id"], []).append(count)
                    item["views"][view].setdefault("moonPixels", {})[tick] = count
                # Read the high-contrast pixels only. No modified image is stored.
                xs, ys = [], []
                for m in re.finditer(b"\xff", mask.tobytes()):
                    y, x = divmod(m.start(), 1280)
                    xs.append(x)
                    ys.append(y)
                width = None
                if len(xs) >= 20:
                    xs.sort()
                    n = len(xs) - 1
                    width = xs[95*n//100] - xs[5*n//100] + 1
                    if tick == anchor and item is study["ids"][0]:
                        centers[view] = [round(sum(xs)/(1280*len(xs)), 6),
                                         round(sum(ys)/(720*len(ys)), 6)]
                values[tick] = dict(width=width, pixels=len(xs))
            item["views"][view]["difference"] = values
    study["focus"] = dict(tick=anchor, key=0, centers=centers)


def brush_cameras(current, original, ids):
    """Keep a fixed screen rectangle meaningful across separately recorded works."""
    with ZipFile(original) as old, ZipFile(current) as new:
        a, b = (json.loads(z.read("plan.json")) for z in (old, new))
        if any(a[k] != b[k] for k in ("shots", "version", "views", "lighting", "length", "aim")):
            raise ValueError(f"{ids[0]} 采样刻与 0.68 的拍摄设置不符")
        for pack in a["packs"]:
            if pack["id"] in ids:
                old_pack = pack_path(original.parent, pack["id"])
                if hashlib.sha256(old_pack.read_bytes()).hexdigest() != pack["sha256"]:
                    raise ValueError(f"{pack['id']} 留档数据包与 0.68 拍摄记录不符")
        for view in VIEWS:
            before = json.loads(old.read(f"A/{view}/exact/camera.json"))
            for key, name in zip("ABC", ids):
                for phase in ("exact", "live-1"):
                    after = json.loads(new.read(f"{key}/{view}/{phase}/camera.json"))
                    if any(before[k] != after[k] for k in ("x", "y", "z", "yaw", "pitch", "dimension")):
                        raise ValueError(f"{name} {view} 机位与 0.68 留档不符")


def brush_metrics(item, raw, report):
    """Report each layer separately. Commands can belong to multiple brushes."""
    name = item["id"]
    layers = (json.loads(raw).get("vision") or {}).get("brushes", [])
    stats = report.get("brushes", [])
    if len(stats) != len(layers):
        raise ValueError(f"{name} 笔刷统计与源图层数量不符")
    item["brushNames"] = [b.get("name") or f"局部层 {i+1}" for i, b in enumerate(layers)]
    for frame in report["frames"]:
        for state in ("before", "after"):
            for metric in ("local_risk", "continuity", "intensity"):
                values = frame[state].get(metric, [])
                if (len(values) != (len(report["views"]) if layers else 0)
                        or any(not 0 <= value <= 1 for value in values)):
                    raise ValueError(f"{name} 第 {frame['tick']} 刻 {metric} 机位统计无效")
    return stats


def ink_reference(folder, groups, *, brush=False):
    """Verify reference commands and keep predicted and observed counts separate."""
    if brush:
        archive = DIST/"studies/ink68/fish/profile.zip"
        studies, titles, model = BRUSH, BRUSH_TITLES, "brush69"
        source, remake_id, title, version = "koi68", "koi_a", "游鱼", "0.68"
        original = json.loads((ROOT/"examples/ink68.vision.json").read_bytes())
    else:
        archive = DIST/"studies/stream67/flow/profile.zip"
        studies, titles, model = INK, INK_TITLES, "ink68"
        source, remake_id, title, version = "flow67", "flow_a", "逐流", "0.67"
    gallery = folder/"gallery"
    comparison = groups[1]
    variants = comparison["ids"]
    reference, remake = baseline_reference(
        archive, folder/studies[1][0]/"profile.zip", variants, source_id=source, remade_id=remake_id,
        slot="A", title=title, version=version, same_shots=27)

    def effect(name):
        source = json.loads((ROOT/f"examples/{name}.mcfx.json").read_bytes())
        if source.pop("id") != name:
            raise ValueError(f"{name} 工程编号不一致")
        source.pop("label")
        return source

    if effect(source) != effect(remake_id):
        raise ValueError(f"{title}原版复刻与 {version} 真源不一致")
    if comparison["shots"] != reference["shots"]:
        raise ValueError(f"{title}的 27 个采样刻与 {version} 留档不符")
    results = json.loads((ROOT/f"examples/{model}.vision.json").read_bytes())
    if set(results) != set(titles):
        raise ValueError("缺少视觉寿命预测")
    reference["model"] = {}
    budget = reference["reference"]["costs"]
    reference["budget"] = {}
    fish = ((83, 152, 200, 243), 152)
    wake = ((199, 211, 216, 221), 216)
    practice = ((79, 119, 122, 155), 122)
    screens = [fish, fish, practice, wake] if brush else [fish, wake, practice]
    if brush:
        reference["brushes"] = {}
        reference["moon"] = dict(view="front", rect=[712, 207, 846, 340], base=1,
                                 threshold=32, ticks=list(wake[0]), counts={})
    for (key, ids), group, (ticks, anchor) in zip(studies, groups, screens, strict=True):
        if not set(ticks) <= set(group["shots"]):
            raise ValueError(f"{key} 缺少轮廓对照画面")
        if brush:
            old_group = {"stroke":"fish", "koi":"fish", "practice":"practice", "moon":"wake"}[key]
            brush_cameras(folder/key/"profile.zip", archive.parents[1]/old_group/"profile.zip", ids)
        for item in group["ids"]:
            name = item["id"]
            rows = remake if item is variants[0] else scheduled_particles(folder/key, item)
            item["nearPairs"] = near_pairs(rows, len(item["packets"]), origins=True)
            raw = (ROOT/f"examples/{name}.mcfx.json").read_bytes()
            if hashlib.sha256(raw).hexdigest() != results[name]["sha256"]:
                raise ValueError(f"{name} 工程与视觉寿命预测不一致")
            comparison_key = "vsKoi68" if brush else "vsFlow67"
            item[comparison_key] = dict(commands=item["particle_commands"] - budget["particle_commands"],
                                        peak=item["peak_sites"] - budget["peak_sites"])
            reference["budget"][name] = item[comparison_key]
            report = results[name]["report"]
            frames = report["frames"]
            duration = len(item["packets"]) - 80
            if (len(frames) < duration or any(f["tick"] != t for t, f in enumerate(frames))
                    or [f["after"]["commands"] for f in frames[:duration]] != item["packets"][:duration]
                    or any(f["after"]["commands"] for f in frames[duration:])
                    or report["after"]["commands"] != item["particle_commands"]):
                raise ValueError(f"{name} 视觉寿命模型与逐刻发射记录不一致")
            item["vision"] = report
            if brush:
                reference["brushes"][name] = brush_metrics(item, raw, report)
                if name in ("flow_a", "flow_c"):
                    # Compare the source and scheduled commands, not ZIP metadata.
                    if (original[name]["sha256"] != results[name]["sha256"]
                            or scheduled_particles(archive.parents[1]/"wake", item) != rows):
                        raise ValueError(f"{name} 对照的工程或逐刻指令与 0.68 留档不符")
            predicted = [f["after"]["live"] for f in frames]
            reference["model"][name] = dict(sha256=results[name]["sha256"], views={})
            for view, label in zip(VIEWS, ["正面", "侧面", "近景", "俯视"], strict=True):
                measured = item["views"][view]
                measured["modelIndex"] = next((i for i, v in enumerate(report["views"])
                                               if v["name"] == label), None)
                delta = [abs(a-b) for a, b in zip(measured["alive"], predicted)]
                metrics = dict(ticks=len(delta), meanAbsoluteError=round(sum(delta)/len(delta), 3),
                               maxAbsoluteError=round(max(delta), 3), peakTick=delta.index(max(delta)))
                measured["accuracy"] = metrics
                reference["model"][name]["views"][view] = metrics
        ink_pixels(gallery, group, ticks, anchor, region=reference.get("moon") if key == "moon" else None)
    paired_images(archive, comparison, reference, gallery)
    (folder/f"{source}.json").write_text(json.dumps(reference, indent=2, ensure_ascii=False))


def verify_static_binding(folder, variants):
    """Binding may reorder layers. Each tick must still emit identical particles."""
    source, bound = (scheduled_particles(folder, item) for item in variants[:2])
    if source != bound:
        raise ValueError("水珠滑落绑定前后的逐刻粒子指令不一致")
    print(f"水珠滑落原版与静态绑定版逐刻一致，共 {sum(source.values())} 条粒子指令")


def pack_path(folder, name):
    for path in [folder/"legacy",DIST]:
        file=path/f"{name}-1.21.8.zip"
        if file.exists():
            return file
    raise FileNotFoundError(name)


def brush_links(text):
    """All three guides are adjacent to index.html in the offline archive."""
    def link(match):
        label, href, suffix = match.groups()
        if href.startswith(("http:", "https:")):
            return match.group()
        name = href.rsplit("/", 1)[-1]
        target = {"BRUSH.md": "BRUSH69-TOOLS.md", "BRUSH-ENGINE.md": "BRUSH-ENGINE.md",
                  "BRUSH69.md": "BRUSH69.md", "playback-0690.json": "measurements/gaps.json",
                  "brush69.vision.json": "measurements/brush69.vision.json",
                  "VISION.md": "VISION.md", "effect-v1.schema.json": "schema/effect-v1.schema.json",
                  "brush.rs": "tests/brush.rs",
                  "calibration.rs": "examples/calibration.rs", "preview-1.21.8.json": "data/preview-1.21.8.json"}
        if name in target:
            href = target[name]
        elif href.startswith("../dist/studies/brush69/"):
            path = href.removeprefix("../dist/studies/brush69/")
            href = path[8:] if path.startswith("gallery/") else "measurements/" + path
        elif name.endswith(".mcfx.json") and name.removesuffix(".mcfx.json") in BRUSH_TITLES:
            href = "sources/" + name
        elif href.startswith("../../particle-engine/") or href == "mod":
            return f"「{label}」"
        elif name.endswith(".md") and name not in ("BRUSH69-TOOLS.md", "RECOVERY.md", "OBSERVER.md"):
            return f"「{label}」"
        return f"[{label}]({href}{suffix or ''})"

    return re.sub(r"\[([^\]]+)\]\(([^#)]+)(#[^)]*)?\)", link, text)


def pen_layers(raw, length, duration):
    """Read the design clock, without inferring emitted particles from a brush count."""
    result = dict(sha256=hashlib.sha256(raw).hexdigest(), layers=[],
                  writing=[0]*length, active=[0]*length, scheduled=[0]*length)
    for layer in json.loads(raw)["emitters"]:
        source = layer["source"]
        if source.get("kind") != "ink_stroke" or source["type"] != "generator":
            continue
        pen, schedule = source["settings"], layer["schedule"]
        if schedule["type"] == "once":
            first = schedule["at_tick"]
            stop, step = first+1, 1
        else:
            first, stop, step = (schedule[k] for k in ("start_tick", "end_tick", "interval_ticks"))
        write = pen.get("write", {})
        start, span = write.get("start", 0), write.get("duration", 0)
        hold, fade = write.get("hold", 0), write.get("fade", 0)
        ease = write.get("ease", 0.8)
        # Same absolute clock and half-open intervals as Write::alpha and Schedule::hits.
        end = start + span
        expiry = end + hold + fade if hold or fade else duration
        lo, hi = max(start, first), min(expiry, stop, duration)
        progress = [-1]*length
        for t in range(lo, hi):
            x = (t-start)/span if t < end else 1.
            progress[t] = round(1000*(x + ease*(x*x*(3-2*x)-x)))
            result["writing"][t] += int(t < end)
            result["active"][t] += 1
            result["scheduled"][t] += int((t-first) % step == 0)
        result["layers"].append(dict(
            id=layer["id"], label=layer.get("label") or layer["id"],
            style=pen.get("style", {}).get("name", ""), points=len(pen["points"]),
            count=pen.get("count", 32), protected=len(pen.get("protect", [])),
            direction=write.get("direction", "forward"), tip=write.get("tip", 0),
            first=first, stop=stop, interval=step, start=start, end=end, fade=fade,
            expire=expiry, progressPermille=progress))
    return result


def pen_camera(current, reference, label):
    if any(current[k] != reference[k] for k in ("x", "y", "z", "yaw", "pitch", "dimension")):
        raise ValueError(f"{label} 与基准机位不一致")


def pen_reference(folder, groups, *, cloud=False):
    """Bind source, pack, camera and packet trace before comparing the physical images."""
    gallery = folder/"gallery"
    comparison = groups[1]
    background = None
    if cloud:
        import temporal_pixels
        series, title, version = CLOUD, "幽兰", "0.70"
        baseline, remake_id, comparison_key = "lan70", "lan_a", "orchid"
        archive = DIST/"studies/pen70/orchid/profile.zip"
        shots = [((90, 151, 212, 273), 212), (temporal_pixels.ORCHID, 212),
                 ((55, 102, 119, 155), 102), (temporal_pixels.RUSH, 152)]
    else:
        series, title, version = PEN, "点睛", "0.69"
        baseline, remake_id, comparison_key = "dian69", "dian_a", "carp"
        archive = DIST/"studies/brush69/stroke/profile.zip"
        shots = [((90, 151, 212, 273), 212), ((83, 90, 152, 243), 152), ((55, 102, 119, 155), 102)]
    reference, remake = baseline_reference(
        archive, folder/comparison_key/"profile.zip", comparison["ids"], source_id=baseline,
        remade_id=remake_id, slot="A", title=title, version=version, same_shots=27)

    def source_body(name):
        src = json.loads((ROOT/f"examples/{name}.mcfx.json").read_bytes())
        if src.pop("id") != name:
            raise ValueError(f"{name} 工程编号与文件名不符")
        src.pop("label")
        return src

    if source_body(remake_id) != source_body(baseline) or reference["shots"] != comparison["shots"]:
        raise ValueError(f"{title} A 与 {version} 原版的工程或 27 个采样刻不符")
    reference.update(strokes={}, budget={})
    if cloud:
        rush_archive = DIST/"studies/pen70/carp/profile.zip"
        rush, rush_rows = baseline_reference(
            rush_archive, folder/"rush/profile.zip", groups[3]["ids"], source_id="dian_c",
            remade_id="dian_c", slot="C", title="点睛 · 动态书写", version="0.70", same_shots=27)
        for home, name in ((archive.parent, baseline), (rush_archive.parent, "dian_c")):
            with ZipFile(pack_path(home, name)) as old:
                expected = json.loads(old.read("mcfx-manifest.json"))["input_sha256"]
            if hashlib.sha256((ROOT/f"examples/{name}.mcfx.json").read_bytes()).hexdigest() != expected:
                raise ValueError(f"{name} 当前工程与旧版采集包的输入摘要不符")
        reference["rush"] = rush
        background, blanks = temporal_pixels.blank_frames(gallery, groups[3]["ids"][0])
        raw_centers = temporal_pixels.load_centers(folder)
        centers = json.loads(raw_centers)
        reference["continuity"] = temporal_pixels.method(blanks, raw_centers)
    for (key, names), study, (ticks, anchor) in zip(series, groups, shots, strict=True):
        budget = study["ids"][0] if cloud else reference["reference"]["costs"]
        commands = {}
        if study["shots"][0] != 1 or not set(ticks) <= set(study["shots"]):
            raise ValueError(f"{key} 缺少笔触对照画面")
        with ZipFile(folder/key/"profile.zip") as captured:
            for slot, name in zip("ABC", names):
                for view in VIEWS:
                    for phase in ("exact", "live-1"):
                        path = f"{slot}/{view}/{phase}/camera.json"
                        pen_camera(json.loads(captured.read(path)), reference["cameras"][view], f"{key}/{path}")
        for item in study["ids"]:
            name = item["id"]
            raw = (ROOT/f"examples/{name}.mcfx.json").read_bytes()
            doc = json.loads(raw)
            with ZipFile(pack_path(folder/key, name)) as pack:
                manifest = json.loads(pack.read("mcfx-manifest.json"))
            duration = len(item["packets"]) - 80
            if (manifest["input_sha256"] != hashlib.sha256(raw).hexdigest()
                    or manifest["id"] != name or doc["id"] != name
                    or doc["timeline"]["duration_ticks"] != duration):
                raise ValueError(f"{name} 工程与实测数据包的摘要、编号或时长不一致")
            if cloud and name == "dian_c":
                rows = rush_rows
            else:
                rows = remake if name == remake_id else scheduled_particles(folder/key, item)
            commands[name] = rows
            item["nearPairs"] = near_pairs(rows, duration + 80, origins=True)
            pen = pen_layers(raw, duration + 80, duration)
            if not pen["layers"] and name != "dian_a":
                raise ValueError(f"{name} 未检测到笔触造型")
            if cloud:
                settings = [e["source"]["settings"] for e in doc["emitters"]
                            if e["source"].get("kind") == "ink_stroke"]
                for source, layer in zip(settings, pen["layers"], strict=True):
                    layer["temporal"] = source.get("temporal", {"mode": "fixed"})
            item["pen"] = pen
            reference["strokes"][name] = dict(
                sha256=pen["sha256"], layers=len(pen["layers"]),
                points=sum(p["points"] for p in pen["layers"]),
                peakWriting=max(pen["writing"]), peakActive=max(pen["active"]),
                peakScheduled=max(pen["scheduled"]), commands=sum(rows.values()),
                peak=max(item["packets"]), nearPairs=sum(item["nearPairs"]))
            reference["budget"][name] = dict(commands=item["particle_commands"]-budget["particle_commands"],
                                             peak=item["peak_sites"]-budget["peak_sites"])
        ink_pixels(gallery, study, ticks, anchor, background=background)
        if cloud and key in ("orchid", "rush"):
            original = source_body(names[0])
            for item in study["ids"][1:]:
                variant = source_body(item["id"])
                for layer in variant["emitters"]:
                    if layer["source"].get("kind") == "ink_stroke":
                        layer["source"]["settings"].pop("temporal", None)
                if variant != original or item["packets"] != study["ids"][0]["packets"]:
                    raise ValueError(f"{key} 比较组改变了笔触以外的设置或逐刻包数")
            stats = temporal_pixels.measure(gallery, study, ticks, reference["cameras"], background,
                                            commands, centers[names[0]])
            reference["continuity"][key] = stats
    paired_images(archive, comparison, reference, gallery)
    (folder/f"{baseline}.json").write_text(json.dumps(reference, indent=2, ensure_ascii=False), encoding="utf-8")


def pen_links(text, *, cloud=False):
    """Keep Markdown links resolvable after extracting the portable study."""
    kind, tool, chapter, baseline, version, titles = (
        ("cloud71", "TEMPORAL", "TEMPORAL-ENGINE", "lan70", "0710", CLOUD_TITLES) if cloud else
        ("pen70", "PEN", "STROKE-ENGINE", "dian69", "0700", PEN_TITLES))
    resources = (f"{kind.upper()}-TOOLS.md", f"{kind.upper()}.md", f"{chapter}.md", "RECOVERY.md",
                 "OBSERVER.md", f"images/{kind}.png", "schema/effect-v1.schema.json", f"{kind}.mp4",
                 "index.html", f"measurements/{baseline}.json", "measurements/gaps.json", "measurements/art.json",
                 "measurements/film.json", "measurements/diagnosis.json", "measurements/diagnosis.csv")
    targets = {p.rsplit("/", 1)[-1]:p for p in resources}
    targets.update({f"{tool}.md":f"{kind.upper()}-TOOLS.md", f"playback-{version}.json":"measurements/gaps.json"})
    targets.update({f"{name}.mcfx.json":f"sources/{name}.mcfx.json" for name in titles})
    if cloud:
        targets["centerlines.json"] = "measurements/centerlines.json"

    def link(match):
        image, label, path, anchor = match.groups()
        if path.startswith(("https:", "http:")):
            return match.group()
        target = targets.get(path.rsplit("/", 1)[-1])
        if target is None:
            return f"「{label}」"
        return f"{image}[{label}]({target}{anchor or ''})"

    return re.sub(r"(!?)\[([^\]]+)\]\(([^#)]+)(#[^)]*)?\)", link, text)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('profiles',type=Path,nargs='*')
    parser.add_argument('--archive',action='store_true')
    parser.add_argument('--pose',action='store_true')
    parser.add_argument('--retarget',action='store_true')
    parser.add_argument('--contact', action='store_true')
    parser.add_argument('--eaves', action='store_true')
    parser.add_argument('--twins65', action='store_true')
    parser.add_argument('--lantern66', action='store_true')
    parser.add_argument('--stream67', action='store_true')
    parser.add_argument('--ink68', action='store_true')
    parser.add_argument('--brush69', action='store_true', help='点睛、游鱼、练习与护月四组实测')
    parser.add_argument('--pen70', action='store_true', help='幽兰、点睛与笔触练习三组实测')
    parser.add_argument('--cloud71', action='store_true', help='行云、幽兰、时域采样练习与快速运动回归')
    parser.add_argument('--hua64', type=Path, help='指定 0.64 主作品组的 profile.zip，逐刻核对花时')
    parser.add_argument('--blossom', action='store_true')
    parser.add_argument('--slian', type=Path, help='指定 0.63 主作品组的 profile.zip，逐刻核对生莲')
    parser.add_argument('--lotus', action='store_true')
    parser.add_argument('--yiqing', type=Path, help='指定 0.62 主作品组的 profile.zip，逐刻核对一倾')
    parser.add_argument('--bamboo', action='store_true')
    parser.add_argument('--slip61', type=Path, help='为 --bamboo 指定 0.61 练习组的 profile.zip，逐刻核对水珠滑落')
    parser.add_argument('--mirror', action='store_true')
    parser.add_argument('--wind',action='store_true')
    parser.add_argument('--fall',action='store_true')
    parser.add_argument('--feather',action='store_true')
    parser.add_argument('--plume',action='store_true')
    args=parser.parse_args()
    if args.hua64 and not args.twins65:
        parser.error('--hua64 需配合 --twins65')
    if args.slian and not args.blossom:
        parser.error('--slian 需配合 --blossom')
    if args.yiqing and not args.lotus:
        parser.error('--yiqing 需配合 --lotus')
    if args.slip61 and not args.bamboo:
        parser.error('--slip61 需配合 --bamboo')
    version,kind,durations,passes=("0.53.0","pose",[240,260],8) if args.pose else ("0.52.0","choreo",[260,184],9)
    GROUPS,TITLES=(POSE,POSE_TITLES) if args.pose else (CHOREO,OLD_TITLES)
    if args.retarget:
        version,kind,durations,passes="0.54.0","retarget",[240,260],8
        GROUPS,TITLES=RETARGET,RETARGET_TITLES
    if args.plume:
        version,kind,durations,passes="0.55.0","plume",[240,260],8
        GROUPS,TITLES=PLUME,PLUME_TITLES
    if args.feather:
        version,kind,durations,passes="0.56.0","feather",[240,260],8
        GROUPS,TITLES=FEATHER,FEATHER_TITLES
    if args.wind:
        version,kind,durations,passes="0.58.0","wind",[240,260,184],8
        GROUPS,TITLES=WIND,WIND_TITLES
    if args.fall:
        version,kind,durations,passes="0.57.0","fall",[240,260,184],8
        GROUPS,TITLES=FALL,FALL_TITLES
    if args.mirror:
        version,kind,durations,passes="0.59.0","mirror",[240,260,184],8
        GROUPS,TITLES=MIRROR,MIRROR_TITLES
    if args.contact:
        version, kind, durations, passes = "0.60.0", "contact", [240, 240, 184], 8
        GROUPS, TITLES = CONTACT, CONTACT_TITLES
    if args.eaves:
        version, kind, durations, passes = "0.61.0", "eaves", [240, 184, 184], 8
        GROUPS, TITLES = EAVES, EAVES_TITLES
    if args.bamboo:
        version, kind, durations, passes = "0.62.0", "bamboo", [240, 184, 184], 8
        GROUPS, TITLES = BAMBOO, BAMBOO_TITLES
    if args.lotus:
        version, kind, durations, passes = "0.63.0", "lotus", [240, 240, 184], 8
        GROUPS, TITLES = LOTUS, LOTUS_TITLES
    if args.blossom:
        version, kind, durations, passes = "0.64.0", "blossom", [240, 240, 184], 8
        GROUPS, TITLES = BLOSSOM, BLOSSOM_TITLES
    if args.twins65:
        version, kind, durations, passes = "0.65.0", "twins65", [240, 240, 240], 8
        GROUPS, TITLES = BINDI, BINDI_TITLES
    if args.lantern66:
        version, kind, durations, passes = "0.66.0", "lantern66", [240,240,240], 8
        GROUPS, TITLES = LANTERNS, LANTERN_TITLES
    if args.stream67:
        version, kind, durations, passes = "0.67.0", "stream67", [240, 240, 240], 8
        GROUPS, TITLES = STREAMS, STREAM_TITLES
    if args.ink68:
        version, kind, durations, passes = "0.68.0", "ink68", [300, 240, 240], 10
        GROUPS, TITLES = INK, INK_TITLES
    if args.brush69:
        if any(value is True for key, value in vars(args).items() if key not in {"brush69", "archive"}):
            parser.error("--brush69 请单独选择一套实测系列")
        version, kind, durations, passes = "0.69.0", "brush69", [300, 300, 240, 240], 10
        GROUPS, TITLES = BRUSH, BRUSH_TITLES
    if args.pen70:
        if any(value is True for key, value in vars(args).items() if key not in {"pen70", "archive"}):
            parser.error("--pen70 请单独选择一套实测系列")
        version, kind, durations, passes = "0.70.0", "pen70", [320, 300, 240], 10
        GROUPS, TITLES = PEN, PEN_TITLES
    if args.cloud71:
        if any(value is True for key, value in vars(args).items() if key not in {"cloud71", "archive"}):
            parser.error("--cloud71 请单独选择一套实测系列")
        version, kind, durations, passes = "0.71.0", "cloud71", [320, 320, 240, 300], 10
        GROUPS, TITLES = CLOUD, CLOUD_TITLES
    pen_study = args.pen70 or args.cloud71
    main_study = kind in TIMED_STUDIES
    probe_study = main_study or kind == "lotus"
    contact_study = probe_study or kind in {"contact", "eaves", "bamboo"}
    timeline_study = probe_study or kind in {"eaves", "bamboo"}
    HERE=DIST/"studies"/kind
    GALLERY=HERE/"gallery"
    if len(args.profiles) not in (0,len(GROUPS)):
        parser.error(f"请按顺序提供 {len(GROUPS)} 个系列的实测目录")
    archives,groups=[],[]
    for i,(name,ids) in enumerate(GROUPS):
        home=HERE/name
        home.mkdir(exist_ok=True,parents=True)
        if args.profiles:
            files = ["profile.zip", "plan.json", "summary.json"]
            if contact_study and (args.profiles[i] / "checkpoint.json").exists():
                files.append("checkpoint.json")
            for file in files:
                src=args.profiles[i]/file
                if (home/file).exists():
                    if not (home/file).samefile(src) and (home/file).read_bytes()!=src.read_bytes():
                        raise ValueError("请保留首测，使用复测脚本")
                else:
                    shutil.copyfile(src,home/file)
        archives.append(home/"profile.zip")
        # The last lamp spark can survive 72 ticks at a grain multiplier of 1.8.
        tail = 80 if contact_study or (args.mirror and name == "practice") else 40
        groups.append(corpus(name, ids, archives[-1], home=HERE, titles=TITLES,
                             duration=durations[i], tail=tail))
        if contact_study:
            contact_samples(archives[-1], groups[-1], timeline=timeline_study, probe=kind if probe_study else False)
            if probe_study and ((home / "pass-one.json").is_file() or (home / "part.json").is_file()):
                lotus_resume(home, archives[-1])
            elif (home / "pass-one.json").is_file() or (home / "interrupted.json").is_file():
                contact_resume(home, archives[-1])
    if args.bamboo:
        verify_static_binding(HERE / "ramp", groups[1]["ids"])
    if args.lotus:
        petal_focus(GALLERY, groups[0], 0, 145)
        petal_focus(GALLERY, groups[1], 2, 149)
        source = args.yiqing or DIST/"studies/bamboo/reed/profile.zip"
        reference = yiqing_reference(source, HERE/"drop/profile.zip", groups[1]["ids"])
        (HERE/"yiqing.json").write_text(json.dumps(reference, indent=2, ensure_ascii=False))
    if args.blossom:
        petal_focus(GALLERY, groups[0], 0, 151)
        petal_focus(GALLERY, groups[1], 2, 151)
        source = args.slian or DIST/"studies/lotus/bloom/profile.zip"
        variants = groups[1]["ids"]
        verify_smart_variant(variants)
        reference, _ = baseline_reference(source, HERE/"petals/profile.zip", variants, source_id="slian",
            remade_id="lot_a", slot="A", title="生莲", version="0.63", same_shots=8)
        for variant in variants[1:]:
            scheduled_particles(HERE/"petals", variant)
        (HERE/"slian.json").write_text(json.dumps(reference, indent=2, ensure_ascii=False))
    if args.stream67:
        stream_reference(HERE, groups)
    if args.ink68 or args.brush69:
        ink_reference(HERE, groups, brush=args.brush69)
    if pen_study:
        pen_reference(HERE, groups, cloud=args.cloud71)
    if args.lantern66:
        petal_focus(GALLERY, groups[1], 0, 211)
        if set(groups[1].get("petals",{}).get("centers",{})) != set(VIEWS):
            raise ValueError("并蒂原版缺少四机位双花焦点")
        lantern_reference(HERE, groups)
    if args.twins65:
        # Use one fixed crop for all eight works. Centering each pair separately
        # would obscure the deliberately different spatial placements.
        petal_focus(GALLERY, groups[1], 0, 211)
        centers = groups[1].get("petals", {}).get("centers", {})
        if set(centers) != set(VIEWS):
            raise ValueError("花时原版缺少四机位双花焦点")
        for study in groups:
            study["petals"] = dict(tick=211, reference="hua_a", centers=centers)
        bindi_reference(HERE, groups, args.hua64 or DIST/"studies/blossom/time/profile.zip")
    if args.slip61:
        slip_reference(args.slip61, HERE / "ramp" / "profile.zip")
    timing_report.report(HERE,archives)
    rows=json.loads((HERE/'diagnosis.json').read_bytes())
    for g in groups:
        for p in g['ids']:
            for view,item in p['views'].items():
                row,=[r for r in rows if r["id"]==p["id"] and r["view"]==view]
                item.update(gap=row["longest"]["elapsedMs"],stalls=len(row["stalls"]),
                            server=row["maxTickMs"],frame=row["maxFrame"],low=row["clientFrames"]["low"])
                if probe_study:
                    item["probe"] = row["serverProbe"]
                if main_study:
                    item["deployment"] = row["deployment"]
            print(p["id"],p["peak_sites"],p["particle_commands"],max(x["live-1"] for x in p["views"].values()))
    (HERE/"art.json").write_text(json.dumps(groups,ensure_ascii=False,indent=2))
    for group,_ in GROUPS:
        stages = ["recheck", "quiet", "client"]
        if args.lotus:
            stages.append("pressure")
        for stage in stages:
            extra=HERE/group/(stage+".zip")
            if not extra.exists():
                continue
            with ZipFile(extra) as z,ZipFile(HERE/group/"profile.zip") as first:
                a=json.loads(z.read("plan.json"))
                b=json.loads(first.read("plan.json"))
                if a["packs"]!=b["packs"] or a["runs"]!=2:
                    raise ValueError("复测与首测数据包不同")
                if timeline_study:
                    # Only camera selection and repeat count may differ. Preserve
                    # the original lighting, timeline and shot list for comparison.
                    if (not a["views"] or not set(a["views"]) <= set(b["views"])
                            or len(set(a["views"])) != len(a["views"])
                            or a != dict(b, views=a["views"], runs=2)):
                        raise ValueError("复测机位或采集设置与首测不一致")
                for view in a["views"]:
                    for key in "ABC"[:len(a["packs"])]:
                        file=f"{key}/{view}/exact/raw.json"
                        if z.read(file)!=first.read(file):
                            raise ValueError("精确基准改变")
                        if args.bamboo or probe_study:
                            expected = emission_track(first, f"{key}/{view}/exact")
                            for repeat in (1, 2):
                                run = f"{key}/{view}/live-{repeat}"
                                if pen_study:
                                    pen_camera(json.loads(z.read(f"{run}/camera.json")),
                                               json.loads(first.read(f"{key}/{view}/exact/camera.json")),
                                               f"{group}/{run}")
                                if emission_track(z, run, probe=kind if probe_study else False) != expected:
                                    raise ValueError(f"{group}/{run} 与首测的逐刻发射不同")
            archives.append(extra)
            timing_report.report(HERE/group/stage,[extra])
            if stage == "pressure":
                archives.extend(HERE/group/stage/f for f in ("diagnosis.json","diagnosis.csv"))
            else:
                rows.extend(json.loads((HERE/group/stage/"diagnosis.json").read_bytes()))
    if probe_study:
        if any(r["serverProbe"]["dropped"] for r in rows):
            raise ValueError("服务端计时记录有丢弃")
        archives.append(HERE/{"cloud71": "lan70.json", "pen70": "dian69.json", "brush69": "koi68.json", "ink68": "flow67.json", "stream67": "deng66.json", "lantern66": "bin65.json", "twins65": "hua64.json", "blossom": "slian.json", "lotus": "yiqing.json"}[kind])
        for label, _ in GROUPS:
            extra = HERE/label/"pressure/conditions.json"
            if extra.is_file() and (HERE/label/"pressure.zip").is_file():
                archives.append(extra)
    counts=Counter((r['id'],phase) for r in rows for phase in {s['phase'] for s in r['stalls']})
    repeated=[dict(id=k[0],phase=k[1],runs=v) for k,v in counts.items() if v>=2]
    if args.ink68 or args.brush69 or pen_study:
        repeated.sort(key=lambda issue: (issue["id"], issue["phase"]))
    (HERE/'gaps.json').write_text(json.dumps(dict(blocked=bool(repeated),repeated=repeated,runs=rows),ensure_ascii=False,indent=2))
    notes=[]
    for r in rows:
        if r["stalls"] or r["maxFrame"]>50 or r["test"]!="profile" or (pen_study and r["clientFrames"]["over"][0]):
            if kind != "choreo":
                notes.append(dict(id=r["id"],view=r["view"],test=r["test"],trial=r["trial"],
                                  gap=r["longest"]["elapsedMs"],frame=r["maxFrame"],
                                  stalls=[f"第 {h['tick']} 刻 · {h['stage']}" for h in r["stalls"]]))
                if probe_study:
                    notes[-1].update(probe=r["serverProbe"],
                        evidence=[message for h in r["stalls"] for message in h["evidence"]])
                if args.twins65 or args.lantern66 or args.stream67 or args.ink68 or args.brush69 or pen_study:
                    notes[-1]["frames"] = [
                        dict(tick=f["tick"], ms=f["ms"], stage=f["stage"])
                        for f in r["clientFrames"]["incidents"]
                    ]
                continue
            notes.append(f"{TITLES[r['id']]} · {r['view']} · {r['test']} #{r['trial']}　最长标记间隔 {r['longest']['elapsedMs']} ms　最长帧 {r['maxFrame']} ms")
    template_name = "twins65" if args.lantern66 else kind
    template = Path(__file__).with_name(template_name + "_gallery.html").read_text()
    if args.lantern66:
        template = (template.replace("水镜 · 并蒂", "水镜 · 流灯").replace("twins65.mp4", "lantern66.mp4")
                    .replace("OBSERVER　　0.65","OBSERVER　　0.66").replace("/*LANTERNS*/false","true"))
    if args.bamboo or probe_study:
        trials = []
        for test, title in (("profile", "首测"), ("recheck", "正逆序复测"),
                            ("quiet", "追加复测"), ("client", "客户端复核")):
            runs = [r for r in rows if r["test"] == test]
            if runs:
                trials.append(dict(title=title, runs=len(runs),
                                   gaps=sum(len(r["stalls"]) for r in runs),
                                   frames=sum(r["clientFrames"]["over"][0] for r in runs)))
        warnings = []
        for issue in repeated:
            first = next(r for r in rows if r["id"] == issue["id"]
                         and any(s["phase"] == issue["phase"] for s in r["stalls"]))
            warnings.append(dict(issue, view=first["view"]))
        history = dict(warnings=warnings, trials=trials)
        template = template.replace("/*HISTORY*/{}", json.dumps(history, ensure_ascii=False))
    if args.mirror:
        # Keep the complete first take, which ended before the last large
        # particles had expired. Never splice independent Observer sessions.
        short = HERE / "practice/tail40/profile.zip"
        with ZipFile(short) as original, ZipFile(HERE / "practice/profile.zip") as longer:
            first = json.loads(original.read("plan.json"))
            second = json.loads(longer.read("plan.json"))
            if (first["length"] != 224 or second["length"] != 264 or
                    any(first[k] != second[k] for k in ("views", "packs", "lighting", "aim", "version", "runs"))):
                raise ValueError("练习尾段对照的机位、时长或版本不符")
            for angle in first["views"]:
                for key in "ABC":
                    for phase in ("exact", "live-1"):
                        path = f"{key}/{angle}/{phase}/raw.json"
                        a = json.loads(original.read(path))
                        b = json.loads(longer.read(path))
                        def trace(run):
                            return [(t["tick"], t["packets"], t["requested"]) for t in run["fences"]]
                        if (a["plan"]["id"] == b["plan"]["id"] or len(a["fences"]) != 224 or
                                trace(a) != trace(b)[:224] or any(t["packets"] or t["requested"] for t in b["fences"][184:])):
                            raise ValueError(f"练习尾段证据不一致 {path}")
        archives.append(short)
        archives.extend((HERE / "dragons/interrupted").glob("*/raw.json"))
        pixels=HERE/"dragons/pixels.json"
        if args.archive or pixels.exists():
            import mirror_pixels
            with ZipFile(HERE/"dragons/profile.zip") as base:
                first=json.loads(base.read("plan.json"))
            mirror_pixels.verify_packs(first)
            actual=mirror_pixels.audit(first)
            if actual != json.loads(pixels.read_bytes()):
                raise ValueError("侧面实拍像素统计已变化，请重新运行 mirror_pixels.py")
            template=template.replace("/*PIXELS*/[]",json.dumps(actual["summary"]))
            archives.extend([pixels,HERE/"dragons/side-2.zip",HERE/"dragons/side-3.zip"])
    def embedded(value):
        return json.dumps(value, ensure_ascii=False, allow_nan=False).replace("<", r"\u003c")

    (GALLERY/"index.html").write_text(template.replace('/*ART*/[]', embedded(groups))
                                    .replace('/*REPEATS*/[]', embedded(notes)))
    if not (HERE/"film.json").exists():
        if args.archive:
            raise ValueError(f"{kind} 缺少 film.json，完成实机短片后再归档")
        return
    film=json.loads((HERE/"film.json").read_text())
    if film["sha256"]!=groups[0]["ids"][0]["sha"] or len(film["ticks"])!=32*passes or len(film["passes"])!=passes:
        raise ValueError("录制版本或时长不同")
    if contact_study:
        camera = "detail" if probe_study else "front"
        with ZipFile(archives[0]) as first:
            live = json.loads(first.read(f"A/{camera}/live-1/raw.json"))
            if pen_study:
                baseline = json.loads(first.read(f"A/{camera}/exact/camera.json"))
                for i, run in enumerate(film["passes"]):
                    pen_camera(run["camera"], baseline, f"{groups[0]['ids'][0]['title']}短片第 {i+1} 段")
        expected = [[f["packets"], f["requested"]] for f in live["fences"][:32 * passes]]
        if (film["view"], film["aim"], film["fps"], film["ticks"]) != (camera, 3.15, 20, expected):
            raise ValueError(f"{TITLES[GROUPS[0][1][0]]}短片与实时首测的拍摄设置或逐刻发射数不一致")
        if main_study:
            if hashlib.sha256((HERE/(kind+".mp4")).read_bytes()).hexdigest() != film["mp4Sha256"]:
                raise ValueError("实机短片的摘要与实录不一致")
            digest = hashlib.sha256(json.dumps(expected).encode()).hexdigest()
            for i, capture in enumerate(film["passes"]):
                if (capture["plan"]["shots"] != list(range(32*i, 32*(i+1)))
                        or capture["markers"] != len(expected) or capture["traceSha256"] != digest
                        or capture["deployment"]["sourceSha256"] != film["sha256"]
                        or capture["deployment"]["reloaded"] != (i == 0)
                        or min(capture["maxTickMs"], capture["maxCpuMs"], capture["maxParticleMs"]) <= 0):
                    raise ValueError(f"实机短片第 {i+1} 段的连续画面、主线程凭证或发射轨迹不符")
        for name, _ in GROUPS:
            records = ["checkpoint", "pass-one", "interrupted", "pause", "resumed", "verified"]
            if probe_study:
                records.extend(["part", "rollback", "prior"])
            for record in records:
                evidence = HERE / name / f"{record}.json"
                if evidence.is_file():
                    archives.append(evidence)
    shutil.copyfile(HERE/(kind+".mp4"),GALLERY/(kind+".mp4"))
    if args.archive:
        with ZipFile(DIST/f'MCFX-Observer-{version}-{kind}.zip','w',ZIP_DEFLATED,compresslevel=2) as out:
            if args.cloud71:
                import temporal_pixels
                out.writestr("measurements/centerlines.json", temporal_pixels.load_centers(HERE))
            for path in GALLERY.rglob('*'):
                if path.is_file():
                    if (args.brush69 or pen_study) and path == GALLERY/"index.html":
                        html = path.read_text(encoding="utf-8")
                        for report in ("gaps.json", "lan70.json" if args.cloud71 else "dian69.json" if args.pen70 else "koi68.json"):
                            html = html.replace(f'href="../{report}"', f'href="measurements/{report}"')
                        out.writestr("index.html", html)
                    else:
                        out.write(path,path.relative_to(GALLERY))
            for path in [*archives,*[HERE/name for name in ["art.json","gaps.json","diagnosis.csv","diagnosis.json","film.json"]]]:
                out.write(path,"measurements/"+str(path.relative_to(HERE)))
            for path in ([] if kind != "choreo" else (DIST/"studies/frames").rglob("*")):
                if path.is_file():
                    out.write(path,path.relative_to(DIST/"studies"))
            for name in TITLES:
                path=pack_path(HERE/next(g for g,ids in GROUPS if name in ids),name)
                out.write(path,"packs/"+path.name)
                out.write(ROOT/f"examples/{name}.mcfx.json",f"sources/{name}.mcfx.json")
            for path in [f"examples/{kind.upper()}.md"] + (["docs/FRAMES.md"] if kind == "choreo" else []):
                guide=(ROOT/path).read_text(encoding="utf-8")
                guide=guide.replace(f"../dist/studies/{kind}/gallery/","")
                guide=guide.replace("../dist/studies/frames/","frames/")
                guide=guide.replace("../../servers/observer/README.md","OBSERVER.md")
                if contact_study:
                    tool = {"contact": "CONTACT", "eaves": "INDEPENDENT", "bamboo": "SURFACE", "lotus": "EVENT-PATTERN", "blossom": "EVENT-ANIMATION", "twins65": "EVENT-GROUPS", "lantern66":"SPATIAL", "stream67":"GUIDANCE", "ink68":"VISION", "brush69":"BRUSH", "pen70":"PEN", "cloud71":"TEMPORAL"}[kind]
                    handbook = f"{kind.upper()}-TOOLS.md"
                    guide = guide.replace(f"../docs/{tool}.md", handbook)
                    manual = (ROOT / f"docs/{tool}.md").read_text(encoding="utf-8")
                    manual = manual.replace(f"../examples/{kind.upper()}.md", f"{kind.upper()}.md")
                    if timeline_study:
                        # The portable gallery only ships this study's assets.
                        manual = re.sub(r"\[([^\]]+)\]\((?:CONTACT|INDEPENDENT)\.md\)", r"「\1」", manual)
                        if probe_study:
                            guide = re.sub(r"\[([^\]]+)\]\(BAMBOO\.md\)", r"「\1」", guide)
                            manual = re.sub(r"\[([^\]]+)\]\((?:SURFACE|CLOCK)\.md\)", r"「\1」", manual)
                        if args.blossom:
                            guide = re.sub(r"\[([^\]]+)\]\(LOTUS\.md\)", r"「\1」", guide)
                            manual = re.sub(r"\[([^\]]+)\]\((?:EVENT-PATTERN|DEPLOYMENT)\.md\)", r"「\1」", manual)
                            intro = (ROOT/"docs/CLIP-EDIT.md").read_text(encoding="utf-8")
                            intro = re.sub(r"\[([^\]]+)\]\(EVENT-PATTERN\.md\)", r"「\1」", intro)
                            out.writestr("CLIP-EDIT.md", intro)
                        if args.twins65:
                            def local_links(text):
                                # Keep only references that the portable package includes.
                                text = text.replace("../docs/GROUP-EDIT.md", "GROUP-EDIT.md")
                                text = text.replace("../examples/TWINS65.md", "TWINS65.md")
                                text = text.replace("EVENT-GROUPS.md", handbook)
                                return re.sub(r"\[([^\]]+)\]\((?:\.\./docs/)?(?:BLOSSOM|EVENT-ANIMATION|EVENT-PATTERN|CLIP-EDIT)\.md\)", r"「\1」", text)

                            guide, manual = local_links(guide), local_links(manual)
                            intro = (ROOT/"docs/GROUP-EDIT.md").read_text(encoding="utf-8")
                            out.writestr("GROUP-EDIT.md", local_links(intro))
                        guide = guide.replace(f"../dist/studies/{kind}/", "measurements/")
                    if args.ink68:
                        def local(text):
                            text = text.replace("../examples/INK68.md", "INK68.md").replace("VISION.md", handbook)
                            text = text.replace("(ink68.vision.json)", "(measurements/ink68.vision.json)")
                            text = text.replace("../docs/playback-0680.json", "measurements/gaps.json")
                            for ref in ("examples/calibration.rs", "data/preview-1.21.8.json"):
                                text = text.replace(f"(../{ref})", f"({ref})")
                            return re.sub(r"\[([^\]]+)\]\((?:\.\./(?:examples|docs)/)?(?:STREAM67|GUIDANCE|FOCUS|JOBS|ALLOCATION|STABILITY|CLIENT-JVM|CLIENT-FRAMES)\.md\)", r"「\1」", text)
                        guide, manual = local(guide), local(manual)
                        out.write(ROOT/"examples/ink68.vision.json", "measurements/ink68.vision.json")
                        for ref in ("examples/calibration.rs", "data/preview-1.21.8.json"):
                            out.write(ROOT/ref, ref)
                    if args.brush69:
                        guide, manual = brush_links(guide), brush_links(manual)
                        for chapter in ("BRUSH-ENGINE.md", "VISION.md"):
                            out.writestr(chapter, brush_links((ROOT/"docs"/chapter).read_text(encoding="utf-8")))
                        out.write(ROOT/"examples/brush69.vision.json", "measurements/brush69.vision.json")
                        for ref in ("examples/calibration.rs", "data/preview-1.21.8.json",
                                    "schema/effect-v1.schema.json", "tests/brush.rs"):
                            out.write(ROOT/ref, ref)
                    if pen_study:
                        guide, manual = pen_links(guide, cloud=args.cloud71), pen_links(manual, cloud=args.cloud71)
                        chapter = ROOT/"docs"/("TEMPORAL-ENGINE.md" if args.cloud71 else "STROKE-ENGINE.md")
                        out.writestr(chapter.name, pen_links(chapter.read_text(encoding="utf-8"), cloud=args.cloud71))
                        out.write(ROOT/"schema/effect-v1.schema.json", "schema/effect-v1.schema.json")
                    if args.stream67:
                        def portable(text):
                            text = text.replace("../examples/STREAM67.md", "STREAM67.md")
                            return re.sub(r"\[([^\]]+)\]\((?:\.\./(?:examples|docs)/)?(?:LANTERN66|SPATIAL|STABILITY|CLIENT|CLIENT-FRAMES)\.md\)", r"「\1」", text)
                        guide, manual = portable(guide), portable(manual)
                    out.writestr(handbook, manual.replace(f"../dist/studies/{kind}/gallery/", ""))
                    for resource in (f"images/{kind}.png", "RECOVERY.md"):
                        if pen_study and resource.endswith(".md"):
                            out.writestr(resource, pen_links((ROOT/"docs"/resource).read_text(encoding="utf-8"), cloud=args.cloud71))
                        else:
                            out.write(ROOT / "docs" / resource, resource)
                out.writestr(Path(path).name,guide)
            observer = ROOT.parent/"servers/observer/README.md"
            if pen_study:
                out.writestr("OBSERVER.md", pen_links(observer.read_text(encoding="utf-8"), cloud=args.cloud71))
            elif args.brush69:
                out.writestr("OBSERVER.md", brush_links(observer.read_text(encoding="utf-8")))
            else:
                out.write(observer,"OBSERVER.md")

if __name__=="__main__":
    main()
