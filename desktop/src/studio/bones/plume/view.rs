use super::*;
const GOLD: Color32 = Color32::from_rgb(252, 192, 89);
const BLUE: Color32 = Color32::from_rgb(95, 191, 255);
const HANDLE: f64 = 8.;
fn node_positions(s: &Skeleton, t: u32, points: bool) -> Vec<V> {
    let f = s.frame(t);
    if points {
        f.dots.into_iter().take(s.points.len()).collect()
    } else {
        f.pivots
    }
}
fn instance_at(index: u32) -> Option<usize> {
    (index & (1 << 25) != 0).then_some(((index >> 10) & 31) as usize)
}
impl Studio {
    fn apply_track(&mut self, s: Skeleton, commit: bool) {
        self.doc["emitters"][self.selected]["source"]["settings"] = json!(s);
        if let Ok(Some(before)) = self.validate_edit()
            && commit
        {
            self.remember(before)
        }
    }
    fn plume_id(&self) -> &str {
        self.doc["emitters"][self.selected]["id"]
            .as_str()
            .unwrap_or("")
    }
    fn handles_at(&self, s: &Skeleton) -> Option<(Vec<V>, LayerMap)> {
        let j = self.rig.glow.selected;
        let a = s.plume.as_ref()?.tracks.get(j)?;
        let sample = self
            .effect
            .accents(self.plume_id(), self.tick)?
            .signals
            .get(j)?
            .sample;
        if a.mode == Follow::Paint {
            return None;
        }
        if a.instance.is_some() {
            let pose = self
                .effect
                .accents(self.plume_id(), self.tick)?
                .signals
                .get(j)?
                .pose
                .filter(|p| p.visible);
            let center = pose.map_or(sample.position, |p| p.center);
            // After detachment the launch axes are fixed at birth. Translating
            // that basis to the live center keeps the drag plane under the mouse.
            let sample = if let Some(t) = pose.and_then(|p| p.released) {
                self.effect
                    .accents(self.plume_id(), t)?
                    .signals
                    .get(j)?
                    .sample
            } else {
                sample
            };
            let basis = sample
                .basis
                .shift(std::array::from_fn(|i| center[i] - sample.position[i]));
            let dv = if a.vector == [0.; 3] {
                [0., 0.42, 0.]
            } else {
                a.vector.map(|x| x * HANDLE)
            };
            let at = |v: V| {
                let r = sample.basis.vector(v);
                std::array::from_fn(|i| center[i] + r[i])
            };
            let mut list = vec![center, at(dv)];
            for i in 0..3 {
                let mut v = [0.; 3];
                v[i] = 0.72;
                list.push(at(v));
            }
            return Some((list, basis));
        }
        let mut points = vec![sample.position];
        let vector = if a.vector == [0.; 3] {
            [0., 0.32, 0.]
        } else {
            a.vector.map(|x| x * HANDLE)
        };
        points.push(
            sample
                .basis
                .point(std::array::from_fn(|i| a.offset[i] + vector[i])),
        );
        if a.mode == Follow::Release || a.mode == Follow::Locked && a.motif.is_none() {
            let mut at = a.offset;
            at[0] += 0.34 + a.spread * HANDLE;
            points.push(sample.basis.point(at));
        }
        Some((points, sample.basis))
    }
    pub(in crate::studio::bones) fn plume_input(
        &mut self,
        ui: &Ui,
        res: &egui::Response,
        s: &Skeleton,
        map: LayerMap,
    ) {
        let (mouse, pressed, down, cancel, snap) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape) || !i.focused,
                i.modifiers.shift,
            )
        });
        let rect = res.rect;
        let camera = self.camera;
        let screen = |v: V| camera.project(rect, v.map(|v| v as f32)).0;
        if !self.running
            && res.hovered()
            && let Some(pos) = mouse
            && ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            })
            && let Some(j) = self.mount_pick(pos, rect)
        {
            self.rig.glow.grip = None;
            self.rig.glow.selected = j;
            self.rig.glow.open = Some(j);
            return;
        }
        if let Some(g) = self.rig.glow.grip.take() {
            if cancel
                || self.rig.page != 12
                || g.layer != self.selected
                || g.time != self.tick
                || self.running
            {
                self.doc = serde_json::from_slice(&g.before).unwrap();
                let _ = self.validate_edit();
                return;
            }
            if !down {
                if g.before != self.snapshot {
                    self.remember(g.before)
                }
                return;
            }
            if let Some(pos) = mouse {
                let mut next = g.original.clone();
                let a = &mut next.plume.as_mut().unwrap().tracks[g.index];
                if let Some(x) = &mut a.instance
                    && g.handle != 1
                    && (g.handle >= 2 || g.tool != 0 || g.lock != 0)
                {
                    let k = if g.handle >= 2 {
                        g.handle - 2
                    } else if g.lock > 0 {
                        g.lock - 1
                    } else {
                        g.axis
                    };
                    let delta = pos - g.pos;
                    let change = f64::from(delta.x - delta.y);
                    let round = |v: f64, h: f64| if snap { (v / h).round() * h } else { v };
                    match g.tool {
                        1 => {
                            x.angles[k] = round(x.angles[k] + change * 0.8, 5.).clamp(-3600., 3600.)
                        }
                        2 => {
                            x.size = round(x.size * (change * 0.009).exp(), 0.05).clamp(0.001, 64.)
                        }
                        _ => {
                            let mut end = a.offset;
                            end[k] += 1.;
                            let axis = screen(g.basis.point(end)) - screen(g.basis.point(a.offset));
                            if axis.length_sq() > 1. {
                                a.offset[k] = round(
                                    a.offset[k] + f64::from(delta.dot(axis) / axis.length_sq()),
                                    0.05,
                                );
                            } else {
                                self.message = "轴与视线重合，请转动视口".into();
                            }
                        }
                    }
                    self.apply_track(next, false);
                    self.rig.glow.grip = Some(g);
                    return;
                }
                let mut point = a.offset;
                if g.handle == 2 {
                    point[0] += 0.34 + a.spread * HANDLE;
                }
                if g.handle == 1 {
                    point = std::array::from_fn(|i| point[i] + HANDLE * a.vector[i]);
                }
                let depth = map.local(g.basis.point(point)).map(|v| v[g.axis] as f32);
                let local = |p| -> Option<V> {
                    let x = Sketch::on_plane(g.axis, depth?, camera, rect, p, map)?;
                    g.basis.local(map.point(x.map(f64::from)))
                };
                if let (Some(from), Some(to)) = (local(g.pos), local(pos)) {
                    if g.handle == 2 {
                        let v = (a.spread + (to[0] - from[0]) / HANDLE).clamp(0., 32.);
                        a.spread = if snap { (v * 20.).round() / 20. } else { v };
                    } else {
                        let target = if g.handle == 0 {
                            &mut a.offset
                        } else {
                            &mut a.vector
                        };
                        for i in 0..3 {
                            let v = target[i]
                                + (to[i] - from[i]) / if g.handle == 0 { 1. } else { HANDLE };
                            target[i] = if snap { (v * 20.).round() / 20. } else { v };
                        }
                    }
                    self.apply_track(next, false);
                } else {
                    self.message = "当前平面与视线平行或缩放为零，请切换 XY / YZ / XZ".into();
                }
            }
            self.rig.glow.grip = Some(g);
            return;
        }
        let payload = res.dnd_release_payload::<Payload>();
        if (!pressed || !res.hovered() || self.running) && payload.is_none() {
            self.camera.navigate(res, self.invert_x);
            return;
        }
        let Some(pos) = mouse else { return };
        let ed = &self.rig.glow;
        if payload.is_none()
            && !ed.append
            && let Some((points, basis)) = self.handles_at(s)
            && let Some(handle) = points.iter().position(|&p| screen(p).distance(pos) < 9.)
        {
            self.rig.glow.grip = Some(Grip {
                original: s.clone(),
                layer: self.selected,
                before: self.snapshot.clone(),
                time: self.tick,
                pos,
                handle,
                tool: ed.tool,
                lock: ed.axis,
                basis,
                index: ed.selected,
                axis: [2, 0, 1][self.rig.plane],
            });
            return;
        }
        if payload.is_none()
            && !ed.append
            && let Some(j) = self.mount_pick(pos, rect)
        {
            self.rig.glow.selected = j;
            self.rig.glow.points = s.plume.as_ref().unwrap().tracks[j].points;
            return;
        }
        let points = ed.points;
        let ns = node_positions(s, self.tick, points);
        let near = ns
            .iter()
            .enumerate()
            .map(|(i, &p)| (i, screen(map.point(p)).distance(pos)))
            .filter(|(_, d)| *d < 18.)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = near else {
            if payload.is_some() {
                self.message = "请放到高亮的关节或造型点上".into();
            }
            self.camera.navigate(res, self.invert_x);
            return;
        };
        self.running = false;
        if points {
            self.rig.dot = i
        } else {
            self.rig.joint = i
        }
        let mut next = s.clone();
        let mut a = Track {
            points,
            route: vec![i],
            ..Default::default()
        };
        if let Some(item) = payload {
            a.mode = item.mode;
            a.name = item.name.clone();
            if item.pattern {
                let result = self
                    .workspace
                    .project
                    .as_ref()
                    .context("请打开工程")
                    .and_then(|p| p.read(&item.name))
                    .and_then(|b| {
                        let x = Instance {
                            pattern: Some(Pattern {
                                source: serde_json::from_slice(&b)?,
                                linked: true,
                            }),
                            ..Default::default()
                        };
                        x.capture(16)?;
                        Ok(x)
                    });
                match result {
                    Ok(m) => {
                        a.instance = Some(Box::new(m));
                        a.life = 40;
                        a.vector = [0., 0.04, 0.];
                        a.quota = 16;
                        a.color = [1.; 3];
                        a.grain = 1.;
                    }
                    Err(e) => {
                        self.message = format!("{e:#}");
                        return;
                    }
                }
            }
            add(&mut next, vec![a], &mut self.rig.glow);
        } else if let Some(track) = next
            .plume
            .as_mut()
            .and_then(|p| p.tracks.get_mut(ed.selected))
        {
            if ed.append && track.points == points && track.route.len() < 64 {
                if track.route.last() != Some(&i) {
                    track.route.push(i);
                }
            } else {
                track.points = points;
                track.route = vec![i];
            }
        } else {
            add(&mut next, vec![a], &mut self.rig.glow)
        }
        self.apply_track(next, true);
    }
    fn mount_pick(&self, pos: Pos2, rect: egui::Rect) -> Option<usize> {
        let layer = self.plume_id();
        let tracks = self.doc["emitters"][self.selected]["source"]["settings"]["plume"]["tracks"]
            .as_array()?;
        self.effect
            .frame(self.tick)
            .ok()?
            .into_iter()
            .filter_map(|site| {
                let j = instance_at(site.index)?;
                if site.emitter != layer || !tracks.get(j)?["instance"]["pattern"].is_object() {
                    return None;
                }
                let dist = self
                    .camera
                    .project(rect, site.position.map(|v| v as f32))
                    .0
                    .distance(pos);
                (dist < 10.).then_some((dist, j))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }
    pub(in crate::studio::bones) fn plume_overlay(
        &self,
        ui: &Ui,
        res: &egui::Response,
        s: &Skeleton,
        map: LayerMap,
    ) {
        let painter = ui.painter_at(res.rect);
        let screen = |v: V| self.camera.project(res.rect, v.map(|x| x as f32)).0;
        let ed = &self.rig.glow;
        let id = self.plume_id();
        if ed.focus
            && s.plume
                .as_ref()
                .and_then(|p| p.tracks.get(ed.selected))
                .is_some_and(|a| a.instance.is_some())
        {
            painter.rect_filled(res.rect, 0., Color32::from_black_alpha(175));
            if let Ok(row) = self.effect.frame(self.tick) {
                for v in row
                    .iter()
                    .filter(|v| v.emitter == id && instance_at(v.index) == Some(ed.selected))
                {
                    let [r, g, b] = v.dust.color.map(|c| (c * 255.) as u8);
                    painter.circle_filled(screen(v.position), 3., Color32::from_rgb(r, g, b));
                }
            }
        }
        if ed.heat
            && let Some(r) = self.effect.accents(id, self.tick)
        {
            for (p, heat) in &r.hot {
                let h = heat[ed.plane];
                if h > 0 {
                    painter.circle_stroke(
                        screen(*p),
                        4. + h.min(9) as f32,
                        (1.2, if h < 4 { GOLD } else { Color32::LIGHT_RED }),
                    );
                }
            }
        }
        if self.running {
            return;
        }
        let nodes = node_positions(s, self.tick, ed.points);
        let positions: Vec<_> = nodes.iter().map(|&p| screen(map.point(p))).collect();
        for (i, &at) in positions.iter().enumerate() {
            painter.circle_stroke(at, 4., (1.3, MINT));
            if res.hover_pos().is_some_and(|p| p.distance(at) < 9.) {
                painter.text(
                    at + vec2(6., 5.),
                    Align2::LEFT_TOP,
                    format!("#{}", i + 1),
                    FontId::proportional(13.),
                    MINT,
                );
            }
        }
        let Some(a) = s.plume.as_ref().and_then(|p| p.tracks.get(ed.selected)) else {
            return;
        };
        if a.points == ed.points {
            for seg in a.route.windows(2) {
                painter.line_segment([positions[seg[0]], positions[seg[1]]], (2., GOLD));
            }
        }
        let mut last = None;
        let range = if let Some(x) = &a.instance {
            // Thresholds can delay a release far beyond the earliest eligible tick.
            let center = self
                .effect
                .accents(id, self.tick)
                .and_then(|r| r.signals.get(ed.selected))
                .and_then(|s| s.pose?.released)
                .unwrap_or(self.tick.max(x.depart.unwrap_or(self.tick)));
            self.tick
                .min(center)
                .saturating_sub(12)
                .max(center.saturating_sub(128))..=center + a.life + 8
        } else {
            self.tick.saturating_sub(16)..=self.tick + 16
        };
        for t in range {
            if let Some(d) = self
                .effect
                .accents(id, t)
                .and_then(|r| r.signals.get(ed.selected))
            {
                if d.pose.is_some_and(|p| !p.visible) {
                    last = None;
                    continue;
                }
                let at = screen(d.pose.map_or(d.sample.position, |p| p.center));
                if let Some(p) = d.pose {
                    if p.released == Some(t) {
                        painter.circle_stroke(at, 7., (2., GOLD));
                        let left = at.x > res.rect.left() + 105.;
                        painter.text(
                            at + vec2(if left { -24. } else { 24. }, 12.),
                            if left {
                                Align2::RIGHT_TOP
                            } else {
                                Align2::LEFT_TOP
                            },
                            format!("脱离 {t} t"),
                            FontId::proportional(12.),
                            GOLD,
                        );
                    }
                    if t.abs_diff(self.tick) == 5 {
                        painter.circle_stroke(at, 5., (1., BLUE));
                    }
                }
                if let Some(prev) = last {
                    painter.line_segment([prev, at], (1., if t <= self.tick { GOLD } else { DIM }));
                }
                if d.fired {
                    painter.circle_filled(at, 1.8, MINT);
                }
                last = Some(at);
            }
        }
        if a.mode == Follow::Release
            && let Some(signal) = self
                .effect
                .accents(id, self.tick)
                .and_then(|r| r.signals.get(ed.selected))
        {
            for ray in 0..a.quota.min(5) {
                let mut last = screen(signal.sample.position);
                for age in 1..a.life {
                    let tip = screen(a.project_release(&signal.sample, self.tick, ray, age));
                    painter.line_segment([last, tip], (1., BLUE.gamma_multiply(0.6)));
                    last = tip;
                }
            }
        }
        if let Some((handles, basis)) = self.handles_at(s) {
            let (p, q) = (handles[0], handles[1]);
            let start = screen(p);
            let end = screen(q);
            painter.line_segment([screen(basis.point([0.; 3])), start], (1.5, GOLD));
            painter.arrow(start, end - start, (1.6, BLUE));
            painter.circle_filled(end, 5., BLUE);
            if a.instance.is_some() {
                for (&p, color) in handles[2..].iter().zip([Color32::LIGHT_RED, MINT, BLUE]) {
                    let tip = screen(p);
                    painter.line_segment([start, tip], (1.2, color));
                    match ed.tool {
                        0 => painter.arrow(start, tip - start, (1.3, color)),
                        1 => {
                            painter.circle_stroke(tip, 6., (2., color));
                        }
                        _ => {
                            painter.rect_filled(
                                egui::Rect::from_center_size(tip, vec2(9., 9.)),
                                1.,
                                color,
                            );
                        }
                    }
                }
            } else if let Some(&tip) = handles.get(2) {
                let at = screen(tip);
                painter.line_segment([start, at], (1., MINT));
                painter.rect_filled(egui::Rect::from_center_size(at, vec2(9., 9.)), 1., MINT);
            }
            painter.circle_filled(start, 6., GOLD);
            painter.text(
                start
                    + if a.instance.is_some() {
                        vec2(30., -19.)
                    } else {
                        vec2(9., -9.)
                    },
                Align2::LEFT_BOTTOM,
                &a.name,
                FontId::proportional(14.),
                GOLD,
            );
        }
    }
    pub(in crate::studio) fn plume_lane(&mut self, ui: &mut Ui, height: f32, d: u32) {
        let Some(s) = self.rig_current() else { return };
        let Some(p) = s.plume else {
            ui.label("请从右侧拖放特效，或点击视口中的关节建立挂点。");
            return;
        };
        let width = (ui.available_width() - 14.).max(150.);
        let mut key = None;
        let (r, head) = ui.allocate_exact_size(vec2(width, 20.), Sense::click_and_drag());
        let x = |t: u32| r.left() + 128. + (width - 128.) * t as f32 / d as f32;
        let painter = ui.painter_at(r);
        painter.text(
            r.left_center(),
            Align2::LEFT_CENTER,
            "随动轨  /  刻",
            FontId::proportional(12.),
            DIM,
        );
        let steps = ((width - 128.) / 80.).max(1.) as u32;
        for i in 0..steps {
            let t = i * d / steps;
            painter.text(
                Pos2::new(x(t), r.center().y),
                Align2::LEFT_CENTER,
                t.to_string(),
                FontId::proportional(12.),
                DIM,
            );
        }
        let to_tick =
            |xpos: f32| (((xpos - x(0)) / (width - 128.) * d as f32).round() as u32).min(d - 1);
        let mut jump = head
            .interact_pointer_pos()
            .filter(|p| p.x >= x(0) && (head.clicked() || head.dragged()))
            .map(|p| to_tick(p.x));
        egui::ScrollArea::vertical()
            .id_salt("follow_lanes")
            .max_height(height)
            .show(ui, |ui| {
                for (i, a) in p.tracks.iter().enumerate() {
                    let (rect, r) =
                        ui.allocate_exact_size(vec2(width, 22.), Sense::click_and_drag());
                    let painter = ui.painter_at(rect);

                    let active = self.rig.glow.selected == i || self.rig.glow.batch.contains(&i);
                    painter.text(
                        rect.left_center(),
                        Align2::LEFT_CENTER,
                        a.name.chars().take(9).collect::<String>(),
                        FontId::proportional(13.),
                        if active { GOLD } else { DIM },
                    );
                    let mut bar = rect;
                    bar.min.x = x(a.start);
                    bar.max.x = x(a.end.unwrap_or(d));
                    painter.rect_filled(
                        bar,
                        3.,
                        if active {
                            Color32::from_rgb(38, 81, 90)
                        } else {
                            Color32::from_rgb(33, 50, 68)
                        },
                    );
                    let n = d.min(width as u32);
                    for k in 0..n {
                        let t = k * d / n;
                        if let Some(signal) = self
                            .effect
                            .accents(self.plume_id(), t)
                            .and_then(|r| r.signals.get(i))
                            && signal.fired
                        {
                            let tip = rect.bottom() - 3.;
                            painter.line_segment(
                                [
                                    Pos2::new(x(t), tip),
                                    Pos2::new(x(t), tip - 3. - signal.emitted.min(12) as f32),
                                ],
                                (1., MINT),
                            );
                        }
                    }
                    if let Some(t) = a.instance.as_ref().and_then(|x| x.depart) {
                        let id = r.id.with("release");
                        let marker = Pos2::new(x(t), rect.center().y);
                        #[cfg(test)]
                        ui.data_mut(|m| {
                            m.insert_temp(egui::Id::new(("release-marker", i)), marker)
                        });
                        let near = |p: Pos2| (p.x - marker.x).abs() <= 7.;
                        if r.hovered() && ui.input(|v| v.pointer.hover_pos().is_some_and(near)) {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if r.drag_started() {
                            let held = ui.input(|v| v.pointer.press_origin().is_some_and(near));
                            ui.data_mut(|m| m.insert_temp(id, held));
                        }
                        if ui.input(|v| v.key_pressed(egui::Key::Escape) || !v.focused) {
                            ui.data_mut(|m| m.remove::<bool>(id));
                        }
                        let dragging = (r.dragged() || r.drag_stopped())
                            && ui.data(|m| m.get_temp::<bool>(id).unwrap_or(false));
                        let show = if dragging && let Some(at) = r.interact_pointer_pos() {
                            let tick = to_tick(at.x).clamp(a.start, a.end.unwrap_or(d) - 1);
                            if r.drag_stopped() {
                                key = Some((i, tick, true));
                                ui.data_mut(|m| m.remove::<bool>(id));
                            }
                            tick
                        } else {
                            t
                        };
                        let center = Pos2::new(x(show), marker.y);
                        painter.vline(center.x, rect.y_range(), (1.5, GOLD));
                        painter.add(egui::Shape::convex_polygon(
                            [vec2(0., -6.), vec2(5., 0.), vec2(0., 6.), vec2(-5., 0.)]
                                .map(|v| center + v)
                                .to_vec(),
                            GOLD,
                            egui::Stroke::NONE,
                        ));
                        if dragging {
                            self.rig.glow.selected = i;
                            self.rig.glow.points = a.points;
                            jump = Some(show);
                            continue;
                        }
                    }
                    for &t in &a.markers {
                        painter.circle_filled(Pos2::new(x(t), rect.center().y), 3., GOLD);
                    }
                    painter.vline(x(self.tick), rect.y_range(), (1.5, Color32::WHITE));
                    if (r.clicked() || r.dragged())
                        && let Some(pos) = r.interact_pointer_pos()
                    {
                        if r.clicked()
                            && ui.input(|inp| inp.modifiers.command || inp.modifiers.ctrl)
                        {
                            if !self.rig.glow.batch.insert(i) {
                                self.rig.glow.batch.remove(&i);
                            }
                            continue;
                        }
                        if r.double_clicked() && pos.x < x(0) && a.instance.is_some() {
                            self.rig.glow.open = Some(i);
                        }
                        self.rig.glow.selected = i;
                        self.rig.glow.points = a.points;
                        if pos.x >= x(0) {
                            let t = to_tick(pos.x);
                            jump = Some(t);
                            if r.double_clicked() {
                                key = Some((i, t, false));
                            }
                        }
                    }
                }
            });
        if let Some((i, t, keep_drive)) = key {
            let mut next = self.rig_current().unwrap();
            let a = &mut next.plume.as_mut().unwrap().tracks[i];
            if t >= a.start && t < a.end.unwrap_or(d) {
                if let Some(x) = &mut a.instance {
                    x.depart = Some(t);
                    if !keep_drive {
                        a.drive = Drive::Always;
                        a.interval = 1;
                    }
                } else {
                    a.drive = Drive::Marker;
                    match a.markers.binary_search(&t) {
                        Ok(k) => {
                            a.markers.remove(k);
                        }
                        Err(k) => a.markers.insert(k, t),
                    }
                }
                self.apply_track(next, true);
            } else {
                self.message = "标记需位于轨道的启用区间内".into();
            }
        }
        if let Some(t) = jump {
            self.jump(t)
        }
    }
}
