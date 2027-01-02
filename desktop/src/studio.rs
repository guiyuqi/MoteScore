mod animation;
mod cadence;
mod clip_library;
mod clips;
mod contact;
mod continuity;
mod dynamics;
mod emission_ui;
mod flow;
mod focus;
mod groups;
mod guard;
mod recovery;
mod ride;
pub(crate) use recovery::Application;
mod key_selection;
mod load_chart;
mod performance;
mod release_ui;
use mcfx::quality::{Policy, sidecar};
mod sheet;
use groups::{Arrangement, Node};
#[cfg(test)]
mod interactions;
mod ribbon;
mod timeline;
use animation::{Animation, Track};
use guard::Pending;
use ribbon::Tab;
mod assembly;
mod bones;
mod brush;
#[cfg(test)]
mod creation;
mod folds;
mod forms;
mod import;
mod ink_ui;
mod layers;
mod material;
mod motion_ui;
mod palette;
mod particles;
mod pen;
mod pen_assets;
mod pen_examples;
mod project_ui;
mod render;
mod sculpt;
mod sketch;
mod streams;
mod svg;
mod trajectory;
mod viewport;
use crate::view::{Camera, Pipeline};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Button, Color32, RichText, Stroke, Ui, Vec2};
use mcfx::{effect::Effect, pack};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

fn brush_preview(id: &str) -> Option<u32> {
    match id {
        "dian69" | "bai69" => Some(141),
        "koi_a" | "koi_b" => Some(151),
        "koi_c" => Some(152),
        "red69" => Some(122),
        "tri69" => Some(123),
        "mist69" => Some(129),
        "moon69" => Some(216),
        _ => None,
    }
}

fn pen_preview(id: &str) -> Option<u32> {
    match id {
        "skim93" | "touch93" => Some(102),
        "tap93" | "pair93" | "chime93" => Some(120),
        "yz93_a" | "yz93_b" | "yz93_c" => Some(122),
        "wing92" => Some(105),
        "split92" => Some(153),
        "arc92" | "fork92" => Some(120),
        "join92" => Some(192),
        "sy92_a" | "sy92_b" | "sy92_c" => Some(195),
        "flock90" | "solo90" => Some(66),
        "swal91" => Some(66),
        "pass91" => Some(90),
        "yield91" | "meet91" => Some(120),
        "ring91" => Some(60),
        "gy91_a" | "gy91_b" | "gy91_c" => Some(135),
        "boat90" | "gust90" => Some(120),
        "line90" => Some(48),
        "hc90_a" | "hc90_b" | "hc90_c" => Some(147),
        "bloom89" | "bud89" => Some(165),
        "light89" | "wave89" => Some(135),
        "open89" => Some(120),
        "pf89_a" | "pf89_b" | "pf89_c" => Some(183),
        "puff88" | "tuft88" | "hl88_a" | "hl88_b" | "hl88_c" => Some(183),
        "ink88" | "lamp88" | "bend88" => Some(135),
        "hall87" | "gust87" | "chm87_a" | "chm87_b" | "chm87_c" => Some(183),
        "air87" | "fade87" | "relay87" => Some(135),
        "bell86" | "tone86" | "shw86_a" | "shw86_b" | "shw86_c" => Some(183),
        "drive86" | "share86" | "tempo86" => Some(135),
        "rain85" | "drop85" | "dew85_a" | "dew85_b" | "dew85_c" => Some(183),
        "chime85" | "trio85" | "pace85" => Some(135),
        "pearl84" | "skip84" | "win84_a" | "win84_b" | "win84_c" => Some(183),
        "tip84" | "three84" | "heft84" => Some(135),
        "skiff83" | "dip83" => Some(183),
        "join83" | "flap83" => Some(117),
        "pond83" => Some(171),
        "fly83_a" | "fly83_b" | "fly83_c" => Some(210),
        "ferry82" => Some(210),
        "mote82" => Some(126),
        "glow82" | "warm82" => Some(102),
        "touch82" => Some(135),
        "den82_a" | "den82_b" | "den82_c" => Some(167),
        "lamp81" | "wick81" => Some(142),
        "pool81" => Some(85),
        "hues81" | "gaze81" => Some(132),
        "qiu81_a" | "qiu81_b" | "qiu81_c" => Some(167),
        "maple80" | "red80" => Some(167),
        "link80" | "relay80" => Some(102),
        "vein80" => Some(136),
        "ju80_a" | "ju80_b" | "ju80_c" => Some(173),
        "frost79" | "petal79" => Some(181),
        "pin79" | "touch79" | "tint79" => Some(102),
        "lu79_a" | "lu79_b" | "lu79_c" => Some(142),
        "snow78" | "ear78" => Some(142),
        "sync78" | "wave78" | "shed78" => Some(102),
        "zhu78_a" | "zhu78_b" | "zhu78_c" => Some(154),
        "reed77" | "sprig77" => Some(154),
        "liu77_a" | "liu77_b" | "liu77_c" => Some(132),
        "bend77" | "trio77" | "drift77" => Some(96),
        "willow" | "twig76" => Some(164),
        "slow76" | "turn76" | "lend76" => Some(96),
        "liu_a" | "liu_b" | "liu_c" => Some(250),
        "kite75" | "silk75" => Some(164),
        "line75" | "pair75" | "blank75" => Some(96),
        "fin_a" | "fin_b" | "fin_c" => Some(250),
        "yue74" | "yi74" => Some(164),
        "line74" | "dash74" | "share74" => Some(96),
        "fish_a" | "fish_b" | "fish_c" => Some(254),
        "hui73" | "hua73" => Some(232),
        "thin73" => Some(96),
        "tip73" => Some(122),
        "loan73" => Some(145),
        "edge_a" | "edge_b" | "edge_c" => Some(254),
        "yan72" | "lue72" => Some(232),
        "dash72" => Some(101),
        "flick72" => Some(108),
        "pace72" => Some(85),
        "swift_a" | "swift_b" | "swift_c" | "swift_d" => Some(253),
        "xing71" => Some(212),
        "lv71" => Some(132),
        "lan_a" | "lan_b" | "lan_c" | "lan70" => Some(206),
        "join71" | "gap71" | "edge71" => Some(102),
        "rush_b" | "rush_c" => Some(152),
        "ye70" => Some(132),
        "dian_a" | "dian_b" | "dian_c" => Some(141),
        "line70" => Some(90),
        "press70" => Some(100),
        "light70" => Some(98),
        _ => None,
    }
}

fn mirror_preview(id: &str) -> Option<u32> {
    if let Some(tick) = pen_preview(id) {
        return Some(tick);
    }
    if let Some(tick) = brush_preview(id) {
        return Some(tick);
    }
    if let Some(tick) = focus::vision::preview_tick(id) {
        return Some(tick);
    }
    match id {
        "flow67" => Some(211),
        "pass67" | "meet67" => Some(218),
        "line67" => Some(201),
        "queue67" => Some(205),
        "deng_a" | "deng_b" | "deng_c" => Some(216),
        "deng66" | "ring66" => Some(207),
        "dual66" => Some(219),
        "bank66" => Some(187),
        "bin_a" | "bin_b" | "bin_c" | "depth66" => Some(211),
        "bin65" | "duo65" => Some(214),
        "hua_a" | "hua_b" | "hua_c" => Some(211),
        "pair65" => Some(209),
        "space65" => Some(204),
        "late65" => Some(143),
        "hua64" => Some(151),
        "lot_a" | "lot_b" | "lot_c" => Some(143),
        "chu64" => Some(154),
        "ripple6" => Some(42),
        "petal64" => Some(43),
        "star64" => Some(60),
        "slian" => Some(145),
        "pour_a" | "pour_b" | "pour_c" => Some(144),
        "yiban" => Some(154),
        "ring63" => Some(43),
        "mark63" => Some(64),
        "silk63" => Some(63),
        "tingzhu" => Some(110),
        "yiqing" => Some(95),
        "slip_a" | "slip_b" => Some(51),
        "slip_c" => Some(88),
        "edge62" => Some(44),
        "spin62" => Some(56),
        "flow62" => Some(83),
        "yanyu" => Some(102),
        "yudi" => Some(81),
        "pond_a" | "pond_b" | "pond_c" => Some(85),
        "wall61" => Some(24),
        "slip61" => Some(51),
        "leaf61" => Some(92),
        "dianbo" => Some(146),
        "yidi" => Some(162),
        "xy_a" | "xy_b" | "xy_c" => Some(143),
        "spark60" => Some(52),
        "rain60" => Some(59),
        "veil60" => Some(109),
        "xianyue" | "yuebai" => Some(88),
        "mingzhu" | "mz_a" | "mz_b" => Some(141),
        "lamp59" => Some(76),
        "stars59" | "bird59" => Some(92),
        _ => None,
    }
}

