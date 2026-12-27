//! A group's time axis starts with its first visual instance. Temporal edits
//! use that shared clock, including when the selected member starts later.
use super::*;
use artwork::float;
use mcfx::effect::{
    Effect,
    contact::independent::{CurveEase, Facing, SpatialFrame, SpatialKey, SpatialShape},
};
mod timing;
mod views;

const MAX_KEYS: usize = 32;
const LAST: u32 = 4095;
const WARN: Color32 = Color32::from_rgb(251, 182, 77);

#[derive(Default)]
pub(in crate::studio::contact) struct Desk {
    pub point: usize,
    pub drag: Option<viewport::artwork::space::Move>,
    slide: Option<timing::Slide>,
    comparison: Option<views::Comparison>,
    lens: usize,
    magnify: bool,
}
impl Desk {
    pub(super) fn dragging(&self) -> bool {
        self.drag.is_some() || self.slide.is_some()
    }
    pub(in crate::studio::contact) fn cancel(&mut self) {
        self.drag = None;
        self.slide = None;
    }
}

pub(super) struct InspectorView<'a> {
    pub effect: &'a Effect,
    pub slot: (usize, usize),
    pub group: usize,
    pub tick: u32,
}

pub(in crate::studio::contact) fn write_key(
    group: &mut EventGroup,
    key: SpatialKey,
    message: &mut String,
) -> bool {
    if key.tick > LAST {
        *message = "空间键须在簇起点后的 4096 刻内。".into();
        return false;
    }
    if key.shape == SpatialShape::Free
        && (key.points.is_empty()
            || key.points.len() > 128
            || key.points.iter().flatten().any(|v| v.abs() > 32.))
    {
        *message = "本簇无法逐点记录。请改用路径或规则造型。".into();
        return false;
    }
    match group.keys.binary_search_by_key(&key.tick, |k| k.tick) {
        Ok(i) if group.keys[i] == key => return false,
        Ok(i) => group.keys[i] = key,
        Err(i) if group.keys.len() < MAX_KEYS => group.keys.insert(i, key),
        Err(_) => {
            *message = "每簇最多 32 个造型键，可先删除一个。".into();
            return false;
        }
    }
    true
}
fn remove(group: &mut EventGroup, local: u32, message: &mut String) -> bool {
    let Ok(i) = group.keys.binary_search_by_key(&local, |k| k.tick) else {
        *message = "请先跳到要删除的造型键。".into();
        return false;
    };
    group.keys.remove(i);
    if group.keys.is_empty() {
        *message = "已删除最后一键，恢复原群体动画。".into();
    }
    true
}

impl Studio {
    pub(in crate::studio) fn can_open_spatial(&self) -> bool {
        !self.event_clip_open()
            && self.contact.draft.is_none()
            && self
                .effect
                .simulation_report()
                .is_some_and(|r| r.instances.iter().any(|x| x.group.is_some()))
    }
    pub(in crate::studio) fn spatial_preview(&mut self) {
        self.running = false;
        self.group_preview();
        let ed = &mut self.contact.physics;
        if let Some(r) = self.effect.simulation_report()
            && let Some(x) = r
                .instances
                .iter()
                .filter(|x| x.group.is_some())
                .min_by_key(|x| {
                    let animated = self
                        .effect
                        .event_binding(r.tracks[x.track].emitter, x.binding)
                        .and_then(|b| b.score.groups.get(x.group.unwrap()))
                        .is_some_and(|g| !g.keys.is_empty());
                    (
                        !animated,
                        x.start
                            .saturating_sub(self.tick)
                            .max(self.tick.saturating_sub(x.end)),
                        x.group,
                        x.track,
                    )
                })
        {
            artwork::choose_instance(ed, r, x);
            ed.art.ensemble.scope = Scope::Group;
            if let Some(f) =
                self.effect
                    .spatial_handles(ed.emitter, x.binding, x.group.unwrap(), self.tick)
            {
                self.camera.target =
                    std::array::from_fn(|i| (f.origin[i] + f.key.center[i]) as f32);
                self.camera.zoom = 1.5;
            }
        }
        ed.art.ensemble.page = Page::Spatial;
        self.message = "时间轴上排为造型键。K 写键，拖动白点调整路径。".into();
    }
    #[cfg(test)]
    pub(in crate::studio) fn spatial_views_preview(&mut self) {
        self.spatial_preview();
        self.contact.physics.art.ensemble.page = Page::Views;
        self.message =
            "选择机位查看当前簇的遮挡和余辉风险。点击「尝试改善构图」对比候选方案。".into();
    }
    /// Old bindings omit many defaults, including fields on every clip
    /// pose. Touch only the edited group field, even for an empty key list.
    fn patch_formation(&mut self, edited: &Binding) -> bool {
        let ed = &self.contact.physics;
        let (emitter, binding) = (ed.emitter, ed.art.binding);
        let Some(old) = self.effect.event_binding(emitter, binding) else {
            return false;
        };
        let Some(index) = old
            .score
            .groups
            .iter()
            .zip(&edited.score.groups)
            .position(|(a, b)| a.keys != b.keys || a.guide != b.guide)
        else {
            return false;
        };
        let updated = &edited.score.groups[index];
        let mut expected = old.clone();
        let (field, value) = if old.score.groups[index].guide != updated.guide {
            expected.score.groups[index]
                .guide
                .clone_from(&updated.guide);
            ("guide", updated.guide.as_ref().map(|g| json!(g)))
        } else {
            expected.score.groups[index].keys.clone_from(&updated.keys);
            (
                "keys",
                (!updated.keys.is_empty()).then(|| json!(updated.keys)),
            )
        };
        if expected != *edited {
            return false;
        }
        let Some(group) = self.doc["contacts"]["simulation"]["emitters"][emitter]["events"]
            [binding]["score"]["groups"][index]
            .as_object_mut()
        else {
            return false;
        };
        if let Some(value) = value {
            group.insert(field.into(), value);
        } else {
            group.remove(field);
        }
        true
    }

