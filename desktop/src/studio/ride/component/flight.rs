//! Editing operates on the original component. The ghost positions, swept
//! separation report and exported sites all use the compiler's route solver.
use super::*;
use egui::Stroke;
use fx::motion::{self, FORMS};

#[derive(Default)]
pub(super) struct Desk {
    open: bool,
    single: bool,
    check: Option<(Vec<u8>, String, Value)>,
}
fn xyz(ui: &mut Ui, name: &str, v: &mut Point) -> bool {
    ui.small(name);
    vector(ui, v)
}
impl Desk {
    pub(super) fn panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        c: &Definition,
        index: usize,
    ) -> Result<()> {
        let n = app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32;
        let t = app.tick.min(n - 1);
        if c.motion.is_none() {
            if button(ui, "沿线飞行") {
                ensure!(n >= 3, "先将时间轴延长至至少 3 刻");
                let m = json!({"orient":"path","keys":[{"tick":0,"offset":[-2,0,0]},{"tick":(n-1)/2,"offset":[0,0.75,1]},{"tick":n-1,"offset":[2,0,0]}]});
                motion::set(&mut app.doc, &c.id, None, m)?;
                self.open = true;
                self.single = false;
                app.running = false;
                return Ok(());
            }
            if c.instances.iter().all(|q| q.motion.is_none()) {
                return Ok(());
            }
        }
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                if self.open {
                    "收起航线"
                } else {
                    "编辑航线"
                },
            ) {
                self.open = !self.open;
            }
            if button(ui, "检查间距") {
                self.check = motion::report(c, n, &[t])
                    .ok()
                    .map(|s| (app.snapshot.clone(), c.id.clone(), s));
            }
        });
        if let Some((doc, id, s)) = &self.check
            && doc == &app.snapshot
            && *id == c.id
        {
            let peak = s["max_speed"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_f64)
                .fold(0., f64::max);
            ui.small(format!(
                "最大位移 {peak:.3} 格/刻 · 检查步长 {} 刻",
                s["stride"]
            ));
            let near = &s["closest"];
            if let Some(d) = near["distance"].as_f64() {
                let a = near["a"].as_str().unwrap_or("源");
                let b = near["b"].as_str().unwrap_or("源");
                let k = near["tick"].as_f64().unwrap();
                let color = if d < 0.25 { GOLD } else { MINT };
                ui.colored_label(color, format!("{a} 与 {b} 最近 {d:.2} 格"));
                if ui.small_button(format!("查看第 {k:.1} 刻")).clicked() {
                    app.jump(k.round() as u32);
                    app.running = false;
                }
                ui.small("仅测支点间距，轮廓遮挡请结合相机查看。");
            }
        }
        if !self.open {
            return Ok(());
        }
        ui.group(|ui| -> Result<()> {
            ui.small("拖方点改路径，拖成员改单份。Ctrl 调高，Shift 吸附。空间帧左下角可横拖份数、间距和张角。");
            if index == 0 {
                self.single = false;
            }
            if index > 0 {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.single, false, "整组");
                    ui.selectable_value(&mut self.single, true, "仅本份");
                });
            }
            let who = if self.single { index } else { 0 };
            let q = who.checked_sub(1).and_then(|i| c.instances.get(i));
            if q.is_some_and(|i| i.locked) {
                ui.label("已锁定，请先解锁。");
                return Ok(());
            }
            let copy = q.map(|i| i.id.as_str());
            let mut m = match q {
                Some(i) => i.motion.clone(),
                None => c.motion.clone(),
            }
            .unwrap_or_default();
            let original = m.clone();
            let mut key = motion::sample_key(c, n, who, t)?;
            let before = key.clone();
            let found = m.keys.binary_search_by_key(&t, |k| k.tick);
            let mut record = false;
            let mut remove = false;
            ui.horizontal_wrapped(|ui| {
                if button(ui, "记录空间帧") {
                    record = true;
                }
                if found.is_ok() && button(ui, "删除空间帧") {
                    remove = true;
                }
                if !m.keys.is_empty()
                    && ui
                        .small_button("清除航线")
                        .on_hover_text("仅清除当前范围的空间动画，保留节奏和造型")
                        .clicked()
                {
                    m.keys.clear();
                }
            });
            ui.horizontal_wrapped(|ui| {
                for k in &m.keys {
                    if ui
                        .selectable_label(k.tick == t, k.tick.to_string())
                        .clicked()
                    {
                        app.jump(k.tick);
                        app.running = false;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("插值");
                ui.selectable_value(&mut m.curve, "smooth".into(), "平滑");
                ui.selectable_value(&mut m.curve, "linear".into(), "直线");
            });
            ui.horizontal(|ui| {
                for (mode, text) in [("fixed", "固定"), ("path", "随路径"), ("target", "朝目标")]
                {
                    ui.selectable_value(&mut m.orient, mode.into(), text);
                }
            });
            if m.orient == "target" {
                xyz(ui, "目标位置", &mut m.target);
            }
            ui.small(format!("第 {t} 刻 · 调整数值自动落帧"));
            xyz(ui, "偏移  X / Y / Z", &mut key.offset);
            xyz(ui, "俯仰 / 转向 / 侧倾（度）", &mut key.rotation);
            ui.add(
                DragValue::new(&mut key.scale)
                    .speed(0.01)
                    .range(0.01..=64.)
                    .prefix("造型尺寸 × "),
            );
            if who == 0 {
                let last = key.form.clone();
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in FORMS {
                        ui.selectable_value(&mut key.form, id.into(), label);
                    }
                });
                if matches!(key.form.as_str(), "path" | "custom") {
                    let custom = key.form == "custom";
                    if last != key.form {
                        key.points = motion::slot_points(c, n, t)?;
                        if !custom {
                            key.points = vec![[0.; 3], [2., 0., 1.], [4., 0., 0.]];
                        }
                    }
                    for (j, v) in key.points.iter_mut().enumerate().skip(1) {
                        ui.push_id(j, |ui| vector(ui, v));
                    }
                    if !custom {
                        ui.horizontal(|ui| {
                            if key.points.len() < 256 && ui.small_button("追加折点").clicked() {
                                let mut p = *key.points.last().unwrap();
                                p[0] += 1.;
                                key.points.push(p);
                            }
                            if key.points.len() > 2 && ui.small_button("移除末点").clicked() {
                                key.points.pop();
                            }
                        });
                    }
                } else if key.form != "rest" {
                    ui.horizontal(|ui| {
                        ui.add(
                            DragValue::new(&mut key.spacing)
                                .range(0.0..=10000.)
                                .speed(0.02)
                                .prefix("间距 "),
                        );
                        if matches!(key.form.as_str(), "vee" | "fan") {
                            ui.add(
                                DragValue::new(&mut key.angle)
                                    .range(0.0..=360.)
                                    .prefix("张角 ")
                                    .suffix("°"),
                            );
                        }
                    });
                }
                ui.checkbox(&mut m.nearest, "队形变化时就近匹配");
                ui.collapsing("自然差异", |ui| {
                    ui.add(DragValue::new(&mut m.seed).prefix("种子 "));
                    ui.add(egui::Slider::new(&mut m.size_variation, 0.0..=0.95).text("尺寸"));
                    ui.add(egui::Slider::new(&mut m.turn_variation, 0.0..=180.).text("转角"));
                });
            }
            if remove {
                if let Ok(i) = found {
                    m.keys.remove(i);
                }
            } else if record || key != before || (original.keys.is_empty() && m != original) {
                match m.keys.binary_search_by_key(&t, |k| k.tick) {
                    Ok(i) => m.keys[i] = key,
                    Err(i) => m.keys.insert(i, key),
                }
            }
            if m != original {
                motion::set(
                    &mut app.doc,
                    &c.id,
                    copy,
                    if m.keys.is_empty() {
                        Value::Null
                    } else {
                        json!(m)
                    },
                )?;
                app.running = false;
            }
            Ok(())
        })
        .inner
    }
}

