//! Animation library. Clips copy curves, never geometry, emission schedules or pivot.
use super::{DIM, MINT, Studio, Track, accent, animation::TRACKS};
use anyhow::{Result, ensure};
use eframe::egui::{self, Color32};
use serde_json::{Value, json};

impl Track {
    fn field(self) -> &'static str {
        match self {
            Self::Reveal => "reveal",
            Self::Density => "density",
            Self::Translation => "translation",
            Self::Rotation => "rotation_deg",
            Self::Scale => "scale",
            Self::Radius => "radius",
            Self::Color => "color",
            Self::Size => "size",
            Self::Rate => "rate",
            Self::LaunchSpeed => "speed",
            Self::Cone => "cone_deg",
            Self::Morph => "morph",
        }
    }
}
fn tick(key: &Value) -> u32 {
    key["tick"].as_u64().unwrap() as u32
}
fn ease(key: &Value) -> &str {
    key["easing"].as_str().unwrap_or("linear")
}

// Restrict a curve to a closed interval. A fragment of a non-linear easing
// is generally not the same easing scaled to fewer ticks. Only sample those
// fragments, preserving all other keys and tangents as authored.
fn window(track: Track, l: &Value, lo: u32, hi: u32) -> Vec<Value> {
    let keys = track.keys(l);
    if keys.is_empty() {
        let v = track.value(l, lo);
        let mut out = vec![json!({"tick":lo,"value":v})];
        if lo != hi {
            out.push(json!({"tick":hi,"value":v}));
        }
        return out;
    }
    let mut times = vec![lo, hi];
    times.extend(keys.iter().map(tick).filter(|t| *t >= lo && *t <= hi));
    for pair in keys.windows(2) {
        let (a, b) = (tick(&pair[0]), tick(&pair[1]));
        if (a < lo || b > hi) && !matches!(ease(&pair[0]), "linear" | "step") {
            times.extend(a.max(lo)..b.min(hi));
        }
    }
    times.sort_unstable();
    times.dedup();
    if track == Track::Morph {
        // Preserve nonlinear cuts tick-for-tick within the 128-key source limit.
        if times.len() > 128 {
            return vec![];
        }
        let s = super::sculpt::settings(l);
        return times.into_iter().map(|t| json!(s.pose(t))).collect();
    }
    let values = mcfx::effect::track_samples(track.binding(l), times.iter().copied()).unwrap();
    times
        .into_iter()
        .zip(values)
        .map(|(t, v)| {
            let i = keys.partition_point(|k| tick(k) <= t);
            let prev = i.checked_sub(1).map(|j| &keys[j]);
            let mut key = prev
                .filter(|k| tick(k) == t)
                .cloned()
                .unwrap_or_else(|| json!({"tick":t,"value":v}));
            if let Some(a) = prev
                && let Some(b) = keys.get(i)
            {
                let cut = tick(a) < lo || tick(b) > hi;
                if cut && ease(a) != "step" {
                    key["easing"] = json!("linear");
                } else if tick(a) < t {
                    key["easing"] = json!(ease(a));
                }
            }
            key
        })
        .collect()
}

fn capture(node: &Value, label: &str, range: [u32; 2], only: Option<Track>) -> Result<Value> {
    let [start, end] = range;
    ensure!(
        !label.trim().is_empty() && start < end,
        "请填写名称并选择至少两个 tick"
    );
    let mut tracks = json!({});
    for tr in TRACKS {
        if only.is_some_and(|t| t != tr) || tr.keys(node).is_empty() {
            continue;
        }
        let mut keys = window(tr, node, start, end);
        ensure!(
            !keys.is_empty(),
            "裁切后的曲面超过 128 帧，请沿原关键帧截取"
        );
        for k in &mut keys {
            k["tick"] = json!(tick(k) - start);
        }
        tracks[tr.field()] = json!({"keyframes":keys});
    }
    ensure!(
        !tracks.as_object().unwrap().is_empty(),
        "所选轨道还没有关键帧"
    );
    Ok(json!({"label":label.trim(),"duration_ticks":end-start+1,"tracks":tracks}))
}

