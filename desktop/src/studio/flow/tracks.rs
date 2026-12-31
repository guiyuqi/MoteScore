//! Lanes are authoring metadata. Audition is local to this editor session.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Ord, PartialOrd, Eq, PartialEq)]
pub(super) enum Track {
    One(usize),
    Lane(u32),
}
impl Track {
    pub fn of(doc: &Scene, i: usize) -> Self {
        match doc.clips[i].lane {
            0 => Self::One(i),
            n => Self::Lane(n),
        }
    }
    fn remap(self, deleted: usize) -> Option<Self> {
        match self {
            Self::One(i) if i == deleted => None,
            Self::One(i) if i > deleted => Some(Self::One(i - 1)),
            _ => Some(self),
        }
    }
}
#[derive(Default)]
pub(super) struct Audition {
    muted: BTreeSet<Track>,
    pub solo: Option<Track>,
    pub preview: Option<Scene>,
}
impl Audition {
    pub fn active(&self) -> bool {
        self.solo.is_some() || !self.muted.is_empty()
    }
    pub fn audible(&self, track: Track) -> bool {
        self.solo
            .map_or_else(|| !self.muted.contains(&track), |s| s == track)
    }
    pub fn toggle(&mut self, track: Track, solo: bool) {
        if solo {
            self.solo = (self.solo != Some(track)).then_some(track);
        } else {
            let was = self.audible(track);
            self.solo = None;
            if was {
                self.muted.insert(track);
            } else {
                self.muted.remove(&track);
            }
        }
    }
    fn remap(&mut self, f: impl Fn(Track) -> Option<Track>) {
        self.muted = self.muted.iter().copied().filter_map(&f).collect();
        self.solo = self.solo.and_then(f);
    }
    pub fn inserting(&mut self, index: usize) {
        self.remap(|k| {
            Some(match k {
                Track::One(i) if i >= index => Track::One(i + 1),
                _ => k,
            })
        });
    }
    pub fn promote(&mut self, i: usize, lane: u32) {
        self.remap(|k| {
            Some(if k == Track::One(i) {
                Track::Lane(lane)
            } else {
                k
            })
        });
    }
    pub fn sync(&mut self, doc: &Scene) {
        if !self.active() {
            self.preview = None;
            return;
        }
        self.remap(|k| {
            (0..doc.clips.len())
                .any(|i| Track::of(doc, i) == k)
                .then_some(k)
        });
        self.preview = self.active().then(|| {
            let mut copy = doc.clone();
            for (i, c) in copy.clips.iter_mut().enumerate() {
                c.enabled &= self.audible(Track::of(doc, i));
            }
            copy
        });
    }
    pub fn status(&self) -> String {
        match self.solo {
            Some(Track::One(i)) => format!("独奏  {:02}", i + 1),
            Some(Track::Lane(n)) => format!("独奏  主轨 {n:02}"),
            None => format!("静音  {} 轨", self.muted.len()),
        }
    }
}

impl Flow {
    pub(super) fn reset_listening(&mut self) {
        if self.listen.active() {
            self.listen = Audition::default();
            self.simulation = Default::default();
            self.note = "已恢复全部轨道的试听。".into();
        }
    }
    pub(super) fn lamp(&mut self, track: Track, right: bool) {
        self.listen.toggle(track, right);
        self.listen.sync(&self.doc);
        self.simulation = Default::default();
        self.note = if self.listen.active() {
            "仅影响试听。右键切换独奏，Esc 恢复全部。保存、预算和导出仍使用片段启用状态。"
        } else {
            "已恢复全部轨道的试听。"
        }
        .into();
    }
    pub(super) fn delete_clip(&mut self) {
        let i = self.selected;
        if i >= self.doc.clips.len() {
            return;
        }
        let name = self.name(i).to_owned();
        self.doc.clips.remove(i);
        self.doc.retain_light_targets();
        self.listen.remap(|k| k.remap(i));
        self.lab.cue = None;
        self.selected = i.min(self.doc.clips.len().saturating_sub(1));
        self.drag = None;
        self.timeline_drag = None;
        self.note = format!("已移除片段「{name}」，原 Pattern 保留。Ctrl+Z 撤销。");
    }
    pub(super) fn clip_keys(&mut self, ctx: &egui::Context) {
        if self.render
            || self.pending.is_some()
            || self.drag.is_some()
            || self.timeline_drag.is_some()
            || !matches!(self.step, Step::Pick | Step::Time | Step::Place)
            || self.doc.clips.is_empty()
            || ctx.wants_keyboard_input()
            || ctx.input(|i| i.pointer.any_down())
        {
            return;
        }
        let mut action = None;
        ctx.input(|input| {
            for event in &input.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = event
                {
                    use egui::Key;
                    match key {
                        Key::L | Key::Delete | Key::Escape if modifiers.is_none() => {
                            action = Some(*key)
                        }
                        Key::A | Key::D | Key::B
                            if (modifiers.ctrl || modifiers.command)
                                && !modifiers.shift
                                && !modifiers.alt =>
                        {
                            action = Some(*key)
                        }
                        _ => {}
                    }
                }
            }
        });
        match action {
            Some(egui::Key::L) => self.toggle_range(),
            Some(egui::Key::A) => self.batch.ids = (0..self.doc.clips.len()).collect(),
            Some(egui::Key::Delete) => self.remove_selection(),
            Some(egui::Key::Escape) => {
                self.clear_batch();
                self.reset_listening();
            }
            Some(egui::Key::D) if self.selection().len() > 1 => {
                let r = self.duplicate_group(true);
                self.message(r);
            }
            Some(k) => {
                let r = self.splice(None, k == egui::Key::B);
                self.message(r);
            }
            _ => {}
        }
    }
    pub(super) fn reveal(&mut self, tick: u32) {
        let dur = self.doc.duration_ticks as f32;
        let len = (dur / self.zoom).max(1.);
        let t = tick as f32;
        if t < self.pan || t >= self.pan + len {
            self.pan = (t - len * 0.15).clamp(0., (dur - len).max(0.));
        }
    }
}
