use super::*;
use mcfx::effect::ParticleTrace;

pub(super) fn op_title(v: &Value) -> &'static str {
    behavior::OPS
        .iter()
        .find(|(op, _, _)| v["kind"] == *op)
        .map_or("行为", |o| o.1)
}
fn coord(p: [f64; 3]) -> String {
    format!("{:.2}  {:.2}  {:.2}", p[0], p[1], p[2])
}
impl Studio {
    pub(in crate::studio) fn motion_open(&self) -> bool {
        self.tab == Tab::Emit
            && self.channels.page == 1
            && self.emitter_active()
            && self.doc["emitters"][self.selected]["emission"]["mode"] != "native"
    }
    pub(in crate::studio) fn motion_dragging(&self) -> bool {
        self.channels.drag.is_some()
    }
    pub(in crate::studio) fn motion_trace(&self) -> Option<ParticleTrace> {
        if !self.motion_open() {
            return None;
        }
        let id = self.doc["emitters"][self.selected]["id"].as_str()?;
        if let Some((layer, t, k)) = &self.channels.pinned
            && layer == id
            && let Some(trace) = self.effect.particle_trace(id, *t, *k)
        {
            return Some(trace);
        }
        let life = self.doc["emitters"][self.selected]["emission"]["trail_ticks"].as_u64()? as u32;
        let t = self
            .effect
            .next_emission(id, self.tick.saturating_sub(life / 2))?;
        self.effect.particle_trace(id, t, 0)
    }
    pub(in crate::studio) fn motion_pick(&mut self, p: egui::Pos2, rect: egui::Rect) -> bool {
        let mut best = 14.;
        let mut choice = None;
        for (i, l) in self.doc["emitters"].as_array().unwrap().iter().enumerate() {
            if l["emission"]["enabled"] != true {
                continue;
            }
            let id = l["id"].as_str().unwrap();
            if let Some((t, k, d)) = self.effect.pick_trace(id, self.tick, |v| {
                self.camera.project(rect, v.map(|x| x as f32)).0.distance(p)
            }) && d < best
            {
                best = d;
                choice = Some((i, id.to_owned(), t, k));
            }
        }
        let Some((i, id, t, k)) = choice else {
            return false;
        };
        self.running = false;
        if i != self.selected {
            self.channels = Default::default();
            self.focus_node(Node::Layer(i));
        }
        self.channels.pinned = Some((id, t, k));
        self.channels.page = 1;
        if !self.tempo_open()
            || self.doc["emitters"][i]["emission"]["behaviors"][self.channels.behavior]["kind"]
                != "guide"
        {
            self.channels.detail = 1;
        }
        self.message = format!("锁定第 {t} 刻脱离的第 {} 颗粒子 · 拖动下方年龄标尺", k + 1);
        true
    }
    pub(super) fn probe_panel(&mut self, ui: &mut Ui) {
        let l = &self.doc["emitters"][self.selected];
        let id = l["id"].as_str().unwrap().to_owned();
        if let Some((requested, accepted, peak)) = self.effect.release_totals(&id) {
            ui.label(format!("已释放 {accepted}/{requested}  · 峰值 {peak}"));
            if requested > accepted {
                ui.colored_label(
                    Color32::GOLD,
                    format!("预算跳过 {} 条轨迹", requested - accepted),
                );
            }
        }
        let Some(tr) = self.motion_trace() else {
            ui.label("暂无轨迹，请检查开关和发射预算。");
            return;
        };
        let t = tr.released;
        let last = tr.path.len() as u32 - 1;
        let mut age = self.tick.saturating_sub(t).min(last);
        let pinned = self
            .channels
            .pinned
            .as_ref()
            .is_some_and(|(s, b, k)| s == &id && *b == t && *k == tr.ordinal);
        ui.horizontal(|ui| {
            if button(
                ui,
                if pinned {
                    "解除锁定"
                } else {
                    "锁定此粒"
                },
            ) {
                self.channels.pinned = (!pinned).then(|| (id.clone(), t, tr.ordinal));
                self.channels.isolate = false;
            }
            if button(ui, "重播这批") {
                self.channels.pinned = Some((id.clone(), t, tr.ordinal));
                self.channels.isolate = true;
                self.jump(t);
                self.running = true;
                self.time = std::time::Instant::now();
            }
        });
        if ui
            .checkbox(&mut self.channels.isolate, "仅看同批轨迹")
            .changed()
            && self.channels.isolate
        {
            self.channels.pinned = Some((id.clone(), t, tr.ordinal));
        }
        ui.colored_label(
            MINT,
            format!("出生 {} t  ·  脱离 {t} t  ·  #{}", tr.birth, tr.ordinal + 1),
        );
        if self.tick < t || self.tick > t + last {
            ui.colored_label(DIM, "播放头在轨迹外，显示最近端点");
        }
        if ui
            .add(egui::Slider::new(&mut age, 0..=last).text("年龄"))
            .changed()
        {
            self.channels.pinned = Some((id.clone(), t, tr.ordinal));
            self.jump(t + age);
        }
        ui.label(format!(
            "寿命 {} t  ·  剩余 {} t",
            tr.life,
            tr.life - 1 - age
        ));
        if last + 1 < tr.life {
            ui.colored_label(
                Color32::GOLD,
                format!("作品末尾截去 {} 刻", tr.life - last - 1),
            );
        }
        let j = age as usize;
        let v = if j + 1 < tr.path.len() {
            std::array::from_fn(|i| tr.path[j + 1][i] - tr.path[j][i])
        } else {
            [0.; 3]
        };
        for (text, x) in [
            ("出生", tr.origin),
            ("脱离", tr.path[0]),
            ("当前", tr.path[j]),
            ("末点", *tr.path.last().unwrap()),
            ("位移", v),
        ] {
            ui.label(format!("{text}   {}", coord(x)));
        }
        ui.label(format!("力场加速度   {:.4?}", tr.forces[j]));
        ui.colored_label(DIM, "本刻生效 · 点击检查行为");
        for &i in &tr.active[j] {
            let b = &self.doc["emitters"][self.selected]["emission"]["behaviors"][i];
            if ui
                .selectable_label(i == self.channels.behavior, op_title(b))
                .clicked()
            {
                self.channels.behavior = i;
                self.channels.detail = 0;
            }
        }
        ui.label("金色为已走过的轨迹，青色为后续轨迹。箭头显示下一步位移和外部力场方向。");
    }
    pub(in crate::studio) fn isolated_batch(&self) -> Option<(&str, u32)> {
        if !self.motion_open() || !self.channels.isolate {
            return None;
        }
        let (id, t, _) = self.channels.pinned.as_ref()?;
        (self.doc["emitters"][self.selected]["id"] == *id).then_some((id, *t))
    }
}
