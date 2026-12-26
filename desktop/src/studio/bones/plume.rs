//! A track can be created wholly in the viewport or edited numerically.
use super::*;
use crate::studio::sketch::Sketch;
use anyhow::{Context, Result};
use eframe::egui::{Align2, Color32, FontId, Sense, vec2};
use mcfx::effect::{
    LayerMap,
    skeleton::{
        plume::*,
        retarget::{Bind, Mapping},
    },
};
mod controls;
mod lanes;
mod library;
mod recipes;
mod stream;
mod view;
pub(super) mod weather;
mod wind;
pub(in crate::studio) use wind::inline_physics;

#[derive(Default)]
pub(super) struct Editor {
    selected: usize,
    air: wind::Desk,
    members: stream::Selection,
    open: Option<usize>,
    library: library::Shelf,
    refresh: bool,
    tool: usize,
    axis: usize,
    focus: bool,
    batch: std::collections::BTreeSet<usize>,
    points: bool,
    append: bool,
    heat: bool,
    plane: usize,
    pub(super) clip: Option<Skeleton>,
    message: String,
    pub(super) grip: Option<Grip>,
}
pub(super) struct Grip {
    original: Skeleton,
    before: Vec<u8>,
    pos: Pos2,
    layer: usize,
    time: u32,
    handle: usize,
    pivot: V,
    keys: Vec<Key>,
    tool: usize,
    lock: usize,
    axis: usize,
    basis: LayerMap,
    index: usize,
}
struct Payload {
    name: String,
    mode: Follow,
    pattern: bool,
}
fn add(s: &mut Skeleton, items: Vec<Track>, ed: &mut Editor) {
    if items.is_empty() {
        return;
    }
    let n = s.count();
    let p = s.plume.get_or_insert_with(Default::default);
    if p.tracks.len() + items.len() > 24 {
        ed.message = "最多 24 条随动轨".into();
        return;
    }
    if n <= 2 && p.budget == 0 {
        p.budget = n + 4;
    }
    ed.selected = p.tracks.len();
    ed.points = items[0].points;
    p.tracks.extend(items);
    ed.message.clear();
}
fn menu<T: Copy + PartialEq>(ui: &mut Ui, title: &str, selected: &mut T, options: &[(T, &str)]) {
    let text = options.iter().find(|x| x.0 == *selected).unwrap().1;
    egui::ComboBox::from_label(title)
        .selected_text(text)
        .show_ui(ui, |ui| {
            for (v, label) in options {
                ui.selectable_value(selected, *v, *label);
            }
        });
}
fn color(ui: &mut Ui, title: &str, v: &mut V) {
    let mut c = v.map(|x| x as f32);
    if ui.color_edit_button_rgb(&mut c).changed() {
        *v = c.map(f64::from)
    }
    ui.small(title);
}
fn controls(ui: &mut Ui, a: &mut Track, t: u32, d: u32, points: usize, joints: usize) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut a.enabled, "启用");
        ui.add(
            egui::TextEdit::singleline(&mut a.name)
                .desired_width(150.)
                .char_limit(64),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(if a.points { "造型点" } else { "关节" });
        for (i, node) in a.route.iter_mut().enumerate() {
            if i > 0 {
                ui.label("/");
            }
            let mut j = *node + 1;
            if ui
                .add(DragValue::new(&mut j).range(1..=if a.points { points } else { joints }))
                .changed()
            {
                *node = j - 1;
            }
        }
        if a.route.len() > 1 && ui.small_button("退一节").clicked() {
            a.route.pop();
        }
    });
    if a.route.len() > 1 {
        ui.add(egui::Slider::new(&mut a.u, 0.0..=1.).text("沿线位置"));
    }
    if a.instance.is_none() {
        menu(
            ui,
            "行为",
            &mut a.mode,
            &[
                (Follow::Locked, "跟随"),
                (Follow::Trail, "延迟光迹"),
                (Follow::Release, "脱离"),
                (Follow::Paint, "分部流光"),
            ],
        );
    }
    if a.stream().is_none() {
        menu(
            ui,
            "驱动",
            &mut a.drive,
            &[
                (Drive::Always, "持续"),
                (Drive::Speed, "移动速度"),
                (Drive::Spin, "旋转速度"),
                (Drive::Turn, "转向角"),
                (Drive::Contact, "落地接触"),
                (Drive::Marker, "动作标记"),
            ],
        );
        match a.drive {
            Drive::Always => (),
            Drive::Marker => {
                let at = a.markers.binary_search(&t);
                if button(
                    ui,
                    if at.is_ok() {
                        "移除本刻标记"
                    } else {
                        "添加本刻标记"
                    },
                ) {
                    match at {
                        Ok(i) => {
                            a.markers.remove(i);
                        }
                        Err(i) => a.markers.insert(i, t),
                    }
                }
                ui.small(format!("标记 {:?}", a.markers));
            }
            Drive::Contact => number(ui, "地面高度 · 格", &mut a.threshold, -1024., 1024.),
            Drive::Speed => number(ui, "最低速度 · 格/刻", &mut a.threshold, 0., 64.),
            _ => number(ui, "最低角度 · °/刻", &mut a.threshold, 0., 180.),
        }
    }
    ui.horizontal_wrapped(|ui| {
        let mut end = a.end.unwrap_or(d);
        ui.add(
            DragValue::new(&mut a.start)
                .prefix("起 ")
                .range(0..=end - 1),
        );
        if ui
            .add(
                DragValue::new(&mut end)
                    .prefix("止 ")
                    .range(a.start + 1..=d),
            )
            .changed()
        {
            a.end = (end != d).then_some(end);
        }
        if a.stream().is_none() && !matches!(a.drive, Drive::Marker | Drive::Contact) {
            ui.add(
                DragValue::new(&mut a.interval)
                    .prefix("每 ")
                    .suffix(" 刻")
                    .range(1..=72000),
            );
        }
    });
    if a.mode != Follow::Paint {
        ui.horizontal_wrapped(|ui| {
            ui.add(DragValue::new(&mut a.quota).prefix("配额 ").range(1..=32));
            ui.add(DragValue::new(&mut a.priority).prefix("优先 ").range(0..=3));
            if a.mode != Follow::Locked || a.instance.is_some() {
                ui.add(DragValue::new(&mut a.life).prefix("寿命 ").range(1..=128));
            }
        });
        if let Some(m) = &a.motif {
            ui.small(format!("{} · 快照 {} 刻", m.id, m.frames.len()));
            if ui.small_button("移除图案").clicked() {
                a.motif = None;
            }
        }
        if a.mode == Follow::Release || a.instance.is_some() {
            number(ui, "速度继承", &mut a.inherit, -4., 4.);
            number(ui, "重力", &mut a.gravity, -4., 4.);
        }
        if a.mode != Follow::Trail {
            number(ui, "扩散", &mut a.spread, 0., 32.);
        }
        axes(ui, "局部偏移", &mut a.offset, 0.01);
        axes(ui, "方向矢量", &mut a.vector, 0.002);
    }
    ui.horizontal(|ui| {
        color(ui, "亮色", &mut a.color);
        color(ui, "底色", &mut a.fade);
    });
    number(ui, "颗粒尺寸", &mut a.grain, 0.01, 4.);
    if matches!(a.mode, Follow::Locked | Follow::Paint) {
        ui.add(
            DragValue::new(&mut a.period)
                .prefix("周期 ")
                .range(2..=72000),
        );
    }
    if a.mode == Follow::Paint {
        ui.add(egui::Slider::new(&mut a.width, 0.01..=1.).text("光带宽度"));
    }
}

