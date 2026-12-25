//! Master selection, relative group moves and transient playback boundaries.
use super::*;
use std::collections::BTreeSet;
type Set = BTreeSet<usize>;

#[derive(Default)]
pub(super) struct Batch {
    pub ids: Set,
    pub auto: automation::Auto,
    pub edit_source: bool,
    pub blank: bool,
    pub last_click: Option<(usize, Pos2, f64)>,
    pub range: Option<[u32; 2]>,
    pub looping: bool,
    pub marking: bool,
    pub marquee: Option<(Pos2, Set)>,
    anchor: Option<usize>,
    drag: Option<GroupDrag>,
}
struct GroupDrag {
    scene: Scene,
    moving: Set,
    lead: usize,
    origin: f32,
}
impl Flow {
    pub(super) fn chosen(&self, i: usize) -> bool {
        self.selected == i
            || (self.batch.ids.contains(&self.selected) && self.batch.ids.contains(&i))
    }
    pub(super) fn selection(&self) -> Set {
        (0..self.doc.clips.len())
            .filter(|&i| self.chosen(i))
            .collect()
    }
    pub(super) fn select(&mut self, i: usize, m: egui::Modifiers) {
        let mut set = self.selection();
        if m.shift {
            let anchor = self.batch.anchor.unwrap_or(self.selected);
            let order: Vec<_> = patterns::lanes(&self.doc)
                .into_iter()
                .flat_map(|mut row| {
                    row.sort_by_key(|&j| self.doc.clips[j].start);
                    row
                })
                .collect();
            let a = order.iter().position(|&j| j == anchor).unwrap_or(0);
            let b = order.iter().position(|&j| j == i).unwrap_or(a);
            if !m.ctrl && !m.command {
                set.clear();
            }
            set.extend(order[a.min(b)..=a.max(b)].iter().copied());
        } else if m.ctrl || m.command {
            if set.len() > 1 && set.remove(&i) {
                self.selected = *set.last().unwrap();
                self.batch.ids = set;
                return;
            }
            set.insert(i);
            self.batch.anchor = Some(i);
        } else {
            set = Set::from([i]);
            self.batch.anchor = Some(i);
        }
        self.selected = i;
        self.batch.ids = set;
        self.lab.cue = None;
    }
    pub(super) fn clear_batch(&mut self) {
        self.batch.ids.clear();
        self.batch.anchor = None;
        self.batch.last_click = None;
        self.batch.drag = None;
        self.batch.marquee = None;
    }
    pub(super) fn remove_selection(&mut self) {
        let ids = self.selection();
        let n = ids.len();
        for i in ids.into_iter().rev() {
            self.selected = i;
            self.delete_clip();
        }
        self.clear_batch();
        if n > 1 {
            self.note = format!("已移除 {n} 段，Ctrl+Z 可一起撤销。");
        }
    }
    pub(super) fn duplicate_group(&mut self, append: bool) -> Result<()> {
        let ids = self.selection();
        ensure!(
            !ids.is_empty() && self.doc.clips.len() + ids.len() <= MAX_CLIPS,
            "复制后最多可有 64 段"
        );
        let mut d = self.doc.clone();
        let start = ids.iter().map(|&i| d.clips[i].start).min().unwrap();
        let end = ids.iter().map(|&i| d.clips[i].end()).max().unwrap();
        let step = if append { end - start } else { 0 };
        ensure!(end + step <= MAX_TIME, "副本将超出 72000 t");
        let mut new = Set::new();
        let mut lead = self.selected;
        for &i in &ids {
            if d.clips[i].lane == 0 {
                let n = (1..=64)
                    .find(|n| d.clips.iter().all(|c| c.lane != *n))
                    .context("没有空闲轨道")?;
                d.clips[i].lane = n;
            }
            let mut c = d.clips[i].clone();
            c.link = None;
            c.window = None;
            c.start += step;
            if i == self.selected {
                lead = d.clips.len();
            }
            new.insert(d.clips.len());
            d.clips.push(c);
        }
        d.duration_ticks = d.duration_ticks.max(end + step);
        d.validate(&self.lib)?;
        for i in ids {
            self.listen.promote(i, d.clips[i].lane);
        }
        self.selected = lead;
        self.doc = d;
        self.batch.ids = new;
        self.batch.anchor = Some(lead);
        if append {
            self.stop(start + step);
            self.reveal(start + step);
            self.lab.reveal_selection = true;
        }
        self.note = "副本保留相对时差，已解除与原事件的关联。".into();
        Ok(())
    }
    pub(super) fn begin_group(&mut self, i: usize, x: f32, copy: bool) -> Result<()> {
        if !self.chosen(i) {
            self.select(i, Default::default());
        }
        self.selected = i;
        if copy {
            self.duplicate_group(false)?;
        }
        let mut moving = self.selection();
        for j in moving.clone() {
            if let Some(link) = &self.doc.clips[j].link {
                moving.extend(self.doc.members(&link.cue));
            }
        }
        self.batch.drag = Some(GroupDrag {
            scene: self.doc.clone(),
            moving,
            lead: self.selected,
            origin: x,
        });
        self.running = false;
        Ok(())
    }
    pub(super) fn move_group(&mut self, p: Pos2, unit: f32) {
        let Some(d) = &self.batch.drag else { return };
        let grid = self.lab.snap.max(1) as f32;
        let anchor = d.scene.clips[d.lead].start as f32;
        let desired = (((anchor + (p.x - d.origin) / unit) / grid).round() * grid - anchor) as i32;
        let mut lo = i32::MIN;
        let mut hi = i32::MAX;
        let mut cues = BTreeSet::new();
        for &i in &d.moving {
            let c = &d.scene.clips[i];
            lo = lo.max(-(c.start as i32));
            hi = hi.min((d.scene.duration_ticks - c.end()) as i32);
            if let Some(l) = &c.link {
                cues.insert(l.cue.as_str());
            }
        }
        for cue in &d.scene.cues {
            if cues.contains(cue.id.as_str()) {
                let [a, b] = cue.window.unwrap_or([0, d.scene.duration_ticks - 1]);
                lo = lo.max(a as i32 - cue.tick as i32);
                hi = hi.min(b as i32 - cue.tick as i32);
            }
        }
        let delta = desired.clamp(lo, hi);
        let mut doc = d.scene.clone();
        if delta != 0 {
            for &i in &d.moving {
                let c = &mut doc.clips[i];
                c.start = c.start.saturating_add_signed(delta);
                c.window = None;
            }
            for cue in &mut doc.cues {
                if cues.contains(cue.id.as_str()) {
                    cue.tick = cue.tick.saturating_add_signed(delta);
                }
            }
        }
        self.doc = doc;
        self.note = format!(
            "一起移动 {} 段   ·   {delta:+} t   ·   保留相对时间和事件关联",
            d.moving.len()
        );
    }
    pub(super) fn end_group(&mut self) {
        self.batch.drag = None;
        self.batch.marquee = None;
    }
    pub(super) fn group_tools(&mut self, ui: &mut Ui) {
        let ids = self.selection();
        if ids.len() < 2 {
            return;
        }
        ui.horizontal(|ui| {
            ui.colored_label(MINT, format!("已选 {} 段", ids.len()));
            if ui.small_button("只留当前").clicked() {
                self.clear_batch();
            }
            if ui.small_button("复制").clicked() {
                let r = self.duplicate_group(true);
                self.message(r);
            }
            if ui.small_button("删除").clicked() {
                self.remove_selection();
            }
        });
        if self.selection() != ids {
            return;
        }
        ui.horizontal(|ui| {
            for (v, title) in [(true, "全部启用"), (false, "全部停用")] {
                if ui.small_button(title).clicked() {
                    for &i in &ids {
                        self.doc.clips[i].enabled = v;
                    }
                }
            }
            if ui.small_button("循环选区").clicked() {
                self.loop_selection();
            }
        });
        ui.separator();
    }
    pub(super) fn loop_selection(&mut self) {
        let ids = self.selection();
        if ids.is_empty() {
            return;
        }
        let a = ids.iter().map(|&i| self.doc.clips[i].start).min().unwrap();
        let b = ids.iter().map(|&i| self.doc.clips[i].end()).max().unwrap();
        self.batch.range = Some([a, b]);
        self.batch.looping = true;
        self.stop(a);
    }
    pub(super) fn toggle_range(&mut self) {
        if self.batch.range.is_none() {
            self.loop_selection();
        } else {
            self.batch.looping = !self.batch.looping;
        }
        if let Some([a, b]) = self.interval()
            && !(a..b).contains(&self.tick)
        {
            self.stop(a);
        }
    }
    pub(super) fn interval(&self) -> Option<[u32; 2]> {
        self.batch.range.filter(|&[a, b]| {
            self.batch.looping
                && a < b
                && b <= self.doc.duration_ticks
                && matches!(self.step, Step::Pick | Step::Time | Step::Place)
                && self.lab.solo.is_none()
        })
    }
    pub(super) fn advance_scene(&mut self, dt: u32) {
        if let Some([a, b]) = self.interval() {
            let elapsed = if (a..b).contains(&self.tick) {
                self.tick - a
            } else {
                0
            };
            self.tick = a + ((u64::from(elapsed) + u64::from(dt)) % u64::from(b - a)) as u32;
        } else {
            let t = self.tick.saturating_add(dt);
            if self.doc.looping {
                self.tick = t % self.doc.duration_ticks;
            } else if t >= self.doc.duration_ticks {
                self.stop(t);
            } else {
                self.tick = t;
            }
        }
    }
    pub(super) fn range_button(&mut self, ui: &mut Ui) {
        let text = match self.interval() {
            Some([a, b]) => format!("{a}–{b} t"),
            None => "循环 L".to_string(),
        };
        let r = ui
            .selectable_label(self.interval().is_some(), text)
            .on_hover_text("Shift 拖标尺设 A–B。L 开关，右键清除。未划区时循环选中片段。");
        if r.clicked() {
            self.toggle_range();
        }
        if r.secondary_clicked() {
            self.batch.range = None;
            self.batch.looping = false;
        }
    }
}