    pub(in crate::studio::contact) fn patch_spatial_panel(&mut self, p: &Program) -> bool {
        let ed = &self.contact.physics;
        if !self.instance_lane_open() || !(ed.art.ensemble.space() || ed.art.ensemble.guided()) {
            return false;
        }
        let Some(b) = p
            .simulation
            .as_ref()
            .and_then(|s| s.emitters.get(ed.emitter))
            .and_then(|e| e.events.get(ed.art.binding))
        else {
            return false;
        };
        self.patch_formation(b)
    }

    pub(in crate::studio::contact) fn store_spatial_binding(&mut self, b: Binding) {
        if self.patch_formation(&b) {
            self.running = false;
            self.finish_edit();
        } else {
            self.store_event_binding(b);
        }
    }

    pub(super) fn edit_spatial_key(&mut self, delete: bool) {
        let ed = &self.contact.physics;
        let Some((_, x)) = self
            .effect
            .simulation_report()
            .and_then(|r| ed.selected_glyph(r))
        else {
            return;
        };
        let Some(g) = x.group else {
            self.message = "先选中已编组的实例。".into();
            return;
        };
        let Some(mut b) = self
            .effect
            .event_binding(ed.emitter, ed.art.binding)
            .cloned()
        else {
            return;
        };
        let Some(frame) = self
            .effect
            .spatial_handles(ed.emitter, ed.art.binding, g, self.tick)
        else {
            return;
        };
        let Some(local) = self.tick.checked_sub(frame.start).filter(|&n| n <= LAST) else {
            self.message = format!("请从簇起点 {}t 开始记录空间键。", frame.start);
            return;
        };
        let group = &mut b.score.groups[g];
        let changed = if delete {
            remove(group, local, &mut self.message)
        } else {
            write_key(
                group,
                SpatialKey {
                    tick: local,
                    ..frame.key
                },
                &mut self.message,
            )
        };
        if changed {
            self.store_spatial_binding(b);
        }
    }
}

