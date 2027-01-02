//! Formation score desk. Selection, solo, scrub, and gesture previews are
//! transient. All authored changes go through the compiler and Studio history.
use super::*;
use crate::studio::assembly::hit;
use egui::pos2;
use fx::formation::{Clip, Key, Score};
use std::collections::BTreeSet;

mod edit;
mod lane;
mod panel;
mod scene;
#[cfg(test)]
mod tests;
use edit::*;

const BLUE: Color32 = Color32::from_rgb(126, 188, 248);
const ROSE: Color32 = Color32::from_rgb(249, 154, 150);
const FORMS: [(&str, &str); 6] = [
    ("line", "横排"),
    ("vee", "雁阵"),
    ("ring", "圆环"),
    ("guide", "引导线"),
    ("custom", "自定"),
    ("offset", "原位"),
];
const MODES: [(&str, &str); 6] = [
    ("auto", "自动"),
    ("fixed", "成员顺序"),
    ("order", "保持次序"),
    ("short", "最短路程"),
    ("cross", "减少交叉"),
    ("turn", "减少转向"),
];

#[derive(Default)]
pub(super) struct Desk {
    pub(super) open: bool,
    pub(super) review: bool,
    component: String,
    clip: String,
    key: usize,
    point: usize,
    selected: BTreeSet<String>,
    group: bool,
    looping: bool,
    solo: bool,
    paths: bool,
    layers: BTreeSet<String>,
    layer_selection: BTreeSet<String>,
    // Bounded page of evaluated motion including encounter, not a playback bake.
    snapshot: Vec<u8>,
    start: u32,
    frames: Vec<Vec<Point>>,
    maps: Value,
    drag: Option<scene::Drag>,
    slide: Option<lane::Slide>,
    warning: String,
}

