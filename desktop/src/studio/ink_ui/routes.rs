use super::projection::{Mesh, material, mesh};
use super::*;
use eframe::egui::{Pos2, Rect, Response};
use mcfx::effect::{morph::patch, rig::Seam, weave::crossing};

use std::array::from_fn;

struct Patch {
    id: String,
    seam: Option<Seam>,
    mesh: Mesh,
}
pub(in crate::studio) struct Gesture {
    patches: Vec<Patch>,
    last: Pos2,
    parts: Vec<Section>,
    adjust: Option<(usize, usize, Uv, Vec<Uv>)>,
}
fn section(id: &str, q: Uv) -> Section {
    Section {
        surface: id.into(),
        path: vec![q],
        masks: vec![],
        domain: None,
    }
}
fn append(path: &mut Vec<Uv>, q: Uv) {
    if path.last() == Some(&q) {
        return;
    }
    if path.len() >= 256 {
        let end = *path.last().unwrap();
        *path = path.iter().step_by(2).copied().collect();
        path.push(end);
    }
    path.push(q);
}
impl Gesture {
    fn pick(&self, p: Pos2) -> Option<(usize, Uv)> {
        self.patches
            .iter()
            .enumerate()
            .filter_map(|(i, m)| m.mesh.pick(p).map(|(q, z)| (z, i, material(q))))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i, q)| (i, q))
    }
    fn sample(&mut self, p: Pos2, radius: f64) {
        let Some((i, q)) = self.pick(p) else { return };
        let b = &self.patches[i];
        if let Some((part, k, anchor, initial)) = &self.adjust {
            let s = &mut self.parts[*part];
            if s.surface != b.id {
                return;
            }
            let last = initial.len() - 1;
            for (j, (x, &y)) in s.path.iter_mut().zip(initial).enumerate() {
                if j == 0 || j == last {
                    continue;
                }
                let d = (initial[*k][0] - y[0]).hypot(initial[*k][1] - y[1]) / radius;
                let w = (1. - d * d).max(0.).powi(2);
                *x = material(from_fn(|k| (y[k] + w * (q[k] - anchor[k])).clamp(0., 1.)));
            }
            return;
        }
        let Some(last) = self.parts.last_mut() else {
            self.parts.push(section(&b.id, q));
            return;
        };
        if last.surface == b.id {
            append(&mut last.path, q);
            return;
        }
        let a = self.patches.iter().find(|a| a.id == last.surface).unwrap();
        if let Some((ea, eb, flip)) = crossing(&a.id, a.seam.as_ref(), &b.id, b.seam.as_ref()) {
            let u = *last.path.last().unwrap();
            if ea.distance(u) > 0.2 || eb.distance(q) > 0.2 {
                return;
            }
            let v = eb.parameter(q);
            let t = (ea.parameter(u) + if flip { 1. - v } else { v }) * 0.5;
            let end = material(ea.uv(t));
            let start = material(eb.uv(if flip { 1. - t } else { t }));
            append(&mut last.path, end);
            if last.path.len() == 1 {
                self.parts.pop();
            }
            let mut next = section(&b.id, start);
            append(&mut next.path, q);
            self.parts.push(next);
        }
    }
}

