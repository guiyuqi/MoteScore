//! Master lanes are a layout hint. Every block references the original
//! pattern ID. Overlaps play in parallel, even when blocks share a lane.
use super::*;
use egui::Button;

pub(super) fn lanes(doc: &Scene) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = vec![];
    for (i, c) in doc.clips.iter().enumerate() {
        if c.lane != 0
            && let Some(row) = rows.iter_mut().find(|row| {
                doc.clips[row[0]].lane == c.lane
                    && row.iter().all(|&j| {
                        let d = &doc.clips[j];
                        c.start >= d.end() || d.start >= c.end()
                    })
            })
        {
            row.push(i);
        } else {
            rows.push(vec![i]);
        }
    }
    rows
}
impl Flow {
    pub(super) fn lane_for(&self, i: usize) -> Result<u32> {
        let lane = self.doc.clips[i].lane;
        if lane != 0 {
            return Ok(lane);
        }
        (1..=64)
            .find(|v| !self.doc.clips.iter().any(|c| c.lane == *v))
            .context("没有空闲轨道")
    }
    pub(super) fn splice(&mut self, other: Option<&str>, split: bool) -> Result<()> {
        ensure!(self.doc.clips.len() < MAX_CLIPS, "最多 64 个片段");
        let i = self.selected;
        let mut a = self.doc.clips[i].clone();
        a.lane = self.lane_for(i)?;
        let mut b = a.clone();
        if split {
            ensure!(
                a.repeats == 1 && self.tick > a.start && self.tick < a.end(),
                "请在单次片段内部切分"
            );
            let delta = self.tick - a.start;
            a.length = delta;
            a.window = None;
            b.first += delta;
            b.length -= delta;
            b.start = self.tick;
            a.trim_keys(0);
            b.trim_keys(delta as i32);
            if let Some(l) = &mut b.link {
                l.offset += delta as i32;
            }
        } else {
            if let Some(id) = other {
                self.load_pattern(id)?;
                let src = &self.lib[id];
                b = Clip::new(id, src.duration());
                b.label = src.label.clone();
                b.lane = a.lane;
            }
            b.link = None;
            b.start = a.end();
            ensure!(b.end() <= MAX_TIME, "片段超过 72000 tick");
        }
        b.window = None;
        self.doc.duration_ticks = self.doc.duration_ticks.max(b.end());
        self.stop(b.start);
        self.listen.promote(i, a.lane);
        self.listen.inserting(i + 1);
        self.doc.clips[i] = a;
        self.doc.clips.insert(i + 1, b);
        self.clear_batch();
        self.selected += 1;
        self.lab.reveal_selection = true;
        self.reveal(self.tick);
        self.note = "片段引用同一份 Pattern。重叠时自动分行，并在主轨一起播放。".into();
        Ok(())
    }
    pub(super) fn pattern_ui(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.colored_label(MINT, "Pattern    /    拼接主轨");
        let c = &mut self.doc.clips[self.selected];
        let split = c.repeats == 1 && self.tick > c.start && self.tick < c.end();
        ui.horizontal(|ui| {
            ui.label("轨道");
            ui.add(egui::DragValue::new(&mut c.lane).range(0..=64))
                .on_hover_text("0 独立成行，编号相同的片段排在同一行，重叠时分行。");
            ui.label("吸附");
            egui::ComboBox::from_id_salt("pattern-snap")
                .width(66.)
                .selected_text(format!("{} t", self.lab.snap.max(1)))
                .show_ui(ui, |ui| {
                    for v in [1, 2, 5, 10, 20] {
                        ui.selectable_value(&mut self.lab.snap, v, format!("{v} t"));
                    }
                });
        });
        ui.horizontal(|ui| {
            if ui
                .button("单段独奏")
                .on_hover_text("仅渲染这个片段。整轨独奏请右键轨道灯。")
                .clicked()
            {
                let mut doc = self.doc.clone();
                for (j, clip) in doc.clips.iter_mut().enumerate() {
                    clip.enabled = j == self.selected;
                }
                self.lab.solo = Some(doc);
                self.simulation = Simulation::default();
                self.toggle_render();
                self.tick = self.doc.clips[self.selected].start;
                self.play();
            }
            if ui.button("接续副本").on_hover_text("Ctrl+D").clicked() {
                let r = self.splice(None, false);
                self.message(r);
            }
            if ui
                .add_enabled(split, Button::new("切分"))
                .on_hover_text("Ctrl+B")
                .on_disabled_hover_text("把播放头放到未重复的片段内部")
                .clicked()
            {
                let r = self.splice(None, true);
                self.message(r);
            }
        });
        let mut ids = self
            .project
            .as_ref()
            .map(|p| p.effects.clone())
            .unwrap_or_else(|| BUILTINS.iter().map(|(id, _, _)| id.to_string()).collect());
        ids.extend(self.lib.keys().cloned());
        ids.sort();
        ids.dedup();
        if self.lab.next.is_empty() {
            self.lab.next = self.doc.clips[self.selected].effect.clone();
        }
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("join-pattern")
                .width(158.)
                .selected_text(&self.lab.next)
                .show_ui(ui, |ui| {
                    for key in ids {
                        ui.selectable_value(&mut self.lab.next, key.clone(), key);
                    }
                });
            if ui.button("接到末尾").clicked() {
                let r = self.splice(Some(&self.lab.next.clone()), false);
                self.message(r);
            }
        });
    }
}
