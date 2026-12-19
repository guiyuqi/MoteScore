//! Event membership, relative starts and step changes in the time inspector.
use super::*;
use egui::{Button, DragValue};
use mcfx::scene::{Cue, QualityKey};

fn label(q: Option<Quality>) -> &'static str {
    match q {
        None => "基础",
        Some(Quality::Balanced) => "均衡",
        Some(Quality::High) => "精细",
        Some(Quality::Economy) => "性能",
    }
}
impl Flow {
    pub(super) fn resonance(&mut self) -> Result<()> {
        let doc = Scene::parse(RESONANCE)?;
        let lib = doc.load(builtin)?;
        self.project = None;
        self.reset(doc, lib, Step::Time);
        self.note = "共鸣    ·    拖动事件组，或点「分段画质」查看 35 t 前后的细节。".into();
        Ok(())
    }
    pub(super) fn time_tabs(&mut self, ui: &mut Ui) -> bool {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding.x = 6.;
            for (n, text) in ["片段", "事件", "分段画质", "自动化", "阶段"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.lab.panel, n, *text);
            }
        });
        match self.lab.panel {
            1 => {
                ui.separator();
                let r = self.cue_ui(ui);
                if let Err(e) = r {
                    self.error = Some(format!("{e:#}"));
                }
            }
            2 => {
                ui.separator();
                self.keys_ui(ui);
            }
            3 => {
                ui.separator();
                self.automation_ui(ui);
            }
            4 => self.stage_ui(ui),
            _ => return false,
        }
        true
    }
    fn add_cue(&mut self, copy: Option<&Cue>) -> Result<()> {
        let id = (1..=65)
            .map(|n| format!("cue{n}"))
            .find(|id| !self.doc.cues.iter().any(|c| &c.id == id))
            .unwrap();
        let mut doc = self.doc.clone();
        let mut selected = self.selected;
        let (tick, label) = if let Some(cue) = copy {
            let members = doc.members(&cue.id);
            ensure!(
                !members.is_empty() && doc.clips.len() + members.len() <= MAX_CLIPS,
                "需要有成员且复制后不超过 64 片段"
            );
            let lo = doc.cue_bounds(&cue.id)?[0];
            let tick = self.tick.max(lo);
            selected = doc.clips.len();
            for i in members {
                let mut c = doc.clips[i].clone();
                let link = c.link.as_mut().unwrap();
                link.cue = id.clone();
                c.start = tick.checked_add_signed(link.offset).context("复制越界")?;
                doc.duration_ticks = doc.duration_ticks.max(c.end());
                doc.clips.push(c);
            }
            (
                tick,
                format!("{} 副本", cue.label.chars().take(120).collect::<String>()),
            )
        } else {
            (self.tick, format!("事件 {}", doc.cues.len() + 1))
        };
        doc.cues.push(Cue {
            id: id.clone(),
            label,
            tick,
            window: None,
        });
        if copy.is_none() {
            let offset = doc.clips[selected].start as i32 - tick as i32;
            doc.bind(selected, &id, offset)?;
        }
        doc.validate(&self.lib)?;
        self.doc = doc;
        self.selected = selected;
        self.lab.cue = Some((selected, id));
        Ok(())
    }
    fn cue_ui(&mut self, ui: &mut Ui) -> Result<()> {
        let i = self.selected;
        if ui
            .button("在播放头新建事件并关联此片段")
            .on_hover_text("保留原来的出场时刻，自动计算相对偏移。")
            .clicked()
        {
            self.add_cue(None)?;
        }
        let clip = &self.doc.clips[i];
        let Some(first) = self.doc.cues.first() else {
            ui.label("让多个片段跟随同一时刻，再分别设定提前或延迟的时间。");
            return Ok(());
        };
        let mut id = self
            .lab
            .cue
            .as_ref()
            .filter(|(j, id)| *j == i && self.doc.cues.iter().any(|q| q.id == *id))
            .map(|(_, id)| id.clone())
            .or_else(|| clip.link.as_ref().map(|l| l.cue.clone()))
            .unwrap_or_else(|| first.id.clone());
        let name = |q: &Cue| format!("{} t    {}", q.tick, q.label);
        egui::ComboBox::from_id_salt("master-event")
            .width(ui.available_width() - 6.)
            .selected_text(name(self.doc.cues.iter().find(|q| q.id == id).unwrap()))
            .show_ui(ui, |ui| {
                for q in &self.doc.cues {
                    ui.selectable_value(&mut id, q.id.clone(), name(q));
                }
            });
        self.lab.cue = Some((i, id.clone()));
        let idx = self.doc.cues.iter().position(|q| q.id == id).unwrap();
        let cue = self.doc.cues[idx].clone();
        if let Some(l) = clip.link.as_ref().filter(|l| l.cue == id) {
            let mut offset = l.offset;
            let changed = ui
                .horizontal(|ui| {
                    ui.label("片段偏移");
                    let r = ui.add(
                        DragValue::new(&mut offset)
                            .range(
                                -(cue.tick as i32)
                                    ..=(self.doc.duration_ticks - clip.span()) as i32
                                        - cue.tick as i32,
                            )
                            .suffix(" t"),
                    );
                    if ui.small_button("同步").clicked() {
                        offset = 0;
                    }
                    r.changed() || offset != l.offset
                })
                .inner;
            if changed {
                self.doc.bind(i, &id, offset)?;
            }
            if ui.link("解除此片段的关联").clicked() {
                self.doc.clips[i].link = None;
            }
        } else {
            let offset = clip.start as i32 - cue.tick as i32;
            let mut bind = None;
            ui.horizontal(|ui| {
                if ui.button("原位关联").clicked() {
                    bind = Some(offset);
                }
                if ui.button("同步出场").clicked() {
                    bind = Some(0);
                }
            });
            if let Some(offset) = bind {
                self.doc.bind(i, &id, offset)?;
            }
        }
        section(ui, "整组编排");
        ui.add(
            egui::TextEdit::singleline(&mut self.doc.cues[idx].label)
                .char_limit(128)
                .hint_text("事件名称"),
        );
        let [lo, hi] = self.doc.cue_bounds(&id)?;
        let mut tick = cue.tick;
        let [a, b] = cue.window.unwrap_or([lo, hi]);
        if ui
            .horizontal(|ui| {
                ui.label("事件时刻");
                let r = ui.add(DragValue::new(&mut tick).range(a..=b).suffix(" t"));
                if ui.link("定位").clicked() {
                    self.stop(tick);
                }
                r.changed()
            })
            .inner
        {
            self.doc.move_cue(&id, tick)?;
        }
        let mut movable = cue.window.is_some();
        let w = &mut self.doc.cues[idx].window;
        if ui.checkbox(&mut movable, "允许整组自动错峰").changed() {
            *w = movable.then_some([tick.saturating_sub(5).max(lo), (tick + 5).min(hi)]);
        }
        if let Some([a, b]) = w {
            ui.horizontal(|ui| {
                ui.label("最早");
                ui.add(DragValue::new(a).range(lo..=tick));
                ui.label("最晚");
                ui.add(DragValue::new(b).range(tick..=hi));
            });
        }
        let members = self.doc.members(&id);
        for &j in &members {
            let c = &self.doc.clips[j];
            let text = format!(
                "{} t   {}   {:+} t",
                c.start,
                self.name(j),
                c.start as i32 - tick as i32
            );
            if ui
                .selectable_label(i == j, RichText::new(text).color(hue(j)))
                .clicked()
            {
                self.selected = j;
            }
        }
        let mut copy = false;
        ui.horizontal(|ui| {
            copy = ui
                .add_enabled(!members.is_empty(), Button::new("复制整组到播放头"))
                .clicked();
            if ui
                .button("解散")
                .on_hover_text("保留全部片段和原来的时刻")
                .clicked()
            {
                for &j in &members {
                    self.doc.clips[j].link = None;
                }
                self.doc.cues.remove(idx);
            }
        });
        if copy {
            self.add_cue(Some(&cue))?;
        }
        ui.colored_label(
            DIM,
            "拖动色条移动整组。负偏移提前出场，正偏移延后。未勾选时仅允许手动移动。",
        );
        Ok(())
    }
    fn keys_ui(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let c = &mut self.doc.clips[i];
        let local = self.tick.saturating_sub(c.start).min(c.span() - 1);
        let t = local % c.length;
        let cycle = c.start + local - t;
        let active = (c.start..c.end()).contains(&self.tick);
        let mut jump = None;
        ui.horizontal(|ui| {
            ui.label("基础画质");
            egui::ComboBox::from_id_salt("base-q")
                .selected_text(c.quality.map_or("沿用源", |q| label(Some(q))))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut c.quality, None, "沿用源");
                    for q in [Quality::High, Quality::Balanced, Quality::Economy] {
                        ui.selectable_value(&mut c.quality, Some(q), label(Some(q)));
                    }
                });
        });
        if active {
            ui.colored_label(
                MINT,
                format!(
                    "片段内 {t} t    ·    当前 {}",
                    c.quality_at(t).map_or("沿用源", |q| label(Some(q)))
                ),
            );
        } else if ui.link("播放头在片段外，定位到片段开头").clicked() {
            jump = Some(c.start);
        }
        ui.add_enabled_ui(active, |ui| {
            ui.label("从播放头开始切换为");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for quality in [
                    Some(Quality::High),
                    Some(Quality::Balanced),
                    Some(Quality::Economy),
                    None,
                ] {
                    if ui.button(label(quality)).clicked() {
                        c.set_key(QualityKey { tick: t, quality });
                    }
                }
            });
        });
        section(ui, "画质节点    ·    按单次片段计时");
        let mut remove = None;
        for (j, k) in c.quality_keys.iter().enumerate() {
            ui.push_id(j, |ui| {
                ui.horizontal(|ui| {
                    if ui.link(format!("+{} t", k.tick)).clicked() {
                        jump = Some(cycle + k.tick);
                    }
                    ui.label(format!(
                        "{}    ·    全局 {} t",
                        label(k.quality),
                        cycle + k.tick
                    ));
                    if ui.small_button("移除").clicked() {
                        remove = Some(j);
                    }
                })
            });
        }
        if let Some(j) = remove {
            c.quality_keys.remove(j);
        }
        let link = c.link.clone();
        let keys = c.quality_keys.clone();
        if let Some(link) = link
            && ui.button("复制到同事件的等长片段").clicked()
        {
            let mut count = 0;
            for j in self.doc.members(&link.cue) {
                if j != i && self.doc.clips[j].length == self.doc.clips[i].length {
                    self.doc.clips[j].quality_keys = keys.clone();
                    count += 1;
                }
            }
            self.note = format!("已同步 {count} 个片段的节点。Ctrl+Z 可撤销。");
        }
        ui.colored_label(DIM,"节点保持到下一次切换，重复播放时从头计算。选「基础」恢复片段画质。智能预算只调整基础档。");
        if let Some(t) = jump {
            self.stop(t);
        }
    }
}

#[test]
fn split_and_clone_preserve_clocks_and_survive_undo() -> Result<()> {
    let dir = test_directory("linked")?;
    let mut f = Flow::start(dir.clone(), None)?;
    f.resonance()?;
    let original = f.doc.clone();
    f.stop(40);
    f.splice(None, true)?;
    assert_eq!(f.doc.clips[1].first, 40);
    assert_eq!(f.doc.clips[1].link.as_ref().unwrap().offset, 40);
    assert_eq!(f.doc.clips[1].quality_at(0), Some(Quality::Economy));
    f.doc.validate(&f.lib)?;
    let cue = f.doc.cues[0].clone();
    f.stop(180);
    f.add_cue(Some(&cue))?;
    assert_eq!(f.doc.clips.len(), 16);
    assert_eq!(f.doc.duration_ticks, 280);
    f.doc.validate(&f.lib)?;
    f.record(original.clone(), false);
    f.history(true);
    assert_eq!(f.doc, original);
    fs::remove_dir_all(&dir)?;
    Ok(())
}
