//! Guidance is an optional visual layer. Analysis, comparison, trajectory
//! handles and the selected control point are never part of the saved score.
use super::*;
use artwork::float;
use mcfx::effect::{
    Effect,
    contact::independent::{
        Avoidance, CurveEase, Detour, Encounter, Guidance, GuidanceReport, GuideHeading, TravelMode,
    },
};
use spatial::InspectorView;
mod controls;
pub(in crate::studio::contact) use controls::excursion;
mod review;

const WARN: Color32 = Color32::from_rgb(255, 176, 92);
const LAST: u32 = 4095;
pub(in crate::studio::contact) type Slot = (usize, usize, usize);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Pane {
    #[default]
    Route,
    Rhythm,
    Avoid,
    Member,
    Review,
}

struct Trial {
    settings: Guidance,
    report: GuidanceReport,
    show: bool,
}

struct Analysis {
    slot: Slot,
    snapshot: Vec<u8>,
    saved: Option<GuidanceReport>,
    trial: Option<Trial>,
}

pub(in crate::studio::contact) struct Desk {
    pane: Pane,
    analysis: Option<Box<Analysis>>,
    pub drag: Option<viewport::artwork::guidance::Move>,
    pub point: usize,
    pub rings: bool,
    pub history: bool,
    pub range: u32,
    pub window: u32,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            pane: Pane::Route,
            analysis: None,
            drag: None,
            point: 0,
            rings: true,
            history: true,
            range: 9,
            window: 4,
        }
    }
}

impl Desk {
    fn update(&mut self, effect: &Effect, slot: Slot, snapshot: &[u8]) {
        if let Some(a) = &self.analysis
            && a.slot == slot
            && a.snapshot == snapshot
        {
            return;
        }
        if self.analysis.as_ref().is_some_and(|a| a.slot != slot) {
            self.point = 0;
        }
        self.drag = None;
        self.analysis = Some(Box::new(Analysis {
            slot,
            snapshot: snapshot.to_vec(),
            saved: effect.guidance_report(slot.0, slot.1, slot.2),
            trial: None,
        }));
    }
    pub(super) fn release(&mut self) {
        self.analysis = None;
        self.drag = None;
    }
    pub(in crate::studio::contact) fn frame(
        &self,
        slot: Slot,
        snapshot: &[u8],
    ) -> Option<(&GuidanceReport, Option<&Guidance>)> {
        let a = self
            .analysis
            .as_ref()
            .filter(|a| a.slot == slot && a.snapshot == snapshot)?;
        if self.pane == Pane::Review
            && let Some(t) = a.trial.as_ref().filter(|t| t.show)
        {
            Some((&t.report, Some(&t.settings)))
        } else {
            Some((a.saved.as_ref()?, None))
        }
    }
    pub(in crate::studio::contact) fn route(&self) -> bool {
        self.pane == Pane::Route
    }
    pub(in crate::studio::contact) fn member(&self) -> bool {
        self.pane == Pane::Member
    }
    fn preview(&mut self, effect: &Effect, settings: Guidance) {
        let Some(a) = &mut self.analysis else { return };
        let (e, b, g) = a.slot;
        a.trial = effect
            .preview_guidance(e, b, g, &settings)
            .map(|report| Trial {
                settings,
                report,
                show: true,
            });
        self.pane = Pane::Review;
    }
}

impl Studio {
    pub(in crate::studio) fn guidance_preview(&mut self) {
        self.running = false;
        self.event_preview();
        let Some(r) = self.effect.simulation_report() else {
            return;
        };
        let Some((x, (e, b, g), guide)) = r
            .instances
            .iter()
            .filter_map(|x| {
                let slot = (r.tracks[x.track].emitter, x.binding, x.group?);
                let guide = self
                    .effect
                    .event_binding(slot.0, slot.1)?
                    .score
                    .groups
                    .get(slot.2)?
                    .guide
                    .as_ref();
                Some((x, slot, guide))
            })
            .min_by_key(|(x, slot, guide)| {
                (
                    guide.is_none(),
                    x.emitted == 0,
                    x.start
                        .saturating_sub(self.tick)
                        .max(self.tick.saturating_sub(x.end)),
                    *slot,
                    x.track,
                )
            })
        else {
            self.message = "在「成员」中勾选同一规则下的两次触发，编为一簇后即可编辑引导。".into();
            return;
        };
        let ed = &mut self.contact.physics;
        artwork::choose_instance(ed, r, x);
        ed.art.hidden = false;
        ed.art.solo = false;
        ed.art.ensemble = Editing {
            scope: Scope::Group,
            page: Page::Guide,
            slot: Some((e, b)),
            ..Default::default()
        };
        let desk = &mut ed.art.ensemble.guide;
        desk.update(&self.effect, (e, b, g), &self.snapshot);
        if let Some((a, _)) = desk.frame((e, b, g), &self.snapshot) {
            // Frame the entire route, including its endpoints. Preserve the
            // current tick whenever a member is visible there.
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for point in a
                .tracks
                .iter()
                .flat_map(|tr| tr.centers.iter().copied())
                .chain(guide.into_iter().flat_map(|q| {
                    q.points
                        .iter()
                        .map(|v| std::array::from_fn(|i| v[i] + a.origin[i]))
                }))
            {
                for i in 0..3 {
                    lo[i] = lo[i].min(point[i]);
                    hi[i] = hi[i].max(point[i]);
                }
            }
            if lo[0].is_finite() {
                self.camera.target = std::array::from_fn(|i| ((lo[i] + hi[i]) * 0.5) as f32);
                // Leave room for tall motion and labels. Horizontal groups can
                // use the wider area on either side of the viewport.
                let span = (hi[0] - lo[0]).max(hi[2] - lo[2]).max(4.);
                let vertical = hi[1] - lo[1] + span * f64::from(self.camera.pitch.sin().abs());
                self.camera.zoom =
                    ((7.4 / span).min(5.5 / vertical.max(1.)) as f32).clamp(0.08, 1.85);
            }
            if !(x.start..=x.end).contains(&self.tick) {
                self.jump(
                    x.start
                        .min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
                );
            }
        }
        self.message =
            "拖白点调整引导线。切到「交会」检查拥挤刻，试算只显示轨迹，应用后更新粒子。".into();
    }
    #[cfg(test)]
    pub(in crate::studio) fn guidance_review_preview(&mut self) {
        self.guidance_preview();
        let desk = &mut self.contact.physics.art.ensemble.guide;
        desk.pane = Pane::Review;
        if let Some(a) = &desk.analysis {
            let (e, b, g) = a.slot;
            if let Some(settings) = self
                .effect
                .event_binding(e, b)
                .and_then(|b| b.score.groups[g].guide.clone())
                .or_else(|| self.effect.guide_from_group(e, b, g))
            {
                let avoid = if settings.avoid == Avoidance::Auto {
                    Avoidance::Off
                } else {
                    Avoidance::Auto
                };
                desk.preview(&self.effect, Guidance { avoid, ..settings });
            }
        }
    }
    pub(super) fn delete_guide_node(&mut self) {
        let ed = &mut self.contact.physics;
        let Some((_, x)) = self
            .effect
            .simulation_report()
            .and_then(|r| ed.selected_glyph(r))
        else {
            return;
        };
        let desk = &mut ed.art.ensemble.guide;
        if !desk.route() || desk.drag.is_some() {
            return;
        }
        if let Some(mut b) = self
            .effect
            .event_binding(ed.emitter, ed.art.binding)
            .cloned()
            && let Some(q) = x
                .group
                .and_then(|g| b.score.groups.get_mut(g))
                .and_then(|g| g.guide.as_mut())
        {
            if controls::delete(q, &mut desk.point) {
                self.store_spatial_binding(b);
            } else {
                self.message = "引导线至少需要两个点。只想保留避让时，点「清空路线」。".into();
            }
        }
    }
}