fn plus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
pub(super) fn active(c: &Definition) -> bool {
    c.motion.is_some() || c.instances.iter().any(|q| q.motion.is_some())
}
const KEY: usize = 64;
const MEMBER: usize = 400;
pub(super) fn handles(c: &Definition, n: u32, t: u32) -> Vec<(usize, Point)> {
    let mut pts = vec![];
    if let Some(m) = &c.motion {
        pts.extend(
            m.keys
                .iter()
                .enumerate()
                .map(|(i, k)| (KEY + i, plus(k.offset, c.pivot))),
        );
    }
    if let Ok(p) = motion::positions(c, n, &[t]) {
        pts.extend(
            p[0].iter()
                .enumerate()
                .filter(|(i, _)| *i == 0 || c.instances[i - 1].enabled)
                .map(|(i, v)| (MEMBER + i, *v)),
        );
    }
    pts
}
pub(super) fn drag(d: &mut Value, row: usize, t: u32, g: &Grab) -> Result<()> {
    let c = &fx::definitions(d)?[row];
    if g.index >= MEMBER {
        return motion::move_member(d, &c.id, g.index - MEMBER, t, g.delta);
    }
    let mut m = c.motion.clone().context("没有航线")?;
    let k = m.keys.get_mut(g.index - KEY).context("空间帧已改变")?;
    k.offset = plus(k.offset, g.delta);
    motion::set(d, &c.id, None, json!(m))
}
pub(super) fn draw(e: &Editor, c: &Definition, ui: &Ui, r: Rect, camera: Camera, t: u32, n: u32) {
    let paint = ui.painter_at(r);
    draw_grips(e, c, &paint, r, t);
    let pos = |p| project(camera, r, p).0;
    let mut draft = c.clone();
    if let Some(g) = e.grab.as_ref().filter(|g| (KEY..MEMBER).contains(&g.index))
        && let Some(k) = draft
            .motion
            .as_mut()
            .and_then(|m| m.keys.get_mut(g.index - KEY))
    {
        k.offset = plus(k.offset, g.delta);
    }
    let mut ticks: Vec<_> = (0..n).step_by(n.div_ceil(80) as usize).collect();
    ticks.extend([n - 1, t.saturating_sub(8), t, (t + 8).min(n - 1)]);
    ticks.sort_unstable();
    ticks.dedup();
    let Ok(paths) = motion::positions(&draft, n, &ticks) else {
        return;
    };
    let now = ticks.binary_search(&t).unwrap();
    for (i, p) in paths[now].iter().enumerate() {
        if i > 0 && !c.instances[i - 1].enabled {
            continue;
        }
        let active = i == e.copy;
        let col = if active {
            GOLD
        } else if i == 0 {
            MINT
        } else {
            Color32::from_rgb(147, 184, 239)
        };
        if active || i == 0 || c.instances.len() < 8 {
            paint.add(egui::Shape::line(
                paths.iter().map(|ps| pos(ps[i])).collect(),
                Stroke::new(
                    if active { 1.8_f32 } else { 1_f32 },
                    col.gamma_multiply(0.64),
                ),
            ));
        }
        for k in [t.saturating_sub(8), (t + 8).min(n - 1)] {
            let point = pos(paths[ticks.binary_search(&k).unwrap()][i]);
            paint.circle_stroke(point, 4., (1., col.gamma_multiply(0.6)));
        }
        let actual = e
            .grab
            .as_ref()
            .filter(|g| g.index == MEMBER + i)
            .map_or(*p, Grab::point);
        let center = pos(actual);
        paint.circle_filled(center, 5., col);
        paint.circle_stroke(center, 9., (1.5, col));
        let dir = pos(paths[(now + 1).min(paths.len() - 1)][i]) - center;
        if dir.length() > 1. {
            paint.arrow(center, dir.normalized() * 22., (1.6, col));
        }
        let name = if i == 0 {
            "源"
        } else {
            &c.instances[i - 1].id
        };
        paint.text(
            center + vec2(12., -13.),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(12.),
            col,
        );
    }
    if let Some(m) = &draft.motion {
        for k in &m.keys {
            let p = pos(plus(c.pivot, k.offset));
            paint.rect_filled(Rect::from_center_size(p, vec2(8., 8.)), 1., Color32::WHITE);
            paint.text(
                p + vec2(0., 8.),
                Align2::CENTER_TOP,
                k.tick.to_string(),
                FontId::proportional(11.),
                Color32::WHITE,
            );
        }
    }
}