const HUIFENG: &[u8] = include_bytes!("../../examples/huifeng.mcfx.json");
const BREEZE: &[u8] = include_bytes!("../../examples/breeze.mcfx.json");
const ORBS: &[u8] = include_bytes!("../../examples/orbs.mcfx.json");
const ORBS_A: &[u8] = include_bytes!("../../examples/orbs_a.mcfx.json");
const ORBS_B: &[u8] = include_bytes!("../../examples/orbs_b.mcfx.json");
const WIND58: &[u8] = include_bytes!("../../examples/wind58.mcfx.json");
const LEAF58: &[u8] = include_bytes!("../../examples/leaf58.mcfx.json");
const PULL58: &[u8] = include_bytes!("../../examples/pull58.mcfx.json");
const YUYU: &[u8] = include_bytes!("../../examples/yuyu.mcfx.json");
const SHUYU: &[u8] = include_bytes!("../../examples/shuyu.mcfx.json");
const BEADS: &[u8] = include_bytes!("../../examples/beads.mcfx.json");
const BEADS_A: &[u8] = include_bytes!("../../examples/beads_a.mcfx.json");
const BEADS_B: &[u8] = include_bytes!("../../examples/beads_b.mcfx.json");
const POP57: &[u8] = include_bytes!("../../examples/pop57.mcfx.json");
const EMBER57: &[u8] = include_bytes!("../../examples/ember57.mcfx.json");
const EDGE57: &[u8] = include_bytes!("../../examples/edge57.mcfx.json");
const LUOYU: &[u8] = include_bytes!("../../examples/luoyu.mcfx.json");
const YILING: &[u8] = include_bytes!("../../examples/yiling.mcfx.json");
const TUZHU: &[u8] = include_bytes!("../../examples/tuzhu.mcfx.json");
const TUZHU_A: &[u8] = include_bytes!("../../examples/tuzhu_a.mcfx.json");
const TUZHU_B: &[u8] = include_bytes!("../../examples/tuzhu_b.mcfx.json");
const LIUYU: &[u8] = include_bytes!("../../examples/liuyu.mcfx.json");
const YIHEN: &[u8] = include_bytes!("../../examples/yihen.mcfx.json");
const ORB: &[u8] = include_bytes!("../../examples/orb.mcfx.json");
const ORB_A: &[u8] = include_bytes!("../../examples/orb_a.mcfx.json");
const ORB_B: &[u8] = include_bytes!("../../examples/orb_b.mcfx.json");
const LUAN: &[u8] = include_bytes!("../../examples/luan.mcfx.json");
const SULING: &[u8] = include_bytes!("../../examples/suling.mcfx.json");
const WHELP: &[u8] = include_bytes!("../../examples/whelp.mcfx.json");
const WHELP_A: &[u8] = include_bytes!("../../examples/whelp_a.mcfx.json");
const WHELP_B: &[u8] = include_bytes!("../../examples/whelp_b.mcfx.json");
const CRANE: &[u8] = include_bytes!("../../examples/crane.mcfx.json");
const EGRET: &[u8] = include_bytes!("../../examples/egret.mcfx.json");
const GLANCE: &[u8] = include_bytes!("../../examples/glance.mcfx.json");
const GLANCEB: &[u8] = include_bytes!("../../examples/glanceb.mcfx.json");
const COIL: &[u8] = include_bytes!("../../examples/coil.mcfx.json");
const BRUSH: &[u8] = include_bytes!("../../examples/brush.mcfx.json");
const TIDE: &[u8] = include_bytes!("../../examples/tide.mcfx.json");
const TIDE_R: &[u8] = include_bytes!("../../examples/tide_r.mcfx.json");
const DRAGON: &[u8] = include_bytes!("../../examples/dragon.mcfx.json");
const INKLINE: &[u8] = include_bytes!("../../examples/inkline.mcfx.json");
const CARP: &[u8] = include_bytes!("../../examples/carp.mcfx.json");
const CARP_N: &[u8] = include_bytes!("../../examples/carp_n.mcfx.json");
const JIN_P: &[u8] = include_bytes!("../../examples/jin_p.mcfx.json");
const BAI_P: &[u8] = include_bytes!("../../examples/bai_p.mcfx.json");
const WAKE_P: &[u8] = include_bytes!("../../examples/wake_p.mcfx.json");
const JIN: &[u8] = include_bytes!("../../examples/jin.mcfx.json");
const BAI: &[u8] = include_bytes!("../../examples/bai.mcfx.json");
const WAKE: &[u8] = include_bytes!("../../examples/wake.mcfx.json");
const SHOAL: &[u8] = include_bytes!("../../examples/shoal.mcfx.json");
const KOI: &[u8] = include_bytes!("../../examples/koi.mcfx.json");
const NECTAR: &[u8] = include_bytes!("../../examples/nectar.mcfx.json");
const RIPPLE: &[u8] = include_bytes!("../../examples/starlet.mcfx.json");
const EDDY: &[u8] = include_bytes!("../../examples/eddy.mcfx.json");
const AROMA: &[u8] = include_bytes!("../../examples/aroma.mcfx.json");
const RAIN: &[u8] = include_bytes!("../../examples/rain.mcfx.json");
const TWINKLE: &[u8] = include_bytes!("../../examples/twinkle.mcfx.json");
const SCENT: &[u8] = include_bytes!("../../examples/scent.mcfx.json");
const METEOR: &[u8] = include_bytes!("../../examples/meteor.mcfx.json");
const VESPER: &[u8] = include_bytes!("../../examples/vesper.mcfx.json");
const ZEPHYR: &[u8] = include_bytes!("../../examples/zephyr.mcfx.json");
const EVER: &[u8] = include_bytes!("../../examples/ever.mcfx.json");
const SIX: &[u8] = include_bytes!("../../examples/six.mcfx.json");
const GLEAM: &[u8] = include_bytes!("../../examples/gleam.mcfx.json");
const ASTER: &[u8] = include_bytes!("../../examples/aster.mcfx.json");
const BOW: &[u8] = include_bytes!("../../examples/bow.mcfx.json");
const PEARL: &[u8] = include_bytes!("../../examples/pearl.mcfx.json");
const CROWN: &[u8] = include_bytes!("../../examples/crown.mcfx.json");
const LUNE: &[u8] = include_bytes!("../../examples/lune.mcfx.json");
const DEW: &[u8] = include_bytes!("../../examples/dew.mcfx.json");
const TEMPO: &[u8] = include_bytes!("../../examples/tempo.mcfx.json");
const EVEN: &[u8] = include_bytes!("../../examples/even.mcfx.json");
const LINE: &[u8] = include_bytes!("../../examples/line.mcfx.json");
const CHIME: &[u8] = include_bytes!("../../examples/chime.mcfx.json");
const RIVER: &[u8] = include_bytes!("../../examples/river.mcfx.json");
const REED: &[u8] = include_bytes!("../../examples/reed.mcfx.json");
const HOMEWARD: &[u8] = include_bytes!("../../examples/home.mcfx.json");
const DRIFT: &[u8] = include_bytes!("../../examples/drift.mcfx.json");
const FIREFLY: &[u8] = include_bytes!("../../examples/firefly.mcfx.json");
const EMBER: &[u8] = include_bytes!("../../examples/ember.mcfx.json");
const STARS: &[u8] = include_bytes!("../../examples/stars.mcfx.json");
const GILT: &[u8] = include_bytes!("../../examples/gilt.mcfx.json");
const FLECK: &[u8] = include_bytes!("../../examples/fleck.mcfx.json");
const SCALES: &[u8] = include_bytes!("../../examples/scales.mcfx.json");
const FAN: &[u8] = include_bytes!("../../examples/fan.mcfx.json");
const SILK: &[u8] = include_bytes!("../../examples/silk.mcfx.json");
const HALO: &[u8] = include_bytes!("../../examples/halo.mcfx.json");
const GLOW: &[u8] = include_bytes!("../../examples/glow.mcfx.json");
const GLINT: &[u8] = include_bytes!("../../examples/glint.mcfx.json");
const POLLEN: &[u8] = include_bytes!("../../examples/pollen.mcfx.json");
const WING: &[u8] = include_bytes!("../../examples/wing.mcfx.json");
const AIRWING: &[u8] = include_bytes!("../../examples/airwing.mcfx.json");
const FLORA: &[u8] = include_bytes!("../../examples/flora.mcfx.json");
const PETAL: &[u8] = include_bytes!("../../examples/petal.mcfx.json");
const PETAL_S: &[u8] = include_bytes!("../../examples/petal_s.mcfx.json");
const ABYSS: &[u8] = include_bytes!("../../examples/abyss.mcfx.json");
const RISE: &[u8] = include_bytes!("../../examples/rise.mcfx.json");
const BURST: &[u8] = include_bytes!("../../examples/burst.mcfx.json");
const ORRERY: &[u8] = include_bytes!("../../examples/orrery.mcfx.json");
const BLOOM: &[u8] = include_bytes!("../../examples/bloom.mcfx.json");
const GLYPH: &[u8] = include_bytes!("../../examples/glyph.mcfx.json");
const SIGIL: &[u8] = include_bytes!("../../examples/sigil.mcfx.json");
const CRYSTAL: &[u8] = include_bytes!("../../examples/crystal.mcfx.json");
const ARC: &[u8] = include_bytes!("../../examples/arc.mcfx.json");
const WISP: &[u8] = include_bytes!("../../examples/wisp.mcfx.json");
const NOVA: &[u8] = include_bytes!("../../examples/nova.mcfx.json");
fn new_project() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
        "id":"custom","label":"新建工程","timeline":{"duration_ticks":60,"loop":true},
        "emitters":[layers::layer("ring",60)]
    }))
    .unwrap()
}
const ORBIT: &[u8] = include_bytes!("../../examples/orbit.mcfx.json");
const RING: &[u8] = include_bytes!("../../examples/ring.mcfx.json");
const MAX_DOCUMENT: usize = 4_000_000;
const MINT: Color32 = Color32::from_rgb(93, 226, 202);
const DIM: Color32 = Color32::from_rgb(154, 174, 195);
const BG: Color32 = Color32::from_rgb(21, 28, 39);
const EDGE: Color32 = Color32::from_rgb(45, 57, 72);
const INK: Color32 = Color32::from_rgb(12, 23, 30);

fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for file in [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simhei.ttf",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    ] {
        if let Ok(data) = fs::read(file) {
            fonts
                .font_data
                .insert("cjk".into(), egui::FontData::from_owned(data).into());
            for family in fonts.families.values_mut() {
                family.push("cjk".into());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|style| {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = BG;
        v.extreme_bg_color = INK;
        v.selection.bg_fill = Color32::from_rgb(37, 79, 88);
        v.selection.stroke = Stroke::new(1.5_f32, MINT);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, EDGE);
        v.widgets.inactive.bg_fill = EDGE;
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(46, 60, 79);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(47, 85, 103);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(37, 102, 100);
        v.widgets.hovered.bg_fill = Color32::from_rgb(50, 75, 90);
        v.widgets.active.bg_fill = Color32::from_rgb(37, 102, 100);
        v.override_text_color = Some(Color32::from_rgb(222, 232, 244));
        style.visuals = v;
        style.spacing.item_spacing = Vec2::new(9., 9.);
        style.spacing.button_padding = Vec2::new(11., 6.);
        style.spacing.interact_size.y = 25.;
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
    });
}
fn accent(ui: &mut Ui, text: &str) -> bool {
    ui.add(Button::new(RichText::new(text).color(INK).strong()).fill(MINT))
        .clicked()
}
fn section(ui: &mut Ui, text: &str) {
    ui.add_space(6.);
    ui.label(RichText::new(text).size(13.).color(DIM));
}
fn number(ui: &mut Ui, key: &str, v: &mut Value, range: std::ops::RangeInclusive<f64>, speed: f64) {
    if let Some(mut n) = v.as_f64() {
        ui.horizontal(|ui| {
            ui.add_sized([98., 24.], egui::Label::new(key));
            if ui
                .add_sized(
                    [100., 24.],
                    egui::DragValue::new(&mut n)
                        .speed(speed)
                        .range(range)
                        .max_decimals(3),
                )
                .changed()
            {
                *v = json!(n);
            }
        });
    }
}
fn integer(ui: &mut Ui, key: &str, v: &mut Value, max: u32) {
    if let Some(n) = v.as_u64() {
        let mut val = n as u32;
        ui.horizontal(|ui| {
            ui.add_sized([98., 24.], egui::Label::new(key));
            if ui
                .add_sized([100., 24.], egui::DragValue::new(&mut val).range(1..=max))
                .changed()
            {
                *v = json!(val);
            }
        });
    }
}
#[derive(Clone, Copy)]
enum SourceSlot {
    Mount(usize),
    Event { emitter: usize, binding: usize },
}
impl SourceSlot {
    fn path(self, layer: usize) -> String {
        match self {
            Self::Mount(i) => {
                format!("/emitters/{layer}/source/settings/plume/tracks/{i}/instance/pattern")
            }
            Self::Event { emitter, binding } => {
                format!("/contacts/simulation/emitters/{emitter}/events/{binding}/pattern")
            }
        }
    }
}
fn source_bytes(doc: &Value) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(doc)?;
    if bytes.len() > MAX_DOCUMENT {
        bytes = serde_json::to_vec(doc)?;
    }
    ensure!(
        bytes.len() <= MAX_DOCUMENT,
        "工程超过 4 MB，请减少点数或图层"
    );
    Ok(bytes)
}
fn save_copy(dir: &Path, doc: &Value, policy: &Policy) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let id = doc["id"].as_str().unwrap();
    let bytes = source_bytes(doc)?;
    Effect::parse(&bytes)?;
    for n in 1..=9999 {
        let path = dir.join(format!("{id}-{n:03}.mcfx.json"));
        let config = sidecar(&path);
        if config.try_exists()? {
            continue;
        }
        if path.try_exists()? || path.is_symlink() || config.is_symlink() {
            continue;
        }
        let settings = if policy != &Policy::default() {
            Some(serde_json::to_vec_pretty(policy)?)
        } else {
            None
        };
        if let Some(data) = &settings {
            match recovery::install_new(&config, data) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        match recovery::install_new(&path, &bytes) {
            Ok(()) => return Ok(path),
            Err(error) => {
                if let Some(data) = settings
                    && !config.is_symlink()
                    && fs::read(&config).ok() == Some(data)
                {
                    let _ = fs::remove_file(&config);
                }
                if error.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(error.into());
                }
            }
        }
    }
    anyhow::bail!("目录中的副本过多")
}

