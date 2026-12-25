//! Path, constraint and clip editing share the same validated rig snapshot.
//! Lane drags preview locally. Commit once on release, discard on Escape.
use super::*;
use egui::{Align2, Color32, FontId, Rect, Sense, vec2};
use mcfx::effect::skeleton::Analysis;
#[derive(Default)]
pub(super) struct Editor {
    pub knot: usize,
    pub goal: usize,
    pub clip: usize,
    pub ghosts: bool,
    result: Option<(Skeleton, u32, Analysis)>,
    note: String,
    drag: Option<(usize, i32, Clip, f32)>,
    #[cfg(test)]
    pub rect: Option<Rect>,
}

impl Editor {
    pub fn panel(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        page: usize,
        t: u32,
        d: u32,
        root: &std::path::Path,
    ) -> Option<u32> {
        let mut seek = None;
        match page {
            4 => self.route(ui, s, t, d, &mut seek),
            5 => self.constraints(ui, s, t, d, &mut seek),
            6 => self.lanes(ui, s, t, d, root, &mut seek),
            _ => self.analysis(ui, s, d, &mut seek),
        }
        if let Some(p) = &s.performance {
            if p.path.is_empty() && p.clips.is_empty() && p.goals.is_empty() && p.aim.is_none() {
                s.performance = None;
            }
            ui.checkbox(&mut self.ghosts, "显示前后 5 刻骨架");
        }
        if !self.note.is_empty() {
            ui.small(&self.note);
        }
        seek
    }
    fn route(&mut self, ui: &mut Ui, s: &mut Skeleton, t: u32, d: u32, seek: &mut Option<u32>) {
        if s.joints.len() < 2 || d < 2 {
            ui.label("先在关节页为根添加一节子骨。");
            return;
        }
        let bound = s.performance.as_ref().is_some_and(|p| !p.path.is_empty());
        if !bound {
            ui.horizontal_wrapped(|ui| {
                if button(ui, "直线路径") {
                    let mut p = forms::cloud_path(s, d);
                    let a = s.joints[0].pivot;
                    let mut b = a;
                    b[0] += 3.;
                    p.path = vec![Knot { tick: 0, at: a }, Knot { tick: d - 1, at: b }];
                    let m = s.performance.get_or_insert_default();
                    m.path = p.path;
                    m.spine = p.spine;
                }
                if d >= 24 && button(ui, "盘旋路径") {
                    let q = forms::cloud_path(s, d);
                    let p = s.performance.get_or_insert_default();
                    p.path = q.path;
                    p.spine = q.spine;
                    p.bend_deg = q.bend_deg;
                }
            });
            ui.small("自动选用最长骨链。起点定位根关节，路径前端沿切线延伸给尾部留出空间。");
            return;
        }
        let mut tip = *s.performance.as_ref().unwrap().spine.last().unwrap();
        ui.horizontal(|ui| {
            ui.label("尾部关节");
            let mut n = tip + 1;
            if ui
                .add(DragValue::new(&mut n).range(2..=s.joints.len()))
                .changed()
            {
                tip = n - 1;
            }
        });
        let ids = Performance::chain(s, tip);
        let p = s.performance.as_mut().unwrap();
        p.spine = ids;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut p.mode, Travel::Spine, "逐节跟随");
            ui.selectable_value(&mut p.mode, Travel::Rigid, "整条移动");
            ui.checkbox(&mut p.uniform, "全程等速");
        });
        ui.small(if p.uniform {
            "中间控制点只决定形状，按弧长分配时间。"
        } else {
            "按控制点时间到达，段内等弧长。"
        });
        number(ui, "最大弯角 °", &mut p.bend_deg, 0.1, 180.);
        let n = p.path.len();
        self.knot = self.knot.min(n - 1);
        selector(ui, "路径点", &mut self.knot, n);
        let i = self.knot;
        let lo = if i == 0 { 0 } else { p.path[i - 1].tick + 1 };
        let hi = if i + 1 == n {
            d - 1
        } else {
            p.path[i + 1].tick - 1
        };
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut p.path[i].tick)
                    .range(lo..=hi)
                    .suffix(" t"),
            );
            if button(ui, "定位") {
                *seek = Some(p.path[i].tick)
            }
        });
        axes(ui, "视口拖动蓝点 · Shift 吸附", &mut p.path[i].at, 0.02);
        sync_seam(p, i);
        ui.horizontal_wrapped(|ui| {
            if button(ui, "此刻加点") {
                if n == 128
                    || p.path.iter().any(|k| k.tick == t)
                    || p.closed && (t <= p.path[0].tick || t >= p.path[n - 1].tick)
                {
                    self.note = "请移动到路径内的空白刻，最多 128 点。".into()
                } else {
                    let j = p.path.partition_point(|v| v.tick < t);
                    let at = if j == 0 || j == n {
                        let mut a = p.path[j.saturating_sub(1)].at;
                        a[0] += if j == 0 { -0.5 } else { 0.5 };
                        a
                    } else {
                        let a = &p.path[j - 1];
                        let b = &p.path[j];
                        std::array::from_fn(|k| {
                            a.at[k]
                                + (b.at[k] - a.at[k]) * f64::from(t - a.tick)
                                    / f64::from(b.tick - a.tick)
                        })
                    };
                    p.path.insert(j, Knot { tick: t, at });
                    self.knot = j;
                    self.note.clear()
                }
            }
            if n > 2 && !p.closed && button(ui, "删除此点") {
                p.path.remove(i);
            }
            if p.closed {
                if button(ui, "打开路径") {
                    p.closed = false
                }
            } else if p.path.len() >= 4 && button(ui, "首尾闭合") {
                p.closed = true;
                sync_seam(p, 0)
            }
            if button(ui, "移除路径") {
                p.path.clear();
                p.spine.clear();
                p.closed = false;
            }
        });
    }
    fn constraints(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        t: u32,
        d: u32,
        seek: &mut Option<u32>,
    ) {
        let n = s.joints.len();
        let p = s.performance.get_or_insert_default();
        let tip = p.spine.last().copied().unwrap_or(n - 1);
        if p.goals.len() < 8 {
            let mut add = None;
            ui.horizontal_wrapped(|ui| {
                if n > 1 && button(ui, "尾端 IK") {
                    add = Some(tip);
                }
                if button(ui, "锁定根部") {
                    add = Some(0);
                }
                if !p.spine.is_empty() && d >= 24 && button(ui, "停驻回望") {
                    self.goal = p.goals.len();
                    p.goals.push(Goal {
                        base: 0,
                        tip,
                        at: [-1.65, 0.52, -1.32],
                        start: d * 97 / 260,
                        end: d * 144 / 260,
                        fade: d * 13 / 260,
                        weight: 0.46,
                    });
                }
            });
            if let Some(i) = add {
                self.goal = p.goals.len();
                let at = s.frame(t).pivots[i];
                s.performance.as_mut().unwrap().goals.push(Goal {
                    base: 0,
                    tip: i,
                    at,
                    start: t,
                    end: d,
                    fade: 0,
                    weight: 1.,
                });
            }
        }
        let p = s.performance.as_mut().unwrap();
        number(ui, "最大弯角 °", &mut p.bend_deg, 0.1, 180.);
        ui.small(
            "IK 固定链首，迭代 12 次以内。超出可达范围时保留骨长。多目标按列表顺序求解，后者优先。",
        );
        if p.aim.is_none() && button(ui, "朝向目标") {
            let mut at = s.joints[0].pivot;
            at[0] += 1.;
            at[1] += 1.;
            p.aim = Some(Aim {
                joint: 0,
                at,
                axis: [1., 0., 0.],
                max_deg: 50.,
                weight: 1.,
                start: t,
                end: d,
                fade: 0,
            });
        }
        if let Some(a) = &mut p.aim {
            ui.colored_label(MINT, "朝向约束 · 旋转关节与自由分支");
            selector(ui, "朝向关节", &mut a.joint, n);
            axes(ui, "注视位置 · 拖动紫色目标", &mut a.at, 0.02);
            axes(ui, "关节的局部前向轴", &mut a.axis, 0.05);
            number(ui, "最大偏角 °", &mut a.max_deg, 0., 180.);
            number(ui, "注视权重", &mut a.weight, 0., 1.);
            range(ui, &mut a.start, &mut a.end, d);
            ui.add(DragValue::new(&mut a.fade).range(0..=d).prefix("过渡刻数 "));
            if button(ui, "移除朝向") {
                p.aim = None
            }
        }
        if p.goals.is_empty() {
            return;
        }
        self.goal = self.goal.min(p.goals.len() - 1);
        selector(ui, "目标", &mut self.goal, p.goals.len());
        let g = &mut p.goals[self.goal];
        if g.tip != 0 {
            let mut end = g.tip + 1;
            ui.add(DragValue::new(&mut end).prefix("末端关节 ").range(2..=n));
            g.tip = end - 1;
            let mut ids = vec![];
            let mut parent = s.joints[g.tip].parent;
            while let Some(i) = parent {
                ids.push(i);
                parent = s.joints[i].parent;
            }
            if !ids.contains(&g.base) {
                g.base = 0
            }
            egui::ComboBox::from_label("固定链首")
                .selected_text(format!("关节 {}", g.base + 1))
                .show_ui(ui, |ui| {
                    for i in ids {
                        ui.selectable_value(&mut g.base, i, format!("关节 {}", i + 1));
                    }
                });
        }
        axes(ui, "目标位置 · 视口拖动红点", &mut g.at, 0.025);
        range(ui, &mut g.start, &mut g.end, d);
        ui.add(DragValue::new(&mut g.fade).prefix("淡入淡出 ").range(0..=d));
        number(ui, "目标权重", &mut g.weight, 0., 1.);
        let center = (g.start + g.end - 1) / 2;
        ui.horizontal(|ui| {
            if button(ui, "转到约束") {
                *seek = Some(center)
            }
            if button(ui, "移除目标") {
                p.goals.remove(self.goal);
            }
        });
        if let Some(g) = p.goals.get(self.goal).cloned()
            && s.validate(d).is_ok()
        {
            let f = s.frame(t);
            let miss = libm::sqrt((0..3).map(|j| (f.pivots[g.tip][j] - g.at[j]).powi(2)).sum());
            ui.colored_label(
                if miss > 0.05 { Color32::GOLD } else { MINT },
                format!("此刻距目标 {miss:.3} 格 · 含混合权重"),
            );
        }
    }
    fn analysis(&mut self, ui: &mut Ui, s: &Skeleton, d: u32, seek: &mut Option<u32>) {
        if self
            .result
            .as_ref()
            .is_some_and(|(old, n, _)| old != s || *n != d)
        {
            self.result = None
        }
        if button(ui, "分析整段") {
            match s.analyze_motion(d) {
                Ok(a) => {
                    self.result = Some((s.clone(), d, a));
                    self.note.clear()
                }
                Err(e) => self.note = e.to_string(),
            }
        }
        ui.small("按本图层局部空间逐刻计算，点数预算包含连线。点击数值定位。");
        if let Some((_, _, a)) = &self.result {
            for (t, text) in [
                (
                    a.fastest_dot,
                    format!("轮廓最大步幅 {:.3} 格/刻", a.dot_step),
                ),
                (a.fastest, format!("最快关节 {:.3} 格/刻", a.speed)),
                (a.tightest, format!("脊柱最大转角 {:.1}°", a.bend)),
                (a.worst_target, format!("满权重目标偏差 {:.3} 格", a.miss)),
                (a.crowded, format!("三视图过近点对峰值 {}", a.near)),
            ] {
                if ui.link(format!("{t} t · {text}")).clicked() {
                    *seek = Some(t)
                }
            }
            ui.label(format!(
                "最大骨长变化 {:.4} 格 · 脊柱近碰 {} 次",
                a.stretch, a.contacts
            ));
            if a.miss > 0.05 {
                ui.colored_label(Color32::GOLD, "检查可达距离、角度约束和重叠目标。");
            }
            if a.speed > s.gap * 2. {
                ui.colored_label(
                    Color32::GOLD,
                    "单刻位移超过两倍间距，建议延长运动段并实机复核余辉。",
                );
            }
        }
    }
}
pub(super) fn sync_seam(p: &mut Performance, i: usize) {
    if p.closed {
        let last = p.path.len() - 1;
        if i == last {
            p.path[0].at = p.path[last].at
        } else {
            p.path[last].at = p.path[0].at
        }
    }
}
fn range(ui: &mut Ui, start: &mut u32, end: &mut u32, d: u32) {
    ui.horizontal_wrapped(|ui| {
        ui.add(DragValue::new(start).prefix("开始 ").range(0..=*end - 1));
        ui.add(DragValue::new(end).prefix("结束前 ").range(*start + 1..=d));
    });
}
impl Editor {
    fn lanes(
        &mut self,
        ui: &mut Ui,
        s: &mut Skeleton,
        t: u32,
        d: u32,
        root: &std::path::Path,
        seek: &mut Option<u32>,
    ) {
        let p = s.performance.get_or_insert_default();
        if p.clips.len() < 32 {
            ui.horizontal_wrapped(|ui| {
                if p.clips.len() <= 26 && d >= 24 && button(ui, "六段动作") {
                    self.clip = p.clips.len();
                    forms::sequence(p, d);
                }
                if button(ui, "加摆动") {
                    self.clip = p.clips.len();
                    p.clips
                        .push(Clip::new("摆动", forms::action(Mode::Wave), t, d));
                }
                ui.menu_button("插入动作", |ui| {
                    for (name, a) in [
                        ("跟随", Mode::Follow),
                        ("振动", Mode::Flap),
                        ("展开", Mode::Open),
                        ("呼吸", Mode::Breath),
                    ] {
                        if ui.button(name).clicked() {
                            self.clip = p.clips.len();
                            p.clips.push(Clip::new(name, forms::action(a), t, d));
                            ui.close();
                        }
                    }
                    ui.separator();
                    for key in ActionClip::list(root).unwrap_or_default() {
                        if ui.button(&key).clicked() {
                            match ActionClip::open(root, &key) {
                                Ok(asset) if asset.actions.len() + p.clips.len() <= 32 => {
                                    self.clip = p.clips.len();
                                    for a in asset.actions {
                                        let start = t.saturating_add(a.start);
                                        if start < d {
                                            let end =
                                                a.end.map_or(d, |v| t.saturating_add(v).min(d));
                                            p.clips.push(Clip::new(&key, a, start, end));
                                        }
                                    }
                                }
                                _ => self.note = "无法读取动作或超出 32 段上限".into(),
                            }
                            ui.close();
                        }
                    }
                });
            });
        }
        ui.small("横拖移动，两端裁剪。点空白定位。上到下混合，Esc 取消拖动。");
        if p.clips.is_empty() {
            return;
        }
        self.clip = self.clip.min(p.clips.len() - 1);
        let (rect, r) = ui.allocate_exact_size(
            vec2(ui.available_width().max(90.), 24. * p.clips.len() as f32),
            Sense::click_and_drag(),
        );
        #[cfg(test)]
        {
            self.rect = Some(rect);
        }
        let paint = ui.painter_at(rect);
        let x = |tick: u32| rect.left() + rect.width() * tick as f32 / d as f32;
        let lane = |i: usize, c: &Clip| {
            Rect::from_min_max(
                egui::pos2(x(c.start), rect.top() + i as f32 * 24. + 1.),
                egui::pos2(x(c.end), rect.top() + i as f32 * 24. + 22.),
            )
        };
        let px = |u: f32| (u * d as f32 / rect.width()).round() as i32;
        if r.clicked()
            && let Some(pos) = r.interact_pointer_pos()
        {
            self.clip = (((pos.y - rect.top()) / 24.) as usize).min(p.clips.len() - 1);
            *seek = Some((px(pos.x - rect.left()).max(0) as u32).min(d - 1));
        }
        if r.drag_started()
            && let Some(pos) = ui.input(|i| i.pointer.press_origin())
        {
            self.clip = (((pos.y - rect.top()) / 24.) as usize).min(p.clips.len() - 1);
            let c = &p.clips[self.clip];
            let row = lane(self.clip, c);
            if row.expand(3.).contains(pos) {
                let edge = if (pos.x - row.left()).abs() < 5. {
                    -1
                } else if (pos.x - row.right()).abs() < 5. {
                    1
                } else {
                    0
                };
                self.drag = Some((self.clip, edge, c.clone(), pos.x));
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape) || !i.focused)
            || !(r.dragged() || r.drag_stopped())
        {
            self.drag = None
        }
        for (i, c) in p.clips.iter_mut().enumerate() {
            let mut draft = c.clone();
            if let Some((id, edge, base, origin)) = &self.drag
                && *id == i
                && base == c
            {
                let dx = ui.input(|i| i.pointer.interact_pos().map_or(0., |p| p.x - *origin));
                draft = trim(base, *edge, px(dx), d);
                if r.drag_stopped() {
                    *c = draft.clone()
                }
            }
            let a = lane(i, &draft);
            paint.rect_filled(
                a,
                3.,
                if i == self.clip {
                    MINT
                } else {
                    Color32::from_rgb(74, 131, 157)
                },
            );
            if a.width() > 12. {
                paint.with_clip_rect(a).text(
                    a.left_center() + vec2(4., 0.),
                    Align2::LEFT_CENTER,
                    &draft.label,
                    FontId::proportional(12.),
                    Color32::BLACK,
                );
            }
            for edge in [a.left() + 2., a.right() - 2.] {
                paint.vline(edge, a.y_range(), (1., Color32::WHITE));
            }
        }
        paint.vline(x(t), rect.y_range(), (1.5, Color32::GOLD));
        if r.drag_stopped() {
            self.drag = None
        }
        selector(ui, "片段", &mut self.clip, p.clips.len());
        let c = &mut p.clips[self.clip];
        ui.text_edit_singleline(&mut c.label);
        range(ui, &mut c.start, &mut c.end, d);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut c.reverse, "倒放");
            ui.checkbox(&mut c.repeat, "循环");
            ui.checkbox(&mut c.replace, "覆盖");
        });
        number(ui, "速度倍率", &mut c.speed, 0.01, 16.);
        number(ui, "权重", &mut c.weight, 0., 1.);
        ui.horizontal_wrapped(|ui| {
            ui.add(DragValue::new(&mut c.fade_in).range(0..=d).prefix("淡入 "));
            ui.add(DragValue::new(&mut c.fade_out).range(0..=d).prefix("淡出 "));
            ui.add(
                DragValue::new(&mut c.offset)
                    .range(0.0..=72000.0)
                    .prefix("源偏移 "),
            );
        });
        axes(ui, "幅度", &mut c.action.amplitude, 0.1);
        ui.add(
            DragValue::new(&mut c.action.period)
                .range(2..=72000)
                .prefix("周期 "),
        );
        number(ui, "逐节延迟", &mut c.action.delay, -1., 1.);
        ui.collapsing("关节遮罩 · 未选时作用于全部", |ui| {
            ui.horizontal_wrapped(|ui| {
                for i in 0..s.joints.len() {
                    let on = c.mask.contains(&i);
                    if ui.selectable_label(on, format!("{}", i + 1)).clicked() {
                        if on {
                            c.mask.retain(|&j| i != j)
                        } else {
                            c.mask.push(i)
                        }
                    }
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if self.clip > 0 && button(ui, "上移") {
                p.clips.swap(self.clip, self.clip - 1);
                self.clip -= 1;
            }
            if self.clip + 1 < p.clips.len() && button(ui, "下移") {
                p.clips.swap(self.clip, self.clip + 1);
                self.clip += 1;
            }
            if p.clips.len() < 32 && button(ui, "复制") {
                p.clips.push(p.clips[self.clip].clone());
                self.clip = p.clips.len() - 1;
            }
            if button(ui, "删除片段") {
                p.clips.remove(self.clip);
            }
        });
    }
}
fn trim(c: &Clip, edge: i32, delta: i32, d: u32) -> Clip {
    let mut v = c.clone();
    let (a, b) = (c.start as i32, c.end as i32);
    match edge {
        -1 => {
            v.start = (a + delta).clamp(0, b - 1) as u32;
            v.offset = (c.offset + f64::from(v.start as i32 - a) * c.speed).clamp(0., 72000.);
        }
        1 => v.end = (b + delta).clamp(a + 1, d as i32) as u32,
        _ => {
            let step = delta.clamp(-a, d as i32 - b);
            v.start = (a + step) as u32;
            v.end = (b + step) as u32;
        }
    }
    v
}
