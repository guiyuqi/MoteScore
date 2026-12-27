//! Scope, member selection and mouse gestures are transient. Write a sparse
//! edit only on an intentional change, using the solver key, never the row.
use super::*;
use mcfx::effect::contact::independent::{
    Accent, Binding, EventGroup, GroupMotion, Instance, InstanceEdit, Score, cluster,
};
use std::collections::HashSet;
pub(in crate::studio::contact) mod guidance;
mod lane;
mod panel;
pub(in crate::studio::contact) mod spatial;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Scope {
    #[default]
    Rule,
    One,
    Group,
}

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Page {
    #[default]
    Design,
    Members,
    Budget,
    Spatial,
    Views,
    Guide,
}

pub(in crate::studio::contact) struct Editing {
    scope: Scope,
    page: Page,
    slot: Option<(usize, usize)>,
    marked: Vec<String>,
    radius: f64,
    window: u32,
    pub marquee: Option<(egui::Pos2, egui::Pos2)>,
    retime: Option<lane::Retime>,
    pub spatial: spatial::Desk,
    pub guide: guidance::Desk,
}
impl Default for Editing {
    fn default() -> Self {
        Self {
            scope: Scope::Rule,
            page: Page::Design,
            slot: None,
            marked: vec![],
            radius: 0.5,
            window: 8,
            marquee: None,
            retime: None,
            spatial: Default::default(),
            guide: Default::default(),
        }
    }
}
impl Editing {
    pub(in crate::studio::contact) fn dragging(&self) -> bool {
        self.marquee.is_some()
            || self.retime.is_some()
            || self.spatial.dragging()
            || self.guide.drag.is_some()
    }
    pub(in crate::studio::contact) fn space(&self) -> bool {
        self.grouped() && matches!(self.page, Page::Spatial | Page::Views)
    }
    pub(in crate::studio::contact) fn guided(&self) -> bool {
        self.grouped() && self.page == Page::Guide
    }
    pub(super) fn rule(&self) -> bool {
        self.scope == Scope::Rule
    }
    pub(super) fn grouped(&self) -> bool {
        self.scope == Scope::Group
    }
    pub(super) fn scope_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 4.;
            for (scope, label) in [
                (Scope::Rule, "整条规则"),
                (Scope::One, "仅这一次"),
                (Scope::Group, "这一簇"),
            ] {
                if hit(ui.selectable_value(&mut self.scope, scope, label), label) {
                    self.page = Page::Design;
                }
            }
        });
    }
    pub(in crate::studio::contact) fn marked(&self, key: &str) -> bool {
        self.marked.iter().any(|k| k == key)
    }
    pub(in crate::studio::contact) fn mark_region(&mut self, keys: Vec<String>) {
        self.marked = keys;
        self.page = Page::Members;
    }
    fn toggle(&mut self, key: &str) {
        if let Some(index) = self.marked.iter().position(|k| k == key) {
            self.marked.remove(index);
        } else if self.marked.len() < 1024 {
            self.marked.push(key.to_owned());
        }
    }
    fn create(&mut self, score: &mut Score, msg: &mut String) -> Option<String> {
        if self.marked.len() < 2 {
            *msg = "先用 Ctrl 点选或框选同一规则下的两个实例。".into();
            return None;
        }
        if !members_fit(score, &self.marked) {
            *msg = "本规则已有 1024 个成员，请先移出闲置成员。".into();
            return None;
        }
        if score.groups.len() >= 128 {
            *msg = "本规则已有 128 簇，请先解散闲置的簇。".into();
            return None;
        }
        let lead = self.marked[0].clone();
        let n = score.groups.len();
        score.groups.push(EventGroup {
            name: format!("群组 {}", n + 1),
            ..Default::default()
        });
        score.assign(&self.marked, Some(n));
        self.marked.clear();
        self.scope = Scope::Group;
        self.page = Page::Design;
        Some(lead)
    }
}

fn members_fit(score: &Score, new: &[String]) -> bool {
    score
        .groups
        .iter()
        .flat_map(|g| &g.members)
        .chain(new)
        .collect::<HashSet<_>>()
        .len()
        <= 1024
}

// Layer IDs are indices in a clip. Move local exclusions and shared layers with
// their authored content when the source clip changes topology.
pub(super) fn remap(score: &mut Score, map: impl Fn(usize) -> Option<usize>) {
    for slots in score
        .edits
        .iter_mut()
        .map(|x| &mut x.hidden)
        .chain(score.groups.iter_mut().map(|x| &mut x.shared))
    {
        *slots = slots
            .iter()
            .copied()
            .filter_map(&map)
            .filter(|&i| i < 8)
            .collect();
        slots.sort_unstable();
    }
}

