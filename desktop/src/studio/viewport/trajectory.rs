use super::*;
use mcfx::effect::trajectory::{Form, Section, Settings};

#[derive(Clone, Copy)]
enum Part {
    Start,
    End,
    Curve,
    Length,
    Width(usize, Section),
    Tilt,
    Knot(usize),
}
#[derive(Clone, Copy)]
pub(super) struct Grip {
    layer: usize,
    map: LayerMap,
    part: Part,
}

impl Grip {
    pub(super) fn label(self) -> String {
        match self.part {
            Part::Knot(i) => format!("控制点 {}", i + 1),
            Part::Width(i, _) => ["起宽", "中宽", "末宽"][i].into(),
            Part::Start => "起角 · 半径".into(),
            Part::End => "终角 · 半径".into(),
            Part::Curve => "弓高".into(),
            Part::Length => "长度".into(),
            Part::Tilt => "倾角".into(),
        }
    }
    pub(super) fn write(self, doc: &mut Value, p: Triple, tick: u32) {
        let settings = &mut doc["emitters"][self.layer]["source"]["settings"];
        let Ok(mut s) = serde_json::from_value::<Settings>(settings.clone()) else {
            return;
        };
        let Some(q) = self.map.local(p) else { return };
        let Some([x, y, z]) = s.rotation().local(q) else {
            return;
        };
        match self.part {
            Part::Knot(i) => {
                let mut pose = s.controls_at(tick);
                pose[i] = [x, y, z];
                if s.keys.is_empty() {
                    s.points = pose;
                } else {
                    s.pose(tick, pose);
                }
            }
            Part::Start | Part::End => {
                let start = matches!(self.part, Part::Start);
                let old = if start { s.start } else { s.start + s.angle };
                let delta = (x.atan2(z).to_degrees() - old + 180.).rem_euclid(360.) - 180.;
                if start {
                    let end = s.start + s.angle;
                    s.angle = (s.angle - delta).clamp(1., 720.);
                    s.start = (end - s.angle).clamp(-1080., 1080.);
                } else {
                    s.angle = (s.angle + delta).clamp(1., 720.);
                }
                s.radius = x.hypot(z).clamp(0.01, 256.);
                s.rise = (y * if start { -2. } else { 2. }).clamp(-512., 512.);
            }
            Part::Curve => {
                let a = (s.start + s.angle * 0.5).to_radians();
                s.bulge = (x * a.sin() + z * a.cos() - s.radius).clamp(-256., 256.);
            }
            Part::Length => {
                s.length = (if s.form == Form::Wave { x * 2. } else { z }).clamp(0.01, 512.)
            }
            Part::Tilt => s.tilt = q[1].atan2(q[0]).to_degrees(),
            Part::Width(i, c) => {
                let h = (0..3)
                    .map(|j| (q[j] - c.center[j]) * c.side[j])
                    .sum::<f64>();
                s.width[i] = ((h - PAD) * 2.).clamp(0., 64.);
            }
        }
        *settings = json!(s);
    }
}
// Keep zero-width endpoints editable at normal zoom.
const PAD: f64 = 0.36;
fn config(app: &Studio) -> Option<Settings> {
    let layer = &app.doc["emitters"][app.selected];
    if layer["source"]["kind"] != "trajectory" || app.path_view == 2 {
        return None;
    }
    serde_json::from_value(layer["source"]["settings"].clone()).ok()
}
pub(super) fn handles(app: &Studio, map: LayerMap) -> Vec<Handle> {
    let Some(s) = config(app) else { return vec![] };
    let mut line = s.sections(app.tick);
    if s.reverse {
        line.reverse();
    }
    let end = line.len() - 1;
    let mut out = vec![];
    let mut push = |part, p| {
        let value = map.point(p);
        out.push(Handle {
            target: Target::Stroke(Grip {
                layer: app.selected,
                map,
                part,
            }),
            value,
            world: v(value),
        });
    };
    let r = s.rotation();
    if s.form.controls() {
        for (i, k) in s.controls_at(app.tick).into_iter().enumerate() {
            push(Part::Knot(i), r.point(k));
        }
    } else if s.form == Form::Arc {
        push(Part::Start, line[0].center);
        push(Part::End, line[end].center);
        let a = (s.start + s.angle * 0.5).to_radians();
        let rad = s.radius + s.bulge;
        push(Part::Curve, r.point([a.sin() * rad, 0., a.cos() * rad]));
    } else {
        push(Part::Length, line[end].center);
    }
    if app.path_view == 1 {
        for (i, k) in [0, end / 2, end].into_iter().enumerate() {
            let c = line[k];
            push(
                Part::Width(i, c),
                std::array::from_fn(|j| c.center[j] + (s.width[i] * 0.5 + PAD) * c.side[j]),
            );
        }
    }
    push(Part::Tilt, r.point([1.4, 0., 0.]));
    out
}
fn active(app: &Studio) -> Option<(Settings, LayerMap)> {
    if app.motion_tab
        || app.editor.observe
        || app.editor.tool != LayerTool::Shape
        || !app.node().is_layer()
    {
        return None;
    }
    let s = config(app)?;
    let id = app.doc["emitters"][app.selected]["id"].as_str()?;
    Some((s, app.effect.layer_map(id, app.tick)?))
}
pub(super) fn guides(app: &Studio, painter: &Painter, rect: Rect) {
    let Some((s, map)) = active(app) else { return };
    let project = |p| app.camera.project(rect, v(map.point(p))).0;
    let line = s.sections(app.tick);
    let draw = |side: f64, width, color| {
        painter.add(egui::Shape::line(
            line.iter().map(|&c| project(c.at(side))).collect(),
            (width, color),
        ));
    };
    if app.path_view == 1 {
        for side in [-1., 1.] {
            draw(side, 1., MINT.gamma_multiply(0.72));
        }
        for h in handles(app, map) {
            if let Target::Stroke(Grip {
                part: Part::Width(_, c),
                ..
            }) = h.target
            {
                painter.line_segment(
                    [project(c.at(-1.)), app.camera.project(rect, h.world).0],
                    (1., DIM),
                );
            }
        }
    }
    draw(0., 1.5, GOLD);
    painter.line_segment(
        [project([0.; 3]), project(s.rotation().point([1.4, 0., 0.]))],
        (1., DIM),
    );
}
pub(super) fn insert(app: &mut Studio, rect: Rect, pos: Pos2) {
    let Some((mut s, map)) = active(app) else {
        return;
    };
    if !s.form.controls() || s.points.len() >= 32 {
        return;
    }
    let nearest = s
        .sections(app.tick)
        .into_iter()
        .map(|c| {
            let d = app
                .camera
                .project(rect, v(map.point(c.center)))
                .0
                .distance(pos);
            (d, c.u)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((d, u)) = nearest else { return };
    if d > 13. {
        return;
    }
    let i = ((u * (s.points.len() - 1) as f64) as usize).min(s.points.len() - 2);
    s.insert(i);
    app.doc["emitters"][app.selected]["source"]["settings"] = json!(s);
    if let Ok(Some(before)) = app.validate_edit() {
        app.point = i + 1;
        app.remember(before);
        app.running = false;
        app.message = "已在选中段中点插入控制点，同步所有造型帧".into();
    }
}
