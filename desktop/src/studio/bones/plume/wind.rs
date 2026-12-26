//! Two clocks on one inspector: field keys in effect ticks, stages in percent.
use super::*;
use mcfx::effect::{
    Effect,
    physics::{Kind, Op, Program, Shape, Space, Stage, Zone},
};
mod gizmo;
const OPS: &[(Op, &str)] = &[
    (Op::Drag, "空气阻力"),
    (Op::Gravity, "重力"),
    (Op::Accelerate, "定向加速"),
    (Op::Float, "漂浮"),
    (Op::Spin, "翻转"),
    (Op::Influence, "受力倍率"),
    (Op::Size, "缩放"),
    (Op::Light, "亮度"),
];
const KINDS: &[(Kind, &str)] = &[
    (Kind::Wind, "定向风"),
    (Kind::Vortex, "旋涡"),
    (Kind::Attract, "吸引"),
    (Kind::Repel, "排斥"),
    (Kind::Turbulence, "湍流"),
    (Kind::Lift, "上升气流"),
    (Kind::Resistance, "阻力区域"),
    (Kind::Guide, "路径引导"),
];

#[derive(Clone, Default)]
pub(super) struct Desk {
    pub page: usize,
    pub zone: usize,
    stage: usize,
    copy: Option<Vec<Stage>>,
    pub drawing: bool,
    pub arrows: bool,
}
impl Desk {
    pub(super) fn for_zones(yes: bool) -> Self {
        Self {
            page: usize::from(yes),
            arrows: true,
            ..Self::default()
        }
    }
}
impl Studio {
    pub(super) fn physics_panel(&mut self, ui: &mut Ui, s: &mut Skeleton, d: u32) -> bool {
        let Some(p) = s.plume.as_mut() else {
            return false;
        };
        let id = self.plume_id().to_string();
        let ed = &mut self.rig.glow;
        if !p
            .tracks
            .get(ed.selected)
            .is_some_and(|a| a.instance.is_some())
        {
            ed.air.page = 0;
            return false;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["挂点与发射", "力场", "寿命", "分析"]
                .into_iter()
                .enumerate()
            {
                if hit(ui.selectable_label(ed.air.page == i, label), label) {
                    ed.air.page = i;
                    ed.air.drawing = false;
                    ed.append = false;
                }
            }
        });
        if ed.air.page == 0 {
            return false;
        }
        let mut jump = None;
        let mut restart = false;
        ui.horizontal_wrapped(|ui| {
            let mut j = ed.selected;
            egui::ComboBox::from_id_salt("wind-track")
                .width(142.)
                .selected_text(&p.tracks[j].name)
                .show_ui(ui, |ui| {
                    for (k, a) in p.tracks.iter().enumerate() {
                        if a.instance.is_some() {
                            ui.selectable_value(&mut j, k, &a.name);
                        }
                    }
                });
            if j != ed.selected {
                ed.selected = j;
                ed.members.keys.clear();
                ed.air.stage = 0;
                ed.air.drawing = false;
            }
            if button(ui, "重播") {
                restart = true;
            }
            ui.toggle_value(&mut ed.members.paths, "轨迹");
        });
        let tick = self.tick;
        let j = ed.selected;
        let r = self.effect.accents(&id, tick);
        let length = r
            .and_then(|r| ed.members.member(r, j))
            .map_or(p.tracks[j].life, |m| m.life);
        let reading = r.and_then(|r| {
            ed.members
                .member(r, j)
                .map(|m| m.pose)
                .or_else(|| r.signals.get(j)?.pose)
        });
        if let Some(q) = reading {
            let v = q.motion;
            ui.colored_label(
                MINT,
                format!(
                    "{}   {:.3} 格/刻",
                    q.released
                        .map_or_else(|| "附着".to_string(), |b| format!("脱离后 {} 刻", tick - b)),
                    norm(v.velocity)
                ),
            );
        } else {
            ui.small("拖动时间轴到彩色实例段，查看运动读数");
        }
        ui.separator();
        match ed.air.page {
            1 => fields(ui, p, ed, tick, d, &mut jump),
            2 => {
                let u = reading.and_then(|q| q.released).map(|b| {
                    100. * tick.saturating_sub(b) as f32 / length.saturating_sub(1).max(1) as f32
                });
                life(
                    ui,
                    &mut ed.air,
                    &mut p.tracks[j].instance.as_mut().unwrap().physics,
                    u,
                    false,
                );
                ui.small("每个实例按自己的实际寿命执行。可在「添加与素材」保存整组随动预设。");
            }
            _ => analysis(ui, ed, &mut p.tracks[j], &self.effect, &id, tick, &mut jump),
        }
        if restart {
            self.seek(0);
            self.running = true;
        } else if let Some(t) = jump {
            self.jump(t)
        }
        true
    }
}
fn norm(v: V) -> f64 {
    v.into_iter().map(|x| x * x).sum::<f64>().sqrt()
}
fn fields(ui: &mut Ui, p: &mut Settings, ed: &mut Editor, t: u32, d: u32, jump: &mut Option<u32>) {
    let j = ed.selected;
    let air = &mut ed.air;
    ui.horizontal_wrapped(|ui| {
        if !p.zones.is_empty() {
            air.zone = air.zone.min(p.zones.len() - 1);
            egui::ComboBox::from_id_salt("wind-fields")
                .width(112.)
                .selected_text(&p.zones[air.zone].name)
                .show_ui(ui, |ui| {
                    for (n, z) in p.zones.iter().enumerate() {
                        if ui.selectable_value(&mut air.zone, n, &z.name).clicked() {
                            air.drawing = false;
                        }
                    }
                });
        }
        if p.zones.len() < 16 && button(ui, "新力场") {
            air.zone = p.zones.len();
            let mut z = Zone {
                name: format!("风场 {}", air.zone + 1),
                ..Default::default()
            };
            z.keys[0].center = [0., 1., 0.];
            p.zones.push(z);
            let x = p.tracks[j].instance.as_mut().unwrap();
            x.physics
                .get_or_insert_with(Default::default)
                .links
                .push(air.zone);
        }
        if !p.zones.is_empty() && button(ui, "删场") {
            p.zones.remove(air.zone);
            for a in &mut p.tracks {
                if let Some(m) = a.instance.as_mut().and_then(|x| x.physics.as_mut()) {
                    m.links.retain_mut(|k| {
                        if *k == air.zone {
                            return false;
                        }
                        if *k > air.zone {
                            *k -= 1
                        }
                        true
                    });
                }
            }
            air.zone = air.zone.saturating_sub(1);
            air.drawing = false;
        }
    });
    let Some(z) = p.zones.get_mut(air.zone) else {
        ui.small("添加一个力场，勾选要影响的发射轨。");
        return;
    };
    zone_controls(ui, air, z, t, d, jump, true);
    ui.small("金点移动 · 蓝点转向 · 紫框半径 · 绿点上下调强度");
    ui.separator();
    ui.strong("影响的发射轨");
    for a in &mut p.tracks {
        if let Some(x) = &mut a.instance {
            let mut on = x
                .physics
                .as_ref()
                .is_some_and(|m| m.links.contains(&air.zone));
            if ui.checkbox(&mut on, &a.name).changed() {
                let m = x.physics.get_or_insert_with(Default::default);
                if on {
                    m.links.push(air.zone)
                } else {
                    m.links.retain(|&i| i != air.zone)
                }
            }
        }
    }
}
fn zone_controls(
    ui: &mut Ui,
    air: &mut Desk,
    z: &mut Zone,
    t: u32,
    d: u32,
    jump: &mut Option<u32>,
    mounted: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut z.enabled, "启用");
        ui.add(
            egui::TextEdit::singleline(&mut z.name)
                .desired_width(116.)
                .char_limit(48),
        );
        if mounted {
            ui.toggle_value(&mut air.arrows, "流向");
        }
    });
    let prev = z.kind;
    menu(ui, "类型", &mut z.kind, KINDS);
    if z.kind != prev {
        air.drawing = false;
        if z.kind == Kind::Lift || z.kind == Kind::Vortex {
            for k in &mut z.keys {
                k.axis = [0., 1., 0.];
            }
        }
    }
    menu(
        ui,
        "范围",
        &mut z.shape,
        &[
            (Shape::Sphere, "球形"),
            (Shape::Box, "长方体"),
            (Shape::Cylinder, "圆柱"),
        ],
    );
    menu(
        ui,
        "坐标",
        &mut z.space,
        &[
            (Space::World, "作品空间"),
            (Space::Socket, "跟随发射挂点"),
            (Space::Local, "随脱离基轴固定"),
        ],
    );
    if mounted && z.space != Space::World {
        ui.small("按各轨挂点分别计算。视口显示当前轨的参考位置。");
    }
    let mut k = z.at(t);
    let before = k;
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("第 {t} 刻"));
        if let Ok(i) = z.keys.binary_search_by_key(&t, |v| v.tick) {
            if z.keys.len() > 1 && button(ui, "删本帧") {
                z.keys.remove(i);
                k = z.at(t);
                return;
            }
            ui.small("◆");
        } else if z.keys.len() < 128 && button(ui, "插关键帧") {
            z.insert(k);
        }
    });
    if k != before {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for v in &z.keys {
            if ui
                .selectable_label(v.tick == t, format!("{}t", v.tick))
                .clicked()
            {
                *jump = Some(v.tick.min(d - 1));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("强度");
        ui.add(
            DragValue::new(&mut k.strength)
                .speed(0.0001)
                .range(-1.0..=1.)
                .fixed_decimals(4),
        );
        ui.label("半径");
        ui.add(
            DragValue::new(&mut k.radius)
                .speed(0.02)
                .range(0.01..=1024.)
                .max_decimals(2),
        );
    });
    axes(ui, "中心", &mut k.center, 0.015);
    if matches!(z.kind, Kind::Wind | Kind::Vortex | Kind::Lift) {
        axes(ui, "方向", &mut k.axis, 0.01);
        if norm(k.axis) < 1e-8 {
            k.axis = before.axis;
        }
    }
    if z.keys.len() >= 128 && z.keys.binary_search_by_key(&t, |v| v.tick).is_err() {
        ui.colored_label(view::GOLD, "已有 128 个关键帧。请先移除一个或选择已有帧。");
    }
    if k != before {
        z.insert(k);
    }
    if z.shape != Shape::Sphere {
        number(ui, "高宽比", &mut z.aspect, 0.05, 16.);
    }
    number(ui, "边缘衰减", &mut z.falloff, 0., 8.);
    if !mounted && z.kind == Kind::Guide {
        if z.guide.len() < 32 && button(ui, "加折点") {
            let end = *z.guide.last().unwrap();
            z.guide.push([end[0] + 1., end[1], end[2]]);
        }
        if z.guide.len() > 2 && button(ui, "退一点") {
            z.guide.pop();
        }
        for (i, pt) in z.guide.iter_mut().enumerate() {
            axes(ui, &format!("#{}", i + 1), pt, 0.015);
        }
    } else if z.kind == Kind::Guide {
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut air.drawing, "在视口续画");
            if z.guide.len() > 2 && ui.button("退一点").clicked() {
                z.guide.pop();
            }
            ui.small(format!("{}/32", z.guide.len()));
        });
        ui.small("续画时仅选折点，点击空处延长。退出续画可移动整条线。");
    }
}
fn life(ui: &mut Ui, air: &mut Desk, slot: &mut Option<Program>, mark: Option<f32>, point: bool) {
    ui.horizontal_wrapped(|ui| {
        for (i, label) in ["轻羽飘落", "环绕", "火星升腾", "灵气汇聚"]
            .into_iter()
            .enumerate()
        {
            if button(ui, label) {
                let b = weather::preset(i);
                let m = slot.get_or_insert_with(Default::default);
                m.stages = b
                    .stages
                    .into_iter()
                    .filter(|v| !point || v.op != Op::Spin)
                    .collect();
                m.max_speed = b.max_speed;
                air.stage = 0;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if button(ui, "加行为") {
            let m = slot.get_or_insert_with(Default::default);
            if m.stages.len() < 24 {
                air.stage = m.stages.len();
                m.stages.push(Stage::default())
            }
        }
        if let Some(m) = slot.as_ref()
            && button(ui, "复制行为")
        {
            air.copy = Some(m.stages.clone())
        }
        if let Some(c) = &air.copy
            && button(ui, "粘贴行为")
        {
            slot.get_or_insert_with(Default::default).stages = c.clone();
            air.stage = 0;
        }
    });
    let Some(m) = slot.as_mut() else {
        ui.small("选择一种预设，或添加行为。寿命从脱离时开始。");
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("限速");
        ui.add(
            DragValue::new(&mut m.max_speed)
                .speed(0.002)
                .range(0.0..=32.),
        );
        ui.small("0 不限");
        if !point {
            ui.checkbox(&mut m.align, "沿速度朝向");
        }
    });
    ui.strong("脱离     0%                 50%              100%");
    for (i, op) in m.stages.iter().enumerate() {
        let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::click());
        if res.clicked() {
            air.stage = i
        }
        let paint = ui.painter();
        let at = |u: f32| rect.left() + 72. + (rect.width() - 76.).max(1.) * u / 100.;
        let c = if !op.enabled {
            DIM
        } else if i == air.stage {
            view::GOLD
        } else {
            MINT
        };
        paint.text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            OPS.iter().find(|p| p.0 == op.op).unwrap().1,
            FontId::proportional(13.),
            c,
        );
        paint.rect_filled(
            egui::Rect::from_min_max(
                Pos2::new(at(op.start as f32), rect.top() + 4.),
                Pos2::new(at(op.end as f32), rect.bottom() - 4.),
            ),
            3.,
            c.gamma_multiply(0.45),
        );
        if let Some(u) = mark {
            let x = at(u.min(100.));
            paint.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                (1., Color32::WHITE),
            );
        }
    }
    if m.stages.is_empty() {
        return;
    }
    air.stage = air.stage.min(m.stages.len() - 1);
    let i = air.stage;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut m.stages[i].enabled, "启用");
        if i > 0 && button(ui, "上移") {
            m.stages.swap(i, i - 1);
            air.stage -= 1;
        }
        if i + 1 < m.stages.len() && button(ui, "下移") {
            m.stages.swap(i, i + 1);
            air.stage += 1;
        }
        if button(ui, "删除行为") {
            m.stages.remove(i);
        }
    });
    let Some(b) = m.stages.get_mut(air.stage) else {
        return;
    };
    let was = b.op;
    if point && b.op != Op::Spin {
        let ops: Vec<_> = OPS.iter().copied().filter(|x| x.0 != Op::Spin).collect();
        menu(ui, "行为", &mut b.op, &ops);
    } else {
        menu(ui, "行为", &mut b.op, OPS);
    }
    if was != b.op {
        b.curve = match b.op {
            Op::Size | Op::Light | Op::Influence => [1., 1.3, 1.],
            Op::Spin => [0., 4., 1.],
            Op::Drag => Stage::default().curve,
            _ => [0., 0.006, 0.],
        };
    }
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut b.start)
                .range(0..=b.end - 1)
                .prefix("从 ")
                .suffix("%"),
        );
        ui.add(
            DragValue::new(&mut b.end)
                .range(b.start + 1..=100)
                .prefix("到 ")
                .suffix("%"),
        );
    });
    let (lo, hi, step) = match b.op {
        Op::Drag => (0., 1., 0.001),
        Op::Size | Op::Light | Op::Influence => (0., 4., 0.01),
        Op::Spin => (-360., 360., 0.2),
        _ => (-4., 4., 0.0001),
    };
    ui.small("强度曲线 · 起点 / 中点 / 终点");
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 77.), Sense::hover());
    ui.painter()
        .rect_filled(rect, 4., Color32::from_rgb(23, 34, 48));
    let range = b.curve.into_iter().map(f64::abs).fold(step * 32., f64::max);
    let mut prev = None;
    for (n, value) in b.curve.iter_mut().enumerate() {
        let pt = Pos2::new(
            rect.left() + 9. + (rect.width() - 18.) * 0.5 * n as f32,
            rect.center().y - (*value / range) as f32 * 28.,
        );
        if let Some(old) = prev {
            ui.painter().line_segment([old, pt], (1.6, MINT));
        }
        ui.painter().circle_filled(pt, 5., view::GOLD);
        let hit = ui.interact(
            egui::Rect::from_center_size(pt, vec2(16., 16.)),
            ui.id().with(("wind-key", n)),
            Sense::drag(),
        );
        if hit.dragged() {
            *value = (*value - f64::from(hit.drag_delta().y) * range / 28.).clamp(lo, hi);
        }
        prev = Some(pt);
    }
    ui.horizontal_wrapped(|ui| {
        for v in &mut b.curve {
            ui.add(DragValue::new(v).speed(step).range(lo..=hi).max_decimals(5));
        }
    });
    if matches!(b.op, Op::Accelerate | Op::Float | Op::Spin) {
        axes(ui, "方向", &mut b.axis, 0.01);
    }
}
fn analysis(
    ui: &mut Ui,
    ed: &mut Editor,
    a: &mut Track,
    effect: &Effect,
    id: &str,
    t: u32,
    jump: &mut Option<u32>,
) {
    let j = ed.selected;
    let Some(stats) = effect.flight_stats(id, j) else {
        return;
    };
    let stream = a.stream().is_some();
    let x = a.instance.as_mut().unwrap();
    if !stats.graph.is_empty() {
        let (rect, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), 62.), Sense::click_and_drag());
        let paint = ui.painter();
        paint.rect_filled(rect, 3., Color32::from_rgb(20, 30, 42));
        let w = rect.width() / stats.graph.len() as f32;
        let mut prev = None;
        for (i, &(speed, n)) in stats.graph.iter().enumerate() {
            let x = rect.left() + (i as f32 + 0.5) * w;
            let base = rect.bottom() - 1.;
            let h = rect.height() - 4.;
            paint.line_segment(
                [
                    Pos2::new(x, base),
                    Pos2::new(x, base - h * n as f32 / stats.peak.max(1) as f32),
                ],
                (w.min(5.), MINT.gamma_multiply(0.4)),
            );
            let p = Pos2::new(x, base - h * (speed / stats.fastest.max(0.00001)) as f32);
            if let Some(a) = prev {
                paint.line_segment([a, p], (1.5, view::GOLD));
            }
            prev = Some(p);
        }
        let end = stats.duration.saturating_sub(1);
        let at = rect.left() + rect.width() * t as f32 / end.max(1) as f32;
        paint.line_segment(
            [Pos2::new(at, rect.top()), Pos2::new(at, rect.bottom())],
            (1.5, Color32::WHITE),
        );
        if (res.clicked() || res.dragged())
            && let Some(p) = res.interact_pointer_pos()
        {
            *jump = Some(
                (((p.x - rect.left()) / rect.width()).clamp(0., 1.) * end as f32).round() as u32,
            );
        }
        ui.small("拖动定位 · 金线为本轨速度，绿柱为整副骨架发射量。各自按峰值显示。");
    }
    ui.strong("当前发射轨 · 第一份阵列");
    ui.label(format!(
        "脱离 {} 个    最多同屏 {} 个",
        stats.instances, stats.simultaneous
    ));
    if let Some(r) = effect.accents(id, t) {
        let pose = ed
            .members
            .member(r, j)
            .map(|m| m.pose)
            .or(r.signals[j].pose);
        if let Some(q) = pose {
            let v = q.motion;
            ui.label(format!(
                "外力 {:.4}    转角 {:.1}°    受 {} 个场影响",
                norm(v.force),
                v.turn,
                v.contacts.count_ones()
            ));
            if v.capped {
                ui.colored_label(view::GOLD, "已触及速度上限");
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("最快 {:.3} 格/刻", stats.fastest));
        if button(ui, "定位最快") {
            *jump = Some(stats.fastest_tick);
        }
    });
    ui.label(format!(
        "急转 {} 次    限速 {} 次    跳过 {} 个",
        stats.sharp_turns, stats.limited, stats.skipped
    ));
    if let Some(d) = stats.closest {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("最近间距 {d:.3} 格"));
            if button(ui, "定位最近") {
                *jump = Some(stats.closest_tick);
            }
        });
        let [f, s, h] = stats.projected;
        ui.colored_label(
            if f + s + h > 0 { view::GOLD } else { MINT },
            format!("投影靠近    正 {f}   侧 {s}   俯 {h}"),
        );
        ui.small("两中心投影距离小于 0.7 格，每对每刻计一次。");
    }
    ui.separator();
    ui.strong("整副骨架 · 含副本");
    ui.label(format!(
        "峰值 {} 点/刻   总计 {} 点",
        stats.peak, stats.samples
    ));
    ui.label(format!(
        "动力学开销 {} 单位    省采 {} 点",
        stats.evaluations, stats.saved
    ));
    ui.add(
        egui::ProgressBar::new(stats.evaluations as f32 / INTEGRATION_LIMIT as f32).text(format!(
            "动力学用量 {:.2}%",
            100. * stats.evaluations as f32 / INTEGRATION_LIMIT as f32
        )),
    );
    ui.small(
        "按实际求解的实例刻、行为和力场估算。编译前按最长寿命预留。视口金色为速度，蓝色为外力。",
    );
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut ed.heat, "重叠热区");
        for (i, k) in ["正", "侧", "俯"].iter().enumerate() {
            ui.selectable_value(&mut ed.plane, i, format!("{k} {}", stats.hot[i]));
        }
    });
    if stream {
        if x.physics.is_none() && button(ui, "开启调节") {
            x.physics = Some(Default::default())
        }
        if let Some(p) = &mut x.physics {
            ui.checkbox(&mut p.adaptive, "低速省采 · 优先保轮廓");
            number(ui, "散开距离", &mut p.spacing, 0., 8.);
            number(ui, "起始方位", &mut p.heading, -360., 360.);
            ui.small("调大散开距离可减少重合，会改变轨迹。省采只改变显示密度。");
        }
    }
}

