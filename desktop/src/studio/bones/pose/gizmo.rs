use super::*;
use crate::studio::sketch::Sketch;
use mcfx::effect::LayerMap;
const RING: f32 = 52.;
pub(in crate::studio::bones) struct Grip {
    start: Pos2,
    center: Pos2,
    layer: usize,
    page: usize,
    time: u32,
    before: Vec<u8>,
    rig: Skeleton,
    target: Option<(usize, V)>,
}
fn dot(a: V, b: V) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn axis(i: usize) -> V {
    let mut a = [0.; 3];
    a[i] = 1.;
    a
}
impl Studio {
    pub(in crate::studio::bones) fn pose_input(
        &mut self,
        ui: &Ui,
        res: &egui::Response,
        s: &Skeleton,
        map: LayerMap,
    ) -> bool {
        let (mouse, pressed, down, cancel, snap, ctrl) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape) || !i.focused,
                i.modifiers.shift,
                i.modifiers.command,
            )
        });
        let t = self.tick;
        let camera = self.camera;
        let screen = |v: V| camera.project(res.rect, map.point(v).map(|c| c as f32)).0;
        let page = self.rig.page;
        let editor = &mut self.rig.pose;
        if let Some(g) = editor.grip.take() {
            if cancel || self.running || g.layer != self.selected || g.time != t || g.page != page {
                self.doc = serde_json::from_slice(&g.before).unwrap();
                let _ = self.validate_edit();
                return true;
            }
            if !down {
                if self.snapshot != g.before {
                    self.remember(g.before)
                }
                return true;
            }
            if let Some(p) = mouse {
                let mut next = g.rig.clone();
                if let Some((index, at)) = g.target {
                    let plane = [2, 0, 1][self.rig.plane];
                    let local =
                        |p| Sketch::on_plane(plane, at[plane] as f32, camera, res.rect, p, map);
                    if let (Some(a), Some(b)) = (local(g.start), local(p)) {
                        let v = std::array::from_fn(|i| {
                            let new = at[i] + f64::from(b[i] - a[i]);
                            if snap && i != plane {
                                (new * 10.).round() / 10.
                            } else {
                                new
                            }
                        });
                        Key::set(&mut next.edit_animation().take.targets[index].keys, t, v)
                    } else {
                        editor.status = "视线平行工作面，请切换 XY、YZ 或 XZ".into()
                    }
                } else {
                    let a = g.start - g.center;
                    let b = p - g.center;
                    let mut deg = -f64::from((a.x * b.y - a.y * b.x).atan2(a.dot(b))).to_degrees();
                    if snap {
                        deg = (deg / 5.).round() * 5.
                    }
                    let j = self.rig.joint;
                    let selected = editor
                        .selected
                        .iter()
                        .copied()
                        .chain([j])
                        .collect::<BTreeSet<_>>();
                    for &i in &selected {
                        if i >= next.joints.len() {
                            continue;
                        }
                        if editor.mirror
                            && i != j
                            && g.rig
                                .animation
                                .as_ref()
                                .and_then(|a| a.parts[i].mirror)
                                .is_some_and(|k| selected.contains(&k) && (k == j || k < i))
                        {
                            continue;
                        }
                        let mut v = axis(editor.axis);
                        if editor.world
                            && let Some(local) = map.local_vector(v)
                        {
                            let axes = g.rig.axes(i, t);
                            v = axes.map(|q| dot(local, q))
                        }
                        let angle = rotate(g.rig.posed_angle(i, t), v, deg, true);
                        stamp(&mut next, i, t, angle, editor.mirror);
                    }
                }
                self.doc["emitters"][self.selected]["source"]["settings"] = json!(next);
                let _ = self.validate_edit();
            }
            self.rig.pose.grip = Some(g);
            return true;
        }
        if !matches!(page, 8 | 9) || self.running || !pressed || !res.hovered() {
            return false;
        }
        let Some(p) = mouse else { return false };
        editor.reconcile(s);
        let f = s.frame(t);
        let center = screen(f.pivots[self.rig.joint]);
        let mut target = None;
        if page == 9
            && let Some(a) = &s.animation
        {
            target = a
                .take
                .targets
                .iter()
                .enumerate()
                .map(|(i, g)| (i, sample(&g.keys, t.into(), false)))
                .filter(|(_, v)| screen(*v).distance(p) < 12.)
                .min_by(|(_, a), (_, b)| screen(*a).distance(p).total_cmp(&screen(*b).distance(p)));
        }
        if let Some((idx, _)) = target {
            editor.target = idx
        } else if page == 9 || (center.distance(p) - RING).abs() > 8. {
            if let Some((i, _)) = f
                .pivots
                .iter()
                .enumerate()
                .map(|(i, &v)| (i, screen(v).distance(p)))
                .filter(|&(_, r)| r < 12.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                self.rig.joint = i;
                editor.set_joint(i, ctrl);
                return true;
            }
            return false;
        }
        editor.grip = Some(Grip {
            start: p,
            center,
            layer: self.selected,
            page,
            time: t,
            before: self.snapshot.clone(),
            rig: s.clone(),
            target,
        });
        true
    }
    pub(in crate::studio::bones) fn pose_overlay(
        &self,
        p: &egui::Painter,
        s: &Skeleton,
        point: impl Fn(V) -> Pos2,
    ) {
        if self.running {
            return;
        }
        let editor = &self.rig.pose;
        let joint = self.rig.joint.min(s.joints.len() - 1);
        let t = self.tick;
        let frame = s.frame(t);
        if editor.ghosts {
            let keys = lane::track(s, joint).unwrap_or_default();
            let k = keys.partition_point(|k| k.tick < t);
            for (key, col) in [
                (keys.get(k.wrapping_sub(1)), MINT),
                (keys.iter().find(|k| k.tick > t), Color32::GOLD),
            ] {
                if let Some(key) = key {
                    let f = s.frame(key.tick);
                    for (i, b) in s.joints.iter().enumerate().skip(1) {
                        p.line_segment(
                            [point(f.pivots[b.parent.unwrap()]), point(f.pivots[i])],
                            (1.3, col.gamma_multiply(0.5)),
                        );
                    }
                }
            }
        }
        for (i, b) in s.joints.iter().enumerate() {
            let here = point(frame.pivots[i]);
            if let Some(parent) = b.parent {
                p.line_segment([point(frame.pivots[parent]), here], (1.6, MINT));
            }
            let active = i == joint || editor.selected.contains(&i);
            p.circle_filled(
                here,
                if active { 5.5 } else { 3.5 },
                if active { Color32::GOLD } else { MINT },
            );
            if active {
                p.circle_stroke(here, 8., (1., Color32::WHITE));
            }
        }
        if self.rig.page == 8 {
            let center = point(frame.pivots[joint]);
            let cols = [Color32::from_rgb(250, 116, 106), MINT, Color32::LIGHT_BLUE];
            p.circle_stroke(center, RING, (2., cols[editor.axis]));
            for i in 0..12 {
                let v = egui::Vec2::angled(std::f32::consts::TAU * i as f32 / 12.);
                p.line_segment(
                    [center + v * (RING - 4.), center + v * (RING + 3.)],
                    (1.4, cols[editor.axis]),
                );
            }
            let axes = s.axes(joint, t);
            let layer = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
            for i in 0..3 {
                let v = if editor.world {
                    self.effect
                        .layer_map(layer, t)
                        .and_then(|m| m.local_vector(axis(i)))
                        .unwrap_or(axes[i])
                } else {
                    axes[i]
                };
                let end = point(std::array::from_fn(|k| frame.pivots[joint][k] + v[k]));
                if end.distance(center) > 0.01 {
                    p.arrow(center, (end - center).normalized() * 36., (1.7, cols[i]));
                }
            }
            p.text(
                center - vec2(0., RING + 6.),
                Align2::CENTER_BOTTOM,
                format!("{} · {}", title(s, joint), ["X", "Y", "Z"][editor.axis]),
                FontId::proportional(14.),
                Color32::WHITE,
            );
        } else if let Some(a) = &s.animation {
            for (i, g) in a.take.targets.iter().enumerate() {
                let col = match g.kind {
                    Kind::Look => Color32::from_rgb(204, 138, 255),
                    Kind::Lock => Color32::GOLD,
                    Kind::Pin => Color32::LIGHT_RED,
                };
                let at = point(sample(&g.keys, t.into(), false));
                p.line_segment([point(frame.pivots[g.tip]), at], (1.3, col));
                p.circle_filled(at, 5., col);
                if i == editor.target {
                    p.circle_stroke(at, 10., (2., col));
                    for pair in g.keys.windows(2) {
                        p.line_segment([point(pair[0].value), point(pair[1].value)], (1.2, col));
                    }
                    if let Some(v) = g.pole {
                        p.line_segment(
                            [point(frame.pivots[g.base]), point(v)],
                            (1., Color32::GRAY),
                        );
                        p.circle_stroke(point(v), 5., (1., col));
                    }
                }
            }
        }
    }
}
