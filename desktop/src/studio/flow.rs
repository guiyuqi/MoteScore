//! Guided start and non-destructive composition. The single-effect editor keeps
//! its own document, camera and history while this workspace is open.
use super::{material::Atlas, particles::Simulation, *};
use egui::{Align2, FontId, Pos2, Rect, Sense, pos2, vec2};
use mcfx::{
    project::Project,
    quality::Quality,
    scene::{Clip, Library, MAX_CLIPS, MAX_TIME, Mix, Scene, Source},
};
use std::sync::Arc;

mod accord;
mod arena;
mod batch;
mod desk;
mod flight;
mod melee;
mod skill;
mod stages;
mod trial;
const VERDICT: &[u8] = include_bytes!("../../../examples/verdict.scene.json");
mod cues;
mod lab;
mod observer;
const RESONANCE: &[u8] = include_bytes!("../../../examples/resonance.scene.json");
mod panels;
mod patterns;
mod recovery_adapter;
mod release;
mod scene_lights;
use lab::Lab;
use mcfx::planning::{Plan, Priority, View};
const TWINS: [&[u8]; 3] = [
    include_bytes!("../../../examples/twins.scene.json"),
    include_bytes!("../../../examples/twins_shift.scene.json"),
    include_bytes!("../../../examples/twins_smart.scene.json"),
];
type Analysis = mpsc::Receiver<Result<(Mix, Option<Mix>)>>;
mod automation;
mod shelf;
mod source;
mod timeline;
mod tracks;
mod viewport;

