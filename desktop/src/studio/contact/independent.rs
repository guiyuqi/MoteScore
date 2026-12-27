//! Particle physics shares surfaces, undo history and transactions with contacts.
//! All picking, isolation and camera state live here, never in the saved program.
use super::*;
use mcfx::effect::contact::independent::{
    Action, Emitter, Event, Kind, Material, Origin, Override, Report as SimulationReport,
    Simulation, Track,
};
pub(super) mod artwork;
pub(super) mod clip;
mod debugger;
pub(super) mod ensemble;
mod skin;
const LOOK: usize = 7;
pub(super) const GLYPH: usize = 8;
pub(super) const EMIT: usize = 3;
pub(super) const SURFACE: usize = 4;
pub(super) const DEBUG: usize = 5;
const BUDGET: usize = 6;
#[derive(Default)]
pub(super) struct Inspector {
    pub emitter: usize,
    pub track: Option<usize>,
    pub event: Option<usize>,
    pub solo: bool,
    pub follow: bool,
    pub hidden: bool,
    pub drag: Option<viewport::physics::EmitterDrag>,
    pub art: artwork::Editor,
}
const KINDS: [(Kind, &str); 4] = [
    (Kind::Rain, "雨滴"),
    (Kind::Spark, "火星"),
    (Kind::Feather, "羽毛"),
    (Kind::Light, "光点"),
];
const ACTIONS: [(Action, &str); 7] = [
    (Action::Pass, "穿过"),
    (Action::Bounce, "反弹"),
    (Action::Slide, "滑动"),
    (Action::Stick, "吸附"),
    (Action::Vanish, "消散"),
    (Action::Tint, "染色"),
    (Action::Float, "漂浮"),
];
fn label<T: PartialEq>(v: T, table: &[(T, &'static str)]) -> &'static str {
    table.iter().find(|item| item.0 == v).unwrap().1
}
pub(super) fn material_menu(ui: &mut Ui, s: &mut Surface) {
    menu(
        ui,
        "材质",
        &mut s.material,
        &[
            (Material::Stone, "石面"),
            (Material::Water, "水面"),
            (Material::Ice, "冰面"),
            (Material::Metal, "金属"),
            (Material::Mud, "泥地"),
            (Material::Leaf, "叶片"),
            (Material::Shield, "护盾"),
        ],
    );
}
fn color(ui: &mut Ui, value: &mut V) {
    ui.horizontal(|ui| {
        ui.label("颜色");
        let mut c = value.map(|x| x as f32);
        if ui.color_edit_button_rgb(&mut c).changed() {
            *value = c.map(f64::from)
        }
    });
}
pub(super) fn control(ui: &mut Ui, title: &str, v: &mut u32, min: u32, max: u32) -> bool {
    let r = ui.add(
        DragValue::new(v)
            .prefix(format!("{title} "))
            .range(min..=max),
    );
    let changed = r.changed();
    hit(r, title);
    changed
}
fn xyz(ui: &mut Ui, title: &str, v: &mut V, min: f64, max: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(title);
        for (i, x) in v.iter_mut().enumerate() {
            hit(
                ui.add(
                    DragValue::new(x)
                        .speed(0.005)
                        .max_decimals(5)
                        .range(min..=max),
                ),
                &format!("{title}{i}"),
            );
        }
    });
}
fn response(ui: &mut Ui, o: &mut Override) {
    menu(ui, "运动", &mut o.action, &ACTIONS);
    if o.action == Action::Bounce {
        field(ui, "弹性", &mut o.restitution, 0., 1.);
    }
    if matches!(
        o.action,
        Action::Bounce | Action::Slide | Action::Float | Action::Pass | Action::Tint
    ) {
        field(ui, "摩擦", &mut o.friction, 0., 1.);
    }
    if matches!(o.action, Action::Slide | Action::Float) {
        control(ui, "边沿停留", &mut o.hold, 0, 240);
    }
    menu(
        ui,
        "接触效果",
        &mut o.style,
        &[
            (Style::None, "无"),
            (Style::Ripple, "涟漪"),
            (Style::Splash, "水花"),
            (Style::Spark, "飞溅"),
            (Style::Flash, "闪光"),
        ],
    );
    if o.style != Style::None {
        ui.horizontal_wrapped(|ui| {
            control(ui, "效果点数", &mut o.count, 1, 64);
            control(ui, "持续", &mut o.life, 1, 240);
        });
        field(ui, "效果半径", &mut o.radius, 0.001, 64.);
    }
    control(ui, "子粒子数", &mut o.children, 0, 12);
    if o.action == Action::Tint || o.style != Style::None {
        color(ui, &mut o.color);
    }
}
impl Inspector {
    fn choose_emitter(&mut self, ui: &mut Ui, sim: &Simulation) {
        self.emitter = self.emitter.min(sim.emitters.len().saturating_sub(1));
        let names: Vec<_> = sim
            .emitters
            .iter()
            .enumerate()
            .map(|(i, e)| format!("{} · {} / {}", i + 1, label(e.kind, &KINDS), e.source))
            .collect();
        if names.len() > 1 {
            let previous = self.emitter;
            menu(
                ui,
                "发射器",
                &mut self.emitter,
                &names
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (i, n.as_str()))
                    .collect::<Vec<_>>(),
            );
            if previous != self.emitter {
                self.track = None;
                self.event = None;
            }
        }
    }
    pub(super) fn response_panel(
        &mut self,
        ui: &mut Ui,
        sim: &mut Option<Simulation>,
        s: &Surface,
    ) {
        let Some(sim) = sim else {
            ui.small("先在「发射」添加粒子，再定制材质响应。");
            return;
        };
        ui.separator();
        self.choose_emitter(ui, sim);
        let Some(e) = sim.emitters.get_mut(self.emitter) else {
            return;
        };
        let current = e.response(s);
        let custom = e.overrides.iter().position(|o| o.surface == s.id);
        let mut edited = custom.is_some();
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                MINT,
                format!(
                    "{}  →  {}",
                    label(e.kind, &KINDS),
                    label(current.action, &ACTIONS)
                ),
            );
            hit(ui.checkbox(&mut edited, "覆盖材质"), "覆盖材质");
        });
        match (custom, edited) {
            (Some(i), false) => {
                e.overrides.remove(i);
            }
            (None, true) => {
                e.overrides.push(Override {
                    surface: s.id.clone(),
                    ..current
                });
            }
            _ => {}
        }
        if let Some(o) = e.overrides.iter_mut().find(|o| o.surface == s.id) {
            response(ui, o);
            ui.small("只覆盖此发射器和交互面。取消勾选可恢复材质默认值。");
        }
        ui.separator();
    }
}

