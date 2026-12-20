//! Java 1.21.8 output capabilities and client-side estimates. Catalog entries
//! without a verified encoder are discoverable, never silently substituted.
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Params {
    #[default]
    Plain,
    Transition([f64; 3]),
    Alpha(f64),
    Resource(&'static str),
}
impl Params {
    pub fn plain(&self) -> bool {
        matches!(self, Self::Plain)
    }
}

pub const BLOCKS: &[&str] = &[
    "minecraft:stone",
    "minecraft:packed_ice",
    "minecraft:ice",
    "minecraft:glass",
    "minecraft:iron_block",
    "minecraft:amethyst_block",
    "minecraft:obsidian",
    "minecraft:redstone_block",
    "minecraft:diamond_block",
    "minecraft:glowstone",
    "minecraft:oak_planks",
    "minecraft:snow_block",
];
pub const ITEMS: &[&str] = &[
    "minecraft:iron_ingot",
    "minecraft:glowstone_dust",
    "minecraft:diamond",
    "minecraft:amethyst_shard",
    "minecraft:snowball",
    "minecraft:gold_nugget",
    "minecraft:redstone",
    "minecraft:blaze_powder",
    "minecraft:slime_ball",
    "minecraft:feather",
    "minecraft:ender_pearl",
    "minecraft:stick",
];

macro_rules! kinds {
    ($($k:ident,$id:literal,$title:literal,$family:literal,$rgb:expr,$life:expr,$layer:expr;)+) => {
        #[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd,Serialize)]
        #[repr(u8)]
        pub enum Kind { $(#[serde(rename= $id)] $k,)+ }
        impl Kind {
            pub const ALL: &'static [Kind]= &[$(Kind::$k,)+];
            pub fn id(self)->&'static str { match self {$(Self::$k=>concat!("minecraft:",$id),)+} }
            pub fn name(self)->&'static str { match self {$(Self::$k=>$title,)+} }
            pub fn group(self)->&'static str { match self {$(Self::$k=>$family,)+} }
            pub fn rgb(self)->[f64;3] { let hex:u32=match self {$(Self::$k=>$rgb,)+}; [16,8,0].map(|s|f64::from((hex>>s)&255u32)/255.) }
            pub fn max_age(self)->u8 {match self {$(Self::$k=>$life,)+}}
            pub fn queue(self)->usize {match self {$(Self::$k=>$layer,)+}}
        }
    }
}
kinds! {
    Dust,"dust","彩色粉尘","基础",0x5de7d5,40,0;
    EndRod,"end_rod","末地烛","基础",0xfff8ed,71,1;
    Transition,"dust_color_transition","渐变粉尘","基础",0xff763f,40,0;
    Flame,"flame","火焰","火焰",0xff9c38,44,0;
    Soul,"soul_fire_flame","灵魂火焰","火焰",0x4be6fa,44,0;
    SmallFlame,"small_flame","小火苗","火焰",0xffcb58,44,0;
    Smoke,"smoke","烟雾","烟雾",0x797574,40,0;
    LargeSmoke,"large_smoke","大团烟","烟雾",0x77716c,100,0;
    WhiteSmoke,"white_smoke","白烟","烟雾",0xd5dddf,40,0;
    Crit,"crit","暴击火花","战斗",0xf8cf92,20,0;
    Enchanted,"enchanted_hit","附魔命中","战斗",0x69f2ee,20,0;
    Spark,"electric_spark","电火花","战斗",0x86edff,3,1;
    Snow,"snowflake","雪花","自然",0xdaf1ff,100,0;
    Sweep,"sweep_attack","横扫剑气","战斗",0xffffff,4,0;
    Cloud,"cloud","云团","烟雾",0xe4e8ec,100,1;
    Poof,"poof","消散烟尘","烟雾",0xe4dbd4,100,0;
    Entity,"entity_effect","药水粒子","魔法",0xa586ff,40,1;
    Flash,"flash","瞬间闪光","魔法",0xffda8b,4,1;
    Block,"block","方块碎屑","碎片",0xafafb0,40,2;
    Item,"item","物品碎屑","碎片",0xe4ebed,40,2;
}
pub const QUEUES: [&str; 3] = ["不透明", "半透明", "地形"];
pub fn catalog() -> &'static [Value] {
    static CATALOG: OnceLock<Vec<Value>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut v: Value =
            serde_json::from_str(include_str!("../data/particles-1.21.8.json")).unwrap();
        serde_json::from_value(v["particles"].take()).unwrap()
    })
}
/// Columns per age: surviving fraction, drift Y, travel per unit velocity,
/// billboard size, alpha and RGB. Only aggregate probe readings, no sprites.
#[derive(serde::Deserialize)]
pub struct Calibration {
    pub queue: usize,
    pub sampled: u32,
    pub ages: Vec<[f32; 8]>,
}
impl Kind {
    pub fn profile(self) -> &'static Calibration {
        static TABLE: OnceLock<Vec<Calibration>> = OnceLock::new();
        &TABLE.get_or_init(|| {
            let mut m: std::collections::BTreeMap<String, Calibration> =
                serde_json::from_str(include_str!("../data/preview-1.21.8.json")).unwrap();
            Self::ALL
                .iter()
                .map(|k| m.remove(k.id()).unwrap())
                .collect()
        })[self as usize]
    }
    pub fn survival(self, age: usize) -> f64 {
        self.profile().ages.get(age).map_or(0., |p| f64::from(p[0]))
    }
    pub fn find(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.id() == id)
    }
    pub fn dust(self) -> bool {
        matches!(self, Self::Dust | Self::Transition)
    }
    pub fn tint(self) -> bool {
        self.dust() || matches!(self, Self::Entity | Self::Flash)
    }
    pub fn resources(self) -> &'static [&'static str] {
        match self {
            Self::Block => BLOCKS,
            Self::Item => ITEMS,
            _ => &[],
        }
    }
    pub fn config(self) -> Value {
        match self {
            Self::Block => json!({"block_state":{"const":BLOCKS[0]}}),
            Self::Item => json!({"item":{"const":ITEMS[0]}}),
            Self::Entity | Self::Flash => {
                json!({"color":{"const":self.rgb()},"alpha":{"const":1.}})
            }
            Self::Dust => json!({"color":{"const":self.rgb()},"scale":{"const":1.}}),
            Self::Transition => {
                json!({"color":{"const":self.rgb()},"to_color":{"const":[0.25,0.54,1.0]},"scale":{"const":1.}})
            }
            _ => Value::Null,
        }
    }
}