const SKY: &[u8] = include_bytes!("../../../examples/skyfall.scene.json");
pub(super) const FALL: &[u8] = include_bytes!("../../../examples/fall.mcfx.json");
const ASTRAL: &[u8] = include_bytes!("../../../examples/astral.scene.json");
const BUILTINS: &[(&str, &str, &[u8])] = &[
    ("bloom", "绽星 · 法阵展开", BLOOM),
    ("glyph", "羽书 · 符文逐绘", GLYPH),
    ("rise", "升华 · 天穹之印", RISE),
    ("abyss", "归墟 · 星海坍缩", ABYSS),
    ("fall", "坠星 · 破空", FALL),
    ("burst", "白昼 · 星爆", BURST),
    ("orrery", "星仪 · 双环共振", ORRERY),
    ("wisp", "巡星", WISP),
    ("crystal", "星棱", CRYSTAL),
    ("sigil", "星晷", SIGIL),
    ("arc", "星弧", ARC),
    ("orbit", "星轨", ORBIT),
    ("nova", "星涌", NOVA),
    ("example_ring", "单环", RING),
    (
        "txarc",
        "淬锋 · 刀光",
        include_bytes!("../../../examples/temper/txarc.mcfx.json"),
    ),
    (
        "dial",
        "星律 · 八方星盘",
        include_bytes!("../../../examples/dial.mcfx.json"),
    ),
    (
        "plume",
        "星律 · 流光瓣",
        include_bytes!("../../../examples/plume.mcfx.json"),
    ),
    (
        "facet",
        "星律 · 星核",
        include_bytes!("../../../examples/facet.mcfx.json"),
    ),
    (
        "warning",
        "落点预警",
        include_bytes!("../../../examples/warning.mcfx.json"),
    ),
    (
        "sharc",
        "掠影 · 弧",
        include_bytes!("../../../examples/shade/sharc.mcfx.json"),
    ),
    (
        "shlift",
        "掠影 · 挑",
        include_bytes!("../../../examples/shade/shlift.mcfx.json"),
    ),
    (
        "shring",
        "掠影 · 环",
        include_bytes!("../../../examples/shade/shring.mcfx.json"),
    ),
    (
        "shpair",
        "掠影 · 双",
        include_bytes!("../../../examples/shade/shpair.mcfx.json"),
    ),
    (
        "skim93",
        "墨境 · 剪水",
        include_bytes!("../../../examples/skim93.mcfx.json"),
    ),
    (
        "touch93",
        "墨境 · 轻沾",
        include_bytes!("../../../examples/touch93.mcfx.json"),
    ),
    (
        "tap93",
        "触水",
        include_bytes!("../../../examples/tap93.mcfx.json"),
    ),
    (
        "pair93",
        "相遇",
        include_bytes!("../../../examples/pair93.mcfx.json"),
    ),
    (
        "chime93",
        "齐鸣",
        include_bytes!("../../../examples/chime93.mcfx.json"),
    ),
    (
        "yz93_a",
        "燕阵 · 原作",
        include_bytes!("../../../examples/yz93_a.mcfx.json"),
    ),
    (
        "yz93_b",
        "燕阵 · 错影",
        include_bytes!("../../../examples/yz93_b.mcfx.json"),
    ),
    (
        "yz93_c",
        "燕阵 · 掠波",
        include_bytes!("../../../examples/yz93_c.mcfx.json"),
    ),
    (
        "wing92",
        "墨境 · 燕阵",
        include_bytes!("../../../examples/wing92.mcfx.json"),
    ),
    (
        "split92",
        "墨境 · 分飞",
        include_bytes!("../../../examples/split92.mcfx.json"),
    ),
    (
        "arc92",
        "列弧",
        include_bytes!("../../../examples/arc92.mcfx.json"),
    ),
    (
        "fork92",
        "分流",
        include_bytes!("../../../examples/fork92.mcfx.json"),
    ),
    (
        "join92",
        "合阵",
        include_bytes!("../../../examples/join92.mcfx.json"),
    ),
    (
        "sy92_a",
        "双燕 · 原作",
        include_bytes!("../../../examples/sy92_a.mcfx.json"),
    ),
    (
        "sy92_b",
        "双燕 · 分路",
        include_bytes!("../../../examples/sy92_b.mcfx.json"),
    ),
    (
        "sy92_c",
        "双燕 · 相随",
        include_bytes!("../../../examples/sy92_c.mcfx.json"),
    ),
    (
        "swal91",
        "墨境 · 双燕",
        include_bytes!("../../../examples/swal91.mcfx.json"),
    ),
    (
        "pass91",
        "墨境 · 擦肩",
        include_bytes!("../../../examples/pass91.mcfx.json"),
    ),
    (
        "yield91",
        "让行",
        include_bytes!("../../../examples/yield91.mcfx.json"),
    ),
    (
        "ring91",
        "环绕",
        include_bytes!("../../../examples/ring91.mcfx.json"),
    ),
    (
        "meet91",
        "交会",
        include_bytes!("../../../examples/meet91.mcfx.json"),
    ),
    (
        "gy91_a",
        "归雁 · 原作",
        include_bytes!("../../../examples/gy91_a.mcfx.json"),
    ),
    (
        "gy91_b",
        "归雁 · 错羽",
        include_bytes!("../../../examples/gy91_b.mcfx.json"),
    ),
    (
        "gy91_c",
        "归雁 · 远航",
        include_bytes!("../../../examples/gy91_c.mcfx.json"),
    ),
    (
        "flock90",
        "墨境 · 归雁",
        include_bytes!("../../../examples/flock90.mcfx.json"),
    ),
    (
        "solo90",
        "墨境 · 孤鸿",
        include_bytes!("../../../examples/solo90.mcfx.json"),
    ),
    (
        "boat90",
        "行舟",
        include_bytes!("../../../examples/boat90.mcfx.json"),
    ),
    (
        "line90",
        "列阵",
        include_bytes!("../../../examples/line90.mcfx.json"),
    ),
    (
        "gust90",
        "风过",
        include_bytes!("../../../examples/gust90.mcfx.json"),
    ),
    (
        "hc90_a",
        "花潮 · 原作",
        include_bytes!("../../../examples/hc90_a.mcfx.json"),
    ),
    (
        "hc90_b",
        "花潮 · 联动",
        include_bytes!("../../../examples/hc90_b.mcfx.json"),
    ),
    (
        "hc90_c",
        "花潮 · 迎风",
        include_bytes!("../../../examples/hc90_c.mcfx.json"),
    ),
    (
        "bloom89",
        "墨境 · 花潮",
        include_bytes!("../../../examples/bloom89.mcfx.json"),
    ),
    (
        "bud89",
        "墨境 · 初蕾",
        include_bytes!("../../../examples/bud89.mcfx.json"),
    ),
    (
        "light89",
        "逐灯",
        include_bytes!("../../../examples/light89.mcfx.json"),
    ),
    (
        "open89",
        "花开",
        include_bytes!("../../../examples/open89.mcfx.json"),
    ),
    (
        "wave89",
        "风浪",
        include_bytes!("../../../examples/wave89.mcfx.json"),
    ),
    (
        "pf89_a",
        "蒲风 · 原作",
        include_bytes!("../../../examples/pf89_a.mcfx.json"),
    ),
    (
        "pf89_b",
        "蒲风 · 次第",
        include_bytes!("../../../examples/pf89_b.mcfx.json"),
    ),
    (
        "pf89_c",
        "蒲风 · 随风",
        include_bytes!("../../../examples/pf89_c.mcfx.json"),
    ),
    (
        "puff88",
        "墨境 · 蒲风",
        include_bytes!("../../../examples/puff88.mcfx.json"),
    ),
    (
        "tuft88",
        "墨境 · 一絮",
        include_bytes!("../../../examples/tuft88.mcfx.json"),
    ),
    (
        "ink88",
        "一源三色",
        include_bytes!("../../../examples/ink88.mcfx.json"),
    ),
    (
        "lamp88",
        "沿线悬灯",
        include_bytes!("../../../examples/lamp88.mcfx.json"),
    ),
    (
        "bend88",
        "风过草尖",
        include_bytes!("../../../examples/bend88.mcfx.json"),
    ),
    (
        "hl88_a",
        "风过长廊 · 原作",
        include_bytes!("../../../examples/hl88_a.mcfx.json"),
    ),
    (
        "hl88_b",
        "风过长廊 · 同源",
        include_bytes!("../../../examples/hl88_b.mcfx.json"),
    ),
    (
        "hl88_c",
        "风过长廊 · 逐风",
        include_bytes!("../../../examples/hl88_c.mcfx.json"),
    ),
    (
        "hall87",
        "墨境 · 风过长廊",
        include_bytes!("../../../examples/hall87.mcfx.json"),
    ),
    (
        "gust87",
        "墨境 · 一阵风",
        include_bytes!("../../../examples/gust87.mcfx.json"),
    ),
    (
        "air87",
        "呼吸微光",
        include_bytes!("../../../examples/air87.mcfx.json"),
    ),
    (
        "fade87",
        "一触渐隐",
        include_bytes!("../../../examples/fade87.mcfx.json"),
    ),
    (
        "relay87",
        "层层传递",
        include_bytes!("../../../examples/relay87.mcfx.json"),
    ),
    (
        "chm87_a",
        "风铃 · 原作",
        include_bytes!("../../../examples/chm87_a.mcfx.json"),
    ),
    (
        "chm87_b",
        "风铃 · 余音",
        include_bytes!("../../../examples/chm87_b.mcfx.json"),
    ),
    (
        "chm87_c",
        "风铃 · 共鸣",
        include_bytes!("../../../examples/chm87_c.mcfx.json"),
    ),
    (
        "bell86",
        "墨境 · 风铃",
        include_bytes!("../../../examples/bell86.mcfx.json"),
    ),
    (
        "tone86",
        "墨境 · 一声",
        include_bytes!("../../../examples/tone86.mcfx.json"),
    ),
    (
        "drive86",
        "一参多用",
        include_bytes!("../../../examples/drive86.mcfx.json"),
    ),
    (
        "tempo86",
        "轻重缓急",
        include_bytes!("../../../examples/tempo86.mcfx.json"),
    ),
    (
        "share86",
        "同源异形",
        include_bytes!("../../../examples/share86.mcfx.json"),
    ),
    (
        "shw86_a",
        "听雨 · 原作",
        include_bytes!("../../../examples/shw86_a.mcfx.json"),
    ),
    (
        "shw86_b",
        "听雨 · 应势",
        include_bytes!("../../../examples/shw86_b.mcfx.json"),
    ),
    (
        "shw86_c",
        "听雨 · 缓急",
        include_bytes!("../../../examples/shw86_c.mcfx.json"),
    ),
    (
        "rain85",
        "墨境 · 听雨",
        include_bytes!("../../../examples/rain85.mcfx.json"),
    ),
    (
        "drop85",
        "墨境 · 一响",
        include_bytes!("../../../examples/drop85.mcfx.json"),
    ),
    (
        "chime85",
        "一触多响",
        include_bytes!("../../../examples/chime85.mcfx.json"),
    ),
    (
        "trio85",
        "一式三用",
        include_bytes!("../../../examples/trio85.mcfx.json"),
    ),
    (
        "pace85",
        "错落有致",
        include_bytes!("../../../examples/pace85.mcfx.json"),
    ),
    (
        "dew85_a",
        "跳珠 · 原作",
        include_bytes!("../../../examples/dew85_a.mcfx.json"),
    ),
    (
        "dew85_b",
        "跳珠 · 合轨",
        include_bytes!("../../../examples/dew85_b.mcfx.json"),
    ),
    (
        "dew85_c",
        "跳珠 · 余韵",
        include_bytes!("../../../examples/dew85_c.mcfx.json"),
    ),
    (
        "pearl84",
        "墨境 · 跳珠",
        include_bytes!("../../../examples/pearl84.mcfx.json"),
    ),
    (
        "skip84",
        "墨境 · 三涟",
        include_bytes!("../../../examples/skip84.mcfx.json"),
    ),
    (
        "tip84",
        "尾尖",
        include_bytes!("../../../examples/tip84.mcfx.json"),
    ),
    (
        "three84",
        "三触",
        include_bytes!("../../../examples/three84.mcfx.json"),
    ),
    (
        "heft84",
        "轻重",
        include_bytes!("../../../examples/heft84.mcfx.json"),
    ),
    (
        "win84_a",
        "蜓戏 · 手排",
        include_bytes!("../../../examples/win84_a.mcfx.json"),
    ),
    (
        "win84_b",
        "蜓戏 · 连点",
        include_bytes!("../../../examples/win84_b.mcfx.json"),
    ),
    (
        "win84_c",
        "蜓戏 · 叠波",
        include_bytes!("../../../examples/win84_c.mcfx.json"),
    ),
    (
        "skiff83",
        "墨境 · 蜓戏",
        include_bytes!("../../../examples/skiff83.mcfx.json"),
    ),
    (
        "dip83",
        "墨境 · 轻点",
        include_bytes!("../../../examples/dip83.mcfx.json"),
    ),
    (
        "join83",
        "同飞",
        include_bytes!("../../../examples/join83.mcfx.json"),
    ),
    (
        "flap83",
        "振翅",
        include_bytes!("../../../examples/flap83.mcfx.json"),
    ),
    (
        "pond83",
        "触水",
        include_bytes!("../../../examples/pond83.mcfx.json"),
    ),
    (
        "fly83_a",
        "渡萤 · 原作",
        include_bytes!("../../../examples/fly83_a.mcfx.json"),
    ),
    (
        "fly83_b",
        "渡萤 · 同轨",
        include_bytes!("../../../examples/fly83_b.mcfx.json"),
    ),
    (
        "fly83_c",
        "渡萤 · 随波",
        include_bytes!("../../../examples/fly83_c.mcfx.json"),
    ),
    (
        "ferry82",
        "墨境 · 渡萤",
        include_bytes!("../../../examples/ferry82.mcfx.json"),
    ),
    (
        "mote82",
        "墨境 · 一萤",
        include_bytes!("../../../examples/mote82.mcfx.json"),
    ),
    (
        "glow82",
        "借光",
        include_bytes!("../../../examples/glow82.mcfx.json"),
    ),
    (
        "warm82",
        "余温",
        include_bytes!("../../../examples/warm82.mcfx.json"),
    ),
    (
        "touch82",
        "点水",
        include_bytes!("../../../examples/touch82.mcfx.json"),
    ),
    (
        "den82_a",
        "枫灯 · 原作",
        include_bytes!("../../../examples/den82_a.mcfx.json"),
    ),
    (
        "den82_b",
        "枫灯 · 同染",
        include_bytes!("../../../examples/den82_b.mcfx.json"),
    ),
    (
        "den82_c",
        "枫灯 · 映夜",
        include_bytes!("../../../examples/den82_c.mcfx.json"),
    ),
    (
        "lamp81",
        "墨境 · 枫灯",
        include_bytes!("../../../examples/lamp81.mcfx.json"),
    ),
    (
        "wick81",
        "墨境 · 一盏",
        include_bytes!("../../../examples/wick81.mcfx.json"),
    ),
    (
        "pool81",
        "灯下",
        include_bytes!("../../../examples/pool81.mcfx.json"),
    ),
    (
        "hues81",
        "冷暖",
        include_bytes!("../../../examples/hues81.mcfx.json"),
    ),
    (
        "gaze81",
        "移目",
        include_bytes!("../../../examples/gaze81.mcfx.json"),
    ),
    (
        "qiu81_a",
        "染秋 · 原色",
        include_bytes!("../../../examples/qiu81_a.mcfx.json"),
    ),
    (
        "qiu81_b",
        "染秋 · 整枝提亮",
        include_bytes!("../../../examples/qiu81_b.mcfx.json"),
    ),
    (
        "qiu81_c",
        "染秋 · 随枝映光",
        include_bytes!("../../../examples/qiu81_c.mcfx.json"),
    ),
    (
        "maple80",
        "墨境 · 染秋",
        include_bytes!("../../../examples/maple80.mcfx.json"),
    ),
    (
        "red80",
        "墨境 · 初红",
        include_bytes!("../../../examples/red80.mcfx.json"),
    ),
    (
        "link80",
        "一色多笔",
        include_bytes!("../../../examples/link80.mcfx.json"),
    ),
    (
        "vein80",
        "点染一叶",
        include_bytes!("../../../examples/vein80.mcfx.json"),
    ),
    (
        "relay80",
        "逐枝入秋",
        include_bytes!("../../../examples/relay80.mcfx.json"),
    ),
    (
        "ju80_a",
        "霜菊 · 原版",
        include_bytes!("../../../examples/ju80_a.mcfx.json"),
    ),
    (
        "ju80_b",
        "霜菊 · 共享外观",
        include_bytes!("../../../examples/ju80_b.mcfx.json"),
    ),
    (
        "ju80_c",
        "霜菊 · 循光",
        include_bytes!("../../../examples/ju80_c.mcfx.json"),
    ),
    (
        "frost79",
        "墨境 · 霜菊",
        include_bytes!("../../../examples/frost79.mcfx.json"),
    ),
    (
        "petal79",
        "墨境 · 一瓣",
        include_bytes!("../../../examples/petal79.mcfx.json"),
    ),
    (
        "pin79",
        "锁点调锋",
        include_bytes!("../../../examples/pin79.mcfx.json"),
    ),
    (
        "touch79",
        "淡墨点霜",
        include_bytes!("../../../examples/touch79.mcfx.json"),
    ),
    (
        "tint79",
        "渐变收锋",
        include_bytes!("../../../examples/tint79.mcfx.json"),
    ),
    (
        "lu79_a",
        "芦雪 · 原版",
        include_bytes!("../../../examples/lu79_a.mcfx.json"),
    ),
    (
        "lu79_b",
        "芦雪 · 细毫重采",
        include_bytes!("../../../examples/lu79_b.mcfx.json"),
    ),
    (
        "lu79_c",
        "芦雪 · 锁点精修",
        include_bytes!("../../../examples/lu79_c.mcfx.json"),
    ),
    (
        "snow78",
        "墨境 · 芦雪",
        include_bytes!("../../../examples/snow78.mcfx.json"),
    ),
    (
        "ear78",
        "墨境 · 一穗",
        include_bytes!("../../../examples/ear78.mcfx.json"),
    ),
    (
        "sync78",
        "同起同落",
        include_bytes!("../../../examples/sync78.mcfx.json"),
    ),
    (
        "wave78",
        "风过草低",
        include_bytes!("../../../examples/wave78.mcfx.json"),
    ),
    (
        "shed78",
        "借风而去",
        include_bytes!("../../../examples/shed78.mcfx.json"),
    ),
    (
        "zhu78_a",
        "风竹 · 原版",
        include_bytes!("../../../examples/zhu78_a.mcfx.json"),
    ),
    (
        "zhu78_b",
        "风竹 · 同风",
        include_bytes!("../../../examples/zhu78_b.mcfx.json"),
    ),
    (
        "zhu78_c",
        "风竹 · 过风",
        include_bytes!("../../../examples/zhu78_c.mcfx.json"),
    ),
    (
        "reed77",
        "墨境 · 风竹",
        include_bytes!("../../../examples/reed77.mcfx.json"),
    ),
    (
        "sprig77",
        "墨境 · 一枝",
        include_bytes!("../../../examples/sprig77.mcfx.json"),
    ),
    (
        "bend77",
        "定根弯梢",
        include_bytes!("../../../examples/bend77.mcfx.json"),
    ),
    (
        "trio77",
        "一枝三叶",
        include_bytes!("../../../examples/trio77.mcfx.json"),
    ),
    (
        "drift77",
        "风过叶落",
        include_bytes!("../../../examples/drift77.mcfx.json"),
    ),
    (
        "liu77_a",
        "风柳 · 原版",
        include_bytes!("../../../examples/liu77_a.mcfx.json"),
    ),
    (
        "liu77_b",
        "风柳 · 柔枝",
        include_bytes!("../../../examples/liu77_b.mcfx.json"),
    ),
    (
        "liu77_c",
        "风柳 · 随枝",
        include_bytes!("../../../examples/liu77_c.mcfx.json"),
    ),
    (
        "willow",
        "墨境 · 风柳",
        include_bytes!("../../../examples/willow.mcfx.json"),
    ),
    (
        "twig76",
        "墨境 · 柳梢",
        include_bytes!("../../../examples/twig76.mcfx.json"),
    ),
    (
        "slow76",
        "徐行",
        include_bytes!("../../../examples/slow76.mcfx.json"),
    ),
    (
        "turn76",
        "折返",
        include_bytes!("../../../examples/turn76.mcfx.json"),
    ),
    (
        "lend76",
        "借墨有度",
        include_bytes!("../../../examples/lend76.mcfx.json"),
    ),
    (
        "liu_a",
        "点睛 · 守形",
        include_bytes!("../../../examples/liu_a.mcfx.json"),
    ),
    (
        "liu_b",
        "点睛 · 匀锋",
        include_bytes!("../../../examples/liu_b.mcfx.json"),
    ),
    (
        "liu_c",
        "点睛 · 行笔",
        include_bytes!("../../../examples/liu_c.mcfx.json"),
    ),
    (
        "kite75",
        "墨境 · 纸鸢",
        include_bytes!("../../../examples/kite75.mcfx.json"),
    ),
    (
        "silk75",
        "墨境 · 牵丝",
        include_bytes!("../../../examples/silk75.mcfx.json"),
    ),
    (
        "line75",
        "一线不断",
        include_bytes!("../../../examples/line75.mcfx.json"),
    ),
    (
        "pair75",
        "双翼齐展",
        include_bytes!("../../../examples/pair75.mcfx.json"),
    ),
    (
        "blank75",
        "断墨留白",
        include_bytes!("../../../examples/blank75.mcfx.json"),
    ),
    (
        "fin_a",
        "点睛 · 智能补笔",
        include_bytes!("../../../examples/fin_a.mcfx.json"),
    ),
    (
        "fin_b",
        "点睛 · 连锋",
        include_bytes!("../../../examples/fin_b.mcfx.json"),
    ),
    (
        "fin_c",
        "点睛 · 守形",
        include_bytes!("../../../examples/fin_c.mcfx.json"),
    ),
    (
        "yue74",
        "墨境 · 跃鲤",
        include_bytes!("../../../examples/yue74.mcfx.json"),
    ),
    (
        "yi74",
        "墨境 · 一跃",
        include_bytes!("../../../examples/yi74.mcfx.json"),
    ),
    (
        "line74",
        "断线重连",
        include_bytes!("../../../examples/line74.mcfx.json"),
    ),
    (
        "dash74",
        "疾笔留形",
        include_bytes!("../../../examples/dash74.mcfx.json"),
    ),
    (
        "share74",
        "主次分明",
        include_bytes!("../../../examples/share74.mcfx.json"),
    ),
    (
        "fish_a",
        "点睛 · 衡锋原版",
        include_bytes!("../../../examples/fish_a.mcfx.json"),
    ),
    (
        "fish_b",
        "点睛 · 屏幕采样",
        include_bytes!("../../../examples/fish_b.mcfx.json"),
    ),
    (
        "fish_c",
        "点睛 · 智能补笔",
        include_bytes!("../../../examples/fish_c.mcfx.json"),
    ),
    (
        "hui73",
        "墨境 · 回锋",
        include_bytes!("../../../examples/hui73.mcfx.json"),
    ),
    (
        "hua73",
        "墨境 · 一划",
        include_bytes!("../../../examples/hua73.mcfx.json"),
    ),
    (
        "thin73",
        "疏而不断",
        include_bytes!("../../../examples/thin73.mcfx.json"),
    ),
    (
        "tip73",
        "急转留锋",
        include_bytes!("../../../examples/tip73.mcfx.json"),
    ),
    (
        "loan73",
        "借墨还形",
        include_bytes!("../../../examples/loan73.mcfx.json"),
    ),
    (
        "edge_a",
        "点睛 · 随势基线",
        include_bytes!("../../../examples/edge_a.mcfx.json"),
    ),
    (
        "edge_b",
        "点睛 · 四点保底",
        include_bytes!("../../../examples/edge_b.mcfx.json"),
    ),
    (
        "edge_c",
        "点睛 · 衡锋",
        include_bytes!("../../../examples/edge_c.mcfx.json"),
    ),
    (
        "yan72",
        "墨境 · 燕回",
        include_bytes!("../../../examples/yan72.mcfx.json"),
    ),
    (
        "lue72",
        "墨境 · 一掠",
        include_bytes!("../../../examples/lue72.mcfx.json"),
    ),
    (
        "dash72",
        "一线疾行",
        include_bytes!("../../../examples/dash72.mcfx.json"),
    ),
    (
        "flick72",
        "摆尾留锋",
        include_bytes!("../../../examples/flick72.mcfx.json"),
    ),
    (
        "pace72",
        "缓急相济",
        include_bytes!("../../../examples/pace72.mcfx.json"),
    ),
    (
        "swift_a",
        "点睛 · 原排程",
        include_bytes!("../../../examples/swift_a.mcfx.json"),
    ),
    (
        "swift_b",
        "点睛 · 匀时",
        include_bytes!("../../../examples/swift_b.mcfx.json"),
    ),
    (
        "swift_c",
        "点睛 · 随势",
        include_bytes!("../../../examples/swift_c.mcfx.json"),
    ),
    (
        "xing71",
        "墨境 · 行云",
        include_bytes!("../../../examples/xing71.mcfx.json"),
    ),
    (
        "lv71",
        "墨境 · 一缕",
        include_bytes!("../../../examples/lv71.mcfx.json"),
    ),
    (
        "lan_a",
        "幽兰 · 原版",
        include_bytes!("../../../examples/lan_a.mcfx.json"),
    ),
    (
        "lan_b",
        "幽兰 · 连笔",
        include_bytes!("../../../examples/lan_b.mcfx.json"),
    ),
    (
        "lan_c",
        "幽兰 · 凝墨",
        include_bytes!("../../../examples/lan_c.mcfx.json"),
    ),
    (
        "join71",
        "连点成线",
        include_bytes!("../../../examples/join71.mcfx.json"),
    ),
    (
        "gap71",
        "疏密有间",
        include_bytes!("../../../examples/gap71.mcfx.json"),
    ),
    (
        "edge71",
        "动中留锋",
        include_bytes!("../../../examples/edge71.mcfx.json"),
    ),
    (
        "rush_b",
        "点睛 · 交错",
        include_bytes!("../../../examples/rush_b.mcfx.json"),
    ),
    (
        "rush_c",
        "点睛 · 运动补偿",
        include_bytes!("../../../examples/rush_c.mcfx.json"),
    ),
    (
        "lan70",
        "墨境 · 幽兰",
        include_bytes!("../../../examples/lan70.mcfx.json"),
    ),
    (
        "ye70",
        "墨境 · 一叶",
        include_bytes!("../../../examples/ye70.mcfx.json"),
    ),
    (
        "dian_a",
        "点睛 · 原版",
        include_bytes!("../../../examples/dian_a.mcfx.json"),
    ),
    (
        "dian_b",
        "点睛 · 笔触造型",
        include_bytes!("../../../examples/dian_b.mcfx.json"),
    ),
    (
        "dian_c",
        "点睛 · 动态书写",
        include_bytes!("../../../examples/dian_c.mcfx.json"),
    ),
    (
        "line70",
        "一笔成线",
        include_bytes!("../../../examples/line70.mcfx.json"),
    ),
    (
        "press70",
        "提按有致",
        include_bytes!("../../../examples/press70.mcfx.json"),
    ),
    (
        "light70",
        "落笔生辉",
        include_bytes!("../../../examples/light70.mcfx.json"),
    ),
    (
        "dian69",
        "墨境 · 点睛",
        include_bytes!("../../../examples/dian69.mcfx.json"),
    ),
    (
        "bai69",
        "墨境 · 留白",
        include_bytes!("../../../examples/bai69.mcfx.json"),
    ),
    (
        "koi_a",
        "游鱼 · 原版",
        include_bytes!("../../../examples/koi_a.mcfx.json"),
    ),
    (
        "koi_b",
        "游鱼 · 局部收笔",
        include_bytes!("../../../examples/koi_b.mcfx.json"),
    ),
    (
        "koi_c",
        "游鱼 · 轮廓保真",
        include_bytes!("../../../examples/koi_c.mcfx.json"),
    ),
    (
        "red69",
        "一点朱砂",
        include_bytes!("../../../examples/red69.mcfx.json"),
    ),
    (
        "tri69",
        "一笔三色",
        include_bytes!("../../../examples/tri69.mcfx.json"),
    ),
    (
        "mist69",
        "墨散成烟",
        include_bytes!("../../../examples/mist69.mcfx.json"),
    ),
    (
        "moon69",
        "逐流 · 护月",
        include_bytes!("../../../examples/moon69.mcfx.json"),
    ),
    (
        "koi68",
        "墨境 · 游鱼",
        include_bytes!("../../../examples/koi68.mcfx.json"),
    ),
    (
        "solo68",
        "墨境 · 一尾",
        include_bytes!("../../../examples/solo68.mcfx.json"),
    ),
    (
        "flow_a",
        "逐流 · 原版",
        include_bytes!("../../../examples/flow_a.mcfx.json"),
    ),
    (
        "flow_b",
        "逐流 · 智能余辉",
        include_bytes!("../../../examples/flow_b.mcfx.json"),
    ),
    (
        "flow_c",
        "逐流 · 多角度避让",
        include_bytes!("../../../examples/flow_c.mcfx.json"),
    ),
    (
        "ember68",
        "余烬渐熄",
        include_bytes!("../../../examples/ember68.mcfx.json"),
    ),
    (
        "trace68",
        "一笔留痕",
        include_bytes!("../../../examples/trace68.mcfx.json"),
    ),
    (
        "cross68",
        "双光交错",
        include_bytes!("../../../examples/cross68.mcfx.json"),
    ),
    (
        "flow67",
        "水镜 · 逐流",
        include_bytes!("../../../examples/flow67.mcfx.json"),
    ),
    (
        "pass67",
        "水镜 · 借道",
        include_bytes!("../../../examples/pass67.mcfx.json"),
    ),
    (
        "deng_a",
        "流灯 · 原版",
        include_bytes!("../../../examples/deng_a.mcfx.json"),
    ),
    (
        "deng_b",
        "流灯 · 引导",
        include_bytes!("../../../examples/deng_b.mcfx.json"),
    ),
    (
        "deng_c",
        "流灯 · 避让",
        include_bytes!("../../../examples/deng_c.mcfx.json"),
    ),
    (
        "line67",
        "循线而行",
        include_bytes!("../../../examples/line67.mcfx.json"),
    ),
    (
        "queue67",
        "鱼贯而入",
        include_bytes!("../../../examples/queue67.mcfx.json"),
    ),
    (
        "meet67",
        "擦肩而过",
        include_bytes!("../../../examples/meet67.mcfx.json"),
    ),
    (
        "deng66",
        "水镜 · 流灯",
        include_bytes!("../../../examples/deng66.mcfx.json"),
    ),
    (
        "dual66",
        "水镜 · 双灯",
        include_bytes!("../../../examples/dual66.mcfx.json"),
    ),
    (
        "bin_a",
        "并蒂 · 原版",
        include_bytes!("../../../examples/bin_a.mcfx.json"),
    ),
    (
        "bin_b",
        "并蒂 · 空间构图",
        include_bytes!("../../../examples/bin_b.mcfx.json"),
    ),
    (
        "bin_c",
        "并蒂 · 智能构图",
        include_bytes!("../../../examples/bin_c.mcfx.json"),
    ),
    (
        "bank66",
        "沿河排灯",
        include_bytes!("../../../examples/bank66.mcfx.json"),
    ),
    (
        "ring66",
        "聚散成环",
        include_bytes!("../../../examples/ring66.mcfx.json"),
    ),
    (
        "depth66",
        "前后错落",
        include_bytes!("../../../examples/depth66.mcfx.json"),
    ),
    (
        "bin65",
        "水镜 · 并蒂",
        include_bytes!("../../../examples/bin65.mcfx.json"),
    ),
    (
        "duo65",
        "水镜 · 双生",
        include_bytes!("../../../examples/duo65.mcfx.json"),
    ),
    (
        "hua_a",
        "花时 · 原版",
        include_bytes!("../../../examples/hua_a.mcfx.json"),
    ),
    (
        "hua_b",
        "花时 · 编排",
        include_bytes!("../../../examples/hua_b.mcfx.json"),
    ),
    (
        "hua_c",
        "花时 · 联合预算",
        include_bytes!("../../../examples/hua_c.mcfx.json"),
    ),
    (
        "late65",
        "单朵晚开",
        include_bytes!("../../../examples/late65.mcfx.json"),
    ),
    (
        "pair65",
        "双滴共环",
        include_bytes!("../../../examples/pair65.mcfx.json"),
    ),
    (
        "space65",
        "群花让位",
        include_bytes!("../../../examples/space65.mcfx.json"),
    ),
    (
        "hua64",
        "水镜 · 花时",
        include_bytes!("../../../examples/hua64.mcfx.json"),
    ),
    (
        "chu64",
        "水镜 · 初绽",
        include_bytes!("../../../examples/chu64.mcfx.json"),
    ),
    (
        "lot_a",
        "生莲 · 原版",
        include_bytes!("../../../examples/lot_a.mcfx.json"),
    ),
    (
        "lot_b",
        "生莲 · 等间隔",
        include_bytes!("../../../examples/lot_b.mcfx.json"),
    ),
    (
        "lot_c",
        "生莲 · 智能",
        include_bytes!("../../../examples/lot_c.mcfx.json"),
    ),
    (
        "ripple6",
        "涟漪渐远",
        include_bytes!("../../../examples/ripple6.mcfx.json"),
    ),
    (
        "star64",
        "星芒绽放",
        include_bytes!("../../../examples/star64.mcfx.json"),
    ),
    (
        "petal64",
        "花瓣舒展",
        include_bytes!("../../../examples/petal64.mcfx.json"),
    ),
    (
        "slian",
        "水镜 · 生莲",
        include_bytes!("../../../examples/slian.mcfx.json"),
    ),
    (
        "yiban",
        "水镜 · 一瓣",
        include_bytes!("../../../examples/yiban.mcfx.json"),
    ),
    (
        "pour_a",
        "一倾 · 原版",
        include_bytes!("../../../examples/pour_a.mcfx.json"),
    ),
    (
        "pour_b",
        "一倾 · 预设",
        include_bytes!("../../../examples/pour_b.mcfx.json"),
    ),
    (
        "pour_c",
        "一倾 · 自绘",
        include_bytes!("../../../examples/pour_c.mcfx.json"),
    ),
    (
        "ring63",
        "落水生纹",
        include_bytes!("../../../examples/ring63.mcfx.json"),
    ),
    (
        "mark63",
        "旋盾留印",
        include_bytes!("../../../examples/mark63.mcfx.json"),
    ),
    (
        "silk63",
        "光丝断落",
        include_bytes!("../../../examples/silk63.mcfx.json"),
    ),
    (
        "tingzhu",
        "水镜 · 听竹",
        include_bytes!("../../../examples/tingzhu.mcfx.json"),
    ),
    (
        "yiqing",
        "水镜 · 一倾",
        include_bytes!("../../../examples/yiqing.mcfx.json"),
    ),
    (
        "slip_a",
        "水珠滑落 · 原版",
        include_bytes!("../../../examples/slip_a.mcfx.json"),
    ),
    (
        "slip_b",
        "水珠滑落 · 绑定",
        include_bytes!("../../../examples/slip_b.mcfx.json"),
    ),
    (
        "slip_c",
        "水珠滑落 · 倾转",
        include_bytes!("../../../examples/slip_c.mcfx.json"),
    ),
    (
        "edge62",
        "斜面描边",
        include_bytes!("../../../examples/edge62.mcfx.json"),
    ),
    (
        "spin62",
        "旋盾弹火",
        include_bytes!("../../../examples/spin62.mcfx.json"),
    ),
    (
        "flow62",
        "两段引流",
        include_bytes!("../../../examples/flow62.mcfx.json"),
    ),
    (
        "yanyu",
        "水镜 · 檐雨",
        include_bytes!("../../../examples/yanyu.mcfx.json"),
    ),
    (
        "yudi",
        "水镜 · 余滴",
        include_bytes!("../../../examples/yudi.mcfx.json"),
    ),
    (
        "pond_a",
        "雨落池塘 · 原版",
        include_bytes!("../../../examples/pond_a.mcfx.json"),
    ),
    (
        "pond_b",
        "雨落池塘 · 独立发射",
        include_bytes!("../../../examples/pond_b.mcfx.json"),
    ),
    (
        "pond_c",
        "雨落池塘 · 风与石",
        include_bytes!("../../../examples/pond_c.mcfx.json"),
    ),
    (
        "wall61",
        "火星撞墙",
        include_bytes!("../../../examples/wall61.mcfx.json"),
    ),
    (
        "slip61",
        "水珠滑落",
        include_bytes!("../../../examples/slip61.mcfx.json"),
    ),
    (
        "leaf61",
        "落叶归根",
        include_bytes!("../../../examples/leaf61.mcfx.json"),
    ),
    (
        "dianbo",
        "水镜 · 点波",
        include_bytes!("../../../examples/dianbo.mcfx.json"),
    ),
    (
        "yidi",
        "水镜 · 一滴",
        include_bytes!("../../../examples/yidi.mcfx.json"),
    ),
    (
        "xy_a",
        "水镜 · 衔月 · 固定水纹",
        include_bytes!("../../../examples/xy_a.mcfx.json"),
    ),
    (
        "xy_b",
        "水镜 · 衔月 · 自动接触",
        include_bytes!("../../../examples/xy_b.mcfx.json"),
    ),
    (
        "xy_c",
        "水镜 · 衔月 · 完整交互",
        include_bytes!("../../../examples/xy_c.mcfx.json"),
    ),
    (
        "spark60",
        "火星落地",
        include_bytes!("../../../examples/spark60.mcfx.json"),
    ),
    (
        "rain60",
        "雨落池塘",
        include_bytes!("../../../examples/rain60.mcfx.json"),
    ),
    (
        "veil60",
        "穿越光幕",
        include_bytes!("../../../examples/veil60.mcfx.json"),
    ),
    (
        "xianyue",
        "水镜 · 衔月",
        include_bytes!("../../../examples/xianyue.mcfx.json"),
    ),
    (
        "yuebai",
        "水镜 · 月白",
        include_bytes!("../../../examples/yuebai.mcfx.json"),
    ),
    (
        "mingzhu",
        "云海 · 明珠",
        include_bytes!("../../../examples/mingzhu.mcfx.json"),
    ),
    (
        "mz_a",
        "云海 · 明珠 · 环珠原版",
        include_bytes!("../../../examples/mz_a.mcfx.json"),
    ),
    (
        "mz_b",
        "云海 · 明珠 · 手工分层",
        include_bytes!("../../../examples/mz_b.mcfx.json"),
    ),
    (
        "lamp59",
        "灯下浮尘",
        include_bytes!("../../../examples/lamp59.mcfx.json"),
    ),
    (
        "stars59",
        "双星交错",
        include_bytes!("../../../examples/stars59.mcfx.json"),
    ),
    (
        "bird59",
        "飞鸟穿月",
        include_bytes!("../../../examples/bird59.mcfx.json"),
    ),
    ("huifeng", "云汀 · 回风", HUIFENG),
    ("breeze", "云汀 · 轻风", BREEZE),
    ("orbs", "云海 · 环珠", ORBS),
    ("orbs_a", "云海 · 环珠 · 连珠原版", ORBS_A),
    ("orbs_b", "云海 · 环珠 · 引力", ORBS_B),
    ("wind58", "风吹余烬", WIND58),
    ("leaf58", "落叶回旋", LEAF58),
    ("pull58", "灵气归心", PULL58),
    ("yuyu", "云汀 · 羽雨", YUYU),
    ("shuyu", "云汀 · 疏羽", SHUYU),
    ("beads", "云海 · 连珠", BEADS),
    ("beads_a", "云海 · 连珠 · 吐珠原版", BEADS_A),
    ("beads_b", "云海 · 连珠 · 固定", BEADS_B),
    ("pop57", "白色爆破", POP57),
    ("ember57", "篝火余烬", EMBER57),
    ("edge57", "剑锋火星", EDGE57),
    ("luoyu", "云汀 · 落羽", LUOYU),
    ("yiling", "云汀 · 一翎", YILING),
    ("tuzhu", "云海 · 吐珠", TUZHU),
    ("tuzhu_a", "云海 · 吐珠 · 衔光", TUZHU_A),
    ("tuzhu_b", "云海 · 吐珠 · 固定", TUZHU_B),
    ("liuyu", "云汀 · 流羽", LIUYU),
    ("yihen", "云汀 · 一痕", YIHEN),
    ("orb", "云海 · 衔光", ORB),
    ("orb_a", "云海 · 衔光 · 原版", ORB_A),
    ("orb_b", "云海 · 衔光 · 固定", ORB_B),
    ("luan", "云汀 · 青鸾", LUAN),
    ("suling", "云汀 · 素翎", SULING),
    ("whelp", "云海 · 幼龙", WHELP),
    ("whelp_a", "云海 · 幼龙 · 基础", WHELP_A),
    ("whelp_b", "云海 · 幼龙 · 比例", WHELP_B),
    ("crane", "云汀 · 惊鸿", CRANE),
    ("egret", "云汀 · 一羽", EGRET),
    ("glance", "云海 · 回眸", GLANCE),
    ("glanceb", "云海 · 回眸 · 姿态", GLANCEB),
    ("coil", "云海 · 盘龙", COIL),
    ("brush", "云海 · 行墨", BRUSH),
    ("tide", "灯河 · 洄游", TIDE),
    ("tide_r", "灯河 · 洄游 · 整移", TIDE_R),
    ("dragon", "云海 · 游龙", DRAGON),
    ("inkline", "云海 · 一笔", INKLINE),
    ("carp", "灯河 · 灵鲤", CARP),
    ("carp_n", "灯河 · 灵鲤 · 骨架", CARP_N),
    ("jin", "灯河 · 锦游", JIN),
    ("bai", "灯河 · 白描", BAI),
    ("wake", "花信 · 蝶醒", WAKE),
    ("jin_p", "灯河 · 锦游 · 外观", JIN_P),
    ("bai_p", "灯河 · 白描 · 外观", BAI_P),
    ("wake_p", "花信 · 蝶醒 · 外观", WAKE_P),
    ("shoal", "灯河 · 游鳞", SHOAL),
    ("koi", "灯河 · 一尾", KOI),
    ("nectar", "花信 · 逐香", NECTAR),
    ("starlet", "灯河 · 星漪", RIPPLE),
    ("eddy", "灯河 · 微澜", EDDY),
    ("aroma", "花信 · 香痕", AROMA),
    ("rain", "灯河 · 星雨", RAIN),
    ("twinkle", "灯河 · 点星", TWINKLE),
    ("scent", "花信 · 留香", SCENT),
    ("meteor", "灯河 · 星落", METEOR),
    ("vesper", "灯河 · 余芒", VESPER),
    ("zephyr", "花信 · 风种", ZEPHYR),
    ("ever", "灯河 · 长明", EVER),
    ("six", "灯河 · 六芒", SIX),
    ("gleam", "花信 · 凝光", GLEAM),
    ("aster", "灯河 · 星绽", ASTER),
    ("bow", "灯河 · 月弦", BOW),
    ("pearl", "花信 · 露华", PEARL),
    ("crown", "灯河 · 星冕", CROWN),
    ("lune", "灯河 · 月弧", LUNE),
    ("dew", "花信 · 凝露", DEW),
    ("tempo", "灯河 · 合星", TEMPO),
    ("even", "灯河 · 引星 · 等距版", EVEN),
    ("line", "灯河 · 一线", LINE),
    ("chime", "花信 · 归萤 · 同步版", CHIME),
    ("river", "灯河 · 引星", RIVER),
    ("reed", "灯河 · 疏星", REED),
    ("home", "花信 · 归萤", HOMEWARD),
    ("drift", "灯河 · 直升", DRIFT),
    ("firefly", "花信 · 流萤", FIREFLY),
    ("ember", "花信 · 萤火", EMBER),
    ("stars", "蝶梦 · 星屑", STARS),
    ("gilt", "折扇 · 飞金", GILT),
    ("fleck", "折扇 · 疏金", FLECK),
    ("scales", "蝶梦 · 鳞光", SCALES),
    ("fan", "折扇 · 游金", FAN),
    ("silk", "折扇 · 素金", SILK),
    ("halo", "蝶梦 · 回环", HALO),
    ("glow", "蝶梦 · 流光", GLOW),
    ("glint", "蝶梦 · 微光", GLINT),
    ("pollen", "花信 · 朝露", POLLEN),
    ("wing", "蝶梦 · 振羽", WING),
    ("airwing", "蝶梦 · 轻羽", AIRWING),
    ("flora", "花信 · 重绽", FLORA),
    ("petal", "花信 · 一瓣春风", PETAL),
    ("petal_s", "花信 · 留白", PETAL_S),
];
const AMBER: Color32 = Color32::from_rgb(255, 193, 109);
const PAPER: Color32 = Color32::from_rgb(225, 235, 247);
const DEEP: Color32 = Color32::from_rgb(9, 15, 25);
const PALETTE: [Color32; 6] = [
    MINT,
    Color32::from_rgb(144, 171, 253),
    AMBER,
    Color32::from_rgb(196, 150, 255),
    Color32::from_rgb(255, 136, 103),
    Color32::from_rgb(123, 203, 253),
];
fn hue(i: usize) -> Color32 {
    PALETTE[i % 6]
}
pub(super) fn builtin_bytes(id: &str) -> Result<&'static [u8]> {
    let s = BUILTINS
        .iter()
        .find(|v| v.0 == id)
        .context("内置效果不存在")?;
    Ok(s.2)
}
fn builtin(id: &str) -> Result<Source> {
    Source::new(id, builtin_bytes(id)?.to_vec(), Policy::default())
}
fn camera() -> Camera {
    Camera {
        yaw: 0.26,
        pitch: 0.33,
        zoom: 0.9,
        target: [0., 2.7, 0.],
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Pick,
    Time,
    Place,
    Review,
    Publish,
}
const STEPS: [(Step, &str, &str); 5] = [
    (
        Step::Pick,
        "选效果",
        "点选新建轨道，拖到轨内指定时刻，拖到轨道名可接续。",
    ),
    (
        Step::Time,
        "排时间",
        "双击编辑源，空白处框选。Shift 拖标尺循环，Ctrl + 滚轮缩放。",
    ),
    (
        Step::Place,
        "摆位置",
        "拖动中心或彩色轴移动效果。空白处转动镜头，右键平移。",
    ),
    (
        Step::Review,
        "看负载",
        "预览错峰和智能分配，或点「实机报告」采集 Observer 反馈。",
    ),
    (
        Step::Publish,
        "导出",
        "保存可编辑的场景，再构建游戏使用的数据包。",
    ),
];
enum Action {
    Home,
    Editor,
    Exit,
    Open(PathBuf),
}
pub(super) struct Flow {
    desk: Option<desk::Desk>,
    flight: Option<flight::StudioFlight>,
    trial: Option<trial::Editor>,
    fight: Option<melee::Editor>,
    joint: Option<accord::Editor>,
    skill: Option<skill::StudioSkill>,
    shelf_tab: usize,
    arena: Option<arena::Arena>,
    pub(super) doc: Scene,
    lib: Library,
    saved: Scene,
    original: Option<(String, Vec<u8>)>,
    project: Option<Project>,
    root: PathBuf,
    location: String,
    namespace: String,
    filter: String,
    copies: Vec<shelf::CopyEntry>,
    listen: tracks::Audition,
    batch: batch::Batch,
    stage: stages::Trial,
    step: Step,
    selected: usize,
    pub(super) tick: u32,
    running: bool,
    clock: Instant,
    camera: Camera,
    render: bool,
    render_start: u32,
    simulation: Simulation,
    textures: Option<render::Materials>,
    distance: u32,
    mix: Option<Mix>,
    suggestion: Option<Mix>,
    analysis: Option<Analysis>,
    lab: Lab,
    observer: observer::Observer,
    release: release::Release,
    metric: usize,
    undo: Vec<source::Revision>,
    redo: Vec<source::Revision>,
    saved_sources: Library,
    gesture: Option<Scene>,
    drag: Option<viewport::Drag>,
    timeline_drag: Option<timeline::Drag>,
    zoom: f32,
    pan: f32,
    note: String,
    error: Option<String>,
    job: Option<mpsc::Receiver<Result<String>>>,
    pending: Option<Action>,
    back: bool,
    lesson: bool,
    direct_file: Option<PathBuf>,
    recent: Vec<PathBuf>,
}
impl Flow {
    pub(super) fn start(root: PathBuf, project: Option<Project>) -> Result<Self> {
        let doc = Scene::parse(VERDICT)?;
        let lib = doc.load(builtin)?;
        let location = project
            .as_ref()
            .map(|p| p.root.display().to_string())
            .unwrap_or_default();
        let mut app = Self {
            desk: None,
            flight: None,
            trial: None,
            fight: None,
            joint: None,
            skill: None,
            shelf_tab: 0,
            arena: None,
            doc: doc.clone(),
            lib,
            saved: doc,
            original: None,
            project,
            observer: observer::Observer::new(&root),
            copies: shelf::scan(&root),
            listen: Default::default(),
            batch: Default::default(),
            stage: Default::default(),
            root,
            location,
            namespace: "fxsky".into(),
            filter: String::new(),
            step: Step::Welcome,
            selected: 0,
            tick: 72,
            running: false,
            clock: Instant::now(),
            camera: lab::astral_camera(),
            render: false,
            render_start: 0,
            simulation: Default::default(),
            textures: None,
            distance: 8,
            mix: None,
            suggestion: None,
            analysis: None,
            lab: Lab::default(),
            release: Default::default(),
            metric: 0,
            saved_sources: Library::new(),
            undo: vec![],
            redo: vec![],
            gesture: None,
            drag: None,
            timeline_drag: None,
            zoom: 1.,
            pan: 0.,
            note: String::new(),
            error: None,
            job: None,
            pending: None,
            back: false,
            lesson: false,
            direct_file: None,
            recent: vec![],
        };
        app.recents();
        Ok(app)
    }
    fn recents(&mut self) {
        let mut paths = vec![];
        if let Ok(dirs) = fs::read_dir(self.root.join("scenes")) {
            for d in dirs.flatten() {
                let path = d.path();
                if path.is_symlink() || !path.is_dir() {
                    continue;
                }
                if let Ok(files) = fs::read_dir(path) {
                    for file in files
                        .flatten()
                        .filter(|f| f.file_name().to_string_lossy().ends_with(".scene.json"))
                    {
                        paths.push((file.metadata().and_then(|m| m.modified()).ok(), file.path()));
                    }
                }
            }
        }
        if let Ok(dirs) = fs::read_dir(self.root.join("battles")) {
            for dir in dirs.flatten() {
                if !dir.file_type().is_ok_and(|x| x.is_dir()) {
                    continue;
                }
                if let Ok(files) = fs::read_dir(dir.path())
                    && let Some(file) = files
                        .flatten()
                        .filter(|x| {
                            let f = x.file_name();
                            let n = f.to_string_lossy();
                            x.file_type().is_ok_and(|f| f.is_file())
                                && (n.ends_with(".trial.json")
                                    || n.ends_with(".melee.json")
                                    || n.ends_with(".accord.json")
                                    || n.ends_with(".skill.json")
                                    || n.ends_with(".flight.json")
                                    || n.ends_with(".practice.json")
                                    || n.ends_with(".battle.json"))
                        })
                        .max_by_key(|x| x.file_name().to_string_lossy().ends_with(".practice.json"))
                {
                    paths.push((file.metadata().and_then(|m| m.modified()).ok(), file.path()));
                }
            }
        }
        paths.sort_by(|a, b| b.cmp(a));
        self.recent = paths.into_iter().take(8).map(|v| v.1).collect();
    }
    fn reset(&mut self, doc: Scene, lib: Library, step: Step) {
        self.lab = Lab::default();
        self.observer = observer::Observer::new(&self.root);
        self.release = Default::default();
        self.saved_sources = lib.clone();
        self.saved = doc.clone();
        self.doc = doc;
        self.lib = lib;
        self.step = step;
        self.tick = if self.doc.id == "skyfall" {
            85.min(self.doc.duration_ticks - 1)
        } else {
            0
        };
        self.selected = 0;
        self.running = false;
        self.render = false;
        self.textures = None;
        self.camera = camera();
        if self.doc.id != "skyfall" {
            self.camera.target = [0., 1., 0.];
        }
        self.namespace = if self.doc.id == "skyfall" {
            "fxsky".into()
        } else {
            "fxscene".into()
        };
        self.distance = 8;
        if self.doc.id.starts_with("twins") {
            self.camera = lab::twin_camera();
            self.tick = 85.min(self.doc.duration_ticks - 1);
            self.namespace = match self.doc.id.as_str() {
                "twins" => "fxtwins",
                "twins_shift" => "fxshift",
                _ => "fxsmart",
            }
            .into();
            self.lab.tab = 1;
        }
        if self.doc.id == "verdict" {
            self.camera = lab::astral_camera();
            self.tick = 72.min(self.doc.duration_ticks - 1);
            self.namespace = "fxverdict".into();
            self.observer.aim = 4.5;
            self.lab.panel = 4;
        }
        if self.doc.id == "astral" {
            self.camera = lab::astral_camera();
            self.tick = 122.min(self.doc.duration_ticks - 1);
            self.namespace = "fxastral".into();
            self.observer.aim = 5.0;
            self.lab.panel = 3;
        }
        if self.doc.id == "resonance" {
            self.camera = self.default_camera();
            self.tick = 86.min(self.doc.duration_ticks - 1);
            self.namespace = "fxres".into();
            self.observer.aim = 5.5;
            self.lab.panel = 1;
        }
        self.filter.clear();
        self.batch = Default::default();
        self.listen = Default::default();
        self.copies = shelf::scan(&self.root);
        self.error = None;
        self.note.clear();
        self.gesture = None;
        self.drag = None;
        self.timeline_drag = None;
        self.zoom = 1.;
        self.pan = 0.;
        self.undo.clear();
        self.redo.clear();
        self.original = None;
        self.invalidate();
    }
    fn invalidate(&mut self) {
        self.reset_trial();
        self.listen.sync(&self.doc);
        if self
            .batch
            .range
            .is_some_and(|[_, b]| b > self.doc.duration_ticks)
        {
            self.batch.range = None;
            self.batch.looping = false;
        }
        self.release.invalidate();
        self.lab.plan = None;
        self.lab.job = None;
        self.lab.selected_view = self
            .lab
            .selected_view
            .min(self.doc.budget.observers.len() + 1);
        self.reset_view();
    }
    fn reset_view(&mut self) {
        self.lab.other = Simulation::default();
        self.mix = None;
        self.suggestion = None;
        self.analysis = None;
        self.simulation = Default::default();
        self.selected = self.selected.min(self.doc.clips.len().saturating_sub(1));
        self.tick = self.tick.min(self.doc.duration_ticks - 1);
    }
    fn dirty(&self) -> bool {
        self.step != Step::Welcome
            && (self.doc != self.saved
                || (self.project.is_none()
                    && self.doc.clips.iter().any(|c| {
                        let old = self.saved_sources.get(&c.effect);
                        self.lib
                            .get(&c.effect)
                            .zip(old)
                            .is_some_and(|(a, b)| a.digest != b.digest || a.policy != b.policy)
                    })))
    }
    fn message<T>(&mut self, result: Result<T>) -> Option<T> {
        match result {
            Ok(value) => {
                self.error = None;
                Some(value)
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                None
            }
        }
    }
    fn move_to(&mut self, to: Step) {
        self.observer.open = false;
        if matches!(to, Step::Review | Step::Publish | Step::Welcome) {
            self.reset_trial();
            self.reset_listening();
        }
        self.step = to;
        self.running = false;
        if to == Step::Publish && self.project.is_some() {
            self.note =
                "游戏 ZIP 仅含所选场景及运行时。请单独安装，避免与同命名空间的工程包冲突。".into();
            return;
        }
        if let Some((_, _, hint)) = STEPS.iter().find(|v| v.0 == to) {
            self.note=if self.doc.id=="skyfall" && self.doc.clips.iter().map(|c| (c.effect.as_str(),c.start)).eq([("bloom",0),("glyph",12),("rise",26),("abyss",42),("fall",147),("burst",170)]) && self.doc.clips[4..].iter().all(|c| c.window.is_none()) {
                match to{
                    Step::Time=>"练习    ·    选中「羽书」拖动色条。按 Ctrl+Z 恢复原排期与错峰范围。",
                    Step::Place=>"练习    ·    选择「羽书」，拖动 Y 轴顶端，观察符文与地阵的高度关系。",
                    Step::Review=>"练习    ·    预览自动错峰。金线为当前排期，绿线为建议。147 t 和 170 t 已锁定。",
                    Step::Publish=>"先保存，再点导出。把生成的目录放入测试世界的 datapacks。",
                    _=>*hint
                }
            }else{*hint}.into();
        }
    }
    fn analyze(&mut self, ctx: &egui::Context) {
        if !matches!(self.step, Step::Review | Step::Publish) || self.mix.is_some() {
            return;
        }
        if let Some(rx) = &self.analysis {
            match rx.try_recv() {
                Ok(result) => {
                    self.analysis = None;
                    if let Some((mix, alt)) = self.message(result) {
                        self.mix = Some(mix);
                        self.suggestion = alt;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(40))
                }
                Err(_) => {
                    self.analysis = None;
                    self.error = Some("分析线程中断".into());
                }
            }
        } else if self.error.is_none() && !ctx.input(|i| i.pointer.primary_down()) {
            let (tx, rx) = mpsc::channel();
            self.analysis = Some(rx);
            let doc = self.doc.clone();
            let lib = self.lib.clone();
            let view = self.viewer();
            let alt = self.lab.plan.as_ref().map(|r| r.candidate.clone());
            std::thread::spawn(move || {
                let result = (|| {
                    Ok((
                        Mix::at(&doc, &lib, view)?,
                        alt.as_ref().map(|d| Mix::at(d, &lib, view)).transpose()?,
                    ))
                })();
                let _ = tx.send(result);
            });
            ctx.request_repaint();
        }
    }
    fn action(&mut self, action: Action) {
        if self.job.is_some() || self.observer.busy() {
            self.error = Some("请等待写入或 Observer 采样结束再切换或退出".into());
            return;
        }
        if self.dirty() {
            self.running = false;
            self.pending = Some(action);
        } else {
            self.do_action(action);
        }
    }
    fn do_action(&mut self, act: Action) {
        match act {
            Action::Home => {
                let start = Self::start(self.root.clone(), self.project.clone());
                if let Some(app) = self.message(start) {
                    *self = app;
                }
            }
            Action::Editor => self.back = true,
            Action::Exit => self.pending = Some(Action::Exit),
            Action::Open(path) => {
                let result = self.open(&path);
                self.message(result);
            }
        }
    }
    #[cfg(test)]
    pub(super) fn battle_movie(&mut self, t: Option<u32>) -> Option<u32> {
        self.arena.as_mut().map(|s| s.movie(t))
    }
    pub(super) fn open(&mut self, path: &Path) -> Result<()> {
        if path.is_dir() || path.file_name().is_some_and(|v| v == "project.json") {
            let project = Project::open(path)?;
            *self = Self::start(self.root.clone(), Some(project))?;
            self.note = "已连接工程。可打开已有场景或从项目素材开始。".into();
            return Ok(());
        }
        let filename = path.file_name().context("无效文件名")?.to_string_lossy();
        if filename.ends_with(".trial.json")
            || (filename.ends_with(".replay.json")
                && fs::metadata(path)?.len() <= 32 << 20
                && serde_json::from_slice::<serde_json::Value>(&fs::read(path)?)?["format"]
                    == "mcfx-battle-replay")
        {
            self.trial = Some(trial::Editor::open(path, self.project.clone(), &self.root)?);
            self.running = false;
            return Ok(());
        }
        if filename.ends_with(".melee.json") || filename.ends_with(".replay.json") {
            ensure!(fs::metadata(path)?.len() <= 32 << 20, "战斗文件超过 32 MiB");
            let source = mcfx::melee::Melee::read(&fs::read(path)?)?;
            self.fight = Some(melee::Editor::new(source, &self.root)?);
            self.running = false;
            return Ok(());
        }
        if filename.ends_with(".accord.json") {
            ensure!(fs::metadata(path)?.len() <= 16 << 20, "联合工程超过 16 MiB");
            self.joint = Some(accord::Editor::new(
                mcfx::accord::Accord::parse(&fs::read(path)?)?,
                self.project.clone(),
                &self.root,
            )?);
            self.running = false;
            return Ok(());
        }
        if filename.ends_with(".skill.json") {
            self.skill = Some(skill::StudioSkill::open(path, &self.root)?);
            self.running = false;
            return Ok(());
        }
        if filename.ends_with(".flight.json") {
            ensure!(fs::metadata(path)?.len() <= 2 << 20, "飞行作品超过 2 MiB");
            self.flight = Some(flight::StudioFlight::new(
                mcfx::flight::Flight::parse(&fs::read(path)?)?,
                &self.root,
            )?);
            self.running = false;
            return Ok(());
        }
        if filename.ends_with(".practice.json") {
            ensure!(fs::metadata(path)?.len() <= 8192, "作品文件过大");
            return self.starter(mcfx::practice::Recipe::parse(&fs::read(path)?)?, false);
        }
        if filename.ends_with(".battle.json") {
            self.running = false;
            self.arena = Some(arena::Arena::open(path, &self.root)?);
            return Ok(());
        }
        if !filename.ends_with(".scene.json") {
            ensure!(
                filename.ends_with(".mcfx.json")
                    || filename.ends_with(".svg")
                    || filename.ends_with(".json"),
                "请拖入场景、效果文件或 project.json"
            );
            ensure!(
                fs::metadata(path)?.len() <= MAX_DOCUMENT as u64,
                "文件超过 4 MB"
            );
            self.direct_file = Some(path.to_owned());
            self.back = true;
            return Ok(());
        }
        ensure!(fs::metadata(path)?.len() <= 262144, "场景文件过大");
        let data = fs::read(path)?;
        let doc = Scene::parse(&data)?;
        let dir = path.parent().context("场景路径无效")?;
        let root = dir.parent().and_then(Path::parent);
        let p = if dir.ends_with("content/mcfx-scenes")
            && root.is_some_and(|r| r.join("project.json").is_file())
        {
            Some(Project::open(root.unwrap())?)
        } else {
            None
        };
        let lib = if let Some(p) = &p {
            ensure!(
                filename == format!("{}.scene.json", doc.id),
                "文件名和场景 ID 不一致"
            );
            p.scene_library(&doc)?
        } else {
            doc.load(|id| Source::read(dir, id))?
        };
        self.reset(doc, lib, Step::Time);
        self.project = p;
        if self.project.is_some() {
            self.original = Some((self.doc.id.clone(), data));
        }
        self.note = "已加载场景和引用。空格播放，F6 进入渲染。".into();
        Ok(())
    }
    fn add(&mut self, id: &str) -> Result<()> {
        self.load_pattern(id)?;
        let at = self.tick.min(MAX_TIME - self.lib[id].duration());
        self.insert_pattern(id, at, None)
    }
    fn save(&mut self) -> Result<()> {
        ensure!(self.job.is_none(), "正在写入，请稍候");
        self.doc.validate(&self.lib)?;
        if let Some(p) = &mut self.project {
            let current = p.scene_library(&self.doc)?;
            ensure!(
                self.doc.dependencies(&self.lib) == self.doc.dependencies(&current),
                "引用的效果已被修改。先点击「刷新引用」检查变化。"
            );
            let bytes = p.save_scene(
                &self.doc,
                self.original
                    .as_ref()
                    .filter(|(id, _)| *id == self.doc.id)
                    .map(|v| v.1.as_slice()),
            )?;
            self.original = Some((self.doc.id.clone(), bytes));
            self.note = format!(
                "已保存到 {} / content/mcfx-scenes/{}.scene.json",
                p.label, self.doc.id
            );
        } else {
            let bytes = self.doc.document_bytes()?;
            let parent = self.root.join("scenes");
            fs::create_dir_all(&parent)?;
            let mut n = 1;
            let dir = loop {
                let dir = parent.join(format!("{}-{n:03}", self.doc.id));
                match fs::create_dir(&dir) {
                    Ok(()) => break dir,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 9999 => n += 1,
                    Err(e) => return Err(e.into()),
                }
            };
            let mut ids = std::collections::BTreeSet::new();
            for c in &self.doc.clips {
                if !ids.insert(&c.effect) {
                    continue;
                }
                let src = &self.lib[&c.effect];
                recovery::install_new(&dir.join(format!("{}.mcfx.json", c.effect)), &src.bytes)?;
                if src.policy != Policy::default() {
                    recovery::install_new(
                        &dir.join(format!("{}.budget.json", c.effect)),
                        &serde_json::to_vec_pretty(&src.policy)?,
                    )?;
                }
            }
            recovery::install_new(&dir.join(format!("{}.scene.json", self.doc.id)), &bytes)?;
            self.note = format!("已保存场景和引用副本   {}", dir.display());
        }
        self.saved_sources = self.lib.clone();
        self.saved = self.doc.clone();
        self.listen.sync(&self.doc);
        self.release.invalidate();
        Ok(())
    }
    fn export(&mut self, project: bool) -> Result<()> {
        ensure!(!self.doc.clips.is_empty(), "请先添加效果");
        self.save()?;
        let scene = self.doc.clone();
        let lib = self.lib.clone();
        let ns = self.namespace.clone();
        let root = self.root.clone();
        let p = if project { self.project.clone() } else { None };
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.note = "正在构建并逐文件核对…".into();
        std::thread::spawn(move || {
            let run = || -> Result<String> {
                if let Some(p) = p {
                    recovery::reserve(&p.root, 128)?;
                    p.build(false)?;
                    p.build(true)?;
                    Ok(format!(
                        "工程已构建   /function {}:mcfx/scenes/{}/spawn",
                        p.namespace, scene.id
                    ))
                } else {
                    recovery::reserve(&root, 64)?;
                    let out = root.join("packs").join(&ns);
                    let a = scene.compile(&lib, &ns)?;
                    a.write(&out, false)?;
                    a.write(&out, true)?;
                    Ok(format!(
                        "导出完成  {}  ·  /function {ns}:spawn",
                        out.display()
                    ))
                }
            };
            let _ = tx.send(run());
        });
        Ok(())
    }
    fn history(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(old) = from.pop() {
            self.listen = Default::default();
            self.lab.cue = None;
            let source = old
                .source
                .and_then(|(id, prev)| self.lib.insert(id.clone(), prev).map(|s| (id, s)));
            to.push(source::Revision {
                doc: std::mem::replace(&mut self.doc, old.doc),
                source,
            });
            self.clear_batch();
            self.invalidate();
            self.running = false;
            self.error = None;
            self.note = if back { "已撤销" } else { "已重做" }.into();
        }
    }
    fn record(&mut self, before: Scene, dragging: bool) {
        if self.doc != before {
            if let Err(e) = self.doc.validate(&self.lib) {
                self.doc = before;
                self.error = Some(format!("{e:#}"));
            } else {
                self.gesture.get_or_insert(before);
                self.invalidate();
                self.error = None;
                self.running = false;
            }
        }
        if !dragging
            && let Some(old) = self.gesture.take()
            && old != self.doc
        {
            if self.undo.len() >= 60 {
                self.undo.remove(0);
            }
            self.undo.push(source::Revision {
                doc: old,
                source: None,
            });
            self.redo.clear();
        }
    }
}
impl Flow {
    fn stop(&mut self, t: u32) {
        self.reset_trial();
        self.running = false;
        self.tick = t.min(self.doc.duration_ticks - 1);
    }
    fn play(&mut self) {
        if !self.running && self.stage_mode() && (self.stage.history.is_empty() || self.stage.ended)
        {
            let pos = if self.stage.ended || self.tick + 1 >= self.doc.duration_ticks {
                0
            } else {
                self.tick
            };
            self.launch(
                if pos == 0 {
                    self.doc.runtime.autoplay.clone()
                } else {
                    None
                },
                pos,
            );
            return;
        }
        if !self.running {
            if let Some([a, b]) = self.interval() {
                if !(a..b).contains(&self.tick) {
                    self.tick = a;
                }
            } else if self.tick + 1 >= self.doc.duration_ticks {
                self.tick = 0;
            }
        }
        self.running = !self.running;
        self.clock = Instant::now();
    }
    fn toggle_render(&mut self) {
        if self.render {
            self.stop(self.render_start);
            self.textures = None;
            self.lab.compare = false;
            self.lab.solo = None;
            self.lab.stress = false;
            self.simulation = Simulation::default();
            self.lab.other = Simulation::default();
        } else {
            self.render_start = self.tick;
            self.running = false;
        }
        self.render = !self.render;
    }
    fn guard(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && (self.dirty()
                || self.job.is_some()
                || self.observer.busy()
                || self.pending.is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.action(Action::Exit);
        }
        if self.pending.is_none() {
            return;
        }
        let mut resolve = None;
        let response = egui::Modal::new("scene-save".into()).show(ctx, |ui| {
            ui.set_width(396.);
            ui.heading("保存场景修改？");
            ui.label(format!("「{}」的轨道或编排有改动。", self.doc.label));
            if let Some(e) = &self.error {
                ui.colored_label(Color32::LIGHT_RED, e);
            }
            ui.horizontal(|ui| {
                if accent(ui, "保存并继续") {
                    resolve = Some(true);
                }
                if ui.button("放弃修改").clicked() {
                    resolve = Some(false);
                }
                if ui.button("取消").clicked() {
                    self.pending = None;
                }
            });
        });
        if response.should_close() {
            self.pending = None;
            return;
        }
        if let Some(save) = resolve {
            if save && let Err(e) = self.save() {
                self.error = Some(format!("{e:#}"));
                return;
            }
            if let Some(a) = self.pending.take() {
                if matches!(a, Action::Exit) {
                    self.saved_sources = self.lib.clone();
                    self.saved = self.doc.clone();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    self.do_action(a);
                }
            }
        }
    }
    fn dropped(&mut self, path: PathBuf) -> Result<()> {
        if self.step != Step::Welcome
            && !self.render
            && path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
        {
            self.observer.import(path)?;
            self.move_to(Step::Review);
            self.observer.open = true;
            return Ok(());
        }
        if self.step != Step::Welcome
            && path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(".mcfx.json"))
        {
            ensure!(
                fs::metadata(&path)?.len() <= MAX_DOCUMENT as u64,
                "文件过大"
            );
            let bytes = fs::read(&path)?;
            let doc: Value = serde_json::from_slice(&bytes)?;
            let id = doc["id"].as_str().context("缺少效果 ID")?;
            let s = Source::new(id, bytes, Policy::beside(&path)?)?;
            if let Some(p) = &self.project {
                ensure!(
                    p.scene_source(id)?.digest == s.digest,
                    "工程场景请引用同一工程中保存的效果"
                );
            } else {
                if let Some(old) = self.lib.get(id) {
                    ensure!(
                        old.digest == s.digest && old.policy == s.policy,
                        "同 ID 已引用另一份效果"
                    );
                }
                self.lib.insert(id.into(), Arc::new(s));
            }
            let before = self.doc.clone();
            self.add(id)?;
            self.record(before, false);
        } else {
            self.action(Action::Open(path));
        }
        Ok(())
    }
    fn draw(&mut self, ctx: &egui::Context, invert: bool) {
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(res) => {
                    self.job = None;
                    if let Some(s) = self.message(res) {
                        self.note = s;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.job = None;
                    self.error = Some("导出线程中断".into());
                }
                _ => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        self.poll_plan(ctx);
        self.poll_observer(ctx);
        if let Some(mut editor) = self.trial.take() {
            match editor.draw(ctx, &self.root, invert) {
                None => self.trial = Some(editor),
                Some(true) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Some(false) => {
                    if editor.project.is_some() {
                        self.project = editor.project;
                    }
                    self.do_action(Action::Home);
                    self.recents();
                    ctx.request_repaint();
                }
            }
            return;
        }
        if let Some(mut editor) = self.fight.take() {
            match editor.draw(ctx, &self.root, invert) {
                None => self.fight = Some(editor),
                Some(true) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Some(false) => {
                    self.do_action(Action::Home);
                    self.recents();
                    ctx.request_repaint();
                }
            }
            return;
        }
        if let Some(mut editor) = self.joint.take() {
            match editor.draw(ctx, &self.root, invert) {
                None => self.joint = Some(editor),
                Some(true) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Some(false) => {
                    self.do_action(Action::Home);
                    self.recents();
                    ctx.request_repaint();
                }
            }
            return;
        }
        if let Some(mut editor) = self.skill.take() {
            match editor.draw(ctx, &self.root, invert) {
                None => self.skill = Some(editor),
                Some(exit) => {
                    if editor.project.is_some() {
                        self.project = editor.project;
                    }
                    if exit {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.do_action(Action::Home);
                        self.recents();
                        ctx.request_repaint();
                    }
                }
            }
            return;
        }
        if let Some(mut editor) = self.flight.take() {
            match editor.draw(ctx, &self.root, invert) {
                None => self.flight = Some(editor),
                Some(false) => {
                    self.do_action(Action::Home);
                    self.recents();
                    ctx.request_repaint();
                }
                Some(true) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
            return;
        }
        if self.desk.is_some() {
            self.draw_desk(ctx, invert);
            return;
        }
        if let Some(mut arena) = self.arena.take() {
            match arena.draw(ctx, invert, &self.root) {
                None => self.arena = Some(arena),
                Some(exit) => {
                    if exit {
                        if self.dirty() || self.job.is_some() || self.observer.busy() {
                            self.action(Action::Exit);
                            self.guard(ctx);
                        } else {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    ctx.request_repaint();
                }
            }
            return;
        }
        let was_rendering = self.render;
        if self.pending.is_none() && self.stage.draft.is_none() {
            if self.render {
                self.textures
                    .get_or_insert_with(|| render::Materials::new(ctx))
                    .material(ctx);
            } else if let Some(p) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                let r = self.dropped(p);
                self.message(r);
            }
            if self.step != Step::Welcome && !ctx.wants_keyboard_input() {
                let key = |k| ctx.input(|i| i.key_pressed(k));
                use egui::Key;
                if key(Key::F6) || (self.render && key(Key::Escape)) {
                    self.toggle_render();
                }
                if key(Key::Space) {
                    self.play();
                }
                if key(Key::ArrowLeft) {
                    self.stop(self.tick.saturating_sub(1));
                }
                if key(Key::ArrowRight) {
                    self.stop(self.tick + 1);
                }
                if !self.render && ctx.input(|i| i.modifiers.command) {
                    if key(Key::S) {
                        let r = self.save();
                        self.message(r);
                    }
                    if key(Key::Z) {
                        self.history(!ctx.input(|i| i.modifiers.shift));
                    }
                    if key(Key::Y) {
                        self.history(false);
                    }
                }
            }
        }
        if self.running {
            let dt = (self.clock.elapsed().as_millis() / 50) as u32;
            if dt > 0 {
                self.clock += Duration::from_millis(dt as u64 * 50);
                if self.stage_mode() && !self.stage.history.is_empty() {
                    self.advance_trial(dt);
                } else {
                    self.advance_scene(dt);
                }
            }
            ctx.request_repaint_after(Duration::from_millis(12));
        }
        if self.step == Step::Welcome {
            self.welcome(ctx);
        } else if self.render {
            egui::TopBottomPanel::top("screen-header").show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.colored_label(MINT, "MCFX  /  主轨");
                    ui.separator();
                    self.screen_modes(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if accent(ui, "返回编辑  Esc") {
                            self.toggle_render();
                        }
                        if ui.button("复位镜头").clicked() {
                            self.camera = self.default_camera();
                        }
                        if self.render {
                            self.textures
                                .get_or_insert_with(|| render::Materials::new(ctx))
                                .menu(ui);
                        }
                    });
                });
            });
            egui::TopBottomPanel::bottom("screen-footer").show(ctx, |ui| {
                if let Some(m) = &self.textures
                    && !m.error.is_empty()
                {
                    ui.colored_label(AMBER, &m.error);
                }
                ui.horizontal(|ui| {
                    self.transport(ui);
                    if self.stage_mode() {
                        self.live_buttons(ui);
                    }
                    ui.spacing_mut().slider_width = (ui.available_width() - 24.).max(100.);
                    if ui
                        .add(
                            egui::Slider::new(&mut self.tick, 0..=self.doc.duration_ticks - 1)
                                .show_value(false),
                        )
                        .changed()
                    {
                        self.stop(self.tick);
                    }
                });
            });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(DEEP))
                .show(ctx, |ui| self.viewport(ui, invert, true));
        } else {
            self.navigation(ctx);
            if self.step != Step::Welcome {
                let publishing = self.step == Step::Publish && self.project.is_some();
                let observing = self.step == Step::Review && self.observer.open;
                if !publishing && !observing {
                    self.analyze(ctx);
                }
                let before = self.doc.clone();
                if !was_rendering && self.stage.draft.is_none() {
                    self.clip_keys(ctx);
                }
                egui::TopBottomPanel::bottom("scene-status")
                    .exact_height(32.)
                    .show(ctx, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.colored_label(
                                MINT,
                                if let Some(p) = &self.project {
                                    p.label.as_str()
                                } else {
                                    "独立场景"
                                },
                            );
                            ui.separator();
                            if self.job.is_some() || self.observer.busy() {
                                ui.spinner();
                            }
                            let msg = self.error.as_ref().unwrap_or(&self.note);
                            let color = if self.error.is_some() {
                                Color32::LIGHT_RED
                            } else {
                                DIM
                            };
                            ui.add(egui::Label::new(RichText::new(msg).color(color)).truncate())
                                .on_hover_text(msg);
                        });
                    });
                if publishing {
                    self.release_page(ctx);
                } else if observing {
                    self.observer_page(ctx);
                } else {
                    egui::SidePanel::right("scene-panel")
                        .exact_width(if ctx.content_rect().width() < 1050. {
                            286.
                        } else {
                            324.
                        })
                        .resizable(false)
                        .frame(egui::Frame::NONE.fill(BG).inner_margin(14.))
                        .show(ctx, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt(self.step as u8)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width().max(20.));
                                    self.inspector(ui);
                                    ui.add_space(20.);
                                });
                        });
                    self.timeline(ctx);
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(DEEP))
                        .show(ctx, |ui| self.viewport(ui, invert, false));
                }
                self.record(before, ctx.input(|i| i.pointer.primary_down()));
            }
        }
        self.stage_dialog(ctx);
        self.guard(ctx);
    }
}
impl Studio {
    pub(super) fn workflow(&mut self, path: Option<PathBuf>) -> Result<()> {
        let mut flow = Flow::start(self.root.clone(), self.workspace.project.clone())?;
        if let Some(p) = path {
            flow.open(&p)?;
        }
        self.running = false;
        self.workflow = Some(flow);
        Ok(())
    }
    pub(super) fn draw_flow(&mut self, ctx: &egui::Context) {
        let mut flow = self.workflow.take().unwrap();
        flow.draw(ctx, self.invert_x);
        if std::mem::take(&mut flow.batch.blank) && flow.pending.is_none() {
            self.request(Pending::Document(assembly::blank()));
            ctx.request_repaint();
            return;
        }
        if std::mem::take(&mut flow.batch.edit_source) && flow.pending.is_none() {
            self.workflow = Some(flow);
            if let Err(e) = self.enter_pattern() {
                self.workflow.as_mut().unwrap().error = Some(format!("打开 Pattern 失败  {e:#}"));
            }
            ctx.request_repaint();
            return;
        }
        if !flow.back {
            self.workflow = Some(flow);
            return;
        }
        if let Some(p) = flow.project {
            if let Err(e) = self.connect(&p.root) {
                flow.project = Some(p);
                flow.error = Some(format!("无法连接工程  {e:#}"));
                flow.back = false;
                flow.lesson = false;
                flow.direct_file = None;
                self.workflow = Some(flow);
                return;
            }
        } else if self.workspace.project.is_some() {
            self.workspace = project_ui::Workspace {
                id: self.doc["id"].as_str().unwrap_or_default().into(),
                ..Default::default()
            };
            self.message = "当前效果已切换至独立编辑".into();
        }
        if flow.lesson {
            self.workspace.visible = false;
            self.request(Pending::Lesson);
        }
        if let Some(p) = flow.direct_file {
            let read = || -> Result<Vec<u8>> { Ok(fs::read(&p)?) };
            match read() {
                Ok(data) if p.extension().is_some_and(|v| v == "svg") => {
                    self.start_svg(data, p.display().to_string())
                }
                Ok(data) if p.to_string_lossy().ends_with(".mcfx.json") => match Policy::beside(&p)
                {
                    Ok(policy) => self.request(Pending::Configured(data, policy)),
                    Err(e) => self.message = e.to_string(),
                },
                Ok(data) => self.request(Pending::Document(data)),
                Err(e) => self.message = e.to_string(),
            }
        }
        ctx.request_repaint();
    }
    #[cfg(test)]
    pub(super) fn demo_frame(&mut self, tab: &str, t: u32) -> Result<()> {
        if tab == "lesson" {
            return self.begin_lesson();
        }
        self.workflow(None)?;
        let flow = self.workflow.as_mut().unwrap();
        if tab.starts_with("slip") {
            let mut ed = trial::Editor::new(
                mcfx::trial::Trial::slip(
                    if tab == "slip" { 1 } else { 3 },
                    mcfx::accord::Policy::Fair,
                ),
                None,
                &flow.root,
            )?;
            ed.t = t;
            flow.trial = Some(ed);
            return Ok(());
        }
        if tab.starts_with("bounds") {
            let mut ed = trial::Editor::new(
                mcfx::trial::Trial::bounds(
                    if tab == "bounds" { 1 } else { 3 },
                    mcfx::accord::Policy::Fair,
                ),
                None,
                &flow.root,
            )?;
            ed.t = t;
            flow.trial = Some(ed);
            return Ok(());
        }
        if tab.starts_with("evade") {
            let mut ed = trial::Editor::new(
                mcfx::trial::Trial::evade(
                    if tab == "evade" { 2 } else { 4 },
                    mcfx::accord::Policy::Fair,
                ),
                None,
                &flow.root,
            )?;
            ed.t = t;
            flow.trial = Some(ed);
            return Ok(());
        }
        if tab.starts_with("clash") {
            let mut e = trial::Editor::new(
                mcfx::trial::Trial::clash(
                    if tab == "clash" { 2 } else { 4 },
                    mcfx::accord::Policy::Fair,
                ),
                None,
                &flow.root,
            )?;
            e.t = t;
            if tab == "clashrules" {
                e.page = 1;
            }
            flow.trial = Some(e);
            return Ok(());
        }
        if tab.starts_with("trial") {
            let mut e = trial::Editor::new(
                mcfx::trial::Trial::demo(
                    if tab == "trial" { 4 } else { 1 },
                    mcfx::accord::Policy::Fair,
                ),
                None,
                &flow.root,
            )?;
            e.t = t;
            e.page = usize::from(tab != "trial");
            flow.trial = Some(e);
            return Ok(());
        }
        if tab.starts_with("melee") {
            let mut e = melee::Editor::new(
                mcfx::melee::Melee::demo(
                    if tab == "melee" { 4 } else { 2 },
                    mcfx::accord::Policy::Fair,
                ),
                &flow.root,
            )?;
            e.t = t;
            flow.fight = Some(e);
            return Ok(());
        }
        if tab.starts_with("accord") {
            let mut e = accord::Editor::new(
                mcfx::accord::Accord::demo(
                    if tab == "accord" { 3 } else { 4 },
                    mcfx::accord::Policy::Fair,
                ),
                None,
                &flow.root,
            )?;
            e.t = t;
            flow.joint = Some(e);
            return Ok(());
        }
        if tab.starts_with("skill") {
            let mut editor = skill::StudioSkill::new(
                if matches!(tab, "skillveil" | "skillbench") {
                    mcfx::skill::Skill::veil(if tab == "skillbench" { 1 } else { 4 }, 2)
                } else if tab.starts_with("skillshade") {
                    mcfx::skill::Skill::shade(4)
                } else if tab.starts_with("skilltemper") {
                    mcfx::skill::Skill::temper(4)
                } else if tab.starts_with("skillbreach") {
                    mcfx::skill::Skill::breach(4)
                } else {
                    mcfx::skill::Skill::frost(0)
                },
                None,
                &flow.root,
            )?;
            if tab.starts_with("skillbreach") {
                editor.demo_debug(tab);
            }
            editor.watch = matches!(tab, "skilltemper" | "skillshade" | "skillveil");
            if tab == "skillbench" {
                editor.demo_bench();
            }
            editor.t = t;
            flow.skill = Some(editor);
            return Ok(());
        }
        if tab.starts_with("flight") {
            flow.flight = Some(flight::StudioFlight::demo(tab, t, &flow.root)?);
            return Ok(());
        }
        if tab.starts_with("hunt") || tab.starts_with("practice") || tab.starts_with("training") {
            return flow.practice_demo(tab, t);
        }
        if matches!(tab, "eclipse" | "landing" | "eclipseplay" | "landingplay") {
            let mut arena = arena::Arena::sample(tab.starts_with("landing"), &flow.root)?;
            arena.demo(t, tab.ends_with("play"))?;
            flow.arena = Some(arena);
            return Ok(());
        }
        if tab.starts_with("verdict") {
            flow.verdict()?;
            if tab == "verdictconfig" {
                flow.configure(0);
            }
            if tab == "verdictplay" {
                flow.toggle_render();
            }
            let id = std::env::var("MCFX_DEMO").unwrap_or("normal".into());
            flow.launch(Some(id), 0);
            flow.advance_trial(t);
            flow.running = false;
            return Ok(());
        }
        if matches!(
            tab,
            "astral" | "astralplay" | "astralloop" | "patternsource"
        ) {
            flow.astral()?;
            flow.stop(t);
            if tab == "astralplay" {
                flow.toggle_render();
            }
            if tab == "astralloop" {
                flow.batch.range = Some([91, 166]);
                flow.batch.looping = true;
            }
            if tab == "patternsource" {
                self.enter_pattern()?;
            }
            return Ok(());
        }
        if matches!(tab, "resonance" | "segments" | "observer") {
            flow.resonance()?;
            flow.stop(t);
            if tab == "observer" {
                flow.move_to(Step::Review);
                let path = PathBuf::from(
                    std::env::var_os("MCFX_OBSERVER_PROFILE").context("缺少 profile.zip")?,
                );
                flow.observer.preview(path, t)?;
            }
            if tab == "segments" {
                flow.lab.panel = 2;
            }
            return Ok(());
        }
        if tab == "release" {
            let root = std::env::var_os("MCFX_PREVIEW_PROJECT").context("须提供示例工程")?;
            flow.open(&PathBuf::from(root).join("content/mcfx-scenes/twins_smart.scene.json"))?;
            flow.move_to(Step::Publish);
            flow.preview_publication()?;
            return Ok(());
        }
        if tab == "patterns" {
            let mut d = Scene::empty("mix");
            d.label = "主轨练习".into();
            flow.reset(d, Library::new(), Step::Time);
            for (start, ids) in [
                (0, ["bloom", "glyph"]),
                (10, ["rise", "fall"]),
                (74, ["fall", "burst"]),
            ] {
                flow.stop(start);
                flow.add(ids[0])?;
                flow.splice(Some(ids[1]), false)?;
            }
            flow.selected = 0;
            flow.lab.next = "glyph".into();
            flow.lab.snap = 5;
            flow.camera.target[1] = 2.0;
            flow.camera.zoom *= 0.9;
            flow.stop(t);
            flow.note =
                "拖到轨道名接续，拖到轨内插入。重叠片段自动分行，Shift + 滚轮左右移动。".into();
            return Ok(());
        }
        if tab.starts_with("twin") {
            let idx = match tab {
                "twinshift" => 1,
                "twinsmart" => 2,
                _ => 0,
            };
            flow.twins(idx)?;
            flow.stop(t);
            if matches!(tab, "twincompare" | "twinreview" | "twinviews") {
                flow.move_to(Step::Review);
                flow.set_plan(lab::Proposal::new(&flow.doc, &flow.lib)?);
                flow.mix = Some(Mix::at(&flow.doc, &flow.lib, flow.viewer())?);
                flow.suggestion = Some(Mix::at(
                    &flow.lab.plan.as_ref().unwrap().candidate,
                    &flow.lib,
                    flow.viewer(),
                )?);
                if tab == "twincompare" {
                    flow.begin_compare();
                }
                if tab == "twinviews" {
                    flow.lab.tab = 2;
                }
            } else if tab == "twintime" {
                flow.move_to(Step::Time);
            } else {
                flow.toggle_render();
            }
            return Ok(());
        }
        if tab != "welcome" {
            let doc = Scene::parse(SKY)?;
            let lib = doc.load(builtin)?;
            flow.reset(doc, lib, Step::Pick);
            let step = match tab {
                "place" => Step::Place,
                "library" => Step::Pick,
                "review" => Step::Review,
                "publish" => Step::Publish,
                _ => Step::Time,
            };
            flow.move_to(step);
            if matches!(step, Step::Review | Step::Publish) {
                flow.mix = Some(Mix::new(&flow.doc, &flow.lib, Some(8.))?);
            }
            flow.stop(t);
            flow.selected = 1;
            if tab == "movie" {
                flow.toggle_render();
            }
            if tab == "review" {
                flow.recommend()?;
            }
        }
        Ok(())
    }
}
impl Studio {
    pub(super) fn begin_lesson(&mut self) -> Result<()> {
        let mut d: Value = serde_json::from_slice(&new_project())?;
        d["id"] = json!("halo");
        d["label"] = json!("光环");
        if let Some(p) = &self.workspace.project
            && p.effects.iter().any(|id| id == "halo")
            && let Some(n) = (2..10000).find(|n| !p.effects.contains(&format!("halo_{n}")))
        {
            d["id"] = json!(format!("halo_{n}"));
        }
        self.load(&serde_json::to_vec(&d)?)?;
        self.lesson = Some(0);
        self.workspace.visible = false;
        self.running = false;
        self.seek(18);
        self.motion_tab = false;
        self.editor.observe = true;
        self.camera.pitch = 1.03;
        self.message = "在右侧调节半径和颜色。遇到不熟悉的参数，可以保留默认值。".into();
        Ok(())
    }
    fn carry_to_scene(&mut self) -> Result<()> {
        ensure!(self.can_render(), "请先结束当前编辑操作");
        self.save_current(false)?;
        let id = self.doc["id"].as_str().context("缺少效果 ID")?;
        let source = Source::new(id, source_bytes(&self.doc)?, self.perf.policy.clone())?;
        let mut scene = Scene::empty(&format!("{}_scene", &id[..id.len().min(42)]));
        scene.duration_ticks = source.duration();
        scene.label = format!(
            "{} · 组合",
            source.label.chars().take(42).collect::<String>()
        );
        let mut flow = Flow::start(self.root.clone(), self.workspace.project.clone())?;
        flow.reset(
            scene,
            Library::from([(id.to_string(), Arc::new(source))]),
            Step::Pick,
        );
        flow.add(id)?;
        flow.stop(self.tick);
        flow.camera = self.camera;
        flow.note = "原效果已保存。继续添加其他效果，或从「排时间」开始。".into();
        self.running = false;
        self.lesson = None;
        self.workflow = Some(flow);
        Ok(())
    }
    pub(super) fn start_composition(&mut self) {
        if let Err(e) = self.carry_to_scene() {
            self.message = format!("加入场景失败  {e:#}");
        }
    }
    pub(super) fn lesson_bar(&mut self, ctx: &egui::Context, history: &mut Option<bool>) {
        use super::animation::Preset;
        let pages = [
            (
                "画光环",
                "从一个圆环开始。调整半径和颜色，再叠加内侧星形。",
                Tab::Draw,
            ),
            (
                "做动画",
                "点「法阵展开」预览参数，应用后按空格播放。",
                Tab::Animate,
            ),
            (
                "看效果",
                "按 F6 观察运动，Esc 返回。右侧显示单实例命令预算。",
                Tab::Budget,
            ),
            (
                "用到场景",
                "保存你的光环，自动把它作为第一条轨道加入新场景。",
                Tab::Home,
            ),
        ];
        let mut page = self.lesson.unwrap_or(0);
        let mut full = false;
        let mut compose = false;
        egui::TopBottomPanel::top("lesson")
            .exact_height(108.)
            .frame(
                egui::Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16, 14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("开始").clicked() {
                        self.request(Pending::Flow(None));
                    }
                    ui.colored_label(MINT, "光环入门");
                    for (i, (title, _, _)) in pages.iter().enumerate() {
                        ui.selectable_value(&mut page, i, format!("{}  {title}", i + 1));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        full = ui.button("全部工具").clicked();
                        if ui
                            .add_enabled(!self.undo.is_empty(), Button::new("撤销"))
                            .clicked()
                        {
                            *history = Some(true);
                        }
                        if self.dirty() {
                            ui.colored_label(AMBER, "未保存");
                        }
                    });
                });
                ui.add_space(5.);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(pages[page].1);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if page == 3 {
                            compose = accent(ui, "保存并放入场景");
                        } else if accent(ui, "下一步") {
                            page += 1;
                        }
                        match page {
                            0 => {
                                if ui.button("叠加星形").clicked() {
                                    let mut star = layers::layer("polygon", 60);
                                    star["source"]["settings"]["radius"]["const"] = json!(1.62);
                                    star["output"]["config"]["color"]["const"] =
                                        json!([1., 0.66, 0.17]);
                                    self.add_art(star);
                                }
                            }
                            1 => {
                                if ui.button("法阵展开").clicked() {
                                    self.prepare_preset(Preset::Bloom);
                                }
                            }
                            2 => {
                                if ui.button("渲染   F6").clicked() {
                                    self.start_render(ctx);
                                }
                            }
                            _ => {
                                if ui.button("只保存效果").clicked() {
                                    self.save_button(false);
                                }
                            }
                        }
                    });
                });
            });
        if self.lesson != Some(page) {
            self.choose_tab(pages[page].2);
            self.tools.load = page == 2;
            self.motion_tab = false;
            self.lesson = Some(page);
            self.message = pages[page].1.into();
        }
        if full {
            self.lesson = None;
        }
        if compose {
            self.start_composition();
        }
    }
}

#[cfg(test)]
mod tests;