#[derive(Clone, PartialEq)]
pub(in crate::studio::contact) struct Target {
    key: String,
    group: Option<usize>,
}
impl Target {
    pub(in crate::studio::contact) fn one(&self) -> bool {
        self.group.is_none()
    }
    pub(in crate::studio::contact) fn transform<'a>(&self, score: &'a Score) -> Option<&'a Accent> {
        match self.group {
            Some(i) => score.groups.get(i).map(|g| &g.transform),
            None => score
                .edits
                .iter()
                .find(|e| e.key == self.key)
                .map(|e| &e.transform),
        }
    }
    pub(in crate::studio::contact) fn transform_mut<'a>(
        &self,
        score: &'a mut Score,
    ) -> Option<&'a mut Accent> {
        match self.group {
            Some(i) if score.group(&self.key) == Some(i) => Some(&mut score.groups[i].transform),
            Some(_) => None,
            None if available(score, &self.key) => Some(&mut score.edit_mut(&self.key).transform),
            None => None,
        }
    }
}
fn unmodified(edit: &InstanceEdit) -> bool {
    !edit.muted && !edit.locked && edit.hidden.is_empty() && edit.transform == Accent::default()
}
fn available(score: &Score, key: &str) -> bool {
    score.edits.len() < 1024 || score.edits.iter().any(|v| v.key == key)
}

impl Inspector {
    pub(in crate::studio::contact) fn same_rule(&self, r: &SimulationReport, x: &Instance) -> bool {
        self.art.binding == x.binding && self.emitter == r.tracks[x.track].emitter
    }
    pub(in crate::studio::contact) fn local_target(&self, x: &Instance) -> Option<Target> {
        Some(Target {
            key: x.key.clone(),
            group: match self.art.ensemble.scope {
                Scope::Rule => return None,
                Scope::One => None,
                Scope::Group => Some(x.group?),
            },
        })
    }
    pub(in crate::studio::contact) fn pick_local(
        &mut self,
        r: &SimulationReport,
        x: &Instance,
        toggle: bool,
    ) {
        if toggle {
            if self.art.ensemble.marked.is_empty()
                && let Some((_, current)) = self.selected_glyph(r)
                && x.key != current.key
            {
                self.art.ensemble.toggle(&current.key);
            }
            self.art.ensemble.toggle(&x.key);
            self.art.ensemble.page = Page::Members;
        } else {
            artwork::choose_instance(self, r, x);
        }
    }
}

impl Studio {
    pub(in crate::studio) fn instance_lane_open(&self) -> bool {
        self.glyph_open() && !self.event_clip_open() && !self.contact.physics.art.ensemble.rule()
    }
    pub(in crate::studio) fn group_preview(&mut self) {
        self.event_preview();
        let Some(r) = self.effect.simulation_report() else {
            return;
        };
        let Some(x) = r.instances.iter().min_by_key(|x| {
            (
                x.group.is_none(),
                x.layers.is_empty(),
                x.start
                    .saturating_sub(self.tick)
                    .max(self.tick.saturating_sub(x.end)),
                self.tick.abs_diff((x.start + x.end) / 2),
            )
        }) else {
            return;
        };
        let ed = &mut self.contact.physics;
        artwork::choose_instance(ed, r, x);
        ed.art.ensemble.scope = if x.group.is_some() {
            // Frame the hit and some of the falling drops for the manual.
            self.camera.target = r.tracks[x.track].events[x.event].position.map(|v| v as f32);
            self.camera.target[1] += 0.45;
            self.camera.zoom = 2.6;
            Scope::Group
        } else {
            Scope::One
        };
        self.message =
            "金点为触发位置，拖动手柄修改视觉造型。Ctrl 框选成员，双击色条修改源片段。".into();
    }
    pub(super) fn ensemble_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let group = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G));
        if !group
            && self.contact.physics.art.ensemble.guided()
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete))
        {
            self.delete_guide_node();
            return;
        }
        if !group && self.contact.physics.art.ensemble.space() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::K)) {
                self.edit_spatial_key(false);
                return;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
                self.edit_spatial_key(true);
                return;
            }
        }
        let clear = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete));
        let mute = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::M));
        let lock = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::L));
        if !(group || clear || mute || lock) {
            return;
        }
        let ed = &mut self.contact.physics;
        let Some(r) = self.effect.simulation_report() else {
            return;
        };
        let Some((_, x)) = ed.selected_glyph(r) else {
            return;
        };
        let Some(mut b) = self
            .effect
            .event_binding(ed.emitter, ed.art.binding)
            .cloned()
        else {
            return;
        };
        let score = &mut b.score;
        if group {
            if ed.art.ensemble.slot != Some((ed.emitter, ed.art.binding)) {
                return;
            }
            let Some(lead) = ed.art.ensemble.create(score, &mut self.message) else {
                return;
            };
            if let Some(s) = r
                .instances
                .iter()
                .find(|s| ed.same_rule(r, s) && s.key == lead)
            {
                artwork::choose_instance(ed, r, s);
            }
        } else if ed.art.ensemble.scope != Scope::One {
            self.message = "单次静音、保护与清除修改请选「仅这一次」。".into();
            return;
        } else if clear {
            if !score.edits.iter().any(|e| e.key == x.key) {
                return;
            }
            score.edits.retain(|e| e.key != x.key);
        } else if available(score, &x.key) {
            let e = score.edit_mut(&x.key);
            e.locked ^= lock;
            e.muted ^= mute;
            if unmodified(e) {
                score.edits.retain(|e| e.key != x.key);
            }
        } else {
            self.message = "已达到每条规则 1024 个局部修改的上限。".into();
            return;
        }
        self.store_event_binding(b);
    }
}