fn emission(
    ui: &mut Ui,
    e: &mut Emitter,
    layers: &[(String, &str)],
    tick: u32,
    duration: u32,
) -> Option<u32> {
    let source = e.source.clone();
    menu(ui, "来源层", &mut e.source, layers);
    if source != e.source {
        e.point = 0;
    }
    let origin = e.origin;
    menu(
        ui,
        "发射位置",
        &mut e.origin,
        &[
            (Origin::World, "固定区域"),
            (Origin::Layer, "跟随图层"),
            (Origin::Point, "指定造型点"),
            (Origin::All, "全部造型点"),
            (Origin::Array, "阵列"),
            (Origin::Stream, "接管已有发射"),
        ],
    );
    if origin != e.origin && origin == Origin::World {
        e.center = [0.; 3];
    }
    if e.origin == Origin::Point {
        ui.add(
            DragValue::new(&mut e.point)
                .prefix("点号 ")
                .range(0..=16383),
        );
    }
    if e.origin == Origin::Stream {
        ui.small("整层接管图案或曲面发射，原发射不再单独绘制。区间只限制出生，初速度与偏移叠加。");
        if button(ui, "仅用原始出生位置与速度") {
            e.center = [0.; 3];
            e.half = [0.; 3];
            e.velocity = [0.; 3];
            e.spread = [0.; 3];
        }
    }
    menu(ui, "粒子类型", &mut e.kind, &KINDS);
    ui.horizontal_wrapped(|ui| {
        let mut end = e.end.unwrap_or(duration);
        control(ui, "起", &mut e.start, 0, end.saturating_sub(1));
        if control(ui, "止", &mut end, e.start + 1, duration) {
            e.end = (end < duration).then_some(end)
        }
        control(ui, "寿命", &mut e.life, 1, 2400);
    });
    if e.origin != Origin::Stream {
        ui.horizontal_wrapped(|ui| {
            control(ui, "每隔", &mut e.interval, 1, 72000);
            ui.label("刻");
            control(ui, "每次", &mut e.count, 1, 256);
        });
    }
    ui.separator();
    vector(
        ui,
        if e.origin == Origin::World {
            "位置"
        } else {
            "偏移"
        },
        &mut e.center,
        -10000.,
    );
    xyz(ui, "半长", &mut e.half, 0., 1000.);
    xyz(ui, "初速度", &mut e.velocity, -64., 64.);
    ui.small("金点移动，蓝点改速度，绿点改范围。Esc 取消。Shift 点来源层可改为单点发射并清零偏移与范围。");
    ui.collapsing("随机分布与受力", |ui| {
        xyz(ui, "速度随机", &mut e.spread, 0., 64.);
        ui.add(
            DragValue::new(&mut e.seed)
                .prefix("种子 ")
                .clamp_existing_to_range(false),
        );
        field(ui, "碰撞半径", &mut e.radius, 0., 8.);
        field(ui, "质量", &mut e.mass, 0.01, 1000.);
        field(ui, "重力", &mut e.gravity, -5., 5.);
        field(ui, "阻力", &mut e.drag, 0., 1.);
        if !matches!(e.origin, Origin::Stream | Origin::World) {
            field(ui, "继承", &mut e.inherit, 0., 1.);
        }
        xyz(ui, "风力", &mut e.wind, -5., 5.);
        let mut animate = e.wind_end.is_some();
        if ui.checkbox(&mut animate, "风力渐变").changed() {
            e.wind_end = animate.then_some(e.wind);
        }
        if let Some(v) = &mut e.wind_end {
            xyz(ui, "终值", v, -5., 5.);
        }
    });
    ui.collapsing("颜色、颗粒与拖尾", |ui| {
        color(ui, &mut e.color);
        field(ui, "颗粒尺寸", &mut e.scale, 0.01, 4.);
        control(ui, "拖尾", &mut e.trail, 0, 16);
    });
    let mut data = json!({"physics":e.physics});
    let jump = crate::studio::bones::inline_physics(ui, &mut data, tick, duration, true);
    e.physics = serde_json::from_value(data["physics"].clone()).unwrap_or_default();
    jump
}