pub struct Studio {
    // The inspector owns cached review data and pending timeline drafts.
    // Keep them off the stack when constructing or moving a Studio.
    ride: Box<ride::Desk>,
    contact: contact::Panel,
    focus: focus::Panel,
    rig: bones::Tools,
    assembly: assembly::Panel,
    ink: ink_ui::Tools,
    channels: streams::Panel,
    workflow: Option<flow::Flow>,
    parent: Option<Box<Studio>>,
    mount_source: Option<SourceSlot>,
    return_choice: Option<bool>,
    confirm_return: bool,
    library: palette::Library,
    macro_panel: bool,
    macro_control: mcfx::automation::Control,
    lesson: Option<usize>,
    doc: Value,
    effect: Effect,
    selected: usize,
    point: usize,
    camera: Camera,
    editor: viewport::Editor,
    pen: pen::Panel,
    sketch: Option<sketch::Sketch>,
    import: import::Import,
    elapsed: u64,
    tick: u32,
    running: bool,
    time: Instant,
    cadence: Option<cadence::Playback>,
    clip_shelf: clip_library::Shelf,
    ghost: bool,
    workspace: project_ui::Workspace,
    motion_tab: bool,
    invert_x: bool,
    guide: bool,
    path_view: u8,
    // Keep the diagnostic viewers off the stack during nested project open and return.
    perf: Box<performance::Controls>,
    export_policy: Policy,
    undo: Vec<(Vec<u8>, String, Policy)>,
    redo: Vec<(Vec<u8>, String, Policy)>,
    drag_start: Option<Vec<u8>>,
    snapshot: Vec<u8>,
    saved: Vec<u8>,
    exported: Option<Vec<u8>>,
    pending: Option<Pending>,
    save_error: Option<String>,
    allow_close: bool,
    tab: Tab,
    dynamics: dynamics::Controls,
    anim: Animation,
    arrange: Arrangement,
    tools: key_selection::Tools,
    // Keep the optional comparison effect and simulations out of nested project opens.
    render: Option<Box<render::Render>>,
    transfer: Option<Value>,
    root: PathBuf,
    namespace: String,
    message: String,
    exporting: Option<mpsc::Receiver<Result<String>>>,
}
impl Studio {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self> {
        let render = cc.wgpu_render_state.as_ref().context("wgpu unavailable")?;
        render
            .renderer
            .write()
            .callback_resources
            .insert(Pipeline::new(&render.device, render.target_format));
        let mut studio = Self::start(&cc.egui_ctx)?;
        let mut args = std::env::args_os().skip(1);
        if let Some(first) = args.next() {
            let arg = if first == "--project" {
                args.next()
            } else {
                Some(first)
            };
            if let Err(e) = studio.workflow(arg.map(PathBuf::from)) {
                studio.message = format!("无法打开  {e:#}");
            }
        } else {
            studio.workflow(None)?;
        }
        Ok(studio)
    }
    pub fn start(ctx: &egui::Context) -> Result<Self> {
        setup(ctx);
        Self::fresh()
    }
    fn fresh() -> Result<Self> {
        let root = std::env::current_exe()?.parent().unwrap().join("MCFX");
        let doc = serde_json::from_slice(WISP)?;
        Ok(Self {
            ride: Default::default(),
            contact: Default::default(),
            focus: Default::default(),
            rig: Default::default(),
            assembly: Default::default(),
            ink: Default::default(),
            channels: Default::default(),
            workflow: None,
            parent: None,
            mount_source: None,
            return_choice: None,
            confirm_return: false,
            library: palette::Library::load(&root),
            macro_panel: false,
            macro_control: mcfx::automation::Control::Radius,
            lesson: None,
            snapshot: serde_json::to_vec(&doc)?,
            saved: serde_json::to_vec(&doc)?,
            pending: None,
            exported: None,
            save_error: None,
            allow_close: false,
            tab: Tab::Home,
            perf: Default::default(),
            export_policy: Policy::default(),
            dynamics: Default::default(),
            anim: Default::default(),
            arrange: Default::default(),
            tools: Default::default(),
            render: None,
            transfer: None,
            doc,
            effect: Effect::parse(WISP)?,
            selected: 0,
            point: 0,
            camera: Camera::default(),
            editor: Default::default(),
            pen: pen::Panel::new(),
            sketch: None,
            import: Default::default(),
            elapsed: 0,
            tick: 0,
            running: true,
            time: Instant::now(),
            cadence: None,
            clip_shelf: Default::default(),
            ghost: true,
            workspace: Default::default(),
            motion_tab: true,
            guide: true,
            path_view: 1,
            invert_x: fs::read_to_string(root.join("invert-x.txt"))
                .map_or(true, |s| s.trim() != "0"),
            undo: vec![],
            redo: vec![],
            drag_start: None,
            root,
            namespace: "fxwisp".into(),
            message: "拖入 project.json、粒子效果、SVG 轮廓或旧版 dust 矩阵".into(),
            exporting: None,
        })
    }
    fn load(&mut self, bytes: &[u8]) -> Result<()> {
        let effect = Effect::parse(bytes)?;
        let mut doc: Value = serde_json::from_slice(bytes)?;
        for layer in doc["emitters"].as_array_mut().unwrap() {
            if let Some(config) = layer
                .pointer_mut("/output/config")
                .and_then(Value::as_object_mut)
                && let Some(value) = config.remove("from_color")
            {
                config.insert("color".into(), value);
            }
        }
        self.library.open = false;
        let snapshot = serde_json::to_vec(&doc)?;
        ensure!(snapshot.len() <= MAX_DOCUMENT, "工程超过 4 MB");
        let prev = std::mem::replace(&mut self.snapshot, snapshot);
        self.remember(prev);
        self.saved.clone_from(&self.snapshot);
        self.contact = Default::default();
        *self.ride = Default::default();
        self.focus = Default::default();
        self.pen = pen::Panel::new();
        self.drag_start = None;
        *self.perf = Default::default();
        self.dynamics = Default::default();
        self.anim = Default::default();
        self.arrange = Default::default();
        self.tools = Default::default();
        self.tab = Tab::Home;
        self.lesson = None;
        self.namespace = if doc["id"] == "huifeng" {
            "fxhuifeng"
        } else if doc["id"] == "breeze" {
            "fxbreeze"
        } else if doc["id"] == "orbs" {
            "fxorbs"
        } else if doc["id"] == "orbs_a" {
            "fxorbs_a"
        } else if doc["id"] == "orbs_b" {
            "fxorbs_b"
        } else if doc["id"] == "wind58" {
            "fxwind58"
        } else if doc["id"] == "leaf58" {
            "fxleaf58"
        } else if doc["id"] == "pull58" {
            "fxpull58"
        } else if doc["id"] == "yuyu" {
            "fxyuyu"
        } else if doc["id"] == "shuyu" {
            "fxshuyu"
        } else if doc["id"] == "beads" {
            "fxbeads"
        } else if doc["id"] == "beads_a" {
            "fxbeads_a"
        } else if doc["id"] == "beads_b" {
            "fxbeads_b"
        } else if doc["id"] == "pop57" {
            "fxpop57"
        } else if doc["id"] == "ember57" {
            "fxember57"
        } else if doc["id"] == "edge57" {
            "fxedge57"
        } else if doc["id"] == "luoyu" {
            "fxluoyu"
        } else if doc["id"] == "yiling" {
            "fxyiling"
        } else if doc["id"] == "tuzhu" {
            "fxtuzhu"
        } else if doc["id"] == "tuzhu_a" {
            "fxtuzhu_a"
        } else if doc["id"] == "tuzhu_b" {
            "fxtuzhu_b"
        } else if doc["id"] == "liuyu" {
            "fxliuyu"
        } else if doc["id"] == "yihen" {
            "fxyihen"
        } else if doc["id"] == "orb" {
            "fxorb"
        } else if doc["id"] == "orb_a" {
            "fxorb_a"
        } else if doc["id"] == "orb_b" {
            "fxorb_b"
        } else if doc["id"] == "luan" {
            "fxluan"
        } else if doc["id"] == "suling" {
            "fxsuling"
        } else if doc["id"] == "whelp" {
            "fxwhelp"
        } else if doc["id"] == "whelp_a" {
            "fxwhelp_a"
        } else if doc["id"] == "whelp_b" {
            "fxwhelp_b"
        } else if doc["id"] == "crane" {
            "fxcrane"
        } else if doc["id"] == "egret" {
            "fxegret"
        } else if doc["id"] == "glance" {
            "fxglance"
        } else if doc["id"] == "glanceb" {
            "fxglanceb"
        } else if doc["id"] == "coil" {
            "fxcoil"
        } else if doc["id"] == "brush" {
            "fxbrush"
        } else if doc["id"] == "tide" {
            "fxtide"
        } else if doc["id"] == "tide_r" {
            "fxtide_r"
        } else if doc["id"] == "dragon" {
            "fxdragon"
        } else if doc["id"] == "inkline" {
            "fxinkline"
        } else if doc["id"] == "carp" {
            "fxcarp"
        } else if doc["id"] == "carp_n" {
            "fxcarp_n"
        } else if doc["id"] == "jin_p" {
            "fxjin_p"
        } else if doc["id"] == "bai_p" {
            "fxbai_p"
        } else if doc["id"] == "wake_p" {
            "fxwake_p"
        } else if doc["id"] == "jin" {
            "fxjin"
        } else if doc["id"] == "bai" {
            "fxbai"
        } else if doc["id"] == "wake" {
            "fxwake"
        } else if doc["id"] == "shoal" {
            "fxshoal"
        } else if doc["id"] == "koi" {
            "fxkoi"
        } else if doc["id"] == "nectar" {
            "fxnectar"
        } else if doc["id"] == "starlet" {
            "fxstarlet"
        } else if doc["id"] == "eddy" {
            "fxeddy"
        } else if doc["id"] == "aroma" {
            "fxaroma"
        } else if doc["id"] == "rain" {
            "fxrain"
        } else if doc["id"] == "twinkle" {
            "fxtwinkle"
        } else if doc["id"] == "scent" {
            "fxscent"
        } else if doc["id"] == "meteor" {
            "fxmeteor"
        } else if doc["id"] == "vesper" {
            "fxvesper"
        } else if doc["id"] == "zephyr" {
            "fxzephyr"
        } else if doc["id"] == "ever" {
            "fxever"
        } else if doc["id"] == "six" {
            "fxsix"
        } else if doc["id"] == "gleam" {
            "fxgleam"
        } else if doc["id"] == "aster" {
            "fxaster"
        } else if doc["id"] == "bow" {
            "fxbow"
        } else if doc["id"] == "pearl" {
            "fxpearl"
        } else if doc["id"] == "crown" {
            "fxcrown"
        } else if doc["id"] == "lune" {
            "fxlune"
        } else if doc["id"] == "dew" {
            "fxdew"
        } else if doc["id"] == "tempo" {
            "fxtempo"
        } else if doc["id"] == "even" {
            "fxeven"
        } else if doc["id"] == "line" {
            "fxline"
        } else if doc["id"] == "chime" {
            "fxchime"
        } else if doc["id"] == "river" {
            "fxriver"
        } else if doc["id"] == "reed" {
            "fxreed"
        } else if doc["id"] == "home" {
            "fxhome"
        } else if doc["id"] == "drift" {
            "fxdrift"
        } else if doc["id"] == "firefly" {
            "fxfirefly"
        } else if doc["id"] == "ember" {
            "fxember"
        } else if doc["id"] == "stars" {
            "fxstars"
        } else if doc["id"] == "gilt" {
            "fxgilt"
        } else if doc["id"] == "fleck" {
            "fxfleck"
        } else if doc["id"] == "scales" {
            "fxscales"
        } else if doc["id"] == "fan" {
            "fxfan"
        } else if doc["id"] == "silk" {
            "fxsilk"
        } else if doc["id"] == "halo" {
            "fxhalo"
        } else if doc["id"] == "glow" {
            "fxglow"
        } else if doc["id"] == "glint" {
            "fxglint"
        } else if doc["id"] == "pollen" {
            "fxpollen"
        } else if doc["id"] == "wing" {
            "fxwing"
        } else if doc["id"] == "airwing" {
            "fxairwing"
        } else if doc["id"] == "flora" {
            "fxflora"
        } else if doc["id"] == "petal" {
            "fxpetal"
        } else if doc["id"] == "petal_s" {
            "fxpetal_s"
        } else if doc["id"] == "abyss_lod" {
            "fxabyssq"
        } else if doc["id"] == "abyss" {
            "fxabyss"
        } else if doc["id"] == "rise" {
            "fxrise"
        } else if doc["id"] == "burst" {
            "fxburst"
        } else if doc["id"] == "orrery" {
            "fxorrery"
        } else if doc["id"] == "bloom" {
            "fxbloom"
        } else if doc["id"] == "glyph" {
            "fxglyph"
        } else if doc["id"] == "example_ring" {
            "fxring"
        } else if doc["id"] == "wisp" {
            "fxwisp"
        } else if doc["id"] == "arc" {
            "fxarc"
        } else if doc["id"] == "sigil" {
            "fxsigil"
        } else if doc["id"] == "crystal" {
            "fxcrystal"
        } else if doc["id"] == "nova" {
            "fxnova"
        } else if doc["id"] == "orbit" {
            "fxorbit"
        } else {
            "myfx"
        }
        .into();
        if let Some(id) = doc["id"].as_str().filter(|s| mirror_preview(s).is_some()) {
            self.namespace = format!("fx{id}");
        }
        self.workspace.id = doc["id"].as_str().unwrap().to_string();
        self.workspace.opened = None;
        self.motion_tab = doc.get("motion").is_some();
        self.rig = Default::default();
        self.cadence = None;
        self.doc = doc;
        self.point = 0;
        self.editor = Default::default();
        self.assembly = Default::default();
        self.ink = Default::default();
        self.channels = Default::default();
        self.sketch = None;
        self.elapsed = 0;
        self.effect = effect;
        self.tick = 0;
        self.time = Instant::now();
        self.selected = 0;
        self.reset_camera();
        self.editor.observe = self.doc["id"] == "sigil" || self.doc["id"] == "crystal";
        if self.doc["components"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        {
            if let Some(t) = pen_preview(&self.workspace.id) {
                self.jump(
                    t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
                );
            }
            self.focus_component();
            return Ok(());
        }
        if !self.effect.ride_plan.modulators.is_empty() {
            if let Some(t) = pen_preview(&self.workspace.id) {
                self.jump(
                    t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
                );
            }
            self.focus_modulation();
            return Ok(());
        }
        if self.doc["rides"].as_array().is_some_and(|v| !v.is_empty()) {
            let at = pen_preview(&self.workspace.id)
                .or_else(|| self.effect.ride_plan.cues.iter().find_map(|c| c.start))
                .unwrap_or(0);
            self.jump(at.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
            self.open_ride();
            if self.focus_first_clip() {
                self.message = "拖动中心点、外圈和蓝点调整本次位置、尺寸与旋转。时间轴上排移动整组，下排只改一层。".into();
            } else if matches!(
                self.workspace.id.as_str(),
                "dew85_a" | "pearl84" | "skip84" | "three84" | "heft84" | "win84_b" | "win84_c"
            ) && self.doc["responses"][0]["repeat"].is_object()
            {
                self.ride.events = true;
                self.ride.page = ride::Page::Score;
                self.message =
                    "拖动触点只改本次位置，拖动时间轴色条改变错拍。双击色条进入共用动画。".into();
            } else if self.workspace.id == "tip84" && self.doc["responses"][0]["socket"].is_object()
            {
                self.ride.events = true;
                self.ride.page = ride::Page::Socket;
                self.message = "青点是金梭尾尖，向上拖动青点再松开，观察触水位置的变化。".into();
            }
            return Ok(());
        }
        if self.preview_pen(pen_preview(&self.workspace.id)) {
            return Ok(());
        }
        if let Some(t) = brush_preview(&self.workspace.id) {
            self.open_brush();
            self.jump(t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
            return Ok(());
        }
        if let Some(t) = focus::vision::preview_tick(&self.workspace.id) {
            self.open_vision();
            self.jump(t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
            return Ok(());
        }
        if self.doc["emitters"][0]["id"] == "empty_canvas"
            || self.doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l.get("copies").is_some() || l.get("seam").is_some())
        {
            self.assemble();
            if self.doc["emitters"][0]["id"] != "empty_canvas" {
                self.assembly.id = self.workspace.id.clone();
                self.assembly.name = self.doc["label"].as_str().unwrap_or_default().to_string();
            }
            self.seek(
                (if self.doc["id"] == "flora" { 105 } else { 62 })
                    .min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
            );
        } else if !groups::groups(&self.doc).is_empty()
            || self.doc.get("transform").is_some()
            || self.doc.get("clips").is_some()
        {
            self.arrange.sheet = true;
            if !groups::groups(&self.doc).is_empty() {
                self.focus_node(Node::Group(0));
            }
            self.show_animation(Track::Rotation);
            self.running = true;
        } else if self.doc["id"] == "bloom" || self.doc["id"] == "glyph" {
            self.show_animation(Track::Reveal);
            self.running = true;
        } else if self.doc["emitters"][0]["source"]["kind"] == "skeleton" {
            self.choose_tab(Tab::Bones);
            self.rig.page =
                if self.doc["emitters"][0]["source"]["settings"]["animation"].is_object() {
                    8
                } else if self.doc["emitters"][0]["source"]["settings"]["performance"].is_object() {
                    6
                } else {
                    2
                };
            self.rig.rest = false;
            self.open_adaptation();
            if self.doc["emitters"][0]["source"]["settings"]["plume"].is_object()
                || self.doc["id"] == "orb_a"
            {
                self.rig.page = 12;
                self.select_accent();
            }
            let preview = match self.doc["id"].as_str() {
                Some("wind58") => Some(38),
                Some("leaf58") => Some(49),
                Some("pull58") => Some(14),
                Some("pop57" | "edge57") => Some(10),
                Some("ember57") => Some(36),
                Some("huifeng" | "breeze" | "yuyu" | "shuyu") => Some(120),
                Some("orbs" | "orbs_a" | "orbs_b" | "beads" | "beads_a" | "beads_b") => Some(137),
                id => id.and_then(mirror_preview),
            };
            self.seek(
                preview
                    .unwrap_or(42)
                    .min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
            );
            self.running = preview.is_none();
        } else if self.doc["emitters"][0]["source"]["kind"] == "surface" {
            self.tab = Tab::Draw;
            self.motion_tab = false;
            self.anim.track = Track::Reveal;
            self.editor.select_shape();
            self.running = false;
            if matches!(self.doc["id"].as_str(), Some("petal" | "petal_s")) {
                self.seek(
                    89.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
                );
                self.point = 10;
            }
        } else if self.doc["emitters"][0]["source"]["kind"] == "trajectory" {
            self.tab = Tab::Draw;
            self.path_view = 1;
            self.anim.track = Track::Reveal;
            self.editor.select_shape();
            self.running = false;
        } else if self.doc["emitters"][0]
            .pointer("/source/settings/radius")
            .is_some()
        {
            self.anim.track = Track::Radius;
        }
        if let Some(index) = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .position(|l| {
                l["source"]["kind"] == "surface"
                    && l["source"]["settings"]["paint"]
                        .as_array()
                        .is_some_and(|p| !p.is_empty())
            })
        {
            self.selected = index;
            self.choose_tab(Tab::Ink);
            self.ink.show_animation();
            if matches!(self.doc["id"].as_str(), Some("halo" | "scales" | "stars")) {
                self.ink.show_ring();
            }
            self.seek(
                (if self.doc["id"] == "pollen" { 105 } else { 72 })
                    .min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
            );
        }
        if self.doc["routes"].as_array().is_some_and(|r| !r.is_empty()) {
            self.choose_tab(Tab::Ink);
            self.ink.show_routes();
            self.seek(76.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
        }
        if self.resume_events() || self.resume_formation() {
            return Ok(());
        }
        if matches!(
            self.doc["id"].as_str(),
            Some(
                "meteor"
                    | "vesper"
                    | "zephyr"
                    | "ever"
                    | "six"
                    | "gleam"
                    | "aster"
                    | "bow"
                    | "crown"
                    | "lune"
                    | "dew"
                    | "pearl"
                    | "tempo"
                    | "even"
                    | "line"
                    | "chime"
                    | "river"
                    | "reed"
                    | "home"
                    | "drift"
            )
        ) && let Some((i, l)) = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .find(|(_, l)| {
                l["emission"]["enabled"] == true
                    && (!matches!(
                        self.doc["id"].as_str(),
                        Some("home" | "chime" | "dew" | "pearl" | "gleam" | "zephyr")
                    ) || l["emission"]["behaviors"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|b| b["kind"] == "guide")))
            })
        {
            let k = l["emission"]["behaviors"]
                .as_array()
                .and_then(|a| a.iter().position(|b| b["kind"] == "guide"))
                .unwrap_or(0);
            self.open_source(i);
            self.channels.page = 1;
            self.channels.behavior = k;
            self.seek(
                (if self.doc["id"] == "meteor" {
                    103
                } else if self.doc["id"] == "vesper" {
                    106
                } else if self.doc["id"] == "zephyr" {
                    168
                } else if self.doc["id"] == "ever" {
                    97
                } else if self.doc["id"] == "six" {
                    98
                } else if self.doc["id"] == "gleam" {
                    180
                } else if self.doc["id"] == "aster" {
                    90
                } else if self.doc["id"] == "pearl" {
                    183
                } else if matches!(
                    self.doc["id"].as_str(),
                    Some("home" | "chime" | "dew" | "bow")
                ) {
                    105
                } else if self.doc["id"] == "crown" {
                    84
                } else {
                    80
                })
                .min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
            );
            if self.doc["emitters"][i]["emission"]["behaviors"][k]["tempo"].is_object() {
                self.open_tempo();
                self.message =
                    "拖动金色节拍点  ·  双击路径插入节拍  ·  Alt 点选实轨  ·  F6 独立渲染".into();
            } else {
                self.message = "Alt 点选一颗粒子  ·  拖动路径或行为条  ·  F6 独立渲染".into();
            }
            return Ok(());
        }
        if let Some(i) = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .position(|l| l["emission"]["surface"].is_object() && l["emission"]["enabled"] == true)
        {
            if matches!(
                self.doc["id"].as_str(),
                Some("gilt" | "fleck" | "scales" | "firefly" | "ember" | "stars")
            ) {
                self.seek(
                    105.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
                );
            }
            self.open_source(i);
            return Ok(());
        }
        self.message = if (self.doc["id"] == "abyss" || self.doc["id"] == "abyss_lod")
            && self.emitter_active()
        {
            self.tab = Tab::Field;
            self.running = false;
            self.anim.track = Track::LaunchSpeed;
            self.seek(62.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
            self.editor.observe = false;
            "归墟 · 星海坍缩   /   F6 重播查看完整效果，选择「力场」编辑引力与涡旋"
        } else if self.doc["id"] == "rise" && self.emitter_active() {
            self.tab = Tab::Emit;
            self.running = false;
            self.anim.track = Track::LaunchSpeed;
            self.seek(66.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
            self.editor.observe = false;
            "升华 · 天穹之印   /   拖动手柄编辑喷射，按 F6 后点「重播」查看完整展开"
        } else if self.doc["id"] == "burst" {
            self.running = false;
            self.editor.observe = true;
            "白昼 · 星爆   /   选择「渲染」播放完整效果，几何预览只显示发射位置和方向"
        } else if self.sculpting() {
            "拖动控制点自动写入形变帧   ·   双击时间轴加帧   ·   从头播放查看全过程"
        } else if self.arrange.sheet {
            "Ctrl 点行名多选   ·   拖菱形调帧，拖横条平移动画   ·   双击行名查看曲线"
        } else if self.tab == Tab::Animate {
            "拖动金色菱形调整时刻   ·   双击时间轴添加关键帧   ·   左右键逐 tick 预览"
        } else {
            "工程已打开"
        }
        .into();
        Ok(())
    }
    fn mirror_camera(&self) -> Camera {
        // A little elevation separates the near and far rims of the channel.
        // The shield sits on edge in a frontal view, so look along the sparks.
        let (yaw, pitch, zoom) = match self.doc["id"].as_str() {
            Some("flow_a" | "flow_b" | "flow_c" | "cross68" | "moon69") => (0.21, 0.42, 0.91),
            Some("spin62") => (0.55, 0.33, 0.91),
            Some("mark63" | "star64") => (0.88, 0.27, 0.98),
            Some("ring63" | "ripple6" | "petal64") => (0.28, 0.65, 1.02),
            Some(
                "flow67" | "pass67" | "line67" | "queue67" | "meet67" | "deng_a" | "deng_b"
                | "deng_c" | "deng66" | "dual66" | "bank66" | "ring66" | "bin_a" | "bin_b"
                | "bin_c" | "depth66" | "bin65" | "duo65" | "hua_a" | "hua_b" | "hua_c" | "late65"
                | "pair65" | "space65" | "hua64" | "chu64" | "lot_a" | "lot_b" | "lot_c",
            ) => (0.21, 0.42, 0.91),
            Some("slian" | "yiban" | "pour_a" | "pour_b" | "pour_c" | "silk63") => {
                (0.21, 0.42, 0.91)
            }
            Some("tingzhu" | "yiqing" | "slip_a" | "slip_b" | "slip_c" | "edge62" | "flow62") => {
                (0.21, 0.33, 0.91)
            }
            _ => (0., 0.07, 0.8),
        };
        Camera {
            target: [0., 3.15, 0.],
            yaw,
            pitch,
            zoom,
        }
    }
    fn reset_camera(&mut self) {
        self.camera = if self.doc["id"].as_str().and_then(mirror_preview).is_some()
            && !matches!(self.doc["id"].as_str(), Some("mingzhu" | "mz_a" | "mz_b"))
        {
            self.mirror_camera()
        } else if matches!(
            self.doc["id"].as_str(),
            Some(
                "mingzhu"
                    | "mz_a"
                    | "mz_b"
                    | "huifeng"
                    | "breeze"
                    | "orbs"
                    | "orbs_a"
                    | "orbs_b"
                    | "wind58"
                    | "leaf58"
                    | "pull58"
                    | "yuyu"
                    | "shuyu"
                    | "beads"
                    | "beads_a"
                    | "beads_b"
                    | "pop57"
                    | "ember57"
                    | "edge57"
                    | "luoyu"
                    | "yiling"
                    | "tuzhu"
                    | "tuzhu_a"
                    | "tuzhu_b"
                    | "liuyu"
                    | "yihen"
                    | "orb"
                    | "orb_a"
                    | "orb_b"
                    | "luan"
                    | "suling"
                    | "whelp"
                    | "whelp_a"
                    | "whelp_b"
                    | "crane"
                    | "egret"
                    | "glance"
                    | "glanceb"
                    | "coil"
                    | "brush"
                    | "dragon"
                    | "inkline"
            )
        ) {
            Camera {
                target: [0., 3.15, 0.],
                yaw: 0.18,
                pitch: 0.12,
                zoom: if matches!(
                    self.doc["id"].as_str(),
                    Some("huifeng" | "breeze" | "yuyu" | "shuyu")
                ) {
                    0.73
                } else {
                    0.92
                },
            }
        } else if matches!(
            self.doc["id"].as_str(),
            Some(
                "wing"
                    | "airwing"
                    | "tide"
                    | "tide_r"
                    | "carp"
                    | "carp_n"
                    | "canvas"
                    | "jin_p"
                    | "bai_p"
                    | "jin"
                    | "bai"
                    | "shoal"
                    | "koi"
                    | "starlet"
                    | "eddy"
                    | "rain"
                    | "twinkle"
                    | "meteor"
                    | "vesper"
                    | "ever"
                    | "six"
                    | "aster"
                    | "bow"
                    | "crown"
                    | "lune"
                    | "tempo"
                    | "even"
                    | "line"
                    | "river"
                    | "reed"
                    | "drift"
                    | "glow"
                    | "glint"
                    | "halo"
                    | "fan"
                    | "silk"
                    | "gilt"
                    | "fleck"
                    | "scales"
                    | "stars"
            )
        ) {
            Camera {
                yaw: 0.035,
                pitch: 0.11,
                zoom: 0.88,
                target: [0., 3.25, 0.],
            }
        } else if matches!(
            self.doc["id"].as_str(),
            Some("pearl" | "gleam" | "zephyr" | "scent" | "aroma" | "wake" | "wake_p" | "nectar")
        ) {
            Camera {
                yaw: 0.05,
                pitch: -0.21,
                zoom: 1.24,
                target: [0., 3.63, 0.45],
            }
        } else if matches!(
            self.doc["id"].as_str(),
            Some(
                "petal"
                    | "petal_s"
                    | "flora"
                    | "pollen"
                    | "ember"
                    | "firefly"
                    | "home"
                    | "chime"
                    | "dew"
            )
        ) {
            Camera {
                yaw: 0.04,
                pitch: 0.47,
                zoom: if matches!(
                    self.doc["id"].as_str(),
                    Some("firefly" | "ember" | "home" | "chime" | "dew")
                ) {
                    0.68
                } else {
                    0.87
                },
                target: [0., 3.33, 0.],
            }
        } else if self.doc["id"] == "abyss" || self.doc["id"] == "abyss_lod" {
            Camera {
                yaw: 0.25,
                pitch: 0.69,
                zoom: 1.,
                target: [0., 1.6, 0.],
            }
        } else if self.doc["id"] == "rise" {
            Camera {
                yaw: 0.24,
                pitch: 0.51,
                zoom: 1.025,
                target: [0., 1.52, 0.],
            }
        } else if self.doc["id"] == "burst" {
            Camera {
                yaw: 0.32,
                pitch: 0.26,
                zoom: 0.96,
                target: [0.; 3],
            }
        } else if self.doc["id"] == "orrery" {
            Camera {
                yaw: 0.35,
                pitch: 0.34,
                zoom: 1.24,
                target: [0., -0.18, 0.],
            }
        } else if matches!(self.doc["id"].as_str(), Some("sigil" | "bloom" | "glyph")) {
            Camera {
                yaw: 0.,
                pitch: 1.36,
                zoom: 1.035,
                target: [0.; 3],
            }
        } else if self.doc["id"] == "crystal" {
            Camera {
                yaw: 0.6,
                pitch: 0.37,
                zoom: 1.31,
                target: [0., -0.22, 0.],
            }
        } else if self.doc["id"] == "nova" {
            Camera::nova()
        } else if self.doc["id"] == "arc" {
            Camera {
                yaw: 0.42,
                pitch: 0.32,
                zoom: 1.43,
                target: [0., 1.55, 0.],
            }
        } else {
            Camera::default()
        };
    }
    fn remember(&mut self, prev: Vec<u8>) {
        while !self.undo.is_empty()
            && (self.undo.len() >= 64
                || self.undo.iter().map(|(doc, ..)| doc.len()).sum::<usize>() + prev.len()
                    > 32_000_000)
        {
            self.undo.remove(0);
        }
        self.undo
            .push((prev, self.namespace.clone(), self.perf.policy.clone()));
        self.redo.clear();
    }
    fn history(&mut self, back: bool) {
        self.ride.retime = None;
        self.ride.delay = None;
        self.ride.cancel_slide();
        self.ride.drag = None;
        let (src, dst) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some((doc, namespace, policy)) = src.pop() {
            self.sketch = None;
            self.pen.reset_drag();
            self.arrange.multi.clear();
            self.tools.clear();
            self.effect = Effect::parse(&doc).unwrap();
            let restored: Value = serde_json::from_slice(&doc).unwrap();
            let changed = restored["id"] != self.doc["id"];
            let retimed =
                restored["timeline"]["duration_ticks"] != self.doc["timeline"]["duration_ticks"];
            if changed || restored["groups"] != self.doc["groups"] {
                self.arrange.folded.clear();
                if changed
                    || self
                        .arrange
                        .parent
                        .is_some_and(|n| n.get(&restored)["id"] != n.get(&self.doc)["id"])
                {
                    self.arrange.parent = None;
                }
            }
            self.doc = restored;
            if changed {
                self.workspace.id = self.doc["id"].as_str().unwrap().to_owned();
                self.workspace.opened = None;
            }
            dst.push((
                std::mem::replace(&mut self.snapshot, doc),
                std::mem::replace(&mut self.namespace, namespace),
                std::mem::replace(&mut self.perf.policy, policy),
            ));
            self.refresh_output();
            self.selected = self
                .selected
                .min(self.doc["emitters"].as_array().unwrap().len() - 1);
            if changed {
                self.selected = 0;
                self.tick = 0;
                self.elapsed = 0;
                self.editor = Default::default();
                self.motion_tab = self.doc.get("motion").is_some();
                self.reset_camera();
            } else {
                self.tick = self
                    .tick
                    .min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1);
            }
            if retimed {
                self.elapsed = u64::from(self.tick);
            }
            if changed || retimed {
                self.clear_vision_selection();
            }
            self.time = Instant::now();
            self.message = if back { "已撤销" } else { "已重做" }.into();
        }
    }
    fn export(&mut self) {
        self.export_variant(false);
    }
    fn export_variant(&mut self, compact: bool) {
        let (tx, rx) = mpsc::channel();
        self.exporting = Some(rx);
        self.exported = (self.workspace.project.is_none()).then(|| self.snapshot.clone());
        let policy = self.perf.policy.clone();
        self.export_policy = policy.clone();
        let ns = self.namespace.clone();
        let root = self.root.clone();
        let doc = self.doc.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<String> {
                recovery::reserve(&root, 64)?;
                let bytes = source_bytes(&doc)?;
                let pack = if compact {
                    pack::compile_compact(&bytes, &ns, &policy)?
                } else {
                    pack::compile_with(&bytes, &ns, &policy)?
                };
                let dir = root
                    .join(if compact { "packs-compact" } else { "packs" })
                    .join(&ns);
                let source = save_copy(&root.join("projects"), &doc, &policy)?;
                pack.write(&dir, false)?;
                pack.write(&dir, true)?;
                Ok(format!(
                    "已导出 {}    ·    真源 {}    ·    /function {ns}:spawn",
                    dir.display(),
                    source.file_name().unwrap().to_string_lossy()
                ))
            })();
            let _ = tx.send(result);
        });
    }
    fn inspect(&mut self, ui: &mut Ui) {
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let old_selection = self.selected;
        if self.tab != Tab::Animate || !self.arrange.sheet {
            self.arrange.multi.clear();
        }
        if self.pen_open() && !(self.tools.load && self.tools.layers) {
            self.pen_inspect(ui, duration);
        } else if self.contact_open() {
            self.contact_inspect(ui, duration);
        } else if self.focus_open() {
            self.focus_inspect(ui, duration);
        } else if self.tab == Tab::Bones {
            self.rig_inspect(ui);
        } else if self.tab == Tab::Ink {
            self.ink_panel(ui, duration);
        } else if self.tab == Tab::Draw && self.assembly.open && !self.motion_tab {
            self.assembly_panel(ui, duration);
        } else if self.tools.load && self.tools.layers {
            self.layer_inspector(ui);
        } else if self.tab == Tab::Budget {
            self.budget_inspector(ui);
        } else if self.ride_open() {
            self.ride_inspector(ui, duration);
        } else if self.tab == Tab::Life {
            self.life_inspector(ui);
        } else if self.tab == Tab::Field {
            self.field_inspector(ui);
        } else if self.events_open() {
            self.events_inspector(ui);
        } else if self.formation_open() {
            self.formation_inspector(ui);
        } else if self.tempo_open() {
            self.tempo_inspector(ui);
        } else if self.tab == Tab::Emit {
            self.emission_inspector(ui);
        } else if self.motion_tab {
            motion_ui::edit(ui, &mut self.doc, &mut self.editor.point);
        } else {
            if self.tab == Tab::Animate
                || !groups::groups(&self.doc).is_empty()
                || !self.node().is_layer()
                || self.doc.get("transform").is_some()
                || self.doc.get("pivot").is_some()
            {
                self.scope_picker(ui);
            }
            let layer = self.node().is_layer();
            let layers = self.doc["emitters"].as_array_mut().unwrap();
            if layer && !(self.tab == Tab::Animate && self.arrange.sheet) {
                let count = layers.len();
                layers::list(ui, layers, &mut self.selected, duration, self.tick);
                if layers.len() < count {
                    focus::prune_layers(&mut self.doc);
                    contact::prune(&mut self.doc);
                }
            }
            if old_selection != self.selected {
                self.point = 0;
            }
            if self.tab == Tab::Animate {
                self.animation_inspector(ui);
            } else if !layer {
                self.parent_inspector(ui);
            } else {
                let r = &mut self.doc["emitters"][self.selected];
                let path = r["source"]["kind"] == "trajectory";
                let surface = r["source"]["kind"] == "surface";
                let mut seek = None;
                let mut appearance = |ui: &mut Ui, r: &mut Value, running: &mut bool| {
                    trajectory::role(ui, r);
                    streams::events::looks::layer(ui, r);
                    palette::params(ui, r, &mut self.library.open);
                    for tr in [Track::Color, Track::Size] {
                        if tr.edit(ui, r, self.tick) {
                            *running = false;
                        }
                    }
                    ui.separator();
                };
                if !path && !surface {
                    appearance(ui, r, &mut self.running);
                }
                layers::shape(ui, r, &mut self.point, self.tick);
                if r["source"]["kind"] == "ink_stroke" && ui.button("编辑书写笔触").clicked()
                {
                    self.open_pen();
                    return;
                }
                if path {
                    if self.tab == Tab::Draw && old_selection != self.selected {
                        self.editor.select_shape();
                    }
                    if ui.button("视口造型").clicked() {
                        self.editor.select_shape();
                        self.path_view = 1;
                        self.running = false;
                    }
                    let limit = self.effect.path_limits(r["id"].as_str().unwrap());
                    if trajectory::inspector(
                        ui,
                        r,
                        self.tick,
                        &mut self.point,
                        &mut self.path_view,
                        limit,
                    ) {
                        self.running = false;
                    }
                }
                if surface {
                    if old_selection != self.selected {
                        self.tab = Tab::Draw;
                        self.editor.select_shape();
                    }
                    seek = sculpt::Panel {
                        editor: &mut self.editor,
                        point: &mut self.point,
                        effect: &self.effect,
                        tick: self.tick,
                        running: &mut self.running,
                    }
                    .draw(ui, r);
                }
                if path || surface {
                    ui.collapsing("粒子材质与样式槽", |ui| {
                        appearance(ui, r, &mut self.running)
                    });
                }
                if Track::Radius.edit(ui, r, self.tick) {
                    self.running = false;
                }
                let seeded = matches!(r["source"]["kind"].as_str(), Some("random_cloud" | "burst"));
                if let Some((t, play)) = seek {
                    self.seek(t);
                    self.running = play;
                }
                if seeded {
                    let mut seed = self.doc["seed"].as_u64().unwrap_or(0) as u32;
                    if ui
                        .add(
                            egui::DragValue::new(&mut seed)
                                .range(0..=i32::MAX as u32)
                                .prefix("全局种子 "),
                        )
                        .changed()
                    {
                        self.doc["seed"] = json!(seed);
                    }
                }
                let r = &mut self.doc["emitters"][self.selected];
                if ui.button("编辑动画轨道").clicked() {
                    self.anim.track = if Track::Radius.supports(r) {
                        Track::Radius
                    } else {
                        Track::Reveal
                    };
                    self.tab = Tab::Animate;
                    self.editor.observe = true;
                }
                ui.separator();
                layers::array(ui, r, self.effect.layer_count(r["id"].as_str().unwrap()));
                if let Some(v) = r.pointer_mut("/schedule/interval_ticks") {
                    integer(ui, "间隔  /  tick", v, 72000);
                }
                ui.separator();
                for tr in [Track::Translation, Track::Rotation, Track::Scale] {
                    if tr.edit(ui, r, self.tick) {
                        self.running = false;
                    }
                }
                if !path
                    && (r["output"]["particle"] == "minecraft:dust" || r.get("cadence").is_some())
                {
                    let jump = ui
                        .collapsing("发射节奏", |ui| {
                            pen::cadence::panel(ui, r, &self.effect, self.tick, duration, None)
                        })
                        .body_returned
                        .flatten();
                    if let Some(t) = jump {
                        self.jump(t);
                    }
                }
            }
        }
        match self.validate_edit() {
            Ok(Some(before)) => {
                if ui.input(|i| i.pointer.any_down()) || self.drag_start.is_some() {
                    self.drag_start.get_or_insert(before);
                } else {
                    self.remember(before);
                }
                self.message = "已修改   ·   Ctrl+S 保存".into();
            }
            Err(()) => self.selected = old_selection,
            Ok(None) => {}
        }
        if !ui.input(|i| i.pointer.any_down())
            && let Some(prev) = self.drag_start.take()
            && prev != self.snapshot
        {
            self.remember(prev);
        }
    }

    fn validate_edit(&mut self) -> Result<Option<Vec<u8>>, ()> {
        let bytes = serde_json::to_vec(&self.doc).unwrap();
        if bytes == self.snapshot {
            return Ok(None);
        }
        let mut bytes = bytes;
        if self.doc["components"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        {
            let original = serde_json::from_slice(&self.snapshot).unwrap();
            if let Err(e) = mcfx::effect::component::localize_edits(&original, &mut self.doc) {
                self.doc = original;
                self.message = format!("无法修改  {e:#}");
                return Err(());
            }
            bytes = serde_json::to_vec(&self.doc).unwrap();
        }
        let parsed = if bytes.len() > MAX_DOCUMENT {
            Err(anyhow::anyhow!("工程超过 4 MB"))
        } else {
            match self.effect.try_refine_edit(&self.snapshot, &bytes) {
                Ok(true) => {
                    self.tools.clear();
                    self.refresh_output();
                    return Ok(Some(std::mem::replace(&mut self.snapshot, bytes)));
                }
                Ok(false) => Effect::parse(&bytes),
                Err(e) => Err(e),
            }
        };
        match parsed {
            Ok(next) => {
                self.tools.clear();
                self.effect = next;
                self.refresh_output();
                Ok(Some(std::mem::replace(&mut self.snapshot, bytes)))
            }
            Err(e) => {
                self.doc = serde_json::from_slice(&self.snapshot).unwrap();
                self.message = format!("无法修改  {e:#}");
                Err(())
            }
        }
    }
    fn density(&mut self, finer: bool) {
        layers::density(&mut self.doc, finer);
        if let Ok(diff) = self.validate_edit() {
            if let Some(before) = diff {
                self.remember(before);
                self.message = format!(
                    "已重采样生成器   ·   每 tick 峰值 {} 个发射点   ·   Ctrl+Z 可恢复",
                    self.effect.counts.peak
                );
            } else {
                self.message = "没有可调整的生成器，点集保持原样".into();
            }
        }
    }
    fn sampling_menu(&mut self, ui: &mut Ui) {
        let c = self.effect.counts;
        let color = if c.within_limits() {
            MINT
        } else {
            Color32::GOLD
        };
        ui.menu_button(
            RichText::new(format!("原始峰值 {}", c.peak)).color(color),
            |ui| {
                ui.label(format!("每 tick 峰值   {} / 16384 个发射点", c.peak));
                ui.label(format!("每周期   {} 点   ·   {} 次发射", c.total, c.events));
                let rate =
                    c.total as f64 * 20. / self.doc["timeline"]["duration_ticks"].as_f64().unwrap();
                ui.label(format!("20 TPS 时单实例平均 {rate:.0} 条粒子命令 / 秒"));
                if !c.within_limits() {
                    ui.colored_label(color, "已超限。每周期最多 100 万点、4096 个发射时刻。");
                }
                ui.separator();
                ui.label("调整已启用的生成器，保留顶点和独立点集。");
                ui.horizontal(|ui| {
                    if ui.button("点数减半").clicked() {
                        self.density(false);
                        ui.close();
                    }
                    if ui.button("点数加倍").clicked() {
                        self.density(true);
                        ui.close();
                    }
                });
            },
        );
    }
    fn seek(&mut self, tick: u32) {
        self.tick = tick;
        self.elapsed = u64::from(tick);
        self.time = Instant::now();
    }
    fn advance(&mut self, ticks: u32, duration: u32, looping: bool) {
        if let Some((a, b)) = self.swarm_loop().or_else(|| self.glyph_loop()) {
            let len = u64::from(b - a + 1);
            let step = u64::from(self.tick.saturating_sub(a)) + u64::from(ticks);
            self.tick = a + (step % len) as u32;
            self.elapsed = u64::from(self.tick);
            return;
        }
        if let Some((_, b)) = self.isolated_batch()
            && let Some(tr) = self.motion_trace()
        {
            let end = b + tr.path.len() as u32 - 1;
            self.tick = (self.tick.max(b).saturating_add(ticks)).min(end);
            self.elapsed = u64::from(self.tick);
            if self.tick == end {
                self.running = false
            }
            return;
        }
        let step = if looping {
            ticks
        } else {
            ticks.min(duration - 1 - self.tick)
        };
        self.elapsed += u64::from(step);
        self.tick = ((u64::from(self.tick) + u64::from(step)) % u64::from(duration)) as u32;
        if !looping && self.tick == duration - 1 {
            self.running = false;
        }
    }
    fn toggle(&mut self, duration: u32, looping: bool) {
        if !self.running
            && let Some((a, b)) = self.swarm_loop().or_else(|| self.glyph_loop())
        {
            if !(a..=b).contains(&self.tick) {
                self.seek(a);
            }
        } else if !self.running && !looping && self.tick == duration - 1 {
            self.seek(0);
        }
        self.running = !self.running;
        self.time = Instant::now();
    }

    pub fn draw(&mut self, ctx: &egui::Context) {
        if self.workflow.is_some() {
            self.draw_flow(ctx);
            return;
        }
        if self.parent.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.render = None;
            self.confirm_return = true;
        }
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let looping = self.doc["timeline"]["loop"].as_bool().unwrap();
        if let Some(rx) = &self.exporting {
            match rx.try_recv() {
                Ok(res) => {
                    if let Some(bytes) = self.exported.take()
                        && res.is_ok()
                        && bytes == self.snapshot
                        && self.export_policy == self.perf.policy
                        && self.workspace.project.is_none()
                    {
                        self.saved = bytes;
                        self.perf.saved = self.perf.policy.clone();
                    }
                    if res.is_ok()
                        && let Some(project) = &mut self.workspace.project
                        && project.on_demand()
                        && let Ok(updated) = project.fresh()
                    {
                        *project = updated;
                    }
                    self.message = res.unwrap_or_else(|e| format!("导出失败  {e:#}"));
                    self.exporting = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.exported = None;
                    self.message = "导出线程中断".into();
                    self.exporting = None;
                }
                Err(_) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if !self.library.open
            && self.render.is_none()
            && !ctx.wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(egui::Key::F6))
        {
            self.start_render(ctx);
        } else if self.render.is_some() {
            self.show_render(ctx, duration, looping);
            self.protect(ctx);
            return;
        }
        let modal = self.library.open
            || self.pending.is_some()
            || self.anim.preset.is_some()
            || self.anim.timing.is_some()
            || self.arrange.clips.is_some()
            || self.arrange.grouping.is_some();
        let mut history = None;
        if !modal
            && !self.editing()
            && self.anim.drag.is_none()
            && self.arrange.slide.is_none()
            && !self.tools.navigating()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S))
        {
            self.save_button(false);
        }
        if !modal
            && !ctx.wants_keyboard_input()
            && !self.editing()
            && self.anim.drag.is_none()
            && self.arrange.slide.is_none()
            && !self.tools.navigating()
            && self.sketch.is_none()
        {
            self.stream_shortcuts(ctx);
            self.design_shortcuts(ctx);
            self.glyph_shortcuts(ctx);
            if self.pen_open() {
                self.pen_space(ctx, duration, looping);
            } else if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                self.toggle(duration, looping);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                self.jump(self.tick.saturating_sub(1));
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                self.jump((self.tick + 1).min(duration - 1));
            }
            if !self.pen_open()
                && self.sculpting()
                && ctx.input(|i| {
                    i.modifiers.is_none()
                        && (i.key_pressed(egui::Key::K) || i.key_pressed(egui::Key::Delete))
                })
            {
                self.surface_key(ctx.input(|i| i.key_pressed(egui::Key::Delete)));
            }
            if self.tab == Tab::Animate
                && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(egui::Key::K))
            {
                let tr = self.current_track();
                let l = self.node().edit(&mut self.doc);
                if tr.key(l, self.tick).is_err() {
                    tr.put(l, self.tick, tr.value(l, self.tick), true);
                    self.running = false;
                    self.finish_edit();
                }
            }
            history = ctx.input(|i| {
                if i.modifiers.command && i.key_pressed(egui::Key::Z) {
                    Some(!i.modifiers.shift)
                } else if i.modifiers.command && i.key_pressed(egui::Key::Y) {
                    Some(false)
                } else {
                    None
                }
            });
        }
        if self.running && self.step_recorded(duration, looping) {
            ctx.request_repaint_after(Duration::from_millis(8));
        } else if self.running {
            let elapsed = (self.time.elapsed().as_millis() / 50) as u32;
            if elapsed > 0 {
                self.time += Duration::from_millis(u64::from(elapsed) * 50);
                self.advance(elapsed, duration, looping);
            }
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        let mut open = None;
        if !ctx.input(|i| i.pointer.any_down()) {
            self.perf.dragging = false;
        }
        if !modal
            && self.parent.is_none()
            && let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            if p.extension().is_some_and(|e| e == "zip") {
                match cadence::Playback::read(&p, &self.doc) {
                    Ok(play) => {
                        self.cadence = Some(play);
                        self.running = false;
                        self.seek(0);
                        self.message =
                            "已载入实测节奏。时间轴切换机位与匀速，按空格播放当前作品。".into();
                    }
                    Err(e) => self.message = format!("读取实测节奏失败  {e:#}"),
                }
            } else if p.to_string_lossy().ends_with(".scene.json")
                || p.to_string_lossy().ends_with(".flight.json")
                || p.to_string_lossy().ends_with(".melee.json")
                || p.to_string_lossy().ends_with(".trial.json")
                || p.to_string_lossy().ends_with(".replay.json")
                || p.to_string_lossy().ends_with(".accord.json")
                || p.to_string_lossy().ends_with(".skill.json")
                || p.to_string_lossy().ends_with(".battle.json")
                || p.to_string_lossy().ends_with(".practice.json")
            {
                self.request(Pending::Flow(Some(p)));
            } else if p.is_dir() || p.file_name().is_some_and(|v| v == "project.json") {
                if let Err(e) = self.connect(&p) {
                    self.message = format!("无法打开数据包  {e:#}");
                }
            } else {
                let read = (|| -> Result<Vec<u8>> {
                    ensure!(
                        fs::metadata(&p)?.len() <= MAX_DOCUMENT as u64,
                        "文件大于 4 MB"
                    );
                    Ok(fs::read(&p)?)
                })();
                match read {
                    Ok(data) if p.to_string_lossy().ends_with(".terrain.json") => {
                        self.terrain_drop(&data)
                    }
                    Ok(data)
                        if p.extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg")) =>
                    {
                        self.start_svg(data, p.file_name().unwrap().to_string_lossy().into_owned());
                    }
                    Ok(data)
                        if p.file_name()
                            .is_some_and(|n| n.to_string_lossy().ends_with(".budget.json")) =>
                    {
                        match Policy::parse(&data) {
                            Ok(policy) => {
                                self.apply_policy(policy, false);
                                self.choose_tab(Tab::Budget);
                            }
                            Err(e) => self.message = format!("无法载入预算  {e:#}"),
                        }
                    }
                    Ok(data)
                        if p.file_name()
                            .is_some_and(|n| n.to_string_lossy().ends_with(".mcfx.json")) =>
                    {
                        match Policy::beside(&p) {
                            Ok(policy) => self.request(Pending::Configured(data, policy)),
                            Err(e) => self.message = format!("配套预算无效  {e:#}"),
                        }
                    }
                    Ok(data) => open = Some(data),
                    Err(e) => self.message = e.to_string(),
                }
            }
        }
        if self.parent.is_some() {
            self.return_bar(ctx);
        }
        if self.lesson.is_some() {
            self.lesson_bar(ctx, &mut history);
        } else {
            self.ribbon(ctx, &mut open, &mut history);
        }
        if self.parent.is_none() {
            self.project_panel(ctx);
        }
        self.import_dialog(ctx);
        egui::TopBottomPanel::bottom("message")
            .min_height(32.)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        MINT,
                        format!("JAVA  {}", self.doc["minecraft_version"].as_str().unwrap()),
                    );
                    ui.separator();
                    ui.add(egui::Label::new(RichText::new(&self.message).color(DIM)).truncate())
                        .on_hover_text(&self.message);
                });
            });
        egui::SidePanel::right("inspector")
            .exact_width(310.)
            .resizable(false)
            .frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(16))
            .show(ctx, |ui| {
                if self.tab == Tab::Animate {
                    ui.spacing_mut().item_spacing.y = 5.;
                }
                if self.pen_open() && !(self.tools.load && self.tools.layers) {
                    self.pen_header(ui);
                } else if self.contact_open() {
                    self.contact_header(ui);
                } else if self.ride_open() {
                    self.ride_header(ui);
                } else if self.focus_open() {
                    self.focus_header(ui);
                } else if self.tools.load && self.tools.layers {
                    ui.horizontal(|ui| {
                        ui.colored_label(MINT, "逐图层分析");
                        if ui.small_button("返回属性").clicked() {
                            self.tools.layers = false;
                        }
                    });
                } else if self.tab == Tab::Budget {
                    ui.horizontal(|ui| {
                        ui.colored_label(MINT, "性能预算");
                        ui.separator();
                        ui.colored_label(DIM, "每实例 · 每 tick");
                    });
                } else if self.tab == Tab::Bones {
                    ui.colored_label(MINT, "骨架与动作    /    局部空间");
                } else if self.tab == Tab::Ink {
                    ui.colored_label(MINT, "曲面绘色    /    颜色与流光");
                } else if matches!(self.tab, Tab::Emit | Tab::Field | Tab::Life) {
                    ui.horizontal(|ui| {
                        let (name, hint) = match self.tab {
                            Tab::Field => ("场景力场", "中心、范围与受力图层"),
                            Tab::Life => ("生命周期", "按每颗粒子的年龄求值"),
                            Tab::Emit
                                if self.formation_open() && self.sequence_index().is_some() =>
                            {
                                if self.channels.formation.sequence.hold.open {
                                    ("造型驻留", "轮廓与预算")
                                } else {
                                    ("造型过渡", "对应与寿命")
                                }
                            }
                            Tab::Emit if self.events_open() => ("事件属性", "调整触发和子粒子"),
                            Tab::Emit if self.formation_open() => ("到达编排", "动作与密度"),
                            Tab::Emit if self.tempo_open() => ("运动分析", "引导路径与实际轨迹"),
                            _ => ("发射源", "选择已有图案或点集"),
                        };
                        ui.colored_label(MINT, name);
                        ui.separator();
                        ui.colored_label(DIM, hint);
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.;
                        ui.spacing_mut().button_padding.x = 9.;
                        if ui
                            .selectable_label(
                                !self.motion_tab && self.tab != Tab::Animate,
                                format!(
                                    "图层 · {}",
                                    self.doc["emitters"].as_array().unwrap().len()
                                ),
                            )
                            .clicked()
                        {
                            self.motion_tab = false;
                            self.tab = Tab::Home;
                            self.arrange.parent = None;
                            self.editor.observe = false;
                        }
                        if ui
                            .selectable_label(!self.motion_tab && self.tab == Tab::Animate, "动画")
                            .clicked()
                        {
                            self.show_animation(self.current_track());
                        }
                        if ui.selectable_label(self.motion_tab, "运动路径").clicked() {
                            self.motion_tab = true;
                            self.tab = Tab::Home;
                            self.editor.observe = false;
                        }
                    });
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt((
                        self.motion_tab,
                        self.tab,
                        self.tools.load && self.tools.layers,
                        self.focus_page(),
                        self.contact_open().then_some(self.contact.page),
                        self.design_page(),
                    ))
                    .show(ui, |ui| self.inspect(ui));
            });
        self.timeline(ctx);
        self.stream_panel(ctx);
        if self.tab == Tab::Emit
            && let Ok(Some(prev)) = self.validate_edit()
        {
            if ctx.input(|i| i.pointer.primary_down()) {
                self.drag_start.get_or_insert(prev);
            } else {
                self.remember(prev);
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(10.);
                    ui.heading(self.doc["label"].as_str().unwrap_or("粒子工程"));
                    ui.label(RichText::new(self.preview_caption()).size(13.).color(DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(6.);
                        if ui.small_button("复位").clicked() {
                            self.reset_camera();
                        }
                        if ui.small_button("俯视").clicked() {
                            self.camera.pitch = std::f32::consts::FRAC_PI_2;
                            self.camera.yaw = 0.;
                        }
                    });
                });
                if let Err(e) = self.viewport(ui) {
                    self.message = e.to_string();
                }
            });
        if let Some(bytes) = open {
            self.request(Pending::Document(bytes));
        }
        if let Some(back) = history
            && !self.editing()
            && self.anim.drag.is_none()
            && self.arrange.slide.is_none()
            && !self.tools.navigating()
        {
            self.history(back);
        }
        if self.pending.is_none() {
            self.library_dialog(ctx);
            self.preset_dialog(ctx);
            self.timing_dialog(ctx);
            self.group_dialog(ctx);
            self.clip_dialog(ctx);
        }
        self.parameters_window(ctx);
        if let Some((emitter, binding, tick)) = self.event_editor() {
            if let Err(e) = self.enter_particle_pattern(emitter, binding, tick) {
                self.message = format!("无法打开事件图案 {e:#}");
            }
            ctx.request_repaint();
            return;
        }
        if let Some(i) = self.take_mount_request() {
            if let Err(e) = self.enter_mount(i) {
                self.message = format!("无法打开挂点图案 {e:#}");
            }
            ctx.request_repaint();
            return;
        }
        if std::mem::take(&mut self.channels.events.enter) && self.events_open() {
            if let Err(e) = self.enter_child() {
                self.message = format!("无法进入子图案  {e:#}");
            }
            ctx.request_repaint();
            return;
        }
        if self.parent.is_some() {
            self.finish_return(ctx);
        } else {
            self.protect(ctx);
        }
    }
}