fn retime(binding: &Value, len: u32, reverse: bool) -> Vec<Value> {
    let src = binding["keyframes"].as_array().unwrap();
    let last = tick(src.last().unwrap());
    let span = len - 1;
    let scale = |t: u32, from: u32, to: u32| {
        ((u64::from(t) * u64::from(to) + u64::from(from / 2)) / u64::from(from)) as u32
    };
    let mut keys = src.clone();
    for k in &mut keys {
        k["tick"] = json!(scale(tick(k), last, span));
    }
    // If compression merges ticks, resample the destination instead of silently
    // choosing one of several source keys. Both endpoints are exact.
    if keys.windows(2).any(|w| tick(&w[0]) == tick(&w[1])) {
        if src[0].get("net").is_some() {
            return vec![];
        }
        let values =
            mcfx::effect::track_samples(binding, (0..len).map(|t| scale(t, span, last))).unwrap();
        keys = values
            .into_iter()
            .enumerate()
            .map(|(t, v)| json!({"tick":t,"value":v}))
            .collect();
    }
    if !reverse {
        return keys;
    }
    let mut result = Vec::new();
    for (i, k) in keys.iter().enumerate().rev() {
        let t = span - tick(k);
        let op = if i == 0 { "linear" } else { ease(&keys[i - 1]) };
        let flipped = match op {
            "ease_in" => "ease_out",
            "ease_out" => "ease_in",
            a => a,
        };
        let mut frame = k.clone();
        frame["tick"] = json!(t);
        frame["easing"] = json!(flipped);
        result.push(frame);
        if op == "step" && tick(k) > tick(&keys[i - 1]) + 1 {
            let mut frame = keys[i - 1].clone();
            frame["tick"] = json!(t + 1);
            frame["easing"] = json!("step");
            result.push(frame);
        }
    }
    result
}

