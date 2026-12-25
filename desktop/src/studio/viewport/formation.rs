//! Scalar grips live on the editing plane. The origin and knots have XYZ axes.
use super::*;
use mcfx::effect::formation::{Formation, Shape};
use mcfx::effect::formation::{RelayPoint, RelayStatus};
#[derive(Clone, Copy)]
enum Key {
    Center,
    Radius,
    Tilt,
    Span(bool),
    Time(bool),
    Frame(i32, i32),
    Stay(i32),
    Knot(usize),
    Flight(Option<usize>, bool, f64, f64),
}
#[derive(Clone, Copy)]
pub(super) struct Grip {
    row: usize,
    op: usize,
    key: Key,
    center: Triple,
    frame: Option<usize>,
}
impl Grip {
    pub(super) fn axes(self) -> bool {
        matches!(self.key, Key::Center | Key::Knot(_) | Key::Flight(..))
    }
    pub(super) fn label(self) -> String {
        match self.key {
            Key::Flight(Some(i), ..) => return format!("局部 {}", i + 1),
            Key::Flight(None, true, ..) => "弯曲",
            Key::Flight(None, false, ..) => "离场",
            Key::Center => "中心",
            Key::Radius => "半径",
            Key::Tilt => "倾角",
            Key::Span(_) => "开口",
            Key::Frame(..) => "造型时刻",
            Key::Stay(_) => "驻留长度",
            Key::Time(true) => "提前",
            Key::Time(false) => "展开",
            Key::Knot(i) => return format!("点 {}", i + 1),
        }
        .into()
    }
    pub(super) fn update(self, d: &Drag, screen: Vec2, snap: bool) -> Option<Triple> {
        let mut x = d.handle.value[0];
        let mut step = 1.;
        let center = d.camera.project(d.rect, v(self.center)).0;
        let r = d.camera.project(d.rect, d.handle.world).0 - center;
        match self.key {
            Key::Stay(max) => x = (x + f64::from(screen.x) / 4.).round().clamp(1., max as f64),
            Key::Frame(lo, hi) => {
                x = (x + f64::from(screen.x) / 3.)
                    .round()
                    .clamp(lo as f64, hi as f64)
            }
            Key::Time(_) => x = (x - f64::from(screen.x) / 2.).round().clamp(1., 80.),
            Key::Tilt => x = (x - f64::from(screen.y)).clamp(-360., 360.),
            Key::Span(reverse) => {
                let turn = if reverse { -1. } else { 1. };
                x = (x + turn * f64::from(screen.x - screen.y)).clamp(1., 360.);
            }
            Key::Radius => {
                x = (x + f64::from(screen.dot(r) / r.length_sq().max(1.)) * x.max(0.42))
                    .clamp(0., 1000.);
                step = 1. / 16.;
            }
            _ => return None,
        }
        if snap {
            x = (x / step).round() * step
        }
        Some([(x * 10000.).round() / 10000., 0., 0.])
    }
    pub(super) fn write(self, doc: &mut Value, val: Triple) {
        let b = &mut doc["emitters"][self.row]["emission"]["behaviors"][self.op];
        let f = if let Some(i) = self.frame {
            let Some(k) = b["formation"]["track"]["keys"].get_mut(i) else {
                return;
            };
            match self.key {
                Key::Flight(local, bend, gain, delay) => {
                    let adjust: Triple = std::array::from_fn(|a| {
                        ((val[a] - self.center[a]) / gain).clamp(-100., 100.)
                    });
                    let x = &mut k["stay"]["exit"];
                    if let Some(index) = local {
                        if !x["marks"].is_array() {
                            x["marks"] = json!([]);
                        }
                        let marks = x["marks"].as_array_mut().unwrap();
                        let point = json!({"index":index,"delta":adjust,"delay":delay});
                        if let Some(mark) = marks.iter_mut().find(|p| p["index"] == index) {
                            *mark = point;
                        } else {
                            marks.push(point);
                        }
                    } else {
                        x[if bend { "bend" } else { "drift" }] = json!(adjust);
                    }
                    return;
                }
                Key::Center => {
                    k["offset"] = json!(val);
                    return;
                }
                Key::Stay(_) => {
                    let span = val[0] as i32;
                    k["stay"]["ticks"] = json!(span);
                    if k["stay"]["fade"].as_i64().unwrap_or(0) > span as i64 {
                        k["stay"]["fade"] = json!(span);
                    }
                    return;
                }
                Key::Frame(..) => {
                    k["at"] = json!(val[0] as i32);
                    return;
                }
                _ => &mut k["pose"],
            }
        } else {
            &mut b["formation"]
        };
        match self.key {
            Key::Frame(..) | Key::Stay(_) | Key::Flight(..) => {}
            Key::Center => b["target"] = json!(val),
            Key::Radius => f["radius"] = json!(val[0]),
            Key::Tilt => f["tilt"] = json!(val[0]),
            Key::Span(_) => f["span"] = json!(val[0]),
            Key::Time(direct) => {
                f[if direct { "approach" } else { "expand" }] = json!(val[0] as u32)
            }
            Key::Knot(i) => {
                if let Ok(shape) = serde_json::from_value::<Formation>(f.clone()) {
                    if shape.radius <= 1e-8 {
                        return;
                    }
                    let rot = LayerMap::rotation([shape.tilt, shape.yaw, shape.roll]);
                    let Some(p) = rot.local_vector(std::array::from_fn(|i| {
                        (val[i] - self.center[i]) / shape.radius
                    })) else {
                        return;
                    };
                    let pt = LayerMap::rotation([0., 0., -shape.phase]).vector(p);
                    f["points"][i] = json!(pt);
                }
            }
        }
    }
}
pub(super) fn handles(app: &Studio, rect: Rect) -> Vec<Handle> {
    let mut out = vec![];
    let row = app.selected;
    let op = app.channels.behavior;
    let b = &app.doc["emitters"][row]["emission"]["behaviors"][op];
    let Ok(f) = serde_json::from_value::<Formation>(b["formation"].clone()) else {
        return out;
    };
    if app.editor.observe || b["enabled"] == false {
        return out;
    }
    let dst = triple(&b["target"]);
    let anchor = if b["shared"] == true {
        [0.; 3]
    } else {
        let Some(tr) = app.motion_trace() else {
            return out;
        };
        let Some(a) = tr.windows.get(op).and_then(|w| tr.path.get(w.0 as usize)) else {
            return out;
        };
        *a
    };
    let frame = app.sequence_index();
    let key = frame.and_then(|i| f.track.as_ref()?.keys.get(i));
    if let Some(i) = frame
        && app.channels.formation.sequence.hold.departure
    {
        let x = &b["formation"]["track"]["keys"][i]["stay"]["exit"];
        if x.is_object() {
            return flight_grips(app, rect, i, x);
        }
    }
    let f = key.map_or(&f, |k| &k.pose);
    let offset = key.map_or([0.; 3], |k| k.offset);
    let center = std::array::from_fn(|i| dst[i] + anchor[i] + offset[i]);
    let base = v(center);
    let mut push = |key, value, world| {
        out.push(Handle {
            target: Target::Formation(Grip {
                row,
                op,
                key,
                center,
                frame,
            }),
            value,
            world,
        })
    };
    push(Key::Center, if key.is_some() { offset } else { dst }, base);
    let px = app.camera.project(rect, base).1.max(1.);
    let in_plane = |x: f32, y: f32| add(base, app.camera.plane(egui::vec2(x, y) / px));
    if f.shape != Shape::Point {
        let axis = f.orient([1., 0., 0.]);
        let q = if f.shape == Shape::Path {
            in_plane(72., -40.)
        } else {
            add(base, scale(v(axis), f.radius.max(0.42) as f32))
        };
        let screen = |p| app.camera.project(rect, p).0;
        let origin = screen(base);
        // On an edge-on or very small footprint the axes can project onto
        // the centre. Move only the scalar controls, never the actual slots.
        let q = if screen(q).distance(origin) < 36. {
            in_plane(57., -32.)
        } else {
            q
        };
        push(Key::Radius, [f.radius, 0., 0.], q);
        let tilt = f.orient([0., -1., 0.]);
        let mut tilt_grip = add(base, scale(v(tilt), (f.radius.max(0.6) + 0.3) as f32));
        if screen(tilt_grip).distance(origin) < 36. || screen(tilt_grip).distance(screen(q)) < 32. {
            tilt_grip = in_plane(if screen(q).x > origin.x { -44. } else { 44. }, -53.);
        }
        push(Key::Tilt, [f.tilt, 0., 0.], tilt_grip);
        if f.shape == Shape::Arc {
            for right in [false, true] {
                push(
                    Key::Span(right == f.reverse),
                    [f.span, 0., 0.],
                    add(base, v(f.outline(if right { 1. } else { 0. }))),
                )
            }
        } else if f.shape == Shape::Path {
            for (i, &p) in f.points.iter().enumerate() {
                let dir = f.orient(LayerMap::rotation([0., 0., f.phase]).vector(p));
                let w = std::array::from_fn(|k| center[k] + dir[k] * f.radius);
                push(Key::Knot(i), w, v(w))
            }
        }
    }
    if let (Some(i), Some(k)) = (frame, key) {
        let tr = &b["formation"]["track"];
        let lo = if i == 0 {
            &tr["start"]
        } else {
            &tr["keys"][i - 1]["at"]
        };
        let hi = &tr["keys"][i + 1]["at"];
        let prior = if i > 0 {
            let h = &tr["keys"][i - 1]["stay"];
            if h.is_object() {
                h["ticks"].as_i64().unwrap_or(6) as i32
            } else {
                0
            }
        } else {
            0
        };
        let span = k.end() - k.at;
        let bound = hi.as_i64().unwrap_or(81) as i32 - 1;
        push(
            Key::Frame(lo.as_i64().unwrap_or(-80) as i32 + 1 + prior, bound - span),
            [k.at as f64, 0., 0.],
            in_plane((k.at as f32 * 3.).clamp(-85., 85.) - 51., 69.),
        );
        if span > 0 {
            push(
                Key::Stay((bound - k.at).min(80)),
                [span as f64, 0., 0.],
                in_plane(49. + (span as f32 * 4.).min(80.), 69.),
            );
        }
        return out;
    }
    let ticks = if f.direct { f.approach } else { f.expand };
    push(
        Key::Time(f.direct),
        [ticks as f64, 0., 0.],
        in_plane(-2. * ticks as f32 - 40., 58.),
    );
    out
}