fn duration(d: &Value) -> u32 {
    d["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32
}
fn form(k: &Key) -> &'static str {
    FORMS.iter().find(|q| q.0 == k.form).map_or("队形", |q| q.1)
}
fn set(d: &mut Value, c: &Definition, s: Score) -> Result<()> {
    fx::formation::set(d, &c.id, (!s.clips.is_empty()).then_some(s))
}
impl Desk {
    pub(super) fn dragging(&self) -> bool {
        self.drag.is_some() || self.slide.is_some()
    }
    pub(super) fn cancel(&mut self) {
        self.drag = None;
        self.slide = None;
    }
    pub(super) fn begin(&mut self, c: &Definition, t: u32) {
        *self = Self {
            open: true,
            paths: true,
            component: c.id.clone(),
            ..Default::default()
        };
        self.sync(c, t);
    }
    fn sync(&mut self, c: &Definition, t: u32) {
        if self.component != c.id {
            self.begin(c, t);
            return;
        }
        let clips = c.formation.as_ref().map_or(&[][..], |s| s.clips.as_slice());
        if let Some(a) = clips.iter().find(|a| a.id == self.clip) {
            self.key = self.key.min(a.keys.len() - 1);
            self.selected.retain(|id| names(c).any(|q| q == id));
        } else if let Some(a) = clips
            .iter()
            .min_by_key(|a| t.abs_diff(t.clamp(a.start, a.end)))
        {
            self.select(a, t);
        } else if !self.clip.is_empty() || !self.group {
            self.clip.clear();
            self.selected = enabled(c);
            self.group = true;
            self.looping = false;
        }
    }
    fn select(&mut self, a: &Clip, t: u32) {
        self.clip = a.id.clone();
        self.key = a
            .keys
            .iter()
            .enumerate()
            .min_by_key(|(_, k)| t.abs_diff(a.start + k.tick))
            .map_or(0, |(i, _)| i);
        self.point = 0;
        self.selected = a.members.iter().cloned().collect();
        self.warning.clear();
    }
    fn current<'a>(&self, c: &'a Definition) -> Option<&'a Clip> {
        c.formation
            .as_ref()?
            .clips
            .iter()
            .find(|a| a.id == self.clip)
    }
    fn frame(&self, t: u32) -> Option<&[Point]> {
        self.frames
            .get(t.checked_sub(self.start)? as usize)
            .map(Vec::as_slice)
    }
    fn cache(&mut self, app: &Studio, c: &Definition) -> Result<()> {
        let n = duration(&app.doc);
        let changed = self.snapshot != app.snapshot;
        if changed
            || self.frame(app.tick.saturating_sub(10)).is_none()
            || self.frame((app.tick + 10).min(n - 1)).is_none()
        {
            let start = app.tick.saturating_sub(42);
            let ticks = (start..(start + 128).min(n)).collect::<Vec<_>>();
            let mut report = fx::formation::report(c, n, &ticks)?;
            let frames: Vec<Vec<Point>> = report["samples"]
                .as_array()
                .context("未找到群体轨迹")?
                .iter()
                .map(|v| serde_json::from_value(v["positions"].clone()))
                .collect::<Result<_, _>>()?;
            self.maps = report["clips"].take();
            self.frames = frames;
            self.start = start;
            self.snapshot.clone_from(&app.snapshot);
        }
        if changed {
            self.layers.clear();
            self.layer_selection.clear();
        }
        if self.solo && self.selected != self.layer_selection {
            self.layers.clear();
            let rows = fx::inventory(&app.doc)?;
            let row = &rows[fx::index(&app.doc, &c.id)?];
            for (i, _) in names(c)
                .enumerate()
                .filter(|(_, id)| self.selected.contains(*id))
            {
                let part = if i == 0 {
                    row
                } else {
                    &row["instances"][i - 1]
                };
                self.layers.extend(
                    part["layers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_owned),
                );
            }
            self.layer_selection.clone_from(&self.selected);
        }
        Ok(())
    }
}
impl Studio {
    pub(in crate::studio) fn swarm_open(&self) -> bool {
        self.ride_open() && self.ride.page == Page::Component && self.ride.component.formation.open
    }
    pub(in crate::studio) fn swarm_loop(&self) -> Option<(u32, u32)> {
        let e = &self.ride.component;
        let desk = &e.formation;
        if !self.swarm_open() || !desk.looping {
            return None;
        }
        let a = self.doc["components"][e.row]["formation"]["clips"]
            .as_array()?
            .iter()
            .find(|v| v["id"] == desk.clip)?;
        Some((a["start"].as_u64()? as u32, a["end"].as_u64()? as u32))
    }
    pub(in crate::studio) fn swarm_layers(&self) -> Option<&BTreeSet<String>> {
        let d = &self.ride.component.formation;
        (self.swarm_open()
            && d.solo
            && d.snapshot == self.snapshot
            && d.layer_selection == d.selected
            && !d.layers.is_empty())
        .then_some(&d.layers)
    }
    fn commit_swarm(&mut self, c: &Definition, score: Score) {
        let mut next = self.doc.clone();
        let err = match set(&mut next, c, score) {
            Ok(()) if self.commit_component(next) => String::new(),
            Ok(()) => self.message.clone(),
            Err(e) => format!("{e:#}"),
        };
        if !err.is_empty() {
            self.message = err.clone()
        }
        self.ride.component.formation.warning = err;
    }
    #[cfg(test)]
    pub(in crate::studio) fn focus_formation_preview(&mut self) -> Result<()> {
        self.focus_component();
        let defs = fx::definitions(&self.doc)?;
        let (i, c) = defs
            .iter()
            .enumerate()
            .find(|(_, q)| q.formation.is_some())
            .context("作品没有队形片段")?;
        self.ride.component.row = i;
        self.ride.component.formation.begin(c, self.tick);
        self.message = "分合与转场 · 金色组心 · 青色位置 · 拖时间条调整节奏".into();
        Ok(())
    }
}