fn shape(ui: &mut Ui, key: &mut SpatialKey, count: usize) {
    use SpatialShape::*;
    let mut choices = vec![
        (Origin, "原始落点"),
        (Line, "直线"),
        (Arc, "弧线"),
        (Ring, "圆环"),
        (Rings, "双环"),
        (Helix, "螺旋"),
        (Sphere, "球面"),
        (Grid, "网格"),
        (Surface, "沿交互面"),
        (Path, "三维路径"),
    ];
    if count <= 128 || key.shape == Free {
        choices.push((Free, "自由摆放"));
    }
    let mut next = key.shape;
    // Keep all options visible together. A single tall popup cuts off the
    // path and free-placement tools on small displays.
    ui.horizontal(|ui| {
        ui.label("空间造型");
        let current = choices
            .iter()
            .find(|(shape, _)| *shape == key.shape)
            .map_or("请选择", |item| item.1);
        let popup = egui::ComboBox::from_id_salt("spatial_shape")
            .width(164.)
            .height(252.)
            .selected_text(current)
            .show_ui(ui, |ui| {
                egui::Grid::new("spatial_choices")
                    .num_columns(2)
                    .spacing(egui::vec2(4., 3.))
                    .show(ui, |ui| {
                        for row in choices.chunks(2) {
                            for &(value, label) in row {
                                if hit(
                                    ui.add_sized(
                                        [76., 24.],
                                        egui::Button::selectable(next == value, label),
                                    ),
                                    label,
                                ) {
                                    next = value;
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        hit(popup.response, "空间造型");
    });
    if next == key.shape {
        return;
    }
    let points = match next {
        Path => vec![
            [-1., 0., 0.],
            [-0.35, 0., 0.44],
            [0.35, 0., -0.44],
            [1., 0., 0.],
        ],
        Free => (0..count.clamp(1, 128))
            .map(|i| key.slot(i, count))
            .collect(),
        _ => vec![],
    };
    if next == Free {
        // Keep the displayed shape as the starting point for per-member edits.
        key.turn = 0.;
        key.radius = 1.;
        key.height = 0.;
        key.center = [0.; 3];
        key.jitter = 0.;
        key.density = 1.;
    }
    if next == Helix && key.height == 0. {
        key.height = 1.;
        key.sweep = 540.;
    }
    key.points = points
        .into_iter()
        .map(|p| p.map(|v| v.clamp(-32., 32.)))
        .collect();
    key.shape = next;
}

fn points(ui: &mut Ui, key: &mut SpatialKey, point: &mut usize, count: usize) {
    let path = key.shape == SpatialShape::Path;
    let n = key.points.len();
    if n == 0 {
        ui.colored_label(WARN, "当前成员数超出逐点编辑范围，请选择规则造型。");
        return;
    }
    *point = (*point).min(n - 1);
    ui.horizontal_wrapped(|ui| {
        let mut selected = *point as u32 + 1;
        if control(
            ui,
            if path { "路径点" } else { "顺位" },
            &mut selected,
            1,
            n as u32,
        ) {
            *point = selected as usize - 1;
        }
        ui.small(format!("/ {n}"));
        if n < 128 && button(ui, "加点") {
            let here = key.points[*point];
            let next =
                key.points
                    .get(*point + 1)
                    .copied()
                    .unwrap_or([here[0] + 0.5, here[1], here[2]]);
            let v = std::array::from_fn(|i| ((here[i] + next[i]) * 0.5).clamp(-32., 32.));
            *point += 1;
            key.points.insert(*point, v);
        }
        if n > if path { 2 } else { 1 } && button(ui, "删点") {
            key.points.remove(*point);
            *point = (*point).min(key.points.len() - 1);
        }
    });
    xyz(ui, "点位", &mut key.points[*point], -32., 32.);
    if !path && key.points.len() < count {
        ui.colored_label(WARN, "自由点少于成员，末点会被共用。");
    }
    ui.small(if path {
        "沿路径分布。拖白点改线，Shift 单击空白追加。"
    } else {
        "每个白点对应一个顺位，拖动可单独摆放。"
    });
}

fn controls(ui: &mut Ui, key: &mut SpatialKey, state: &mut Desk, count: usize) {
    use SpatialShape::*;
    shape(ui, key, count);
    if matches!(key.shape, Path | Free) {
        points(ui, key, &mut state.point, count);
    }
    ui.horizontal_wrapped(|ui| {
        float(
            ui,
            if matches!(key.shape, Path | Free) {
                "点集倍率"
            } else {
                "半径"
            },
            &mut key.radius,
            0.01,
            16.,
        );
        float(ui, "方位角", &mut key.turn, -1080., 1080.);
        if matches!(key.shape, Arc | Helix) {
            float(ui, "扫角", &mut key.sweep, -1440., 1440.);
        }
        if !matches!(key.shape, Path | Free | Grid | Origin) {
            float(
                ui,
                if key.shape == Sphere {
                    "半高"
                } else {
                    "高差"
                },
                &mut key.height,
                -16.,
                16.,
            );
        }
    });
    xyz(ui, "群心", &mut key.center, -32., 32.);
    menu(
        ui,
        "到下一键",
        &mut key.ease,
        &[
            (CurveEase::Linear, "线性"),
            (CurveEase::Smooth, "平滑"),
            (CurveEase::Step, "阶梯"),
            (CurveEase::EaseIn, "缓入"),
            (CurveEase::EaseOut, "缓出"),
        ],
    );
    ui.collapsing("成员大小、疏密和朝向", |ui| {
        ui.horizontal_wrapped(|ui| {
            float(ui, "成员倍率", &mut key.scale, 0.01, 8.);
            if !matches!(key.shape, Origin | Free) {
                float(ui, "疏密", &mut key.density, 0.25, 4.);
            }
            float(ui, "扰动", &mut key.jitter, 0., 2.);
        });
        menu(
            ui,
            "朝向",
            &mut key.facing,
            &[
                (Facing::Fixed, "保持原朝向"),
                (Facing::Tangent, "沿切线"),
                (Facing::Target, "朝向目标"),
            ],
        );
        if key.facing == Facing::Target {
            xyz(ui, "目标", &mut key.target, -32., 32.);
        }
    });
}

impl InspectorView<'_> {
    pub(super) fn panel(
        &self,
        ui: &mut Ui,
        state: &mut Desk,
        b: &mut Binding,
        views: bool,
        message: &mut String,
    ) -> Option<u32> {
        let group = &mut b.score.groups[self.group];
        let sampled = if views {
            self.effect
                .spatial_frame(self.slot.0, self.slot.1, self.group, self.tick)
        } else {
            self.effect
                .spatial_handles(self.slot.0, self.slot.1, self.group, self.tick)
        };
        let Some(frame) = sampled else {
            ui.colored_label(WARN, "本簇没有可用成员，请检查静音与触发条件。");
            return None;
        };
        let start = frame.start;
        let local = self.tick.checked_sub(start);
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            if button(ui, "簇起点") {
                jump = Some(start);
            }
            if let Some(k) = group.keys.first()
                && button(ui, "首键")
            {
                jump = Some(start + k.tick);
            }
            ui.colored_label(MINT, format!("{start}t"));
            if let Some(t) = local {
                ui.small(format!("+{t}t  ·  {} 键", group.keys.len()));
            }
        });
        if views {
            return self.views(ui, state, group, &frame).or(jump);
        }
        if group.keys.is_empty() {
            ui.small("记录当前站位后，空间键将接管排列。删除所有键可恢复原动画。");
        }
        if group.members.len() > 128 {
            ui.colored_label(
                WARN,
                "超过 128 个成员的簇请用规则造型。切换形状时，K 会采用前一键。",
            );
        }
        let Some(t) = local.filter(|&x| x <= LAST) else {
            ui.colored_label(WARN, "在簇起点起的 4096 刻以内记录关键帧。");
            return jump;
        };
        let (n, prev, next) = neighbours(&group.keys, t);
        ui.horizontal_wrapped(|ui| {
            for (target, label) in [(prev, "上一键"), (next, "下一键")] {
                if hit(
                    ui.add_enabled(target.is_some(), egui::Button::new(label)),
                    label,
                ) {
                    jump = target.map(|a| start + a);
                }
            }
            if n.is_some() {
                if button(ui, "删造型键") {
                    remove(group, t, message);
                }
            } else if hit(
                ui.button("写键 K")
                    .on_hover_text("记录当前插值。不同造型之间按顺位烘焙为自由点。"),
                "写造型键",
            ) {
                write_key(
                    group,
                    SpatialKey {
                        tick: t,
                        ..frame.key.clone()
                    },
                    message,
                );
            }
        });
        let report = self.effect.simulation_report()?;
        if !report.instances.iter().any(|x| {
            x.group == Some(self.group)
                && x.binding == self.slot.1
                && x.emitted > 0
                && (x.start..=x.end).contains(&self.tick)
                && report.tracks[x.track].emitter == self.slot.0
        }) {
            ui.colored_label(WARN, "本刻没有在场成员。请检查错拍与源片段寿命。");
        }
        let mut key = group
            .keys
            .iter()
            .find(|k| k.tick == t)
            .cloned()
            .unwrap_or(SpatialKey {
                tick: t,
                ..frame.key
            });
        let before = key.clone();
        controls(ui, &mut key, state, group.members.len());
        if key != before {
            write_key(group, key, message);
        }
        ui.small("调整即落键。金心平移，蓝环旋转，绿角缩放。Shift 吸附，Esc 取消。");
        jump
    }
}

fn relocate(group: &mut EventGroup, old: u32, dest: u32, message: &mut String) -> bool {
    if dest > LAST || dest == old {
        return false;
    }
    if group.keys.iter().any(|k| k.tick == dest) {
        *message = "目标刻已有空间键，未覆盖。".into();
        return false;
    }
    let Some(k) = group.keys.iter_mut().find(|k| k.tick == old) else {
        return false;
    };
    k.tick = dest;
    group.keys.sort_by_key(|k| k.tick);
    true
}

fn neighbours(keys: &[SpatialKey], tick: u32) -> (Option<usize>, Option<u32>, Option<u32>) {
    let n = keys.partition_point(|k| k.tick < tick);
    let here = keys.get(n).is_some_and(|k| k.tick == tick);
    (
        here.then_some(n),
        n.checked_sub(1).map(|i| keys[i].tick),
        keys.get(n + usize::from(here)).map(|k| k.tick),
    )
}