impl Studio {
    pub(in crate::studio) fn selected_is_stream(&self) -> bool {
        self.doc["emitters"][self.selected]["source"]["settings"]["plume"]["tracks"]
            [self.rig.glow.selected]["instance"]["stream"]
            .is_object()
    }
    pub(in crate::studio) fn select_accent(&mut self) {
        if let Some(s) = self.rig_current()
            && let Some(p) = s.plume
        {
            let j = p
                .tracks
                .iter()
                .position(|a| a.instance.as_ref().is_some_and(|x| x.physics.is_some()))
                .or_else(|| p.tracks.iter().position(|a| a.mode != Follow::Paint))
                .unwrap_or(0);
            self.rig.glow.selected = j;
            self.rig.glow.air = wind::Desk::for_zones(!p.zones.is_empty());
            self.rig.glow.members = Default::default();
            if let Some(r) = p.tracks.get(j).and_then(Track::stream) {
                self.rig.glow.members.track = j;
                self.rig.glow.members.compact = true;
                self.rig.glow.members.paths = r.max_live <= 6;
                if r.max_live <= 6 {
                    self.rig.glow.members.expanded = Some(j);
                }
            }
            self.rig.glow.points = p.tracks.get(j).is_some_and(|a| a.points);
        }
    }
    fn transfer_tracks(&self, s: &mut Skeleton, d: u32) -> Result<()> {
        let src = self.rig.glow.clip.as_ref().context("先复制随动轨")?;
        let data = src.plume.as_ref().context("没有可复制的轨道")?;
        let map = if Bind::capture(src) == Bind::capture(s) {
            None
        } else {
            let mut bind = src.clone();
            bind.edit_animation().take =
                mcfx::effect::skeleton::animation::Animation::empty(src.joints.len()).take;
            Some(Mapping::auto_for_duration(&bind.motion(d)?, s, d)?)
        };
        let data = data.transfer(src, s, map.as_ref())?;
        data.validate(s, d)?;
        s.plume = Some(Box::new(data));
        Ok(())
    }
    pub(super) fn plume_panel(&mut self, ui: &mut Ui, s: &mut Skeleton) {
        let d = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        if self.physics_panel(ui, s, d) {
            return;
        }
        let id = self.doc["emitters"][self.selected]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let is_stream = self.selected_is_stream();
        if is_stream {
            ui.horizontal_wrapped(|ui| {
                if button(ui, "重播") {
                    self.seek(0);
                    self.running = true;
                }
                ui.selectable_value(&mut self.rig.glow.members.compact, true, "发射参数");
                ui.selectable_value(&mut self.rig.glow.members.compact, false, "添加与素材");
            });
        }
        let compact = is_stream && self.rig.glow.members.compact;
        let r = self.effect.accents(&id, self.tick);
        let reading = r
            .and_then(|v| v.signals.get(self.rig.glow.selected))
            .cloned();
        let reading = if let Some(t) = reading.as_ref().and_then(|v| v.pose?.released) {
            self.effect
                .accents(&id, t)
                .and_then(|r| r.signals.get(self.rig.glow.selected))
                .cloned()
        } else {
            reading
        };
        if let Some(r) = r {
            ui.colored_label(
                MINT,
                format!(
                    "本体 {}    随动 {}    省去 {}",
                    r.body, r.accents, r.rejected
                ),
            );
            if !r.members.is_empty() {
                let count = r.members.iter().filter(|m| m.grade.active()).count();
                let saved: usize = r
                    .members
                    .iter()
                    .map(|m| m.wanted.saturating_sub(m.cost))
                    .sum();
                ui.small(format!(
                    "在场 {count}   分级节省 {saved}   未入场 {}",
                    r.skipped
                ));
            }
            if let Some(a) = r.signals.get(self.rig.glow.selected) {
                if let Some(pose) = a.pose {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            egui::Color32::GOLD,
                            if !pose.visible {
                                "未显示"
                            } else if pose.released.is_some() {
                                "自由飞行"
                            } else {
                                "已附着"
                            },
                        );
                        ui.small(format!(
                            "源 {} t   尺寸 {:.2}   亮度 {:.2}",
                            pose.source_tick, pose.size, pose.light
                        ));
                    });
                }
                let paint = s
                    .plume
                    .as_ref()
                    .and_then(|p| p.tracks.get(self.rig.glow.selected))
                    .is_some_and(|x| x.mode == Follow::Paint);
                let detail = if paint {
                    "沿用本体".to_string()
                } else {
                    format!("{} 点", a.emitted)
                };
                ui.small(format!(
                    "{:.3} 格/刻   {:.1}°/刻   {} · {detail}",
                    a.sample.speed(),
                    a.sample.spin,
                    if a.fired { "触发" } else { "待机" }
                ));
            }
        }
        let ed = &mut self.rig.glow;
        if !compact {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut ed.points, false, "关节");
                ui.selectable_value(&mut ed.points, true, "造型点");
                ui.toggle_value(&mut ed.append, "接续选点");
                ui.toggle_value(&mut ed.heat, "余辉热图");
            });
            if ed.heat {
                if let Some(r) = r {
                    ui.small(format!(
                        "与历史重叠 · 正 {} 侧 {} 顶 {}",
                        r.overlaps[0], r.overlaps[1], r.overlaps[2]
                    ));
                }
                ui.horizontal(|ui| {
                    for (i, v) in ["正面", "侧面", "俯视"].into_iter().enumerate() {
                        ui.selectable_value(&mut ed.plane, i, v);
                    }
                });
            }
            let items = recipes::show(ui, s, d);
            add(s, items, ed);
        }
        let inst = s
            .plume
            .as_ref()
            .and_then(|v| v.tracks.get(ed.selected))
            .is_some_and(|v| v.instance.is_some());
        if inst {
            ui.horizontal_wrapped(|ui| {
                for (i, k) in ["移动", "旋转", "缩放"].iter().enumerate() {
                    ui.selectable_value(&mut ed.tool, i, *k);
                }
                ui.toggle_value(&mut ed.focus, "聚焦");
            });
            ui.horizontal_wrapped(|ui| {
                for (i, k) in ["平面", "X", "Y", "Z"].iter().enumerate() {
                    ui.selectable_value(&mut ed.axis, i, *k);
                }
                ui.small("双击图案回源");
            });
        } else {
            ui.small("金点调位置，蓝点调方向，绿方块调扩散。");
        }
        let mut replace = None;
        if !compact {
            ui.horizontal_wrapped(|ui| {
                for (name, mode) in [
                    ("光珠", Follow::Locked),
                    ("光迹", Follow::Trail),
                    ("碎光", Follow::Release),
                    ("流光", Follow::Paint),
                ] {
                    let res = ui.add(egui::Button::new(name).sense(Sense::click_and_drag()));
                    res.dnd_set_drag_payload(Payload {
                        name: name.into(),
                        mode,
                        pattern: false,
                    });
                    if hit(res, name) {
                        let i = if ed.points {
                            self.rig.dot
                        } else {
                            self.rig.joint
                        };
                        add(
                            s,
                            vec![Track {
                                name: name.into(),
                                mode,
                                points: ed.points,
                                route: vec![i],
                                ..Default::default()
                            }],
                            ed,
                        );
                    }
                }
            });

            if let Some(project) = &self.workspace.project {
                ui.collapsing("工程图案 · 拖到挂点", |ui| {
                    ui.small(
                        "拖动创建关联实例，单击替换选中轨。最多 256 刻，每刻按配额采样静止彩尘。",
                    );
                    egui::ScrollArea::vertical()
                        .max_height(118.)
                        .show(ui, |ui| {
                            for name in &project.effects {
                                if self.doc["id"] == *name {
                                    continue;
                                }
                                let r =
                                    ui.add(egui::Button::new(name).sense(Sense::click_and_drag()));
                                if r.clicked() {
                                    replace = Some(name.clone());
                                }
                                r.dnd_set_drag_payload(Payload {
                                    name: name.clone(),
                                    mode: Follow::Locked,
                                    pattern: true,
                                });
                            }
                        });
                });
            }
            ui.horizontal_wrapped(|ui| {
                if s.plume.is_some() && button(ui, "复制随动轨") {
                    ed.clip = Some(s.clone());
                    ed.message = "切换图层后可适配粘贴".into();
                }
            });
            if self.rig.glow.clip.is_some() && button(ui, "适配粘贴 · 替换随动轨") {
                self.rig.glow.message = match self.transfer_tracks(s, d) {
                    Ok(()) => "随动轨已适配，可撤销".into(),
                    Err(e) => format!("{e:#}"),
                };
            }
            self.shelf_panel(ui, s, d);
        }
        let ed = &mut self.rig.glow;
        if !ed.message.is_empty() {
            ui.colored_label(MINT, &ed.message);
        }
        let Some(settings) = s.plume.as_ref() else {
            return;
        };
        let mut p = settings.clone();
        let mut mirror = None;
        ed.batch.retain(|&i| i < p.tracks.len());
        if let Some(name) = replace {
            match self
                .workspace
                .project
                .as_ref()
                .unwrap()
                .read(&name)
                .and_then(|v| Ok(serde_json::from_slice::<Value>(&v)?))
            {
                Ok(source) => {
                    for (j, a) in p.tracks.iter_mut().enumerate() {
                        if j == ed.selected || ed.batch.contains(&j) {
                            a.mode = Follow::Locked;
                            a.motif = None;
                            a.instance.get_or_insert_with(Default::default).pattern =
                                Some(Pattern {
                                    source: source.clone(),
                                    linked: true,
                                });
                        }
                    }
                }
                Err(e) => ed.message = format!("{e:#}"),
            }
        }
        ui.horizontal_wrapped(|ui| {
            if hit(ui.selectable_label(p.smart, "智能调配"), "智能调配") {
                p.smart = true;
            }
            if hit(ui.selectable_label(!p.smart, "固定配额"), "固定配额") {
                p.smart = false;
            }
            let mut budget = if p.budget == 0 { s.count() } else { p.budget };
            if ui
                .add(DragValue::new(&mut budget).range(1..=512).prefix("上限 "))
                .on_hover_text("每份每刻。设为造型点数时随造型自动调整")
                .changed()
            {
                p.budget = if budget == s.count() { 0 } else { budget };
            }
            ui.add(
                DragValue::new(&mut p.memory)
                    .range(0..=24)
                    .prefix("余辉 ")
                    .suffix(" 刻"),
            );
        });
        let cap = if p.budget == 0 { s.count() } else { p.budget };
        if !compact {
            ui.checkbox(&mut p.hide_body, "只发射，不绘制骨架本体");
        }
        let pinned = usize::from(!p.hide_body) * s.points.iter().filter(|a| a.pin).count()
            + p.tracks
                .iter()
                .filter(|a| a.enabled && a.mode != Follow::Paint && a.priority == 3)
                .count();
        if pinned > cap {
            ui.colored_label(
                egui::Color32::GOLD,
                format!("保护点最多 {pinned} 个，超过上限 {cap}。请提高上限或减少保护点。"),
            );
        }
        ed.selected = ed.selected.min(p.tracks.len().saturating_sub(1));
        if !p.tracks.is_empty() {
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("socket")
                    .width(108.)
                    .selected_text(&p.tracks[ed.selected].name)
                    .show_ui(ui, |ui| {
                        for (i, a) in p.tracks.iter().enumerate() {
                            if ui
                                .selectable_value(
                                    &mut ed.selected,
                                    i,
                                    format!("{} {}", i + 1, a.name),
                                )
                                .clicked()
                            {
                                ed.points = a.points;
                            }
                        }
                    });
                if button(ui, "镜像挂点") {
                    mirror = Some(p.tracks[ed.selected].mirrored(s));
                }
                if button(ui, "删轨") {
                    p.tracks.remove(ed.selected);
                    crate::studio::focus::remove_track(&mut self.doc, &id, ed.selected);
                    ed.batch.clear();
                }
            });
        }
        if let Some(a) = p.tracks.get_mut(ed.selected) {
            stream::panel(ui, ed, a, self.tick, d, self.effect.accents(&id, self.tick));
            if a.instance.is_none() && a.motif.is_none() && button(ui, "转为随动实例") {
                a.mode = Follow::Locked;
                a.instance = Some(Box::default());
            }
            if a.instance.is_some() {
                controls::instance(
                    ui,
                    ed,
                    a,
                    self.tick,
                    d,
                    self.workspace.project.as_ref(),
                    reading.as_ref(),
                );
                ui.collapsing("挂点、触发与外观", |ui| {
                    controls(ui, a, self.tick, d, s.points.len(), s.joints.len())
                });
                if ui.button("移除实例，保留挂点").clicked() {
                    a.instance = None;
                }
            } else {
                controls(ui, a, self.tick, d, s.points.len(), s.joints.len());
            }
            if let Some(x) = &mut a.instance
                && let Some(t) = &mut x.depart
            {
                *t = (*t).clamp(a.start, a.end.unwrap_or(d) - 1);
            }
            if !ed.batch.is_empty() {
                let template = a.clone();
                ui.small(format!("Ctrl 选轨 · 附加 {} 条", ed.batch.len()));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("批量应用外观和联动").clicked() {
                        for &j in &ed.batch {
                            let b = &mut p.tracks[j];
                            b.color = template.color;
                            b.fade = template.fade;
                            b.grain = template.grain;
                            b.priority = template.priority;
                            if let (Some(to), Some(from)) = (&mut b.instance, &template.instance) {
                                to.bindings = from.bindings.clone();
                                to.size = from.size;
                                to.rate = from.rate;
                            }
                        }
                    }
                    if ui.button("清空多选").clicked() {
                        ed.batch.clear();
                    }
                });
            }
            if std::mem::take(&mut ed.refresh)
                && let Some(pr) = &mut self.workspace.project
                && let Ok(f) = pr.fresh()
            {
                *pr = f;
            }
        }
        s.plume = (!p.tracks.is_empty()).then_some(p);
        if let Some(result) = mirror {
            match result {
                Ok(a) => add(s, vec![a], ed),
                Err(e) => ed.message = e.to_string(),
            }
        }
    }
}

