//! Behaviour targets use instance coordinates. Relative guides translate
//! with the chosen particle at the start of the action, not with the camera.
use super::*;
use mcfx::effect::ParticleTrace;
#[derive(Clone, Copy)]
enum Key {
    Control,
    Via(usize),
    Target(&'static str),
}
#[derive(Clone, Copy)]
pub(super) struct Grip {
    row: usize,
    op: usize,
    key: Key,
}
impl Grip {
    pub(super) fn label(self) -> String {
        match self.key {
            Key::Control => "控制点 1".into(),
            Key::Via(i) => format!("控制点 {}", i + 2),
            Key::Target(name) => name.into(),
        }
    }
    pub(super) fn write(self, doc: &mut Value, value: Triple) {
        let b = &mut doc["emitters"][self.row]["emission"]["behaviors"][self.op];
        match self.key {
            Key::Control => b["control"] = json!(value),
            Key::Via(i) => b["via"][i] = json!(value),
            Key::Target(_) => b["target"] = json!(value),
        }
    }
}
fn selected(app: &Studio) -> &Value {
    &app.doc["emitters"][app.selected]["emission"]["behaviors"][app.channels.behavior]
}
fn start(t: &ParticleTrace, i: usize) -> Option<Triple> {
    t.path.get(t.windows.get(i)?.0 as usize).copied()
}
fn shifted(b: &Value, p: Triple) -> Triple {
    if b["kind"] == "guide" && b["shared"] != true {
        p
    } else {
        [0.; 3]
    }
}
pub(super) fn handles(app: &Studio) -> Vec<Handle> {
    let mut out = vec![];
    let b = selected(app);
    let title = match b["kind"].as_str() {
        Some("guide") => "终点",
        Some("attract") => "吸引点",
        Some("orbit") => "环绕中心",
        _ => return out,
    };
    if app.editor.observe || app.tempo_open() {
        return out;
    }
    let op = app.channels.behavior;
    let anchor = app.motion_trace().and_then(|tr| start(&tr, op));
    if b["kind"] == "guide" && b["shared"] != true && anchor.is_none() {
        return out;
    }
    let base = shifted(b, anchor.unwrap_or_default());
    let mut push = |key, val: &Value| {
        let value = triple(val);
        out.push(Handle {
            target: Target::Guide(Grip {
                row: app.selected,
                op,
                key,
            }),
            value,
            world: add(v(value), v(base)),
        });
    };
    if b["kind"] == "guide" {
        push(Key::Control, &b["control"]);
        if let Some(knots) = b["via"].as_array() {
            for (j, k) in knots.iter().enumerate() {
                push(Key::Via(j), k)
            }
        }
    }
    push(Key::Target(title), &b["target"]);
    out
}
fn guide(app: &Studio, tr: &ParticleTrace) -> Vec<Triple> {
    let Some(p) = start(tr, app.channels.behavior) else {
        return vec![];
    };
    let id = app.doc["emitters"][app.selected]["id"].as_str().unwrap();
    app.effect.guide_points(id, app.channels.behavior, p)
}
pub(super) fn insert(app: &mut Studio, rect: Rect, p: Pos2) {
    let b = selected(app);
    if b["kind"] != "guide" || app.editor.observe || app.tempo_open() {
        return;
    }
    let Some(t) = app.motion_trace() else { return };
    let op = app.channels.behavior;
    let Some(anchor) = start(&t, op) else { return };
    let path = guide(app, &t);
    let distance = |q: Triple| app.camera.project(rect, v(q)).0.distance(p);
    let Some((j, &pt)) = path
        .iter()
        .enumerate()
        .min_by(|a, b| distance(*a.1).total_cmp(&distance(*b.1)))
    else {
        return;
    };
    if distance(pt) > 14. {
        return;
    }
    let offset = shifted(b, anchor);
    let q: Triple = std::array::from_fn(|i| pt[i] - offset[i]);
    let b = &mut app.doc["emitters"][app.selected]["emission"]["behaviors"][op];
    if !b["via"].is_array() {
        b["via"] = json!([])
    }
    let a = b["via"].as_array_mut().unwrap();
    if a.len() >= 16 {
        app.message = "路径已达到 16 个中间控制点".into();
        return;
    }
    let pos = (j * (a.len() + 1) / path.len()).min(a.len());
    a.insert(pos, json!(q));
    app.channels.grip = pos + 1;
    app.running = false;
    app.finish_edit();
}
pub(super) fn paint(app: &Studio, ink: &Painter, rect: Rect, h: &Handles) {
    if app.editor.observe {
        return;
    }
    let Some(tr) = app.motion_trace() else { return };
    let xy = |p: Triple| app.camera.project(rect, v(p)).0;
    let b = selected(app);
    let age = app
        .tick
        .saturating_sub(tr.released)
        .min(tr.path.len() as u32 - 1) as usize;
    if app.tempo_open() {
        app.paint_tempo(ink, rect);
    } else if b["kind"] == "guide" {
        let curve = guide(app, &tr).into_iter().map(xy).collect::<Vec<_>>();
        if curve.len() > 1 {
            ink.add(egui::Shape::line(
                curve,
                (3.7, Color32::from_rgba_unmultiplied(112, 143, 245, 115)),
            ));
            let mut polygon = vec![xy(start(&tr, app.channels.behavior).unwrap())];
            polygon.extend(&h.screen);
            ink.add(egui::Shape::line(
                polygon,
                (0.9, Color32::from_rgb(83, 117, 161)),
            ));
        }
    }
    let path = tr.path.iter().copied().map(xy).collect::<Vec<_>>();
    if age > 0 {
        ink.add(egui::Shape::line(path[..=age].to_vec(), (2., GOLD)));
    }
    if age + 1 < path.len() {
        ink.add(egui::Shape::line(path[age..].to_vec(), (2., MINT)));
    }
    if tr.birth < tr.released {
        ink.line_segment([xy(tr.origin), path[0]], (1.6, DIM));
    }
    ink.circle_stroke(path[0], 5., (1.5, GOLD));
    ink.circle_stroke(*path.last().unwrap(), 6., (1.5, MINT));
    let at = path[age];
    ink.circle_filled(at, 4., Color32::WHITE);
    ink.circle_stroke(at, 8., (1.5, GOLD));
    if let Some(next) = path.get(age + 1)
        && next.distance(at) > 0.1
    {
        ink.arrow(at, (*next - at).normalized() * 26., (1.6, GOLD));
    }
    let force = tr.forces[age];
    let dest = xy(std::array::from_fn(|i| tr.path[age][i] + force[i] * 10.));
    if dest.distance(at) > 0.01 {
        ink.arrow(
            at,
            (dest - at).normalized() * 32.,
            (1.7, Color32::LIGHT_RED),
        );
    }
    let tag = format!(
        "脱离 {} t   ·   年龄 {}/{}   ·   #{}",
        tr.released,
        age,
        tr.life - 1,
        tr.ordinal + 1
    );
    ink.text(
        rect.left_top() + egui::vec2(17., 38.),
        egui::Align2::LEFT_TOP,
        tag,
        egui::FontId::proportional(14.),
        MINT,
    );
}