impl InspectorView<'_> {
    pub(super) fn guidance_panel(
        &self,
        ui: &mut Ui,
        desk: &mut Desk,
        group: &mut EventGroup,
        selected: &Instance,
        snapshot: &[u8],
    ) -> Option<u32> {
        let (e, b) = self.slot;
        desk.update(self.effect, (e, b, self.group), snapshot);
        let Some(report) = desk.analysis.as_ref().and_then(|a| a.saved.as_ref()) else {
            ui.colored_label(WARN, "本簇没有运动轨迹，请检查触发条件、时长和静音。");
            return None;
        };
        let start = report.start;
        let duration = report
            .tracks
            .iter()
            .map(|t| (t.start - start) + t.centers.len() as u32)
            .max()
            .unwrap_or_default();
        let local = self.tick.checked_sub(start).filter(|&v| v <= LAST);
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            for (pane, name) in [
                (Pane::Route, "路线"),
                (Pane::Rhythm, "节奏"),
                (Pane::Avoid, "避让"),
                (Pane::Member, "偏移"),
                (Pane::Review, "交会"),
            ] {
                if hit(ui.selectable_value(&mut desk.pane, pane, name), name)
                    && pane != Pane::Review
                    && let Some(a) = &mut desk.analysis
                {
                    a.trial = None;
                }
            }
        });
        if desk.pane == Pane::Review {
            return self.review(ui, desk, group);
        }
        ui.horizontal_wrapped(|ui| {
            if button(ui, "簇起点") {
                jump = Some(start);
            }
            if let Some(t) = local {
                ui.colored_label(MINT, format!("+{t}t"));
            } else {
                ui.small(format!("起于 {start}t"));
            }
            hit(ui.checkbox(&mut desk.rings, "间距圈"), "间距圈");
            hit(ui.checkbox(&mut desk.history, "轨迹"), "运动轨迹");
        });
        let Some(q) = group.guide.as_mut() else {
            ui.small("沿路线排队，或保留原有运动只做避让。空间键位置和物理触发不变。");
            ui.horizontal_wrapped(|ui| {
                if button(ui, "预览路线")
                    && let Some(settings) = self.effect.guide_from_group(e, b, self.group)
                {
                    desk.preview(self.effect, settings);
                }
                if button(ui, "仅加避让") {
                    group.guide = Some(Guidance {
                        avoid: Avoidance::Auto,
                        ..Default::default()
                    });
                    desk.pane = Pane::Avoid;
                }
            });
            return jump;
        };
        match desk.pane {
            Pane::Route => {
                controls::route(ui, q, desk);
                if !group.keys.is_empty() {
                    ui.small(format!(
                        "{} 个空间键保留原站位，键间才跟随路线。",
                        group.keys.len()
                    ));
                }
                if button(ui, "移除引导") {
                    group.guide = None;
                    desk.point = 0;
                }
            }
            Pane::Rhythm => {
                jump = controls::rhythm(ui, q, start).or(jump);
                if !q.points.is_empty() && q.end >= duration {
                    ui.colored_label(WARN, "本簇会在止刻前结束。可提前止刻，或延长图案寿命。");
                }
            }
            Pane::Avoid => {
                jump = controls::avoid(ui, q, local, start).or(jump);
            }
            Pane::Member => {
                if group.keys.iter().any(|k| Some(k.tick) == local) {
                    ui.colored_label(WARN, "空间键固定本刻站位，偏移会在相邻刻显现。");
                }
                jump = controls::member(ui, q, selected, local, start, &mut desk.window).or(jump);
            }
            Pane::Review => unreachable!(),
        }
        jump
    }
}