#[derive(Clone, Copy)]
struct Placement {
    start: u32,
    len: u32,
    repeats: u32,
    reverse: bool,
    alternate: bool,
}
impl Placement {
    fn end(self) -> u32 {
        self.start + self.len * self.repeats - 1
    }
}
fn stamp(node: &mut Value, clip: &Value, p: Placement, duration: u32) -> Result<Track> {
    ensure!(
        p.len >= 2 && p.repeats >= 1 && p.end() < duration,
        "片段超出效果时长，请缩短片段、减少重复次数或提前起点"
    );
    let tracks: Vec<_> = TRACKS
        .into_iter()
        .filter(|tr| clip["tracks"].get(tr.field()).is_some())
        .collect();
    for tr in &tracks {
        ensure!(
            tr.supports(node),
            "当前对象不支持「{}」轨道，请改选目标或单独截取兼容轨道",
            tr.name()
        );
    }
    let mut bytes = 0;
    for &tr in &tracks {
        let mut out = vec![];
        // A constant prefix or suffix needs only the boundary key next to the
        // clip. Extra keys at timeline ends would prevent sliding a short pulse.
        if p.start > 0 {
            let first = tr
                .keys(node)
                .first()
                .map_or(p.start - 1, |k| tick(k).min(p.start - 1));
            out = window(tr, node, first, p.start - 1);
            ensure!(!out.is_empty(), "保留的曲面帧数超过限制");
        }
        let keys = retime(&clip["tracks"][tr.field()], p.len, p.reverse);
        let back = if p.alternate {
            retime(&clip["tracks"][tr.field()], p.len, !p.reverse)
        } else {
            vec![]
        };
        ensure!(
            !keys.is_empty() && (tr != Track::Morph || keys.len() * p.repeats as usize <= 128),
            "曲面帧重叠或多于 128 帧，请减少重复次数或改变时长"
        );
        for i in 0..p.repeats {
            for key in if p.alternate && i % 2 == 1 {
                &back
            } else {
                &keys
            } {
                let mut k = key.clone();
                k["tick"] = json!(p.start + i * p.len + tick(key));
                out.push(k);
            }
        }
        if p.end() + 1 < duration {
            let last = tr
                .keys(node)
                .last()
                .map_or(p.end() + 1, |k| tick(k).max(p.end() + 1));
            let tail = window(tr, node, p.end() + 1, last);
            ensure!(!tail.is_empty(), "保留的曲面帧数超过限制");
            out.extend(tail);
        }
        let binding = json!({"keyframes":out});
        bytes += serde_json::to_vec(&binding)?.len();
        ensure!(
            bytes <= super::MAX_DOCUMENT,
            "关键帧超过工程大小上限，请缩短片段"
        );
        tr.replace(node, binding);
    }
    Ok(tracks[0])
}
pub(super) struct Dialog {
    create: bool,
    label: String,
    range: [u32; 2],
    single: bool,
    pick: usize,
    place: Placement,
    stagger: u32,
    error: String,
}
fn library(doc: &Value) -> &[Value] {
    doc["clips"].as_array().map_or(&[], Vec::as_slice)
}
impl Studio {
    pub(super) fn open_clips(&mut self) {
        self.running = false;
        let n = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let lib = library(&self.doc);
        let len = lib
            .first()
            .map_or(n, |c| c["duration_ticks"].as_u64().unwrap() as u32);
        let tr = self.current_track();
        let keys = tr.keys(self.node().get(&self.doc));
        let range = if keys.len() >= 2 {
            [tick(&keys[0]), tick(keys.last().unwrap())]
        } else {
            [0, n - 1]
        };
        self.arrange.clips = Some(Dialog {
            create: lib.is_empty() && self.transfer.is_none(),
            label: format!("{} {}", tr.name(), lib.len() + 1),
            range,
            stagger: 0,
            single: true,
            pick: 0,
            place: Placement {
                start: self.tick.min(n.saturating_sub(len)),
                len,
                repeats: 1,
                reverse: false,
                alternate: false,
            },
            error: String::new(),
        });
    }
    fn add_clip(&mut self, clip: Value) -> Result<usize> {
        let count = library(&self.doc).len();
        ensure!(count < 128, "片段库已满，请先删除不用的片段");
        if self.doc.get("clips").is_none() {
            self.doc["clips"] = json!([]);
        }
        self.doc["clips"].as_array_mut().unwrap().push(clip);
        if let Some(before) = self
            .validate_edit()
            .map_err(|_| anyhow::anyhow!("{}", self.message))?
        {
            self.remember(before);
        }
        Ok(count)
    }
    fn apply_clip(&mut self, pick: usize, p: Placement, stagger: u32) -> Result<()> {
        let clip = library(&self.doc)[pick].clone();
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let mut next = self.doc.clone();
        let targets = self.selected_nodes();
        let end = p.end() + stagger * (targets.len() - 1) as u32;
        ensure!(end < duration, "片段超出时间范围");
        let mut bytes = 0;
        let mut tr = self.current_track();
        for (i, n) in targets.iter().enumerate() {
            let target = n.edit(&mut next);
            let placement = Placement {
                start: p.start + stagger * i as u32,
                ..p
            };
            tr = stamp(target, &clip, placement, duration)?;
            bytes += serde_json::to_vec(target)?.len();
            ensure!(bytes <= super::MAX_DOCUMENT, "批量写入将超过工程 4 MB 上限");
        }
        self.doc = next;
        if let Some(before) = self
            .validate_edit()
            .map_err(|_| anyhow::anyhow!("{}", self.message))?
        {
            self.remember(before);
        }
        self.show_animation(tr);
        self.jump(p.start);
        self.message = format!(
            "已应用「{}」   ·   {}–{} t   ·   关键帧可独立编辑，Ctrl+Z 撤销",
            clip["label"].as_str().unwrap(),
            p.start,
            end
        );
        Ok(())
    }
    pub(super) fn clip_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.arrange.clips.take() else {
            return;
        };
        let modal = egui::Modal::new("clips".into()).show(ctx, |ui| self.clip_contents(ui, &mut d));
        if !modal.inner && !modal.should_close() {
            self.arrange.clips = Some(d);
        }
    }
    fn clip_contents(&mut self, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
        let n = self.node();
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let mut close = false;
        let count = self.selected_nodes().len() as u32;
        ui.set_width(452.);
        ui.horizontal(|ui| {
            ui.heading("动画片段库");
            ui.colored_label(MINT, n.name(&self.doc));
        });
        ui.horizontal(|ui| {
            let was = d.create;
            ui.selectable_value(&mut d.create, false, "应用片段");
            ui.selectable_value(&mut d.create, true, "截取动画");
            if was != d.create {
                d.error.clear();
            }
            if count > 1 {
                ui.colored_label(
                    DIM,
                    if d.create {
                        "仅截取当前图层".to_owned()
                    } else {
                        format!("已选 {count} 层")
                    },
                );
            }
        });
        ui.separator();
        let mut add = None;
        if d.create {
            ui.horizontal(|ui| {
                ui.label("片段名称");
                ui.add(
                    egui::TextEdit::singleline(&mut d.label)
                        .desired_width(270.)
                        .char_limit(64),
                );
            });
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut d.single,
                    true,
                    format!("仅{}", self.current_track().name()),
                );
                ui.selectable_value(&mut d.single, false, "所有已有关键帧的轨道");
            });
            ui.horizontal(|ui| {
                for (t, prefix) in d.range.iter_mut().zip(["起点 ", "终点 "]) {
                    ui.add(
                        egui::DragValue::new(t)
                            .prefix(prefix)
                            .suffix(" t")
                            .range(0..=duration - 1),
                    );
                }
                if ui.button("全时段").clicked() {
                    d.range = [0, duration - 1];
                }
            });
            ui.colored_label(
                DIM,
                "包含起点和终点。保存到当前效果后，可在其他层、分组或整体上复用。",
            );
            if accent(ui, "收录片段") {
                match capture(
                    n.get(&self.doc),
                    &d.label,
                    d.range,
                    d.single.then_some(self.current_track()),
                ) {
                    Ok(clip) => add = Some(clip),
                    Err(e) => d.error = e.to_string(),
                }
            }
        } else {
            let lib = library(&self.doc);
            let mut remove = false;
            if lib.is_empty() {
                ui.label("本效果尚无片段。可截取当前动画，或从另一个效果复制。");
            } else {
                let mut idx = d.pick;
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("clip-picker")
                        .width(220.)
                        .truncate()
                        .selected_text(lib[idx]["label"].as_str().unwrap())
                        .show_ui(ui, |ui| {
                            for (i, c) in lib.iter().enumerate() {
                                ui.selectable_value(
                                    &mut idx,
                                    i,
                                    format!(
                                        "{}   ·   {} t",
                                        c["label"].as_str().unwrap(),
                                        c["duration_ticks"]
                                    ),
                                );
                            }
                        });
                    if ui
                        .button("复制片段")
                        .on_hover_text("打开另一效果后，可在片段库中粘贴")
                        .clicked()
                    {
                        self.transfer = Some(lib[idx].clone());
                    }
                    remove = ui
                        .button("删除")
                        .on_hover_text("保留已生成的关键帧，可撤销")
                        .clicked();
                });
                let c = &lib[idx];
                let length = c["duration_ticks"].as_u64().unwrap() as u32;
                if d.pick != idx {
                    d.pick = idx;
                    d.place.len = length;
                    d.place.repeats = 1;
                    d.error.clear();
                }
                let names = TRACKS
                    .iter()
                    .filter(|tr| c["tracks"].get(tr.field()).is_some())
                    .map(|tr| tr.name())
                    .collect::<Vec<_>>();
                ui.colored_label(DIM, format!("原长 {length} t   ·   {}", names.join("、")));
                let p = &mut d.place;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut p.start)
                            .prefix("起点 ")
                            .suffix(" t")
                            .range(0..=duration - 1),
                    );
                    if ui.button("播放头").clicked() {
                        p.start = self.tick;
                    }
                    ui.add(
                        egui::DragValue::new(&mut p.len)
                            .prefix("单次 ")
                            .suffix(" t")
                            .range(2..=72000),
                    );
                    if ui.button("原长").clicked() {
                        p.len = length;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut p.repeats)
                            .prefix("重复 ")
                            .suffix(" 次")
                            .range(1..=duration.div_ceil(2)),
                    );
                    ui.checkbox(&mut p.reverse, "倒放");
                    ui.checkbox(&mut p.alternate, "往返");
                    if ui.button("铺满余下时间").clicked() {
                        p.len = ((duration - p.start) / p.repeats).max(2);
                    }
                });
                if count > 1 {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut d.stagger)
                                .range(0..=duration - 1)
                                .prefix("逐层延迟 ")
                                .suffix(" t"),
                        );
                        ui.colored_label(DIM, "按时间轴从上到下排列");
                    });
                }
                let end = p.end() + d.stagger * (count - 1);
                let valid = end < duration;
                ui.colored_label(
                    if valid { MINT } else { Color32::LIGHT_RED },
                    format!("写入 {}–{end} t   ·   效果终点 {} t", p.start, duration - 1),
                );
                ui.colored_label(DIM,"只替换上述轨道在区间内的动画。应用后生成独立关键帧，片段库的改动不会影响已有动画。");
                if ui
                    .add_enabled_ui(valid, |ui| accent(ui, "应用并生成关键帧"))
                    .inner
                {
                    match self.apply_clip(idx, *p, d.stagger) {
                        Ok(()) => close = true,
                        Err(e) => d.error = e.to_string(),
                    }
                }
            }
            if remove {
                self.doc["clips"].as_array_mut().unwrap().remove(d.pick);
                if library(&self.doc).is_empty() {
                    self.doc.as_object_mut().unwrap().remove("clips");
                }
                self.finish_edit();
                self.open_clips();
                *d = self.arrange.clips.take().unwrap();
            }
            if let Some(c) = &self.transfer {
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("粘贴到本效果").clicked() {
                        add = Some(c.clone());
                    }
                    ui.colored_label(DIM, format!("已复制「{}」", c["label"].as_str().unwrap()));
                });
            }
        }
        if let Some(c) = add {
            let len = c["duration_ticks"].as_u64().unwrap() as u32;
            match self.add_clip(c) {
                Ok(idx) => {
                    d.create = false;
                    d.pick = idx;
                    d.error.clear();
                    d.place = Placement {
                        start: self.tick.min(duration.saturating_sub(len)),
                        len,
                        repeats: 1,
                        reverse: false,
                        alternate: false,
                    };
                    d.label = format!("片段 {}", idx + 2);
                }
                Err(e) => d.error = e.to_string(),
            }
        }
        if !d.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &d.error);
        }
        ui.separator();
        close |= ui.button("关闭").clicked();

        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{BLOOM, Effect, Node, ORRERY, pack, source_bytes};

    fn v(tr: Track, l: &Value, t: u32) -> f64 {
        tr.value(l, t).as_f64().unwrap()
    }

    #[test]
    fn constant_margins_do_not_pin_the_animation_to_timeline_ends() -> Result<()> {
        let mut target = json!({"source":{},"density":{"const":0.3}});
        let clip =
            json!({"tracks":{"density":{"keyframes":[{"tick":0,"value":0},{"tick":3,"value":1}]}}});
        stamp(
            &mut target,
            &clip,
            Placement {
                start: 5,
                len: 4,
                repeats: 1,
                reverse: false,
                alternate: false,
            },
            20,
        )?;
        let times = Track::Density
            .keys(&target)
            .iter()
            .map(tick)
            .collect::<Vec<_>>();
        assert_eq!(times, [4, 5, 8, 9]);
        for t in 0..20 {
            if !(5..=8).contains(&t) {
                assert_eq!(v(Track::Density, &target, t), 0.3);
            }
        }
        Ok(())
    }

    #[test]
    fn cropped_easings_preserve_every_other_tick_and_play_backwards() -> Result<()> {
        let src = json!({"source":{},"reveal":{"keyframes":[
            {"tick":0,"value":0,"easing":"ease_out"},
            {"tick":10,"value":1,"easing":"step"},
            {"tick":17,"value":0.4,"easing":"smooth"},
            {"tick":26,"value":1,"easing":"ease_in"},
            {"tick":35,"value":0.2}
        ]}});
        let clip = capture(&src, "片段", [3, 31], None)?;
        let tr = Track::Reveal;
        let mut target = json!({"source":{},"reveal":{"keyframes":[{"tick":0,"value":1,"easing":"smooth"},{"tick":73,"value":0}]}});
        let old = target.clone();
        stamp(
            &mut target,
            &clip,
            Placement {
                start: 5,
                len: 29,
                repeats: 2,
                reverse: true,
                alternate: false,
            },
            74,
        )?;
        for t in 0..74 {
            let expected = if (5..63).contains(&t) {
                v(tr, &src, 31 - (t - 5) % 29)
            } else {
                v(tr, &old, t)
            };
            assert!((v(tr, &target, t) - expected).abs() < 1e-10, "tick {t}");
        }
        let short = retime(&clip["tracks"]["reveal"], 3, false);
        assert_eq!(short.len(), 3);
        assert_eq!(short[0]["value"], tr.value(&src, 3));
        assert_eq!(short[2]["value"], tr.value(&src, 31));
        Ok(())
    }

    #[test]
    fn clips_travel_between_documents_and_stamp_as_one_edit() -> Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load(ORRERY)?;
        let clip = capture(&app.doc["groups"][0], "日轮", [6, 88], None)?;
        assert_eq!(clip["tracks"].as_object().unwrap().len(), 2);
        app.transfer = Some(clip.clone());
        app.load(BLOOM)?;
        let i = app.add_clip(app.transfer.clone().unwrap())?;
        let original = app.snapshot.clone();
        app.arrange.multi = vec![Node::Layer(0), Node::Layer(1)];
        let p = Placement {
            start: 5,
            len: 36,
            repeats: 2,
            reverse: false,
            alternate: false,
        };
        let undo = app.undo.len();
        assert!(app.apply_clip(i, p, 30).is_err());
        assert_eq!(app.snapshot, original);
        assert_eq!(app.undo.len(), undo);
        app.apply_clip(i, p, 10)?;
        assert_eq!(app.undo.len(), undo + 1);
        for tr in [Track::Rotation, Track::Scale] {
            let initial = &clip["tracks"][tr.field()]["keyframes"][0]["value"];
            for t in [5, 41] {
                for j in 0..2 {
                    let l = &app.doc["emitters"][j];
                    let key = tr.key(l, t + j as u32 * 10).unwrap();
                    assert_eq!(tr.keys(l)[key]["value"], *initial);
                }
            }
        }
        let data = source_bytes(&app.doc)?;
        let reopened = Effect::parse(&data)?;
        assert_eq!(reopened.frame(46)?, app.effect.frame(46)?);
        assert_eq!(
            pack::compile(&data, "fxclipped")?.stats["peak_sites"],
            reopened.counts.peak
        );
        app.history(true);
        assert_eq!(app.snapshot, original);
        app.history(true);
        assert!(!app.dirty());
        Ok(())
    }
    #[test]
    fn target_mismatch_is_atomic_and_root_and_group_can_share_scale() -> Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load(ORRERY)?;
        let p = Placement {
            start: 0,
            len: 49,
            repeats: 2,
            reverse: true,
            alternate: false,
        };
        let undo = app.undo.len();
        assert!(app.apply_clip(2, p, 0).is_err()); // Group cannot receive dust color
        assert_eq!(app.undo.len(), undo);
        assert!(!app.dirty());
        app.apply_clip(0, p, 0)?;
        app.focus_node(Node::Whole);
        app.apply_clip(0, p, 0)?;
        let src: Value = serde_json::from_slice(ORRERY)?;
        for t in 0..100 {
            let root = Track::Scale.value(&app.doc, t);
            let group = Track::Scale.value(&app.doc["groups"][0], t);
            if t <= p.end() {
                assert_eq!(root, group);
            } else {
                assert_eq!(root, Track::Scale.value(&src, t));
                assert_eq!(group, Track::Scale.value(&src["groups"][0], t));
            }
        }
        assert!(app.dirty());
        app.history(true);
        app.history(true);
        assert!(!app.dirty());
        Ok(())
    }

    #[test]
    fn emission_clip_can_play_backwards_without_replacing_the_shape_or_timing() -> Result<()> {
        let mut source: Value = serde_json::from_slice(crate::studio::RISE)?;
        let l = &mut source["emitters"][0];
        Track::Cone.put(l, 54, json!(30), true);
        let clip = capture(l, "上升", [20, 54], None)?;
        let mut target = l.clone();
        target["emission"]["timing"] = json!("pulse");
        let p = Placement {
            start: 80,
            len: 35,
            repeats: 1,
            reverse: true,
            alternate: false,
        };
        stamp(&mut target, &clip, p, 140)?;
        assert_eq!(target["source"], l["source"]);
        assert_eq!(target["emission"]["timing"], "pulse");
        for tr in [Track::Rate, Track::LaunchSpeed, Track::Cone] {
            assert!(clip["tracks"][tr.field()].is_object());
            for t in 0..35 {
                assert!((v(tr, &target, 80 + t) - v(tr, l, 54 - t)).abs() < 1e-8);
            }
        }
        let mut old = target.clone();
        old.as_object_mut().unwrap().remove("emission");
        let snapshot = old.clone();
        assert!(stamp(&mut old, &clip, p, 140).is_err());
        assert_eq!(old, snapshot);
        source["emitters"][0] = target;
        source["clips"] = json!([clip]);
        mcfx::effect::Effect::parse(&serde_json::to_vec(&source)?)?;
        Ok(())
    }
}

#[test]
fn morph_clip_is_cropped_reversed_and_alternated_without_losing_net() -> Result<()> {
    use super::{forms, sculpt};
    let mut src = forms::piece("上翅", 184, 0);
    forms::motion(&mut src, "振翅", 184);
    let clip = capture(&src, "折返", [65, 84], Some(Track::Morph))?;
    let mut dest = forms::piece("方片", 184, 1);
    let p = Placement {
        start: 10,
        len: 20,
        reverse: true,
        alternate: true,
        repeats: 2,
    };
    assert_eq!(stamp(&mut dest, &clip, p, 184)?, Track::Morph);
    let a = sculpt::settings(&src);
    let b = sculpt::settings(&dest);
    for t in 0..20 {
        for (x, y) in [(10 + t, 84 - t), (30 + t, 65 + t)] {
            let expected = a.pose(y);
            let actual = b.pose(x);
            for (p, q) in actual
                .net
                .iter()
                .flatten()
                .zip(expected.net.iter().flatten())
            {
                assert!((p - q).abs() < 1e-9);
            }
        }
    }
    let mut bad = super::layers::layer("ring", 184);
    assert!(stamp(&mut bad, &clip, p, 184).is_err());
    Ok(())
}