impl Studio {
    pub(in crate::studio) fn routes(&self) -> Vec<Route> {
        self.doc
            .get("routes")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }
    fn world_uv(&self, rect: Rect, id: &str, q: Uv) -> Option<Pos2> {
        let s = self.effect.surface(id)?;
        let p = self
            .effect
            .layer_map(id, self.tick)?
            .point(patch(&s.controls(self.tick), q));
        Some(self.camera.project(rect, p.map(|x| x as f32)).0)
    }
    pub(super) fn route_input(
        &mut self,
        r: &Response,
        pos: Option<Pos2>,
        down: bool,
        pressed: bool,
    ) {
        if pressed
            && r.hovered()
            && let Some(p) = pos
        {
            self.running = false;
            let patches = self.doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|l| {
                    let id = l["id"].as_str()?;
                    Some(Patch {
                        id: id.into(),
                        mesh: mesh(self, id, r.rect)?,
                        seam: l
                            .get("seam")
                            .and_then(|v| serde_json::from_value(v.clone()).ok()),
                    })
                })
                .collect::<Vec<_>>();
            let mut g = Gesture {
                patches,
                last: p,
                parts: vec![],
                adjust: None,
            };
            if let Some((id, q)) = g.pick(p) {
                if self.ink.pen == Pen::Adjust {
                    if let Some(current) = self.routes().get(self.ink.route) {
                        let mut dist = 22.;
                        for (i, part) in current
                            .parts
                            .iter()
                            .enumerate()
                            .filter(|(_, x)| x.surface == g.patches[id].id)
                        {
                            for (j, &uv) in part
                                .path
                                .iter()
                                .enumerate()
                                .skip(1)
                                .take(part.path.len().saturating_sub(2))
                            {
                                if let Some(pt) = self.world_uv(r.rect, &part.surface, uv)
                                    && pt.distance(p) < dist
                                {
                                    dist = pt.distance(p);
                                    g.adjust = Some((i, j, q, part.path.clone()));
                                }
                            }
                        }
                        g.parts = current.parts.clone();
                    }
                    if g.adjust.is_none() {
                        self.message = "请拖动选中纹路的内侧节点，接缝端点已锁定".into();
                        return;
                    }
                } else {
                    g.parts.push(section(&g.patches[id].id, q));
                }
                self.ink.gesture = Some(g);
            }
        }
        let Some(mut g) = self.ink.gesture.take() else {
            self.camera.navigate(r, self.invert_x);
            return;
        };
        if let Some(p) = pos {
            let steps = ((p.distance(g.last) / 3.).ceil() as usize).min(360);
            for k in 1..=steps {
                let point = g.last.lerp(p, k as f32 / steps as f32);
                if r.rect.contains(point) {
                    g.sample(point, self.ink.radius);
                }
            }
            g.last = p;
        }
        if down {
            self.ink.gesture = Some(g);
            return;
        }
        let mut routes = self.routes();
        let pen = &mut self.ink;
        if g.adjust.is_some() {
            if let Some(r) = routes.get_mut(pen.route) {
                r.parts = g.parts;
            }
        } else if matches!(pen.pen, Pen::Hide | Pen::Restore) {
            let Some(r) = routes.get_mut(pen.route) else {
                self.message = "请选择要遮挡的纹路".into();
                return;
            };
            for seg in g.parts {
                for part in r.parts.iter_mut().filter(|p| p.surface == seg.surface) {
                    part.masks.push(Mask {
                        path: seg
                            .path
                            .iter()
                            .map(|&q| part.domain.unwrap_or_default().map(q))
                            .collect(),
                        radius: pen.radius,
                        hardness: pen.hardness,
                        strength: pen.opacity,
                        restore: pen.pen == Pen::Restore,
                    });
                }
            }
        } else {
            g.parts.retain(|p| p.path.len() > 1);
            if g.parts.is_empty() {
                self.message = "按住左键拖过相连的曲面".into();
                return;
            }
            let first = g.parts[0].path[0];
            let first_id = g.parts[0].surface.clone();
            let last = g.parts.last_mut().unwrap();
            let end = last.path.last_mut().unwrap();
            if last.surface == first_id && (first[0] - end[0]).hypot(first[1] - end[1]) < 0.04 {
                *end = first;
            }
            let kind = match pen.pen {
                Pen::Brush => Kind::Brush,
                Pen::Erase => Kind::Erase,
                Pen::Gradient => Kind::Gradient,
                _ => Kind::Line,
            };
            let samples = if kind == Kind::Line {
                pen.route_samples.max(g.parts.len() * 2)
            } else {
                0
            };
            let serial = (1..)
                .find(|i| !routes.iter().any(|r| r.id == format!("path_{i}")))
                .unwrap();
            let style = Layer {
                kind,
                name: format!("纹路 {serial}"),
                samples,
                color: pen.palette[0],
                end: pen.palette[1],
                radius: pen.radius,
                hardness: pen.hardness,
                opacity: pen.opacity,
                ..Default::default()
            };
            pen.route = routes.len();
            routes.push(Route {
                id: format!("path_{serial}"),
                parts: g.parts,
                style,
                branch: None,
                adaptive: true,
            });
        }
        self.doc["routes"] = json!(routes);
        self.finish_edit();
    }
    pub(super) fn route_overlay(&self, ui: &Ui, r: &Response) {
        if self.running {
            return;
        }
        let painter = ui.painter_at(r.rect);
        if self.ink.guides {
            for l in self.doc["emitters"].as_array().unwrap() {
                let Some(id) = l["id"].as_str() else { continue };
                for edge in mcfx::effect::rig::Edge::ALL {
                    let pts = (0..=14)
                        .filter_map(|i| self.world_uv(r.rect, id, edge.uv(i as f64 / 14.)))
                        .collect::<Vec<_>>();
                    if pts.len() > 1 {
                        painter.add(egui::Shape::line(pts, (1., MINT.gamma_multiply(0.48))));
                    }
                }
            }
        }
        let show = |parts: &[Section], c: Color32| {
            for p in parts {
                let points = p
                    .path
                    .iter()
                    .filter_map(|&q| self.world_uv(r.rect, &p.surface, q))
                    .collect::<Vec<_>>();
                if self.ink.pen == Pen::Adjust {
                    for &q in &points {
                        painter.circle_filled(q, 2., c);
                    }
                }
                if points.len() > 1 {
                    painter.add(egui::Shape::line(points, (1.8, c)));
                }
            }
        };
        if let Some(g) = &self.ink.gesture {
            show(&g.parts, swatch(self.ink.palette[1]));
        } else if (self.ink.guides || self.ink.pen == Pen::Adjust)
            && let Some(route) = self.routes().get(self.ink.route)
        {
            show(&route.parts, Color32::GOLD);
        }
    }
    fn route_palette(&mut self, ui: &mut Ui) {
        let p = &mut self.ink;
        ui.horizontal_wrapped(|ui| {
            for (name, pal) in [
                ("金箔", [[1., 0.34, 0.025], [1., 0.91, 0.36]]),
                ("碧玉", [[0.01, 0.19, 0.45], [0.12, 1., 0.88]]),
                ("月白", [[0.34, 0.67, 1.], [1., 1., 0.76]]),
                ("朱砂", BLOOM),
            ] {
                if button(ui, name) {
                    p.palette = pal;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("起色");
            rgb(ui, &mut p.palette[0]);
            ui.label("末色");
            rgb(ui, &mut p.palette[1]);
        });
        if p.pen == Pen::Line {
            ui.horizontal_wrapped(|ui| {
                for (n, title) in [(64, "长线"), (40, "中线"), (12, "短线")] {
                    if hit(ui.selectable_label(p.route_samples == n, title), title) {
                        p.route_samples = n
                    }
                }
                ui.add(
                    DragValue::new(&mut p.route_samples)
                        .range(2..=4095)
                        .suffix(" 点"),
                );
            });
            ui.label("从各面分配点数，每段至少两个点。");
        } else {
            ui.add(egui::Slider::new(&mut p.radius, 0.01..=0.75).text("影响半径"));
            ui.add(egui::Slider::new(&mut p.hardness, 0.0..=1.).text("硬度"));
        }
        ui.add(egui::Slider::new(&mut p.opacity, 0.01..=1.).text("强度"));
        ui.colored_label(
            DIM,
            "沿已连接的面片画一笔。修线可拉动内侧节点。色层中可改名、连接分支。",
        );
    }
    pub(super) fn route_panel(&mut self, ui: &mut Ui, duration: u32) {
        ui.spacing_mut().button_padding.x = 6.;
        let mut routes = self.routes();
        let before = routes.clone();
        ui.colored_label(
            MINT,
            format!(
                "跨面纹路  ·  {} 条   峰值 {} 点",
                routes.len(),
                self.effect.counts.peak
            ),
        );
        if routes.is_empty() {
            self.route_palette(ui);
            return;
        }
        self.ink.route = self.ink.route.min(routes.len() - 1);
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("route-id")
                .width(145.)
                .selected_text(&routes[self.ink.route].style.name)
                .show_ui(ui, |ui| {
                    for (i, r) in routes.iter().enumerate() {
                        ui.selectable_value(&mut self.ink.route, i, &r.style.name);
                    }
                });
            if button(ui, "上一条") {
                self.ink.route = self.ink.route.saturating_sub(1);
            }
            if button(ui, "下一条") {
                self.ink.route = (self.ink.route + 1).min(routes.len() - 1);
            }
        });
        let i = self.ink.route;
        let choices = routes
            .iter()
            .map(|r| (r.id.clone(), r.style.name.clone()))
            .collect::<Vec<_>>();
        let r = &mut routes[i];
        let actual = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|l| self.effect.surface(l["id"].as_str()?))
            .flat_map(|s| s.settings.paint.iter())
            .filter(|l| l.span.as_ref().is_some_and(|s| s.route == r.id))
            .collect::<Vec<_>>();
        ui.colored_label(
            DIM,
            format!(
                "{} 段   描线 {} 点   跟光 {} 点",
                r.parts.len(),
                r.style.samples,
                actual.iter().filter(|p| p.tracking).count()
            ),
        );
        match self.ink.editor {
            0 => self.route_palette(ui),
            1 => {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut r.style.visible, "显示");
                    ui.add(
                        egui::TextEdit::singleline(&mut r.style.name)
                            .desired_width(145.)
                            .char_limit(32),
                    );
                });
                ui.horizontal(|ui| {
                    rgb(ui, &mut r.style.color);
                    rgb(ui, &mut r.style.end);
                    if r.style.kind == Kind::Line {
                        ui.add(
                            DragValue::new(&mut r.style.samples)
                                .range(((2 + usize::from(r.style.tracking)) * r.parts.len())..=4095)
                                .suffix(" 点"),
                        );
                    }
                });
                ui.add(egui::Slider::new(&mut r.style.opacity, 0.0..=1.).text("混合强度"));
                ui.checkbox(&mut r.adaptive, "按弧长与弯曲程度分配");
                ui.horizontal_wrapped(|ui| {
                    if button(ui, "反转笔顺") {
                        r.parts.reverse();
                        for p in &mut r.parts {
                            p.path.reverse();
                        }
                    }
                    if button(ui, "清空遮罩") {
                        for p in &mut r.parts {
                            p.masks.clear();
                        }
                    }
                    if button(ui, "平滑笔触") {
                        for p in &mut r.parts {
                            let old = p.path.clone();
                            for (c, w) in p.path[1..].iter_mut().zip(old.windows(3)) {
                                *c = from_fn(|j| (w[0][j] + 2. * w[1][j] + w[2][j]) / 4.);
                            }
                        }
                    }
                });
                if i > 0 || r.branch.is_some() {
                    ui.separator();
                    ui.colored_label(MINT, "连接动画");
                    ui.horizontal_wrapped(|ui| {
                        for (kind, name) in [
                            (Link::Fork, "分叉"),
                            (Link::Relay, "接力"),
                            (Link::Gather, "汇聚"),
                        ] {
                            if hit(
                                ui.selectable_label(
                                    r.branch.as_ref().is_some_and(|b| b.mode == kind),
                                    name,
                                ),
                                name,
                            ) {
                                r.branch = Some(Branch {
                                    mode: kind,
                                    parent: r
                                        .branch
                                        .as_ref()
                                        .map_or(choices[0].0.clone(), |b| b.parent.clone()),
                                    at: 0.5,
                                    delay: 0,
                                });
                            }
                        }
                        if button(ui, "独立") {
                            r.branch = None;
                        }
                    });
                    if let Some(b) = &mut r.branch {
                        egui::ComboBox::from_id_salt("upstream")
                            .selected_text(
                                choices
                                    .iter()
                                    .find(|c| c.0 == b.parent)
                                    .map_or("上游", |c| c.1.as_str()),
                            )
                            .show_ui(ui, |ui| {
                                for (k, (id, label)) in
                                    choices.iter().enumerate().filter(|(k, _)| *k != i)
                                {
                                    ui.selectable_value(
                                        &mut b.parent,
                                        id.clone(),
                                        format!("{}  {label}", k + 1),
                                    );
                                }
                            });
                        ui.horizontal(|ui| {
                            ui.add(
                                DragValue::new(&mut b.at)
                                    .range(0.0..=1.)
                                    .speed(0.01)
                                    .prefix("分支时相 "),
                            );
                            ui.add(
                                DragValue::new(&mut b.delay)
                                    .range(-72000..=72000)
                                    .suffix(" 刻延迟"),
                            );
                        });
                        ui.label("分叉取上游首轮时相，接力取结束刻，汇聚反向抵达。");
                    }
                }
                if button(ui, "删除纹路") {
                    let id = routes.remove(i).id;
                    for r in &mut routes {
                        if r.branch.as_ref().is_some_and(|b| b.parent == id) {
                            r.branch = None;
                        }
                    }
                    self.ink.route = i.saturating_sub(1);
                }
            }
            3 => self.checking_panel(ui, &mut r.style, Some(&r.id)),
            _ => {
                if r.branch.is_some()
                    && let Some(f) = actual.first().and_then(|l| l.flow.as_ref())
                {
                    ui.colored_label(
                        MINT,
                        format!(
                            "分支起点 {:.1} 刻",
                            (f.keys[0].tick as f64 - f.clock[1]) / f.clock[0]
                        ),
                    );
                }
                let mut tick = self.tick;
                if let (Some(authored), Some(compiled)) = (
                    r.style.flow.as_ref(),
                    actual.first().and_then(|l| l.flow.as_ref()),
                ) {
                    tick = ((compiled.time(tick) - authored.clock[1]) / authored.clock[0])
                        .round()
                        .clamp(0., f64::from(duration - 1)) as u32;
                }
                Self::flow_panel(ui, &mut r.style, duration, tick);
            }
        }
        if before != routes {
            if routes.is_empty() {
                self.doc.as_object_mut().unwrap().remove("routes");
            } else {
                self.doc["routes"] = json!(routes);
            }
        }
    }
}