pub(super) fn paint(app: &Studio, p: &Painter, rect: Rect, h: &Handles) {
    if let Some(i)=app.sequence_index() && app.channels.formation.sequence.hold.departure &&
        app.doc["emitters"][app.selected]["emission"]["behaviors"][app.channels.behavior]["formation"]["track"]["keys"][i]["stay"]["exit"].is_object(){
        if app.channels.formation.sequence.hold.paths{paint_flight(app,p,rect,i);}
        return;
    }
    let Some(center) = h.points.first() else {
        return;
    };
    let point = |w| app.camera.project(rect, v(w)).0;
    let row = &app.doc["emitters"][app.selected];
    let id = row["id"].as_str().unwrap();
    let b = &row["emission"]["behaviors"][app.channels.behavior];
    let Ok(f) = serde_json::from_value::<Formation>(b["formation"].clone()) else {
        return;
    };
    let opts = &app.channels.formation;
    let key = app.sequence_index();
    let mut at = app.tick;
    let mut pose = &f;
    if let Some(i) = key
        && let Some(track) = &f.track
        && let Some(k) = track.keys.get(i)
    {
        let due = app.sequence_beat().unwrap_or(app.tick);
        let last = app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        at = due.saturating_add_signed(k.at).min(last);
        pose = &k.pose;
        if opts.sequence.ghosts {
            let origin = center.world.map(f64::from);
            for (j, color) in [(i.checked_sub(1), Color32::LIGHT_BLUE), (Some(i + 1), GOLD)] {
                let Some(neighbor) = j.and_then(|n| track.keys.get(n)) else {
                    continue;
                };
                let center = std::array::from_fn(|a| origin[a] - k.offset[a] + neighbor.offset[a]);
                let tick = due.saturating_add_signed(neighbor.at).min(last);
                for q in app
                    .effect
                    .pose_outline(&neighbor.pose, tick, center)
                    .into_iter()
                    .step_by(2)
                {
                    p.circle_filled(point(q), 1.3, color.gamma_multiply(0.42));
                }
            }
        }
        if (opts.links || opts.sequence.ghosts)
            && let Some(s) = app.sequence_stage(i)
        {
            let manual = k.mapping == mcfx::effect::formation::Mapping::Manual;
            for link in &s.links {
                let a = point(link.from);
                let b = point(link.to);
                let pinned = manual && k.pins.contains(&[link.source, link.dest]);
                let color = if !link.alive {
                    Color32::LIGHT_RED
                } else if pinned {
                    GOLD
                } else {
                    MINT
                };
                if opts.links {
                    p.line_segment(
                        [a, b],
                        (
                            if pinned { 2. } else { 1. },
                            color.gamma_multiply(if pinned { 0.96 } else { 0.46 }),
                        ),
                    );
                }
                p.circle_stroke(a, 2.6, (1., Color32::LIGHT_BLUE));
                p.circle_filled(b, 2.4, color);
                if manual && opts.links {
                    for (q, n, c) in [(a, link.source, Color32::LIGHT_BLUE), (b, link.dest, color)]
                    {
                        p.text(
                            q + egui::vec2(4., -3.),
                            egui::Align2::LEFT_BOTTOM,
                            (n + 1).to_string(),
                            egui::FontId::proportional(12.),
                            c,
                        );
                    }
                }
            }
        }
    }
    let f = pose;
    if !opts.sequence.hold.open || key.is_none() || app.effect.stay_points(id, app.tick).is_empty()
    {
        let mut outline = app
            .effect
            .pose_outline(f, at, center.world.map(f64::from))
            .into_iter()
            .map(point)
            .collect::<Vec<_>>();
        if matches!(f.shape, Shape::Layer | Shape::Sphere) {
            for q in outline {
                p.circle_filled(q, 1.6, MINT.gamma_multiply(0.7));
            }
        } else if outline.len() > 1 && f.shape != Shape::Point {
            if matches!(f.shape, Shape::Ring | Shape::Petal) {
                outline.push(outline[0]);
            }
            p.add(egui::Shape::line(outline, (1.6, MINT.gamma_multiply(0.83))));
        }
    }
    let d = app
        .effect
        .formation_density((!opts.joint).then_some(id), app.tick, opts.spacing);
    let mut pixels = std::collections::HashSet::new();
    let mut stacked = 0;
    for m in &d.points {
        let q = point(m.at);
        if !rect.contains(q) {
            continue;
        }
        if !pixels.insert(((q.x / 5.).floor() as i32, (q.y / 5.).floor() as i32)) {
            stacked += 1
        }
        if key.is_none() && opts.links && q.distance(point(m.destination)) > 3. {
            p.line_segment(
                [q, point(m.destination)],
                (1., Color32::from_rgba_unmultiplied(126, 175, 247, 88)),
            );
        }
        if opts.heat {
            let color = if m.nearest <= 0.001 {
                Color32::LIGHT_RED
            } else if m.nearest < opts.spacing {
                GOLD
            } else {
                MINT
            };
            p.circle_stroke(q, 4., (1., color));
        }
    }
    if let Some((key, birth, ordinal)) = &app.channels.pinned
        && key == id
        && let Some(trace) = app.effect.particle_trace(id, *birth, *ordinal)
        && let Some(at) = app
            .tick
            .checked_sub(*birth)
            .and_then(|age| trace.path.get(age as usize))
    {
        let q = point(*at);
        p.circle_stroke(q, 9., (2., Color32::WHITE));
        let tag = format!("第 {} 刻出生 · #{}", birth, ordinal + 1);
        p.text(
            q + egui::vec2(12., -12.),
            egui::Align2::LEFT_BOTTOM,
            tag,
            egui::FontId::proportional(13.),
            Color32::WHITE,
        );
    }
    let summary = if rect.width() < 520. {
        if opts.heat {
            format!("视角重叠 {stacked} 点")
        } else {
            format!("本刻编队 {} 点", d.total)
        }
    } else if opts.heat {
        format!("红 重合   黄 过近   青 分开   ·   当前视角同格重叠 {stacked} 点（5 px）")
    } else {
        format!("本刻编队 {} 点   ·   转动视角检查轮廓", d.total)
    };
    p.text(
        rect.left_top() + egui::vec2(17., 39.),
        egui::Align2::LEFT_TOP,
        summary,
        egui::FontId::proportional(13.),
        MINT,
    );
    for (i, (q, g)) in h.screen.iter().zip(&h.points).enumerate().skip(1) {
        let Target::Formation(grip) = g.target else {
            continue;
        };
        if matches!(
            grip.key,
            Key::Frame(..) | Key::Stay(_) | Key::Time(_) | Key::Radius | Key::Tilt
        ) {
            p.line_segment([h.screen[0], *q], (1., Color32::from_rgb(95, 128, 163)));
        }
        if h.points.len() > 4 && i != h.active && !matches!(grip.key, Key::Knot(_)) {
            p.text(
                *q + egui::vec2(9., 3.),
                egui::Align2::LEFT_TOP,
                grip.label(),
                egui::FontId::proportional(13.),
                MINT,
            );
        }
    }
}