/// A hidden origin allows a standalone generator to use the same animation,
/// motion sampling, transforms and scheduler as a bone-mounted one.
pub(super) fn exercise(i: usize) -> Skeleton {
    let mut s = forms::empty();
    let mut a = Track {
        mode: Follow::Locked,
        quota: 1,
        inherit: 0.,
        ..Default::default()
    };
    let mut r = Stream::default();
    match i {
        0 => {
            a.name = "白色爆破".into();
            a.vector = [0.; 3];
            a.color = [1.; 3];
            a.fade = [0.68, 0.78, 1.];
            a.life = 24;
            a.gravity = 0.0025;
            a.grain = 0.96;
            r.timing = Timing::Burst;
            r.region = Region::Sphere;
            r.radius = 0.06;
            r.speed = [0.085, 0.215];
            r.max_live = 32;
            r.count = [32; 2];
            r.shorter = 7;
        }
        1 => {
            a.name = "篝火余烬".into();
            a.vector = [0., 0.04, 0.];
            a.offset = [0., -1.5, 0.];
            a.gravity = -0.0004;
            a.life = 45;
            a.grain = 0.8;
            a.fade = [1., 0.086, 0.015];
            r.rate = [12., 5., 10.];
            r.region = Region::Cone;
            r.radius = 0.5;
            r.cone = 38.;
            r.speed = [0.017, 0.055];
            r.shorter = 16;
            r.max_live = 24;
            r.tint = 0.55;
        }
        3 => {
            a.name = "连续发射".into();
            a.vector = [0., 0.065, 0.];
            a.gravity = 0.001;
            a.life = 35;
            r.rate = [8.; 3];
            r.region = Region::Disk;
        }
        _ => {
            a.name = "剑锋火星".into();
            a.offset = [2.3, 0., 0.];
            a.vector = [0., 0.015, 0.];
            a.inherit = 0.17;
            a.life = 14;
            a.gravity = 0.008;
            a.grain = 0.86;
            s.joints[0].poses = [
                (0, -69.),
                (17, 72.),
                (47, 54.),
                (62, -61.),
                (90, -49.),
                (109, 80.),
                (145, 58.),
                (161, -76.),
            ]
            .map(|(tick, v)| Pose {
                tick,
                angle: [0., v * 0.26, v],
            })
            .to_vec();
            r.timing = Timing::Distance;
            r.spacing = 0.19;
            r.region = Region::Sphere;
            r.radius = 0.038;
            r.speed = [0.012, 0.06];
            r.max_live = 32;
            r.shorter = 5;
        }
    }
    a.instance = Some(Box::new(Instance {
        charge: 0,
        stream: Some(r),
        fade_ticks: if i == 2 { 6 } else { 11 },
        wind: if i == 1 { [0.0007, 0., 0.] } else { [0.; 3] },
        ..Default::default()
    }));
    s.plume = Some(Box::new(Settings {
        hide_body: true,
        budget: 32,
        tracks: vec![a],
        ..Default::default()
    }));
    s
}
