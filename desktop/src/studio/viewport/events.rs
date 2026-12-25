//! Static event origins and moving, time-indexed instance pivots.
use super::*;
use crate::studio::streams::events::instances;
use std::collections::BTreeSet;
#[derive(Clone, Copy)]
enum Key {
    Axis,
    Spread,
    Gravity,
    Center,
    Radius,
    Size,
    Offset,
    Scale,
    Turn,
    Phase,
}
#[derive(Clone, Copy)]
pub(super) struct Grip {
    row: usize,
    rule: usize,
    center: Triple,
    key: Key,
    local: Option<usize>,
}
fn norm(v: Triple) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}
fn unit(v: Triple) -> Triple {
    let n = norm(v);
    if n < 1e-8 {
        [0., 1., 0.]
    } else {
        v.map(|x| x / n)
    }
}
impl Grip {
    pub(super) fn label(self) -> &'static str {
        match self.key {
            Key::Axis => "方向与速度",
            Key::Spread => "张角",
            Key::Gravity => "重力",
            Key::Center => "球心",
            Key::Radius => "半径",
            Key::Size => "闪光大小",
            Key::Offset => "图案位置",
            Key::Scale => "图案缩放",
            Key::Turn => "图案旋转",
            Key::Phase => "播放相位",
        }
    }
    pub(super) fn axes(self) -> bool {
        matches!(self.key, Key::Axis | Key::Center | Key::Offset)
    }
    pub(super) fn update(self, drag: &Drag, d: Vec2, snap: bool) -> Option<Triple> {
        let x = drag.handle.value[0];
        let (a, step, min, max) = match self.key {
            Key::Phase => (x + f64::from(d.x) * 0.005, 0.05, -32., 32.),
            Key::Scale => (x + f64::from(d.x) * 0.01, 0.1, 0.001, 1000.),
            Key::Turn => {
                let mut a = drag.handle.value;
                a[0] += f64::from(d.y) * 0.65;
                a[1] += f64::from(d.x) * 0.65;
                if snap {
                    for v in &mut a[..2] {
                        *v = (*v / 5.).round() * 5.;
                    }
                }
                return Some(a.map(|x| (x * 1000.).round() / 1000.));
            }
            Key::Spread => (x + f64::from(d.x) * 0.65, 5., 0., 180.),
            Key::Gravity => (x + f64::from(d.y) * 0.002, 0.025, -10., 10.),
            Key::Size => (x + f64::from(d.x) * 0.01, 0.1, 0.01, 4.),
            Key::Radius => {
                let ray = drag.camera.project(drag.rect, drag.handle.world).0
                    - drag.camera.project(drag.rect, v(self.center)).0;
                (
                    x + x.max(0.5) * f64::from(d.dot(ray) / ray.length_sq().max(1.)),
                    0.0625,
                    0.01,
                    10000.,
                )
            }
            _ => return None,
        };
        let n = if snap { (a / step).round() * step } else { a };
        Some([((n * 10000.).round() / 10000.).clamp(min, max), 0., 0.])
    }
    pub(super) fn write(self, doc: &mut Value, value: Triple) {
        self.write_selection(doc, value, &BTreeSet::new(), None);
    }
    pub(super) fn write_selection(
        self,
        doc: &mut Value,
        value: Triple,
        selected: &BTreeSet<usize>,
        initial: Option<&Value>,
    ) {
        let Some(r) = doc["emitters"][self.row]["emission"]["events"]["rules"].get_mut(self.rule)
        else {
            return;
        };
        if let Some(id) = self.local {
            let (k, base) = match self.key {
                Key::Offset => ("offset", 0.),
                Key::Turn => ("rotation", 0.),
                Key::Scale => ("scale", 1.),
                Key::Phase => ("phase", 0.),
                _ => unreachable!(),
            };
            let m = &mut r["pattern"]["motion"];
            let one = BTreeSet::from([id]);
            let ids = if selected.contains(&id) {
                selected
            } else {
                &one
            };
            let old = initial
                .and_then(|v| instances::get(v, id))
                .unwrap_or(&Value::Null);
            instances::patch(m, ids, |v| {
                let current = initial
                    .and_then(|m| instances::get(m, v["id"].as_u64().unwrap() as usize))
                    .unwrap_or(&Value::Null);
                v[k] = if matches!(self.key, Key::Offset | Key::Turn) {
                    let a = read(old, k, [0.; 3]);
                    let b = read(current, k, [0.; 3]);
                    json!([0, 1, 2].map(|j| b[j] + (value[j] - a[j])))
                } else {
                    let a = old[k].as_f64().unwrap_or(base);
                    let b = current[k].as_f64().unwrap_or(base);
                    if matches!(self.key, Key::Scale) {
                        json!((b * value[0] / a).clamp(0.001, 1000.))
                    } else {
                        json!((b + value[0] - a).clamp(-32., 32.))
                    }
                }
            });
            return;
        }
        match self.key {
            Key::Phase => r["pattern"]["motion"]["phase"] = json!(value[0]),
            Key::Axis => {
                let diff = std::array::from_fn(|i| value[i] - self.center[i]);
                r["speed"] = json!(((norm(diff) - 0.65) / 2.5).clamp(0., 100.));
                r["axis"] = json!(unit(diff));
                r["align"] = json!(false);
            }
            Key::Offset => r["pattern"]["offset"] = json!(value),
            Key::Turn => r["pattern"]["rotation"] = json!(value),
            Key::Scale => r["pattern"]["scale"] = json!(value[0]),
            Key::Center => r["center"] = json!(value),
            Key::Spread => r["spread"] = json!(value[0]),
            Key::Gravity => r["gravity"] = json!(value[0]),
            Key::Radius => r["radius"] = json!(value[0]),
            Key::Size => r["size"] = json!(value[0]),
        }
    }
}
fn read(r: &Value, key: &str, default: Triple) -> Triple {
    if r[key].is_array() {
        triple(&r[key])
    } else {
        default
    }
}
pub(super) fn handles(app: &Studio, rect: Rect) -> Vec<Handle> {
    let row = app.selected;
    let rule = app.channels.events.rule;
    let r = &app.doc["emitters"][row]["emission"]["events"]["rules"][rule];
    let mut points = Vec::new();
    if !r.is_object() || app.channels.events.hide || brushing(app) {
        return points;
    }
    let edit = &app.channels.events;
    let batch = app.active_batch().map(|(_, b)| b);
    let instance = batch.and_then(|b| {
        b.instances
            .get(edit.anchor.min(b.instances.len().saturating_sub(1)))
    });
    let local = instance.filter(|_| edit.local).map(|u| u.id);
    let mut push = |key, center, world, value| {
        points.push(Handle {
            target: Target::Event(Grip {
                row,
                rule,
                local: if matches!(key, Key::Turn | Key::Offset | Key::Scale | Key::Phase) {
                    local
                } else {
                    None
                },
                key,
                center,
            }),
            world,
            value,
        })
    };
    if r["on"] == "enter" {
        let center = read(r, "center", [0.; 3]);
        let radius = r["radius"].as_f64().unwrap_or(1.);
        push(Key::Center, center, v(center), center);
        let end = add(
            v(center),
            app.camera.plane(Vec2::new(radius.max(0.5) as f32, 0.)),
        );
        push(Key::Radius, center, end, [radius, 0., 0.]);
    }
    let Some(b) = batch else {
        return points;
    };
    let o = &b.anchors[app.channels.events.anchor.min(b.anchors.len() - 1)];
    let center = o.position;
    let k = app.camera.project(rect, v(center)).1.max(0.01);
    let shift = |x, y| add(v(center), app.camera.plane(Vec2::new(x, y) / k));
    if r["pattern"].is_object() {
        let m = &r["pattern"]["motion"];
        let c = local.map_or(&r["pattern"], |id| {
            instances::get(m, id).unwrap_or(&Value::Null)
        });
        let offset = read(c, "offset", [0.; 3]);
        let pivot = instance.map_or_else(
            || add(v(center), v(offset)),
            |u| v(u.pose(app.tick).position),
        );
        let size = c["scale"].as_f64().unwrap_or(1.);
        let k = app.camera.project(rect, pivot).1.max(0.01);
        let aux = |x, y| add(pivot, app.camera.plane(Vec2::new(x, y) / k));
        push(Key::Offset, center, pivot, offset);
        let base = pivot.map(f64::from);
        if instance.is_some() {
            let clock = if local.is_some() { c } else { m };
            push(
                Key::Phase,
                base,
                aux(62., 62.),
                [clock["phase"].as_f64().unwrap_or(0.), 0., 0.],
            );
        }
        push(
            Key::Scale,
            base,
            aux(80. + (size * 14.).min(65.) as f32, -16.),
            [size, 0., 0.],
        );
        push(
            Key::Turn,
            base,
            aux(-70., 48.),
            read(c, "rotation", [0.; 3]),
        );
    } else if r["style"] == "flash" {
        let s = r["size"].as_f64().unwrap_or(o.size);
        push(
            Key::Size,
            center,
            shift(32. + s as f32 * 40., 0.),
            [s, 0., 0.],
        );
    } else {
        let axis = unit(if r["align"] == true && norm(o.velocity) > 1e-8 {
            o.velocity
        } else {
            read(r, "axis", [0., 1., 0.])
        });
        let speed = r["speed"].as_f64().unwrap_or(0.24);
        let tip = std::array::from_fn(|i| center[i] + axis[i] * (0.65 + speed * 2.5));
        push(Key::Axis, center, v(tip), tip);
        if r["style"] != "ring" {
            let a = r["spread"].as_f64().unwrap_or(46.);
            push(
                Key::Spread,
                center,
                shift(34. + a as f32 * 0.48, -10.),
                [a, 0., 0.],
            );
        }
        let g = r["gravity"].as_f64().unwrap_or(0.04);
        push(
            Key::Gravity,
            center,
            shift(-24., 44. + (g as f32 * 110.).clamp(-22., 56.)),
            [g, 0., 0.],
        );
    }
    points
}