// Use fixed-size handles in the lower part of the viewport so a wide
// formation can still be edited when both end points are outside the view.
pub(super) fn grips(e: &Editor, c: &Definition, r: Rect, t: u32) -> Vec<(usize, Pos2, f64)> {
    let Some(m) = &c.motion else { return vec![] };
    if !e.flight.open || e.flight.single || e.rhythm.show || r.width() < 285. {
        return vec![];
    }
    let start = r.left_bottom() + vec2(53., -46.);
    let mut v = vec![];
    if !m.keys.iter().any(|k| k.form == "custom") {
        v.push((34, start, (1 + c.instances.len()) as f64));
    }
    if let Some(k) = m.keys.iter().find(|k| k.tick == t)
        && !matches!(k.form.as_str(), "custom" | "path" | "rest")
    {
        v.push((35, start + vec2(91., 0.), k.spacing));
        if matches!(k.form.as_str(), "vee" | "fan") {
            v.push((36, start + vec2(182., 0.), k.angle));
        }
    }
    v
}
fn drag_value(index: usize, origin: f64, dx: f64) -> f64 {
    match index {
        34 => (origin + (dx / 18.).round()).clamp(1., 32.),
        35 => (origin + dx * 0.025).clamp(0., 10000.),
        _ => (origin + dx * 0.5).clamp(0., 360.),
    }
}
pub(super) fn tweak(d: &mut Value, row: usize, t: u32, g: &Grab) -> Result<()> {
    let c = &fx::definitions(d)?[row];
    let v = drag_value(g.index, g.origin[0], g.delta[0]);
    if g.index == 34 {
        let mut n = c.instances.len() + 1;
        let target = v as usize;
        while n > target {
            let item = &c.instances[n - 2];
            ensure!(
                item.adopt.is_none() && !item.locked,
                "末尾成员已关联或锁定，无法缩减"
            );
            fx::edit(d, &c.id, &item.id, None)?;
            n -= 1;
        }
        for _ in n..target {
            let current = &fx::definitions(d)?[row];
            let id = (1..)
                .map(|i| format!("{}_{i}", c.id))
                .find(|id| !current.instances.iter().any(|q| q.id == *id))
                .unwrap();
            let x = (current.instances.len() + 1) as f64 * 1.6;
            fx::edit(d, &c.id, &id, Some(json!({"offset":[x,0,0]})))?;
        }
        return Ok(());
    }
    let mut k = c
        .motion
        .as_ref()
        .and_then(|m| m.keys.iter().find(|k| k.tick == t))
        .context("请先选中空间帧")?
        .clone();
    if g.index == 35 {
        k.spacing = v;
    } else {
        k.angle = v;
    }
    motion::edit_key(d, &c.id, None, t, Some(k))
}
fn draw_grips(e: &Editor, c: &Definition, paint: &egui::Painter, r: Rect, t: u32) {
    for (i, p, val) in grips(e, c, r, t) {
        let raw = e
            .grab
            .as_ref()
            .filter(|g| g.index == i)
            .map_or(val, |g| drag_value(i, val, g.delta[0]));
        let text = match i {
            34 => format!("↔ {raw:.0} 份"),
            35 => format!("↔ {raw:.2} 格"),
            _ => format!("↔ {raw:.1}°"),
        };
        let rect = Rect::from_center_size(p, vec2(86., 24.));
        paint.rect_filled(rect, 4., Color32::from_rgb(21, 38, 52));
        paint.rect_stroke(rect, 4., (1., MINT), egui::StrokeKind::Inside);
        paint.text(
            p,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(13.),
            MINT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formation_handles_keep_a_slot_per_member_and_respect_locks() -> Result<()> {
        let mut d = json!({"timeline":{"duration_ticks":100},"components":[{"id":"flock","layers":["wing"],
            "motion":{"keys":[{"tick":20,"form":"vee","spacing":2,"angle":80}]}}]});
        let mut e = Editor::default();
        e.flight.open = true;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(620., 400.));
        let apply = |d: &mut Value, i, dx| -> Result<()> {
            let c = &fx::definitions(d)?[0];
            let (_, start, val) = grips(&e, c, rect, 20)
                .into_iter()
                .find(|g| g.0 == i)
                .unwrap();
            let g = Grab {
                tick: 20,
                source: vec![],
                index: i,
                rect,
                camera: Camera::default(),
                start,
                origin: [val, 0., 0.],
                delta: [dx, 0., 0.],
                vertical: false,
            };
            tweak(d, 0, 20, &g)
        };
        apply(&mut d, 34, 36.)?;
        apply(&mut d, 35, 40.)?;
        apply(&mut d, 36, 20.)?;
        let group = &fx::definitions(&d)?[0];
        let key = &group.motion.as_ref().unwrap().keys[0];
        assert_eq!(group.instances.len(), 2);
        assert_eq!((key.spacing, key.angle), (3., 90.));
        assert_eq!(grips(&e, group, rect, 19).len(), 1);
        d["components"][0]["instances"][1]["locked"] = true.into();
        assert!(apply(&mut d, 34, -18.).is_err());
        d["components"][0]["instances"][1]["locked"] = false.into();
        apply(&mut d, 34, -18.)?;
        assert_eq!(fx::definitions(&d)?[0].instances.len(), 1);
        let k = &mut d["components"][0]["motion"]["keys"][0];
        k["form"] = "custom".into();
        k["points"] = json!([[0, 0, 0], [1, 0, 0]]);
        assert!(grips(&e, &fx::definitions(&d)?[0], rect, 20).is_empty());
        Ok(())
    }
}