// Separate test processes can have identical PIDs in different namespaces
// and share the same temporary directory. Only use a path we created.
#[cfg(test)]
fn test_directory(name: &str) -> Result<PathBuf> {
    let root = std::env::temp_dir();
    for i in 0..1024 {
        let path = root.join(format!("mcfx-{name}-{}-{i}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.into()),
        }
    }
    anyhow::bail!("cannot reserve a test directory for {name}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_point_document_reopens() -> Result<()> {
        let mut doc: Value = serde_json::from_slice(&new_project())?;
        let points = vec![json!({"position":[1.22,2.44,3.66],"color":[0.12,0.34,0.56,1]}); 16384];
        doc["emitters"][0]["source"] = json!({"type":"points","points":points});
        let mut extra = doc["emitters"][0].clone();
        extra["id"] = json!("extra");
        extra["enabled"] = json!(false);
        doc["emitters"].as_array_mut().unwrap().push(extra);
        assert!(serde_json::to_vec_pretty(&doc)?.len() > MAX_DOCUMENT);
        let bytes = source_bytes(&doc)?;
        assert!(bytes.len() <= MAX_DOCUMENT);
        assert_eq!(Effect::parse(&bytes)?.frame(0)?.len(), 16384);
        Ok(())
    }

    #[test]
    fn edit_reload_and_export_sources() -> Result<()> {
        let ctx = egui::Context::default();
        let mut ui = Studio::start(&ctx)?;
        ui.load(ORBIT)?;
        assert_eq!(ui.effect.frame(0)?.len(), 258);
        ui.history(true);
        ui.load(RING)?;
        assert_eq!(ui.effect.frame(0)?.len(), 64);
        ui.history(true);
        assert_eq!(ui.namespace, "fxwisp");
        assert_eq!(ui.effect.frame(0)?.len(), 64);
        ui.history(false);
        assert!(ui.load(b"{}").is_err());
        assert_eq!(ui.effect.frame(0)?.len(), 64);
        let dir = crate::studio::test_directory("studio-test")?;
        ui.root = dir.clone();
        ui.export();
        let msg = ui.exporting.take().unwrap().recv()??;
        assert!(msg.contains("fxring"));
        let file = dir.join("projects/example_ring-001.mcfx.json");
        let bytes = fs::read(file)?;
        pack::compile(&bytes, "fxring")?.write(&dir.join("packs/fxring"), true)?;
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn density_matches_compile_and_restores_original() -> Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load(SIGIL)?;
        let before = app.snapshot.clone();
        app.density(false);
        let stats = pack::compile(&app.snapshot, "fxsigil")?.stats;
        assert!(app.effect.counts.peak < 1300);
        assert_eq!(stats["peak_sites"], app.effect.counts.peak);
        assert_eq!(stats["particle_commands"], app.effect.counts.total);
        assert_eq!(stats["events"], app.effect.counts.events);
        app.history(true);
        assert_eq!(app.snapshot, before);
        Ok(())
    }
    #[test]
    fn reading_every_inspector_does_not_edit_the_document() -> Result<()> {
        let ctx = egui::Context::default();
        let mut app = Studio::start(&ctx)?;
        for kind in [
            "polygon",
            "prism",
            "stroke",
            "disc",
            "box",
            "octahedron",
            "random_cloud",
            "burst",
            "spray",
            "trails",
            "wave",
            "helix",
            "bezier",
            "sphere",
            "points",
            "line",
            "ring",
        ] {
            let mut doc: Value = serde_json::from_slice(&new_project())?;
            doc["emitters"][0] = layers::layer(kind, 60);
            app.load(&serde_json::to_vec(&doc)?)?;
            let n = app.undo.len();
            let msg = app.message.clone();
            let _ = ctx.run(Default::default(), |ctx| app.draw(ctx));
            assert_eq!(app.doc, doc, "{kind}");
            assert_eq!(app.message, msg, "{kind}");
            assert_eq!(app.undo.len(), n);
        }
        Ok(())
    }
    #[test]
    fn layer_edit_and_round_trip() -> Result<()> {
        let ctx = egui::Context::default();
        let mut app = Studio::start(&ctx)?;
        app.load(&new_project())?;
        for k in [
            "helix", "sphere", "points", "line", "bezier", "ring", "bezier",
        ] {
            let mut next = app.doc.clone();
            let layers = next["emitters"].as_array_mut().unwrap();
            let i = layers::append(layers, layers::layer(k, 60));
            app.load(&serde_json::to_vec(&next)?)?;
            app.selected = i;
            let _ = ctx.run(Default::default(), |ctx| app.draw(ctx));
            assert_eq!(app.doc, next);
        }
        let bytes = serde_json::to_vec(&app.doc)?;
        let count = app.effect.frame(0)?.len();
        assert_eq!(count, 601);
        assert_eq!(pack::compile(&bytes, "demo")?.stats["peak_sites"], count);
        app.load(NOVA)?;
        assert_eq!(app.namespace, "fxnova");
        app.history(true);
        assert_eq!(app.effect.frame(0)?.len(), count);
        app.history(false);
        assert_eq!(app.effect.frame(0)?.len(), 646);
        Ok(())
    }

    #[test]
    #[ignore = "needs Vulkan or a software adapter"]
    fn offscreen() -> Result<()> {
        use eframe::egui_wgpu::{Renderer, ScreenDescriptor};
        use wgpu::*;
        let narrow = std::env::var_os("MCFX_NARROW").is_some();
        let (width, height) = if narrow { (960, 640) } else { (1280, 800) };
        let instance = Instance::new(&InstanceDescriptor::default());
        let adapter =
            pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))?;
        eprintln!("{:?}", adapter.get_info());
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))?;
        let format = TextureFormat::Rgba8Unorm;
        let mut renderer = Renderer::new(&device, format, Default::default());
        renderer
            .callback_resources
            .insert(Pipeline::new(&device, format));
        let ctx = egui::Context::default();
        let mut app = Studio::start(&ctx)?;
        let dir = crate::studio::test_directory("preview")?;
        fs::create_dir_all(dir.join("src/constellation"))?;
        fs::create_dir_all(dir.join("content/poses"))?;
        fs::create_dir_all(dir.join("content/mcfx"))?;
        fs::write(
            dir.join("project.json"),
            r#"{"id":"constellation","label":"星图工坊","namespace":"constellation","datapack":"src/constellation","minecraft_version":"1.21.8"}"#,
        )?;
        fs::write(
            dir.join("src/constellation/pack.mcmeta"),
            r#"{"pack":{"pack_format":81}}"#,
        )?;
        fs::write(
            dir.join("content/poses/watcher.json"),
            include_bytes!("../../examples/watcher.json"),
        )?;
        fs::write(dir.join("content/mcfx/arc.mcfx.json"), ARC)?;
        app.connect(&dir)?;
        app.read_effect("arc")?;
        app.seek(14);
        app.running = false;
        assert_eq!(app.workspace.pose.as_ref().unwrap().id, "watcher");
        fs::remove_dir_all(dir)?;
        if let Some(project) = std::env::var_os("MCFX_PREVIEW_PROJECT") {
            app.load(WISP)?;
            app.connect(Path::new(&project))?;
            app.workspace.visible = false;
            app.seek(31);
            app.camera = Camera {
                yaw: 0.53,
                pitch: 0.49,
                zoom: 1.68,
                target: [0., 1., 0.],
            };
            ensure!(app.workspace.pose.is_some(), "请使用恰好一个姿势的预览工程");
        } else {
            let source = match std::env::var("MCFX_EXAMPLE").as_deref() {
                Ok("arc") => None,
                Ok("abyss") => Some(ABYSS),
                Ok("rise") => Some(RISE),
                Ok("burst") => Some(BURST),
                Ok("orrery") => Some(ORRERY),
                Ok("glyph") => Some(GLYPH),
                Ok("sigil") => Some(SIGIL),
                Ok("crystal") => Some(CRYSTAL),
                _ => Some(BLOOM),
            };
            if let Some(source) = source {
                app.workspace = Default::default();
                app.load(source)?;
                if app.tab == Tab::Animate {
                    let tick = std::env::var("MCFX_TICK")
                        .ok()
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or(60)
                        .min(99);
                    app.seek(tick);
                    if source == ORRERY {
                        app.anim.track = Track::Rotation;
                    } else if source == GLYPH {
                        app.selected = 5;
                    } else {
                        app.anim.track = Track::Scale;
                    }
                }
                app.running = false;
                if source == ABYSS {
                    app.seek(
                        std::env::var("MCFX_TICK")
                            .ok()
                            .and_then(|s| s.parse::<u32>().ok())
                            .unwrap_or(62)
                            .min(159),
                    );
                }
                if source == RISE {
                    app.seek(
                        std::env::var("MCFX_TICK")
                            .ok()
                            .and_then(|s| s.parse::<u32>().ok())
                            .unwrap_or(66)
                            .min(139),
                    );
                }
                if source == BURST {
                    app.seek(
                        std::env::var("MCFX_TICK")
                            .ok()
                            .and_then(|s| s.parse::<u32>().ok())
                            .unwrap_or(0)
                            .min(99),
                    );
                }
            }
        }
        if let Ok(tab) = std::env::var("MCFX_TAB") {
            match tab.as_str() {
                "groups" => app.open_groups(),
                "clips" => app.open_clips(),
                "sheet" => app.arrange.sheet = true,
                "render" => {
                    app.start_render(&ctx);
                    app.running = false;
                }
                "load" => {
                    app.tools.load = true;
                    app.tools.metric = 2;
                }
                "select" => {
                    app.tools.boxing = true;
                    app.tools.view.reset(99);
                    app.tools.view.zoom(30, 2.);
                    for n in [Node::Group(0), Node::Group(1)] {
                        for k in Track::Rotation.keys(n.get(&app.doc)) {
                            let t = k["tick"].as_u64().unwrap() as u32;
                            if (20..=55).contains(&t) {
                                app.tools.selected.insert((n, Track::Rotation, t));
                            }
                        }
                    }
                }
                "budget" | "compare" | "optimized" => {
                    app.choose_tab(Tab::Budget);
                    app.preset_abyss();
                    app.perf.distance = std::env::var("MCFX_DISTANCE")
                        .ok()
                        .and_then(|x| x.parse().ok())
                        .unwrap_or(8);
                    app.perf.instances = std::env::var("MCFX_INSTANCES")
                        .ok()
                        .and_then(|x| x.parse().ok())
                        .unwrap_or(1);
                    app.perf.spacing = std::env::var("MCFX_SPACING")
                        .ok()
                        .and_then(|x| x.parse().ok())
                        .unwrap_or(0);
                    app.refresh_output();
                    if tab == "compare" {
                        app.start_comparison(&ctx);
                    }
                    if tab == "optimized" {
                        app.start_render(&ctx);
                        app.running = false;
                    }
                }
                "life" => app.choose_tab(Tab::Life),
                "field" => app.choose_tab(Tab::Field),
                "layers" => {
                    app.tools.load = true;
                    app.tools.layers = true;
                    app.tools.metric = 0;
                    app.editor.observe = true;
                }
                "emit" => app.choose_tab(Tab::Emit),
                "zone" => {
                    app.choose_tab(Tab::Emit);
                    app.editor.area = true;
                }
                "draw" => app.choose_tab(Tab::Draw),
                "home" => app.choose_tab(Tab::Home),
                "view" => app.choose_tab(Tab::View),
                "project" => app.choose_tab(Tab::Project),
                "exit" => {
                    app.density(false);
                    app.request(Pending::Exit);
                }
                _ => {}
            }
        }
        if std::env::var("MCFX_SCENE").as_deref() == Ok("lesson") {
            app.begin_lesson()?;
        } else if let Ok(tab) = std::env::var("MCFX_SCENE") {
            let tick = std::env::var("MCFX_TICK")
                .ok()
                .and_then(|v| v.parse().ok())
                .or_else(|| pen_preview(&tab))
                .or_else(|| focus::vision::preview_tick(&tab))
                .unwrap_or(85);
            if mirror_preview(&tab).is_some() {
                app.load(flow::builtin_bytes(&tab)?)?;
                app.jump(tick);
                if let Ok(mode) = std::env::var("MCFX_FOCUS") {
                    if mode == "trail921" {
                        app.focus_trail_preview()?;
                    } else if mode == "wake93" {
                        app.focus_wake_preview()?;
                    } else if mode == "formation92" {
                        app.focus_formation_preview()?;
                    } else if mode == "encounter91" {
                        app.focus_encounter_preview()?;
                    } else if mode == "component88" {
                        app.focus_component();
                    } else if mode == "mod87" {
                        app.focus_modulation();
                    } else if mode == "params86" {
                        ensure!(app.focus_clip_parameters(), "请打开有事件片段的作品");
                    } else if mode == "clip85" {
                        ensure!(app.focus_first_clip(), "请打开有事件片段的作品");
                    } else if mode == "rhythm841" {
                        app.open_ride();
                        app.ride.events = true;
                        app.ride.page = ride::Page::Rhythm;
                    } else if matches!(mode.as_str(), "ride84" | "socket84") {
                        app.open_ride();
                        app.ride.events = true;
                        app.ride.page = if mode == "socket84" {
                            ride::Page::Socket
                        } else {
                            ride::Page::Score
                        };
                        app.jump(tick);
                    } else if mode == "ride83" {
                        app.open_ride();
                        app.ride.events = true;
                        app.jump(tick);
                    } else if matches!(mode.as_str(), "continuity71" | "compare71") {
                        app.start_render(&ctx);
                        let r = app
                            .render
                            .as_mut()
                            .ok_or_else(|| anyhow::anyhow!("无法启动笔迹检查"))?;
                        r.continuity.open = true;
                        r.continuity.compare = mode == "compare71";
                        app.running = false;
                    } else if matches!(mode.as_str(), "pen70" | "pen70-edit") {
                        ensure!(app.preview_pen(Some(tick)), "未找到书写笔触");
                        if mode == "pen70" {
                            app.start_render(&ctx);
                            ensure!(app.render.is_some(), "无法进入笔触渲染");
                            app.running = false;
                        } else if std::env::var("MCFX_PEN_PAGE").as_deref() != Ok("authored") {
                            app.pen.preview(
                                std::env::var("MCFX_PEN_PAGE").as_deref().unwrap_or("shape"),
                            );
                        }
                    } else if matches!(mode.as_str(), "brush69" | "brush69-edit") {
                        app.open_brush();
                        app.jump(tick);
                        if mode == "brush69" {
                            app.start_render(&ctx);
                            app.running = false;
                            let vision =
                                &mut app.render.as_mut().context("无法进入局部对照")?.vision;
                            vision.compare = true;
                            vision.local_overlay();
                        }
                    } else if matches!(mode.as_str(), "vision68" | "vision68-edit") {
                        app.open_vision();
                        if mode == "vision68" {
                            ensure!(app.effect.vision_report().is_some(), "请先启用视觉寿命");
                            app.start_render(&ctx);
                            app.running = false;
                            app.render
                                .as_mut()
                                .context("无法进入轮廓检查")?
                                .vision
                                .compare = true;
                        }
                    } else if let Some(page) = mode.strip_prefix("contact") {
                        app.choose_tab(Tab::View);
                        app.toggle_contact();
                        app.contact.page = page.parse().unwrap_or(0);
                    } else if mode == "surface62" {
                        app.choose_tab(Tab::View);
                        app.surface_preview();
                    } else if mode == "guide67" || mode == "review67" {
                        app.choose_tab(Tab::View);
                        if mode == "guide67" {
                            app.guidance_preview();
                        } else {
                            app.guidance_review_preview();
                        }
                    } else if mode == "spatial66" {
                        app.choose_tab(Tab::View);
                        app.spatial_preview();
                    } else if mode == "views66" {
                        app.choose_tab(Tab::View);
                        app.spatial_views_preview();
                    } else if mode == "group65" {
                        app.choose_tab(Tab::View);
                        app.group_preview();
                    } else if mode == "clip64" {
                        app.choose_tab(Tab::View);
                        app.clip_preview();
                        ensure!(app.event_clip_open(), "所选作品没有可预览的动画片段");
                    } else if mode == "event63" {
                        app.choose_tab(Tab::View);
                        app.event_preview();
                    } else if mode == "independent" {
                        app.choose_tab(Tab::View);
                        app.independent_preview();
                    } else {
                        app.focus_preview(&ctx, &mode);
                    }
                }
            } else if matches!(
                tab.as_str(),
                "huifeng"
                    | "breeze"
                    | "orbs"
                    | "orbs_a"
                    | "orbs_b"
                    | "wind58"
                    | "leaf58"
                    | "pull58"
                    | "yuyu"
                    | "shuyu"
                    | "beads"
                    | "beads_a"
                    | "beads_b"
                    | "pop57"
                    | "ember57"
                    | "edge57"
                    | "luoyu"
                    | "yiling"
                    | "tuzhu"
                    | "tuzhu_a"
                    | "tuzhu_b"
                    | "liuyu"
                    | "yihen"
                    | "orb"
                    | "orb_a"
                    | "orb_b"
                    | "luan"
                    | "suling"
                    | "whelp"
                    | "whelp_a"
                    | "whelp_b"
                    | "crane"
                    | "egret"
                    | "glance"
                    | "glanceb"
                    | "coil"
                    | "brush"
                    | "dragon"
                    | "inkline"
                    | "tide"
                    | "tide_r"
                    | "carp"
                    | "carp_n"
                    | "jin_p"
                    | "bai_p"
                    | "jin"
                    | "bai"
                    | "shoal"
                    | "koi"
                    | "starlet"
                    | "eddy"
                    | "aroma"
                    | "wake"
                    | "wake_p"
                    | "nectar"
                    | "rain"
                    | "twinkle"
                    | "scent"
                    | "meteor"
                    | "vesper"
                    | "zephyr"
                    | "ever"
                    | "six"
                    | "gleam"
                    | "aster"
                    | "bow"
                    | "crown"
                    | "lune"
                    | "dew"
                    | "pearl"
                    | "tempo"
                    | "even"
                    | "line"
                    | "chime"
                    | "river"
                    | "reed"
                    | "home"
                    | "drift"
                    | "gilt"
                    | "fleck"
                    | "scales"
                    | "firefly"
                    | "ember"
                    | "stars"
            ) {
                app.load(match tab.as_str() {
                    "huifeng" => HUIFENG,
                    "breeze" => BREEZE,
                    "orbs" => ORBS,
                    "orbs_a" => ORBS_A,
                    "orbs_b" => ORBS_B,
                    "wind58" => WIND58,
                    "leaf58" => LEAF58,
                    "pull58" => PULL58,
                    "yuyu" => YUYU,
                    "shuyu" => SHUYU,
                    "beads" => BEADS,
                    "beads_a" => BEADS_A,
                    "beads_b" => BEADS_B,
                    "pop57" => POP57,
                    "ember57" => EMBER57,
                    "edge57" => EDGE57,
                    "luoyu" => LUOYU,
                    "yiling" => YILING,
                    "tuzhu" => TUZHU,
                    "tuzhu_a" => TUZHU_A,
                    "tuzhu_b" => TUZHU_B,
                    "liuyu" => LIUYU,
                    "yihen" => YIHEN,
                    "orb" => ORB,
                    "orb_a" => ORB_A,
                    "orb_b" => ORB_B,
                    "luan" => LUAN,
                    "suling" => SULING,
                    "whelp" => WHELP,
                    "whelp_a" => WHELP_A,
                    "whelp_b" => WHELP_B,
                    "crane" => CRANE,
                    "egret" => EGRET,
                    "glance" => GLANCE,
                    "glanceb" => GLANCEB,
                    "coil" => COIL,
                    "brush" => BRUSH,
                    "tide" => TIDE,
                    "tide_r" => TIDE_R,
                    "dragon" => DRAGON,
                    "inkline" => INKLINE,
                    "carp" => CARP,
                    "carp_n" => CARP_N,
                    "jin_p" => JIN_P,
                    "bai_p" => BAI_P,
                    "wake_p" => WAKE_P,
                    "jin" => JIN,
                    "bai" => BAI,
                    "wake" => WAKE,
                    "shoal" => SHOAL,
                    "koi" => KOI,
                    "nectar" => NECTAR,
                    "starlet" => RIPPLE,
                    "eddy" => EDDY,
                    "aroma" => AROMA,
                    "rain" => RAIN,
                    "twinkle" => TWINKLE,
                    "scent" => SCENT,
                    "meteor" => METEOR,
                    "vesper" => VESPER,
                    "zephyr" => ZEPHYR,
                    "ever" => EVER,
                    "six" => SIX,
                    "gleam" => GLEAM,
                    "aster" => ASTER,
                    "bow" => BOW,
                    "pearl" => PEARL,
                    "crown" => CROWN,
                    "lune" => LUNE,
                    "dew" => DEW,
                    "tempo" => TEMPO,
                    "even" => EVEN,
                    "line" => LINE,
                    "chime" => CHIME,
                    "river" => RIVER,
                    "reed" => REED,
                    "home" => HOMEWARD,
                    "drift" => DRIFT,
                    "firefly" => FIREFLY,
                    "ember" => EMBER,
                    "stars" => STARS,
                    "gilt" => GILT,
                    "fleck" => FLECK,
                    _ => SCALES,
                })?;
                app.jump(tick);
                if matches!(
                    tab.as_str(),
                    "luan" | "suling" | "whelp" | "whelp_a" | "whelp_b"
                ) {
                    app.rig.page = 11;
                }
                if let Ok(mode) = std::env::var("MCFX_READABILITY") {
                    app.start_render(&ctx);
                    if let Some(r) = &mut app.render {
                        r.inspect(&mode);
                    }
                    app.running = false;
                }
            } else if matches!(tab.as_str(), "fan" | "halo" | "silk") {
                app.load(match tab.as_str() {
                    "halo" => HALO,
                    "silk" => SILK,
                    _ => FAN,
                })?;
                app.jump(tick);
            } else if matches!(tab.as_str(), "ink" | "glow") {
                app.load(GLOW)?;
                app.jump(tick);
                if tab == "ink" {
                    app.ink = Default::default();
                }
            } else if matches!(tab.as_str(), "wings" | "weights" | "morph") {
                app.load(WING)?;
                app.jump(tick);
                if tab == "weights" {
                    app.assembly.page = 1;
                    app.editor.sculpt.paint = Some(Default::default());
                }
                if tab == "morph" {
                    app.arrange.sheet = true;
                    app.show_animation(Track::Morph);
                }
            } else if tab == "petal" {
                app.load(PETAL)?;
                app.jump(tick);
            } else if tab == "trajectory" {
                app.load(include_bytes!("../../examples/shade/sharc.mcfx.json"))?;
                app.tab = Tab::Draw;
                app.selected = 0;
                app.editor.select_shape();
                app.jump(tick);
            } else if tab == "library" {
                app.library.open = true;
            } else {
                app.demo_frame(&tab, tick)?;
            }
        }
        let before = app.snapshot.clone();
        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: 1.,
        };
        let extent = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: (width * height * 4) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let movie = std::env::var_os("MCFX_RGBA")
            .map(fs::File::create)
            .transpose()?;
        let mut movie = movie.map(std::io::BufWriter::new);
        let frames = if movie.is_some() {
            app.workflow
                .as_mut()
                .map(|f| {
                    if let Some(n) = f.battle_movie(None) {
                        n
                    } else if f.doc.runtime.empty() {
                        f.doc.duration_ticks
                    } else {
                        let rt = &f.doc.runtime;
                        let id = std::env::var("MCFX_DEMO").unwrap_or("normal".into());
                        rt.trace(&f.doc, rt.demos.iter().find(|d| d.id == id))
                            .unwrap()
                            .len() as u32
                    }
                })
                .unwrap_or_else(|| app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32)
        } else {
            1
        };
        let warmup = if matches!(std::env::var("MCFX_TAB").as_deref(), Ok("clips" | "groups")) {
            9
        } else {
            2
        };
        for i in 0..frames + warmup {
            if movie.is_some() {
                if let Some(flow) = &mut app.workflow {
                    if flow.battle_movie(Some(i.saturating_sub(warmup))).is_some() {
                        // The battle owns its own clock.
                    } else if flow.doc.runtime.empty() {
                        flow.tick = i.saturating_sub(warmup);
                    } else if i > warmup {
                        flow.advance_trial(1);
                    }
                } else {
                    app.seek(i.saturating_sub(warmup));
                }
            }
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(width as f32, height as f32),
                    )),
                    ..Default::default()
                },
                |ctx| app.draw(ctx),
            );
            assert!(app.snapshot == before, "Rendering modified the source");
            assert!(!app.message.contains("无法修改"), "{}", app.message);
            let jobs = ctx.tessellate(output.shapes, 1.);
            for (id, data) in &output.textures_delta.set {
                renderer.update_texture(&device, &queue, *id, data);
            }
            let mut encoder = device.create_command_encoder(&Default::default());
            let other = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
            {
                let mut pass = encoder
                    .begin_render_pass(&RenderPassDescriptor {
                        color_attachments: &[Some(RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: Operations {
                                load: LoadOp::Clear(Color::BLACK),
                                store: StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    })
                    .forget_lifetime();
                renderer.render(&mut pass, &jobs, &screen);
            }
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 4),
                        rows_per_image: None,
                    },
                },
                extent,
            );
            queue.submit(other.into_iter().chain([encoder.finish()]));
            if let Some(out) = &mut movie
                && i >= warmup
            {
                buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
                device.poll(PollType::wait_indefinitely())?;
                out.write_all(&buffer.slice(..).get_mapped_range())?;
                buffer.unmap();
            }
            for id in &output.textures_delta.free {
                renderer.free_texture(id);
            }
        }
        if let Some(mut out) = movie {
            out.flush()?;
            return Ok(());
        }
        buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::wait_indefinitely())?;
        let pixels = buffer.slice(..).get_mapped_range();
        let cyan = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                let (x, y) = (i % width as usize, i / width as usize);
                (110..830).contains(&x)
                    && (220..590).contains(&y)
                    && c[1] > 232
                    && c[2] > 192
                    && c[0] < 78
            })
            .count();
        assert!(
            std::env::var_os("MCFX_TAB").is_some()
                || std::env::var_os("MCFX_TICK").is_some()
                || std::env::var_os("MCFX_SCENE").is_some()
                || cyan > 55,
            "particle pass missing: {cyan} cyan pixels"
        );
        if let Ok(path) = std::env::var("MCFX_SCREENSHOT") {
            let mut png = png::Encoder::new(fs::File::create(path)?, width, height);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            png.write_header()?.write_image_data(&pixels)?;
        }
        Ok(())
    }
}