pub(super) fn pick(app: &mut Studio, ui: &egui::Ui, response: &egui::Response) -> bool {
    use crate::studio::streams::events::Asset;
    let drop = response.dnd_hover_payload::<Asset>().is_some();
    let double = response.double_clicked();
    let (pos, down, pressed, alt, ctrl, esc) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_down(),
            i.pointer.primary_pressed(),
            i.modifiers.alt,
            i.modifiers.command,
            i.key_pressed(egui::Key::Escape),
        )
    });
    if !drop && brushing(app) {
        let brush = &mut app.channels.events.brush;
        if esc {
            if brush.stroke.take().is_none() {
                brush.enabled = false;
            }
            return true;
        }
        if pressed && response.contains_pointer() {
            app.running = false;
            brush.stroke = Some(BTreeSet::new());
        }
        if let Some(mut ids) = brush.stroke.take() {
            if let Some(mouse) = pos.filter(|p| response.rect.contains(*p)) {
                let mut dist = 15.;
                let mut hit = None;
                for (i, at, _) in marks(app, response.rect) {
                    let d = mouse.distance(at);
                    if d < dist {
                        dist = d;
                        hit = Some(i);
                    }
                }
                ids.extend(hit);
            }
            if down {
                app.channels.events.brush.stroke = Some(ids);
            } else if !ids.is_empty() {
                let edit = &mut app.channels.events;
                let c = &mut app.doc["emitters"][app.selected]["emission"]["events"]["rules"]
                    [edit.rule]["pattern"];
                crate::studio::streams::events::looks::stroke(c, &mut edit.brush, ids);
                app.finish_edit();
            }
            return true;
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        return false;
    }
    app.channels.events.brush.stroke = None;
    if let Some((start, old)) = app.channels.events.marquee.take() {
        if esc {
            return true;
        }
        let end = pos.unwrap_or(old);
        if down {
            app.channels.events.marquee = Some((start, end));
            return true;
        }
        let box_rect = Rect::from_two_pos(start, end);
        if let Some((_, b)) = app.active_batch() {
            let found = b
                .instances
                .iter()
                .enumerate()
                .filter(|(_, u)| {
                    box_rect.contains(
                        app.camera
                            .project(response.rect, v(u.pose(app.tick).position))
                            .0,
                    )
                })
                .map(|(i, u)| (i, u.id))
                .collect::<Vec<_>>();
            if let Some(&(anchor, id)) = found.first() {
                let e = &mut app.channels.events;
                if !ctrl || e.selected.is_empty() {
                    e.focus(anchor, Some(id));
                }
                e.selected.extend(found.iter().map(|&(_, id)| id));
            }
        }
        return true;
    }
    if app.channels.events.hide
        || !response.contains_pointer()
        || !(double || drop || ((ctrl || alt) && pressed))
    {
        return false;
    }
    let Some(pos) = pos else { return false };
    let project = |p| app.camera.project(response.rect, v(p)).0.distance(pos);
    let choice = app.active_batch().and_then(|(_, b)| {
        b.anchors
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let u = b.instances.get(i);
                (
                    i,
                    u.map(|u| u.id),
                    project(u.map_or(o.position, |u| u.pose(app.tick).position)),
                )
            })
            .filter(|x| x.2 <= 16.)
            .min_by(|a, b| a.2.total_cmp(&b.2))
    });
    if let Some((i, id, _)) = choice {
        if drop {
            ui.painter().circle_stroke(pos, 14., (2., MINT));
            if let Some(asset) = response.dnd_release_payload::<Asset>() {
                app.drop_pattern((*asset).clone());
            }
        }
        let e = &mut app.channels.events;
        if double
            && app.doc["emitters"][app.selected]["emission"]["events"]["rules"][e.rule]["pattern"]
                .is_object()
        {
            e.enter = true;
        }
        if ctrl
            && let Some(id) = id
            && !e.selected.is_empty()
        {
            e.selected.insert(id);
            e.anchor = i;
            e.local = true;
        } else if !drop || !down {
            e.focus(i, id);
        }
        app.running = false;
        return true;
    }
    if drop
        && let Some(layer) = app.doc["emitters"][app.selected]["id"].as_str()
        && let Some((birth, slot, d)) = app.effect.pick_trace(layer, app.tick, project)
        && d < 12.
        && let Some(trace) = app.effect.particle_trace(layer, birth, slot)
    {
        ui.painter().circle_stroke(pos, 10., (2., MINT));
        let progress = f64::from(app.tick - birth) / f64::from(trace.life.saturating_sub(1).max(1));
        if let Some(asset) = response.dnd_release_payload::<Asset>() {
            app.drop_on_trace((*asset).clone(), slot, progress);
        }
        return true;
    }
    if alt
        && pressed
        && app
            .active_batch()
            .is_some_and(|(_, b)| !b.instances.is_empty())
    {
        app.channels.events.marquee = Some((pos, pos));
        app.running = false;
        return true;
    }
    false
}
fn brushing(app: &Studio) -> bool {
    let ed = &app.channels.events;
    ed.part==5 && ed.brush.enabled && app.doc["emitters"][app.selected]["emission"]["events"]["rules"][ed.rule]["pattern"]["look"].is_object()
}
fn marks(app: &Studio, rect: Rect) -> impl Iterator<Item = (usize, Pos2, bool)> + '_ {
    let id = app.doc["emitters"][app.selected]["id"].as_str().unwrap();
    let edit = &app.channels.events;
    let focus = app.active_batch().map(|v| v.0);
    let batches = app.effect.particle_events(id);
    app.effect
        .child_samples(id, app.tick)
        .iter()
        .filter_map(move |p| {
            let m = p.mark?;
            if batches[p.batch].rule != edit.rule
                || edit.solo != 0
                    && (Some(p.batch) != focus || edit.solo == 2 && p.origin != edit.anchor)
            {
                return None;
            }
            Some((
                m.layer,
                app.camera.project(rect, v(p.position)).0,
                p.protected,
            ))
        })
}
pub(super) fn paint(app: &Studio, p: &Painter, rect: Rect, handles: &Handles) {
    if brushing(app) {
        let brush = &app.channels.events.brush;
        for (id, pt, locked) in marks(app, rect) {
            let hit = brush.stroke.as_ref().is_some_and(|s| s.contains(&id));
            let color = if hit {
                Color32::WHITE
            } else if locked {
                Color32::GOLD
            } else {
                MINT
            };
            p.circle_stroke(
                pt,
                if hit || id == brush.layer { 9. } else { 5. },
                (1.7, color),
            );
        }
        return;
    }
    if app.channels.events.hide {
        return;
    }
    let project = |a: Triple| app.camera.project(rect, v(a)).0;
    for (h, &pos) in handles.points.iter().zip(&handles.screen) {
        let Target::Event(grip) = h.target else {
            continue;
        };
        let center = project(grip.center);
        if matches!(grip.key, Key::Radius) {
            for i in 0..3 {
                let mut last = None;
                for j in 0..=48 {
                    let (s, c) = (std::f64::consts::TAU * j as f64 / 48.).sin_cos();
                    let mut x = grip.center;
                    x[i] += h.value[0] * c;
                    x[(i + 1) % 3] += h.value[0] * s;
                    let at = project(x);
                    if let Some(old) = last {
                        p.line_segment([old, at], (1., MINT.gamma_multiply(0.55)));
                    }
                    last = Some(at);
                }
            }
        }
        p.line_segment([center, pos], (1.25, MINT));
    }
    let Some((batch, b)) = app.active_batch() else {
        return;
    };
    let anchor = app.channels.events.anchor.min(b.anchors.len() - 1);
    let id = app.doc["emitters"][app.selected]["id"].as_str().unwrap();
    let pattern =
        app.doc["emitters"][app.selected]["emission"]["events"]["rules"][b.rule]["pattern"]
            .is_object();
    let limit = if app.channels.events.solo == 2 { 0 } else { 64 };
    let edit = &app.channels.events;
    if let Some((a, b)) = edit.marquee {
        let area = Rect::from_two_pos(a, b);
        p.rect_filled(area, 0., MINT.gamma_multiply(0.09));
        p.rect_stroke(area, 0., (1., MINT), egui::StrokeKind::Inside);
    }
    if !b.instances.is_empty() {
        for (i, u) in b.instances.iter().enumerate() {
            let selected = i == anchor || edit.local && edit.selected.contains(&u.id);
            if i != anchor && (limit == 0 || !selected && i >= 256) {
                continue;
            }
            let pose = u.pose(app.tick);
            let at = project(pose.position);
            let color = if u.active(app.tick) {
                Color32::GOLD
            } else {
                Color32::GRAY
            };
            if selected || i < 16 {
                for pair in u.poses.windows(2) {
                    let c = if pair[1].attached {
                        MINT
                    } else {
                        Color32::GOLD
                    };
                    p.line_segment(
                        [project(pair[0].position), project(pair[1].position)],
                        (1.3, c.gamma_multiply(if selected { 0.85 } else { 0.24 })),
                    );
                }
            }
            p.circle_stroke(at, if selected { 8. } else { 4.5 }, (1.6, color));
            if i == anchor {
                for (dir, c) in [(pose.direction, MINT), (pose.side, Color32::LIGHT_RED)] {
                    let tip = project(std::array::from_fn(|k| pose.position[k] + dir[k] * 0.9));
                    if tip.distance(at) > 2. {
                        p.arrow(at, tip - at, (1.8, c));
                    }
                }
                p.text(
                    at + Vec2::new(0., 12.),
                    egui::Align2::CENTER_TOP,
                    format!("#{} · 源 {} t", u.id + 1, pose.source_tick),
                    egui::FontId::proportional(12.),
                    color,
                );
            }
        }
        return;
    }
    let mut last = std::collections::BTreeMap::new();
    let mut drawn = 0;
    for t in b.start..b.start + b.ticks {
        for sample in app
            .effect
            .child_samples(id, t)
            .iter()
            .filter(|s| s.batch == batch && (s.origin == anchor || s.origin < limit))
        {
            drawn += 1;
            if drawn > 8192 {
                break;
            }
            let at = project(sample.position);
            let old = last
                .insert((sample.origin, sample.ray), at)
                .unwrap_or_else(|| project(b.anchors[sample.origin].position));
            let color = if sample.origin == anchor {
                MINT
            } else {
                MINT.gamma_multiply(0.45)
            };
            if !pattern || t > b.start {
                p.line_segment([old, at], (1.25, color));
            }
            if t == app.tick {
                p.circle_filled(at, 2.65, color);
            }
        }
    }
    for (i, o) in b
        .anchors
        .iter()
        .enumerate()
        .filter(|(i, _)| *i == anchor || (limit > 0 && *i < 256))
    {
        let color = if b.count > 0 {
            Color32::GOLD
        } else {
            Color32::LIGHT_RED
        };
        let at = project(o.position);
        p.circle_stroke(at, if i == anchor { 8. } else { 4. }, (1.6, color));
        if i == anchor {
            p.text(
                at + Vec2::new(0., 12.),
                egui::Align2::CENTER_TOP,
                format!("{} t · #{}", b.tick, o.slot + 1),
                egui::FontId::proportional(12.),
                color,
            );
        }
    }
}
