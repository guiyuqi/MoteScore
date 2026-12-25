use super::*;
use egui::{Align2, Color32, FontId, Rect, Sense, vec2};
use mcfx::effect::skeleton::animation::*;
use mcfx::project::PoseAsset;
use std::collections::BTreeSet;
use std::path::Path;
mod gizmo;
mod lane;
mod library;
#[derive(Default)]
pub(super) struct Editor {
    pub status: String,
    selected: BTreeSet<usize>,
    keys: BTreeSet<(usize, u32)>,
    clipboard: Vec<(usize, Key)>,
    mirror: bool,
    world: bool,
    axis: usize,
    ghosts: bool,
    pair: usize,
    pub target: usize,
    pub clip: usize,
    curve: bool,
    zoom: f32,
    pan: u32,
    scroll: usize,
    drag: Option<lane::Drag>,
    name: String,
    assets: Vec<String>,
    linked: bool,
    source: Option<PoseAsset>,
    metrics: Option<(Skeleton, u32, Metrics)>,
    pub(super) grip: Option<gizmo::Grip>,
    #[cfg(test)]
    pub(super) board: Option<Rect>,
}
impl Editor {
    pub(super) fn select_tab(&mut self) {
        self.drag = None;
        self.keys.clear();
        self.scroll = 0;
        self.status.clear();
    }
    pub(super) fn panel(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        (page, t, d): (usize, u32, u32),
        root: &Path,
        joint: &mut usize,
    ) -> Option<u32> {
        self.reconcile(s);
        if !self.status.is_empty() {
            ui.colored_label(MINT, &self.status);
        }
        let mut seek = None;
        let bird = s.joints.len() == 17
            && s.animation
                .as_ref()
                .is_some_and(|a| a.parts[5].id == "l_wing");
        let dragon = d == 260
            && s.joints.len() == 15
            && s.performance.as_ref().is_some_and(|p| p.spine.len() == 13);
        if page == 8 {
            if bird
                && d >= 240
                && s.animation
                    .as_ref()
                    .is_some_and(|a| a.take.tracks.iter().all(Vec::is_empty))
                && button(ui, "惊鸿六式")
            {
                bird::stance(s);
                seek = Some(107)
            }
            if dragon && s.animation.is_none() && button(ui, "昂首回望") {
                bird::glance(s, false);
                seek = Some(121)
            }
        } else if page == 9 {
            if bird
                && d >= 240
                && s.animation
                    .as_ref()
                    .is_some_and(|a| a.take.targets.is_empty())
                && button(ui, "双足着地")
            {
                bird::legs(s);
                seek = Some(90)
            }
            if dragon
                && s.animation
                    .as_ref()
                    .is_some_and(|a| a.take.targets.is_empty())
                && button(ui, "追光注视")
            {
                let mut demo = s.clone();
                demo.edit_animation()
                    .take
                    .tracks
                    .iter_mut()
                    .for_each(Vec::clear);
                demo.edit_animation().take.targets.clear();
                bird::glance(&mut demo, true);
                s.edit_animation().take.targets = demo.edit_animation().take.targets.clone();
                seek = Some(121)
            }
        }
        ui.push_id(("pose53", page), |ui| match page {
            8 => self.pose(ui, s, t, d, joint),
            9 => self.targets(ui, s, t, d, *joint, &mut seek),
            _ => self.library(ui, s, t, d, root),
        });
        seek
    }
}