/// Trails and detached event motifs keep their own zones. Decoding an
/// optional compact program for inspection must not expand the source JSON.
pub(in crate::studio) fn inline_physics(
    ui: &mut Ui,
    parent: &mut Value,
    t: u32,
    d: u32,
    point: bool,
) -> Option<u32> {
    let mut jump = None;
    ui.collapsing("动力学 · 力场与寿命", |ui| {
        let key = ui.id().with("dynamics");
        let mut air = ui.data(|d| d.get_temp::<Desk>(key)).unwrap_or_default();
        let mut slot: Option<Program> =
            serde_json::from_value(parent["physics"].clone()).unwrap_or_default();
        let old = slot.clone();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut air.page, 0, "力场");
            ui.selectable_value(&mut air.page, 1, "寿命");
            if slot.is_some() && button(ui, "移除动力学") {
                slot = None;
            }
        });
        if air.page == 1 {
            life(ui, &mut air, &mut slot, None, point);
        } else {
            if slot.as_ref().is_none_or(|p| p.zones.len() < 16) && button(ui, "新力场") {
                let p = slot.get_or_insert_with(Default::default);
                air.zone = p.zones.len();
                p.zones.push(Zone {
                    name: format!("风场 {}", air.zone + 1),
                    ..Default::default()
                });
            }
            if let Some(p) = &mut slot
                && !p.zones.is_empty()
            {
                air.zone = air.zone.min(p.zones.len() - 1);
                ui.horizontal_wrapped(|ui| {
                    for (i, z) in p.zones.iter().enumerate() {
                        ui.selectable_value(&mut air.zone, i, &z.name);
                    }
                    if button(ui, "删场") {
                        p.zones.remove(air.zone);
                        air.zone = air.zone.saturating_sub(1);
                    }
                });
                if let Some(z) = p.zones.get_mut(air.zone) {
                    zone_controls(ui, &mut air, z, t, d, &mut jump, false);
                }
            }
            ui.small(if point {
                "只作用于粉尘轨迹。挂点取发射原点。"
            } else {
                "脱离后开始受力，挂点取原跟随位置。"
            });
        }
        if old != slot {
            if let Some(p) = &slot {
                parent["physics"] = json!(p);
            } else {
                parent.as_object_mut().unwrap().remove("physics");
            }
        }
        ui.data_mut(|d| d.insert_temp(key, air));
    });
    jump
}
