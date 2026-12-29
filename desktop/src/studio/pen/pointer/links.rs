use super::super::links::{copy, effective};
use super::*;
use mcfx::effect::stroke::Flex;

pub(super) fn start(
    s: &Stroke,
    t: u32,
    mods: egui::Modifiers,
    line: Vec<Pos2>,
    mouse: Pos2,
) -> Option<Action> {
    if s.rig.is_some() {
        return None;
    }
    let root = *line.first()?;
    if mouse.distance(root) <= 12. || (mods.alt && nearest(&line, mouse)?.2 <= 12.) {
        return Some(Action::Socket {
            copy: mods.alt,
            cursor: mouse,
        });
    }
    if !s.closed
        && s.flex.as_ref().is_none_or(|f| f.weight > 0.)
        && mouse.distance(*line.last()?) <= 14.
    {
        Some(Action::Bend {
            depth: mods.shift,
            initial: s.flex.as_ref().map_or([0.; 3], |f| f.value(t as f64)),
        })
    } else {
        None
    }
}
pub(super) fn project_arc(app: &Studio, rect: Rect, id: &str, t: u32) -> Vec<Pos2> {
    let Some(pts) = app.effect.stroke_line(id, t, 97) else {
        return vec![];
    };
    let Some(map) = app.effect.layer_map(id, t) else {
        return vec![];
    };
    pts.into_iter()
        .map(|p| project(app.camera, rect, map, p))
        .collect()
}
fn snap(app: &Studio, rect: Rect, pos: Pos2) -> Option<(String, f64, Pos2)> {
    let mut best = None;
    let mut min = 18.;
    for (j, row) in app.doc["emitters"].as_array()?.iter().enumerate() {
        if j == app.selected || row["source"]["kind"] != KIND || !Node::Layer(j).visible(&app.doc) {
            continue;
        }
        let id = row["id"].as_str()?;
        let line = project_arc(app, rect, id, app.tick);
        if let Some((k, u, d)) = nearest(&line, pos)
            && d < min
        {
            min = d;
            best = Some((
                id.to_owned(),
                (k as f64 + f64::from(u)) / 96.,
                line[k].lerp(line[k + 1], u),
            ));
        }
    }
    best
}
pub(super) fn drop_on(app: &mut Studio, rect: Rect, pos: Pos2, mut s: Stroke, duplicate: bool) {
    let Some((parent, arc, _)) = snap(app, rect, pos) else {
        app.message = "请把金色根点拖到另一条可见笔触上".into();
        return;
    };
    let i = app.selected;
    let mut b = s.bind.take().unwrap_or_default();
    b.parent = parent;
    b.arc = arc;
    b.offset = [0.; 3];
    let j = if duplicate {
        let Some(j) = copy(app, i, b) else { return };
        j
    } else {
        app.doc["emitters"][i]["source"]["settings"]["bind"] = json!(b);
        i
    };
    if let Ok(Some(prev)) = app.validate_edit() {
        app.remember(prev);
        app.edit_pen_layer(j);
        app.pen.links();
        app.message = "已挂接 · 拖根点可沿父笔滑动，Alt 拖动可复制".into()
    }
}
pub(super) fn paint(app: &Studio, rect: Rect, p: &Painter) {
    let i = app.selected;
    let Some(s) = effective(&app.doc, i) else {
        return;
    };
    let id = app.doc["emitters"][i]["id"].as_str().unwrap();
    let Some(map) = app.effect.layer_map(id, app.tick) else {
        return;
    };
    let stroke = app.pen.gesture.as_ref().map_or(&s, |g| &g.stroke);
    let l = |points: Vec<Pos2>, color| {
        if points.len() > 1 {
            p.add(Shape::line(points, (1.4, color)));
        }
    };
    if let Some(b) = &s.bind {
        l(
            project_arc(app, rect, &b.parent, app.tick),
            GOLD.gamma_multiply(0.55),
        );
        if let Some(q) = app.effect.stroke_anchor(&b.parent, app.tick, b.arc) {
            let pos = app.camera.project(rect, f32x(q)).0;
            p.circle_stroke(pos, 9., (1., GOLD));
        }
        if let Some(t) = app.effect.stroke_release(id) {
            l(
                (t..(t + 80).min(app.effect_duration()))
                    .filter_map(|k| app.effect.stroke_anchor(id, k, 0.))
                    .map(|a| app.camera.project(rect, f32x(a)).0)
                    .collect(),
                GOLD.gamma_multiply(0.45),
            );
        }
    }
    for t in [app.tick.saturating_sub(6), app.tick + 6] {
        l(project_arc(app, rect, id, t), MINT.gamma_multiply(0.26));
    }
    let line: Vec<_> = if !s.drives.is_empty() {
        project_arc(app, rect, id, app.tick)
    } else {
        stroke
            .centerline_at(app.tick, 96)
            .into_iter()
            .map(|x| project(app.camera, rect, map, x))
            .collect()
    };
    if let (Some(&a), Some(&b)) = (line.first(), line.last()) {
        l(line, MINT);
        p.circle_filled(a, 5., GOLD);
        if !stroke.closed {
            p.circle_filled(b, 6., MINT);
        }
        if let Some(Gesture {
            action: Action::Socket { cursor, .. },
            ..
        }) = &app.pen.gesture
        {
            let pos = snap(app, rect, *cursor).map_or(*cursor, |(_, _, q)| q);
            p.line_segment([a, pos], (1.5, GOLD));
            p.circle_stroke(pos, 7., (2., GOLD));
        }
    }
}
pub(super) fn flex(s: &mut Stroke, t: u32, base: Point, delta: Point) {
    let f = s.flex.get_or_insert_with(Flex::default);
    if f.keys.is_empty() && t > 0 {
        f.set(0, [0.; 3])
    }
    f.set(
        t,
        std::array::from_fn(|i| base[i] + delta[i] / f.weight.max(0.01)),
    );
}