// Work in the actual sampled path. At an intermediate key the end position
// is constrained, so use a point en route where the control has leverage.
fn flight_grips(app: &Studio, rect: Rect, i: usize, x: &Value) -> Vec<Handle> {
    let mut result = Vec::new();
    let row = app.selected;
    let op = app.channels.behavior;
    let id = app.doc["emitters"][row]["id"].as_str().unwrap();
    let Some(due) = app.sequence_beat() else {
        return result;
    };
    let Some(r) = app.effect.departure_report(id, due, i) else {
        return result;
    };
    let local = app.channels.formation.sequence.hold.part == 3;
    let mut best = std::collections::BTreeMap::<(usize, usize), &RelayPoint>::new();
    for (t, ..) in r.coverage {
        for p in app.effect.stay_points(id, t) {
            if p.key != i
                || p.due != due
                || (!p.protected && p.status != RelayStatus::Live)
                || !rect
                    .shrink(8.)
                    .contains(app.camera.project(rect, v(p.position)).0)
            {
                continue;
            }
            for axis in 0..if local { 1 } else { 2 } {
                if p.control[axis] < 0.01 {
                    continue;
                }
                let sample = best.entry((axis, p.index)).or_insert(p);
                if sample.control[axis] < p.control[axis] {
                    *sample = p;
                }
            }
        }
    }
    let mut choices: Vec<_> = best.into_iter().collect();
    choices.sort_by(|((a, _), s), ((b, _), t)| {
        a.cmp(b)
            .then_with(|| t.control[*b].total_cmp(&s.control[*a]))
    });
    let mut used = Vec::new();
    let mut inserted = [false; 2];
    for ((axis, index), p) in choices {
        if !local && inserted[axis] {
            continue;
        }
        let world = v(p.position);
        let screen = app.camera.project(rect, world).0;
        if used
            .iter()
            .any(|q| screen.distance(*q) < if local { 6. } else { 28. })
        {
            continue;
        }
        let bend = axis == 1;
        let prev = if local {
            x["marks"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|m| m["index"] == index)
                .map(|m| &m["delta"])
        } else {
            Some(&x[if bend { "bend" } else { "drift" }])
        };
        let original: Triple = prev
            .and_then(|p| serde_json::from_value(p.clone()).ok())
            .unwrap_or_default();
        let gain = p.control[axis];
        let center = std::array::from_fn(|a| p.position[a] - original[a] * gain);
        let key = Key::Flight(local.then_some(index), bend, gain, p.control[2]);
        result.push(Handle {
            target: Target::Formation(Grip {
                row,
                op,
                key,
                center,
                frame: Some(i),
            }),
            world,
            value: p.position,
        });
        used.push(screen);
        inserted[axis] = true;
        if result.len() >= 128 || (!local && inserted == [true, true]) {
            break;
        }
    }
    result
}
fn paint_flight(app: &Studio, p: &Painter, rect: Rect, i: usize) {
    let Some(due) = app.sequence_beat() else {
        return;
    };
    let id = app.doc["emitters"][app.selected]["id"].as_str().unwrap();
    let Some(r) = app.effect.departure_report(id, due, i) else {
        return;
    };
    let mut paths = std::collections::BTreeMap::new();
    for t in (r.start - 1).max(0)..=r.end {
        for q in app.effect.stay_points(id, t as u32) {
            if q.due != due || q.status == RelayStatus::Expired {
                continue;
            }
            let key = (q.birth, q.ordinal);
            if (q.key != i || paths.len() >= 128) && !paths.contains_key(&key) {
                continue;
            }
            let point = app.camera.project(rect, v(q.position)).0;
            let gap = q.status == RelayStatus::Missing;
            if let Some((time, prev, missing)) = paths.insert(key, (t, point, gap))
                && t == time + 1
            {
                let color = if gap || missing {
                    Color32::LIGHT_RED
                } else if t <= app.tick as i32 {
                    GOLD
                } else {
                    MINT
                };
                p.line_segment([prev, point], (1.2, color.gamma_multiply(0.66)));
            }
            if t == r.end {
                p.circle_filled(point, 2.2, if gap { Color32::LIGHT_RED } else { MINT });
            }
        }
    }
}