impl Studio {
    pub(in crate::studio) fn independent_open(&self) -> bool {
        self.contact_open() && self.contact.page >= EMIT
    }
    pub(in crate::studio) fn contact_dragging(&self) -> bool {
        self.contact_open()
            && (self.contact.design.retime.is_some()
                || self.contact.drag.is_some()
                || self.contact.physics.drag.is_some()
                || self.contact.physics.art.drag.is_some()
                || self.contact.physics.art.ensemble.dragging()
                || self
                    .contact
                    .physics
                    .art
                    .clip
                    .as_ref()
                    .is_some_and(|s| s.retime.is_some()))
    }
    pub(in crate::studio) fn toggle_independent(&mut self) {
        if self.design_active() && self.independent_open() {
            self.contact.page = EMIT;
            return;
        }
        let open = !self.independent_open();
        self.contact = Panel {
            open,
            page: EMIT,
            surface: self.contact.surface,
            ..Default::default()
        };
        if open {
            self.focus.open = false;
            self.tools.layers = false;
            self.tools.load = false;
            self.editor.observe = true;
            self.running = false;
            self.message = "先添加发射器，在「环境」放置交互面，点选视口中的粒子查看碰撞。".into();
        }
    }
    pub(super) fn physics_header(&mut self, ui: &mut Ui) {
        if self.clip_header(ui) {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.spacing_mut().button_padding.x = 4.;
            for (page, title) in [
                (EMIT, "发射"),
                (SURFACE, "环境"),
                (LOOK, "外观"),
                (GLYPH, "图案"),
                (DEBUG, "调试"),
                (BUDGET, "预算"),
            ] {
                if hit(
                    ui.selectable_value(&mut self.contact.page, page, title),
                    &format!("物理{title}"),
                ) {
                    if page == DEBUG && self.contact.physics.track.is_none() {
                        self.select_active_particle();
                    } else if page == GLYPH {
                        self.event_preview();
                    }
                }
            }
        });
    }
    pub(super) fn physics_inspect(&mut self, ui: &mut Ui, p: &mut Program, duration: u32) {
        if self.contact.page == EMIT {
            let layers: Vec<_> = labels(&self.doc)
                .into_iter()
                .filter(|(id, _)| !p.rules.iter().any(|r| r.template.as_ref() == Some(id)))
                .collect();
            let Some((source, _)) = layers
                .iter()
                .find(|(id, _)| self.doc["emitters"][self.selected]["id"] == *id)
                .or(layers.first())
            else {
                ui.label("请先启用一个普通图层作为来源。");
                return;
            };
            let inspector = &mut self.contact.physics;
            let n = p.simulation.as_ref().map_or(0, |s| s.emitters.len());
            ui.horizontal_wrapped(|ui| {
                if n < 64 && button(ui, "添加发射器") {
                    let sim = p.simulation.get_or_insert_with(Default::default);
                    inspector.emitter = sim.emitters.len();
                    inspector.track = None;
                    inspector.event = None;
                    sim.emitters.push(Emitter {
                        source: source.clone(),
                        center: [0., 2.6, 0.],
                        half: [0.9, 0., 0.45],
                        ..Default::default()
                    });
                }
                if n > 0
                    && n < 64
                    && p.simulation.as_ref().is_some_and(|s| {
                        s.emitters[inspector.emitter.min(n - 1)].origin != Origin::Stream
                    })
                    && button(ui, "复制发射器")
                {
                    let sim = p.simulation.as_mut().unwrap();
                    let mut copy = sim.emitters[inspector.emitter.min(n - 1)].clone();
                    copy.seed = copy.seed.wrapping_add(1);
                    sim.emitters.push(copy);
                    inspector.emitter = n;
                    inspector.track = None;
                    inspector.event = None;
                }
                if n > 0 && button(ui, "删除发射器") {
                    let sim = p.simulation.as_mut().unwrap();
                    sim.emitters.remove(inspector.emitter.min(n - 1));
                    inspector.track = None;
                    inspector.event = None;
                    if sim.emitters.is_empty() {
                        p.simulation = None;
                    }
                }
            });
            let Some(sim) = &mut p.simulation else {
                ui.label("从一滴雨开始");
                ui.small("① 添加发射器，拖动视口中的金点定位。\n② 在「环境」添加交互面，指定材质。\n③ 在「外观」单独调整本体与拖尾。\n④ 选中「调试」事件，绑定「图案」后检查「预算」。");
                return;
            };
            inspector.choose_emitter(ui, sim);
            let Some(e) = sim.emitters.get_mut(inspector.emitter) else {
                return;
            };
            let jump = ui
                .push_id(inspector.emitter, |ui| {
                    emission(ui, e, &layers, self.tick, duration)
                })
                .inner;
            if let Some(t) = jump {
                self.jump(t);
            }
            if p.surfaces.is_empty() && button(ui, "下一步 · 设置环境") {
                self.contact.page = SURFACE;
            }
            return;
        }
        if p.simulation.is_none() {
            if button(ui, "先添加发射器") {
                self.contact.page = EMIT;
            }
            return;
        }
        match self.contact.page {
            DEBUG => self.inspect_body(ui, p),
            LOOK => self.body_look(ui, p.simulation.as_mut().unwrap()),
            GLYPH if self.event_clip_open() => self.clip_panel(ui, p),
            GLYPH => self.glyph_panel(ui, p),
            _ => self.physics_budget(ui, p),
        }
    }
}