fn title(s: &Skeleton, i: usize) -> String {
    s.animation
        .as_ref()
        .map_or_else(|| format!("关节 {}", i + 1), |a| a.parts[i].name.clone())
}
fn mirror(mut v: V) -> V {
    v[0] = -v[0];
    v[1] = -v[1];
    v
}
fn edit_axis(ui: &mut Ui, v: &mut V) -> bool {
    ui.horizontal_wrapped(|ui| {
        let mut change = false;
        for (x, name) in v.iter_mut().zip(["X ", "Y ", "Z "]) {
            change |= ui
                .add(DragValue::new(x).speed(0.5).prefix(name).max_decimals(2))
                .changed()
        }
        change
    })
    .inner
}
fn selection(ui: &mut Ui, s: &Skeleton, id: &str, i: &mut usize) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(title(s, *i))
        .show_ui(ui, |ui| {
            for k in 0..s.joints.len() {
                ui.selectable_value(i, k, format!("{:02}  {}", k + 1, title(s, k)));
            }
        });
}
fn stamp(s: &mut Skeleton, i: usize, t: u32, value: V, flip: bool) {
    let a = s.edit_animation();
    Key::set(&mut a.take.tracks[i], t, value);
    if flip && let Some(other) = a.parts[i].mirror {
        Key::set(&mut a.take.tracks[other], t, mirror(value));
    }
}
impl Editor {
    fn reconcile(&mut self, s: &Skeleton) {
        self.selected.retain(|&i| i < s.joints.len());
        self.keys
            .retain(|&(i, t)| lane::track(s, i).is_some_and(|v| v.iter().any(|k| k.tick == t)));
        self.pair = self.pair.min(s.joints.len() - 1);
        let (g, c) = s
            .animation
            .as_ref()
            .map_or((0, 0), |a| (a.take.targets.len(), a.clips.len()));
        self.target = self.target.min(g.saturating_sub(1));
        self.clip = self.clip.min(c.saturating_sub(1));
    }
    fn set_joint(&mut self, i: usize, append: bool) {
        if !append {
            self.selected.clear()
        }
        self.selected.insert(i);
        self.scroll = i.saturating_sub(2);
    }
    fn pose(&mut self, ui: &mut Ui, s: &mut Skeleton, t: u32, d: u32, joint: &mut usize) {
        ui.horizontal_wrapped(|ui| {
            let old = *joint;
            selection(ui, s, "bone", joint);
            if old != *joint {
                self.set_joint(*joint, false)
            }
            ui.checkbox(&mut self.mirror, "镜像");
            ui.checkbox(&mut self.ghosts, "残影");
        });
        let i = *joint;
        ui.horizontal_wrapped(|ui| {
            for (n, axis) in ["X", "Y", "Z"].iter().enumerate() {
                ui.selectable_value(&mut self.axis, n, *axis);
            }
            ui.selectable_value(&mut self.world, false, "局部");
            ui.selectable_value(&mut self.world, true, "世界");
        });
        ui.small("点关节，Ctrl 加选，拖转环旋转。Shift 吸附 5°");
        let old = s.posed_angle(i, t);
        let mut value = old;
        if edit_axis(ui, &mut value) {
            let selected = self
                .selected
                .iter()
                .copied()
                .chain([i])
                .collect::<BTreeSet<_>>();
            for &j in &selected {
                if self.mirror
                    && j != i
                    && s.animation
                        .as_ref()
                        .and_then(|a| a.parts[j].mirror)
                        .is_some_and(|k| selected.contains(&k) && (k == i || k < j))
                {
                    continue;
                }
                let v = s.posed_angle(j, t);
                stamp(
                    s,
                    j,
                    t,
                    std::array::from_fn(|k| v[k] + value[k] - old[k]),
                    self.mirror,
                )
            }
        }
        ui.horizontal_wrapped(|ui| {
            if button(ui, "记录全身") {
                for j in 0..s.joints.len() {
                    let v = s.posed_angle(j, t);
                    stamp(s, j, t, v, false);
                }
                self.keys = (0..s.joints.len()).map(|j| (j, t)).collect();
            }
            if button(ui, "记录所选") {
                self.keys.clear();
                for j in self.selected.iter().copied().chain([i]) {
                    let v = s.posed_angle(j, t);
                    stamp(s, j, t, v, self.mirror);
                    self.keys.insert((j, t));
                }
            }
            if button(ui, "复位") {
                stamp(s, i, t, [0.; 3], self.mirror)
            }
            if button(ui, "翻转全身") {
                let values: Vec<_> = (0..s.joints.len())
                    .map(|j| {
                        let k = s
                            .animation
                            .as_ref()
                            .and_then(|a| a.parts[j].mirror)
                            .unwrap_or(j);
                        mirror(s.posed_angle(k, t))
                    })
                    .collect();
                for (j, v) in values.into_iter().enumerate() {
                    stamp(s, j, t, v, false)
                }
            }
        });
        ui.collapsing("根位移", |ui| {
            let mut v = s
                .animation
                .as_deref()
                .map_or([0.; 3], |a| sample(&a.take.offset, t.into(), false));
            if edit_axis(ui, &mut v) || button(ui, "记录根位移") {
                Key::set(&mut s.edit_animation().take.offset, t, v)
            }
        });
        if let Some(keys) = lane::track_mut(s, i)
            && let Some(k) = keys.iter_mut().find(|k| k.tick == t)
        {
            ui.label("到下一帧的额外圈数 · XYZ");
            ui.horizontal(|ui| {
                for v in &mut k.turns {
                    ui.add(DragValue::new(v).range(-10..=10));
                }
            });
        }
        ui.collapsing("关节名称、镜像与角度范围", |ui| {
            let mut b = s
                .animation
                .as_ref()
                .map_or_else(|| Part::numbered(i), |a| a.parts[i].clone());
            let original = b.clone();
            ui.horizontal(|ui| {
                ui.label("名称");
                ui.text_edit_singleline(&mut b.name);
            });
            ui.horizontal(|ui| {
                ui.label("ID");
                ui.text_edit_singleline(&mut b.id);
            });
            ui.label(format!(
                "镜像配对　{}",
                b.mirror.map_or_else(|| "未配对".into(), |k| title(s, k))
            ));
            ui.horizontal_wrapped(|ui| {
                selection(ui, s, "pair", &mut self.pair);
                if self.pair != i && button(ui, "配对") {
                    b.mirror = Some(self.pair)
                }
                if button(ui, "解绑") {
                    b.mirror = None
                }
            });
            let mut limit = b.limits.is_some();
            if ui.checkbox(&mut limit, "限制局部旋转 °").changed() {
                b.limits = limit.then_some([[-180.; 3], [180.; 3]])
            }
            if let Some([lo, hi]) = &mut b.limits {
                edit_axis(ui, lo);
                edit_axis(ui, hi);
            }
            let mut bend = b.bend.is_some();
            if ui.checkbox(&mut bend, "限制 IK 与路径弯角").changed() {
                b.bend = bend.then_some(100.)
            }
            if let Some(v) = &mut b.bend {
                number(ui, "弯角", v, 0.1, 180.);
            }
            if b != original {
                let a = s.edit_animation();
                if let Some(old) = original.mirror {
                    a.parts[old].mirror = None
                }
                if let Some(k) = b.mirror {
                    if let Some(previous) = a.parts[k].mirror {
                        a.parts[previous].mirror = None
                    }
                    a.parts[k].mirror = Some(i);
                }
                a.parts[i] = b;
            }
        });
        ui.collapsing("循环与过渡", |ui| {
            if button(ui, "平滑所选帧") {
                self.ease(s, Ease::Smooth)
            }
            if d > 1 && button(ui, "首尾对齐") {
                for j in 0..s.joints.len() {
                    let v = s.posed_angle(j, 0);
                    stamp(s, j, d - 1, v, false)
                }
                self.status = "已对齐首尾旋转。路径与约束请看运动分析".into();
            }
            if button(ui, "生成缓冲帧") {
                for (j, k) in self.keys.clone() {
                    if j >= s.joints.len() {
                        continue;
                    }
                    let prev = k.saturating_sub(5);
                    let v = s.posed_angle(j, k);
                    let old = s.posed_angle(j, prev);
                    if let Some(track) = lane::track_mut(s, j) {
                        if !track.iter().any(|a| a.tick == prev) {
                            Key::set(track, prev, old);
                        }
                        for a in track.iter_mut().filter(|a| a.tick >= prev && a.tick <= k) {
                            a.ease = Ease::Smooth
                        }
                        if k + 5 < d && !track.iter().any(|a| a.tick > k && a.tick <= k + 5) {
                            Key::set(track, k + 5, v);
                        }
                    }
                }
            }
        });
    }
    fn targets(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        t: u32,
        d: u32,
        joint: usize,
        seek: &mut Option<u32>,
    ) {
        ui.small("选中关节后创建目标。拖动视口里的彩色点即记录当刻位置。");
        ui.horizontal_wrapped(|ui| {
            for (kind, label) in [
                (Kind::Pin, "跟随"),
                (Kind::Look, "注视"),
                (Kind::Lock, "定点"),
            ] {
                if button(ui, label) {
                    let parent = s.joints[joint].parent.unwrap_or(0);
                    let base = s.joints[parent].parent.unwrap_or(parent);
                    let mut pos = s.frame(t).pivots[joint];
                    if kind == Kind::Look {
                        pos[0] += 2.;
                    }
                    let a = s.edit_animation();
                    self.target = a.take.targets.len();
                    a.take
                        .targets
                        .push(Target::new(kind, base, joint, t, d, pos));
                }
            }
            if button(ui, "烘焙为 FK") {
                match s.bake_fk(d) {
                    Ok(v) => {
                        *s = v;
                        self.status = "已烘焙整段姿态。Ctrl+Z 可还原约束".into()
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
        });
        let n = s.animation.as_ref().map_or(0, |a| a.take.targets.len());
        if n == 0 {
            return;
        }
        self.target = self.target.min(n - 1);
        selector(ui, "目标", &mut self.target, n);
        let mut g = s.animation.as_ref().unwrap().take.targets[self.target].clone();
        ui.horizontal_wrapped(|ui| {
            ui.label("末端");
            selection(ui, s, "tip", &mut g.tip);
            if g.kind != Kind::Look {
                ui.label("链首");
                selection(ui, s, "base", &mut g.base)
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut g.start)
                    .range(0..=g.end - 1)
                    .prefix("起 "),
            );
            ui.add(
                DragValue::new(&mut g.end)
                    .range(g.start + 1..=d)
                    .prefix("止前 "),
            );
            ui.add(DragValue::new(&mut g.fade).range(0..=d).prefix("渐变 "));
            ui.add(DragValue::new(&mut g.release).range(0..=d).prefix("释放 "));
        });
        number(ui, "IK 权重", &mut g.weight, 0., 1.);
        let mut pos = sample(&g.keys, t.into(), false);
        ui.horizontal_wrapped(|ui| {
            ui.label(match g.kind {
                Kind::Lock => "定点",
                Kind::Look => "注视",
                Kind::Pin => "跟随",
            });
            if button(ui, "记录位置") {
                Key::set(&mut g.keys, t, pos)
            }
            if button(ui, "定位") {
                *seek = Some(g.start)
            }
            if button(ui, "移除") {
                s.edit_animation().take.targets.remove(self.target);
            }
        });
        if s.animation.as_ref().unwrap().take.targets.len() != n {
            return;
        }
        if edit_axis(ui, &mut pos) {
            Key::set(&mut g.keys, t, pos)
        }
        if g.kind == Kind::Look {
            axes(ui, "局部前方", &mut g.axis, 0.05);
            number(ui, "最大偏角", &mut g.max_deg, 0., 180.);
        } else if g.base != g.tip {
            let mut pole = g.pole.is_some();
            if ui.checkbox(&mut pole, "双骨弯曲方向").changed() {
                g.pole = pole.then_some([0., 1., 0.])
            }
            if let Some(v) = &mut g.pole {
                axes(ui, "方向参考点", v, 0.02)
            }
        }
        s.edit_animation().take.targets[self.target] = g;
    }
    fn ease(&self, s: &mut Skeleton, mode: Ease) {
        for &(i, t) in &self.keys {
            if let Some(tr) = lane::track_mut(s, i)
                && let Some(k) = tr.iter_mut().find(|k| k.tick == t)
            {
                k.ease = mode
            }
        }
    }
}
