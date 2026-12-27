use super::*;
use mcfx::effect::contact::independent::{Encounter, Report as Simulation};

const ALERT: Color32 = Color32::from_rgb(255, 132, 82);
const PROTECTED: Color32 = Color32::from_rgb(205, 161, 255);

pub(super) struct Brush<'a> {
    pub p: &'a Painter,
    pub r: Rect,
    pub camera: Camera,
    pub desk: &'a Desk,
    pub tick: u32,
    pub report: &'a GuidanceReport,
}
impl Brush<'_> {
    fn at(&self, v: V) -> Pos2 {
        project(self.camera, self.r, v)
    }
    fn tag(&self, pos: Pos2, tint: Color32, text: String) {
        let layout = self
            .p
            .layout_no_wrap(text, egui::FontId::proportional(12.), tint);
        self.p.rect_filled(
            Rect::from_min_size(pos, layout.size()).expand(2.),
            2.,
            Color32::from_black_alpha(190),
        );
        self.p.galley(pos, layout, tint);
    }
    pub(super) fn route(&self, guide: &Guidance) {
        if guide.points.is_empty() {
            return;
        }
        let mut updated;
        let q = if let Some((i, v)) = self.desk.drag.as_ref().and_then(Move::node) {
            updated = guide.clone();
            updated.points[i] = v;
            &updated
        } else {
            guide
        };
        let at = |v| self.at(add(self.report.origin, v));
        let curve: Vec<_> = q.curve().into_iter().map(at).collect();
        if curve.len() > 1 {
            let step = (curve.len() / 8).max(1);
            for (i, reverse) in [
                (step, q.reverse),
                (curve.len() - 1 - step, q.reverse ^ q.alternate),
            ] {
                let mut dir = curve[(i + 1).min(curve.len() - 1)] - curve[i.saturating_sub(1)];
                if reverse {
                    dir = -dir;
                }
                if dir.length() > 0.01 {
                    self.p.arrow(curve[i], dir.normalized() * 17., (1.6, MINT));
                }
            }
            self.p.add(egui::Shape::line(
                curve,
                (
                    1.45,
                    MINT.gamma_multiply(if self.desk.route() { 0.92 } else { 0.42 }),
                ),
            ));
        }
        if !self.desk.route() {
            return;
        }
        for (i, &node) in q.points.iter().enumerate() {
            let pos = at(node);
            let current = i == self.desk.point;
            self.p
                .circle_filled(pos, 5., if current { GOLD } else { Color32::WHITE });
            self.p.circle_stroke(pos, 6.3, (1.3, BLUE));
            if current {
                self.tag(pos + vec2(7., 8.), GOLD, format!("P{}", i + 1));
            }
            #[cfg(test)]
            self.p
                .ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(("guide_node", i)), pos));
        }
    }

    fn ring(&self, center: V, tint: Color32) {
        let radius = self.report.clearance * 0.5;
        let line = (0..=32)
            .map(|i| {
                let (s, c) = (TAU * i as f64 / 32.).sin_cos();
                self.at(add(center, [radius * s, 0., radius * c]))
            })
            .collect();
        self.p
            .add(egui::Shape::line(line, (1.1, tint.gamma_multiply(0.72))));
    }
    fn history(&self, tr: &GuideTrack, active: bool) {
        let hi = tr
            .centers
            .len()
            .min((self.tick + self.desk.range + 1).saturating_sub(tr.start) as usize);
        let lo = self.tick.saturating_sub(tr.start + self.desk.range) as usize;
        if hi <= lo + 1 {
            return;
        }
        let alpha = if active { 0.95 } else { 0.52 };
        let trace = |line: &[V], tint: Color32, width: f32| {
            self.p.add(egui::Shape::line(
                line[lo..hi].iter().map(|&v| self.at(v)).collect(),
                (width, tint.gamma_multiply(alpha)),
            ));
        };
        if tr.original[lo..hi] != tr.planned[lo..hi] {
            trace(&tr.original, Color32::LIGHT_GRAY, 1.);
        }
        if tr.planned[lo..hi] != tr.centers[lo..hi] {
            trace(&tr.planned, GOLD, 1.4);
        }
        trace(&tr.centers, BLUE, if active { 2. } else { 1.4 });
        for i in (lo..hi).step_by(((hi - lo) / 6).max(2)) {
            self.p
                .circle_filled(self.at(tr.centers[i]), 1.8, BLUE.gamma_multiply(alpha));
        }
    }

    // The closest approach can be between ticks. Draw the exact interpolated
    // separation, distinct from the two handles at the playhead.
    fn encounter(&self, x: &Encounter, prior: bool) {
        let [Some(a), Some(b)] = x.pair.map(|id| {
            let tr = self.report.tracks.iter().find(|t| t.id == id)?;
            let i = sample(tr, x.tick)?;
            let v = if prior { &tr.planned } else { &tr.centers };
            let c = v[i];
            let d = v.get(i + 1).copied().unwrap_or(c);
            Some(self.at(add(c, mul(sub(d, c), x.fraction))))
        }) else {
            return;
        };
        let tint = if x.locked {
            PROTECTED
        } else if prior {
            GOLD
        } else {
            ALERT
        };
        self.p
            .line_segment([a, b], (if prior { 1.2 } else { 2. }, tint));
        self.p.circle_stroke(a, 3., (1.3, tint));
        self.p.circle_stroke(b, 3., (1.3, tint));
        self.tag(
            a.lerp(b, 0.5) + vec2(5., if prior { 15. } else { -31. }),
            tint,
            format!(
                "{} {:.2} 格",
                if prior {
                    "避让前"
                } else if x.locked {
                    "锁定"
                } else {
                    "最近"
                },
                x.distance
            ),
        );
    }

    pub(super) fn tracks(
        &self,
        selected: Option<usize>,
        sim: &Simulation,
        guide: Option<&Guidance>,
        solo: bool,
    ) {
        let encounter =
            |x: &&Encounter| x.tick == self.tick && x.distance + 1e-6 < self.report.clearance;
        let before = self.report.before.iter().find(encounter);
        let after = self.report.after.iter().find(encounter);
        let mut shown = 0;
        for tr in &self.report.tracks {
            let active = Some(tr.id) == selected;
            if solo && !active {
                continue;
            }
            let risk = after.filter(|x| x.pair.contains(&tr.id));
            // Dense groups still retain the selected and closest pair, and
            // the timeline always reflects the full analysis.
            if shown >= 96 && !active && risk.is_none() {
                continue;
            }
            if self.desk.history {
                self.history(tr, active);
            }
            let Some(i) = sample(tr, self.tick) else {
                continue;
            };
            shown += 1;
            let tint = if let Some(x) = risk {
                if x.locked { PROTECTED } else { ALERT }
            } else if active {
                MINT
            } else {
                BLUE
            };
            let c = tr.centers[i];
            let pos = self.at(c);
            if self.desk.rings {
                self.ring(c, tint);
            }
            self.p
                .circle_stroke(pos, if active { 7. } else { 5. }, (1.5, tint));
            self.p
                .circle_filled(pos, if self.desk.member() { 4. } else { 2. }, tint);
            #[cfg(test)]
            self.p
                .ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(("guide_member", tr.id)), pos));
            if active || risk.is_some() {
                let track = sim.instances[tr.id].track;
                let mut label = format!("#{track}");
                if active && guide.is_some_and(|q| q.heading == GuideHeading::Velocity) {
                    let (s, b) = tr.yaw[i].to_radians().sin_cos();
                    let dir = self.at(add(c, [b, 0., s])) - pos;
                    if dir.length() > 0.01 {
                        self.p.arrow(pos, dir.normalized() * 25., (2., tint));
                    }
                    label.push_str(&format!("  {:.0}°  倾 {:.1}°", tr.yaw[i], tr.bank[i]));
                }
                self.tag(pos + vec2(9., -16.), tint, label);
            }
            if let Some(d) = self
                .desk
                .drag
                .as_ref()
                .filter(|d| matches!(d.grip,Grip::Member(id,_) if id==tr.id))
            {
                let to = self.at(add(c, d.delta));
                self.p.line_segment([pos, to], (1.6, GOLD));
                self.ring(add(c, d.delta), GOLD);
                self.p.circle_filled(to, 5., GOLD);
            }
        }
        if !solo {
            if let Some(x) = before.filter(|x| Some(*x) != after) {
                self.encounter(x, true);
            }
            if let Some(x) = after {
                self.encounter(x, false);
            }
        }
    }
}
