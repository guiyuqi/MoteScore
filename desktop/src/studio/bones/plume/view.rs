use super::*;
pub(super) const GOLD: Color32 = Color32::from_rgb(252, 192, 89);
pub(super) const BLUE: Color32 = Color32::from_rgb(95, 191, 255);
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
    pub(super) fn apply_track(&mut self, s: Skeleton, commit: bool) {
        self.doc["emitters"][self.selected]["source"]["settings"] = json!(s);
        if let Ok(Some(before)) = self.validate_edit()
            && commit
        {
            self.remember(before)
        }
    }
    pub(super) fn plume_id(&self) -> &str {
        self.doc["emitters"][self.selected]["id"]
            .as_str()
            .unwrap_or("")
    }
    fn handles_at(&self, s: &Skeleton, rect: egui::Rect) -> Option<(Vec<V>, LayerMap)> {
        if self.rig.glow.air.page == 1 {
            return self.wind_handles(s, rect);
        }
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
            if let Some(r) = a.stream()
                && !matches!(r.region, Region::Point | Region::Contour)
            {
                let [u, _] = transverse(a.vector);
                list.push(at(u.map(|c| c * (r.radius + 0.2))));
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
            && self.rig.glow.air.page != 1
            && res.hovered()
            && let Some(pos) = mouse
            && ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            })
            && let Some((j, member)) = self.mount_pick(pos, rect)
        {
            self.rig.glow.grip = None;
            self.rig.glow.selected = j;
            if let Some(key) = member {
                self.rig.glow.members.select(j, key, false);
            }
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
                if g.handle >= 10 {
                    self.drag_wind(&g, pos, rect, snap);
                    self.rig.glow.grip = Some(g);
                    return;
                }
                let mut next = g.original.clone();
                let a = &mut next.plume.as_mut().unwrap().tracks[g.index];
                if g.handle >= 5
                    && let Some(r) = a.instance.as_mut().and_then(|x| x.stream.as_mut())
                {
                    let delta = pos - g.pos;
                    let change = f64::from(delta.x - delta.y);
                    let round = |u: f64, h: f64| if snap { (u / h).round() * h } else { u };
                    if g.handle == 5 {
                        let [u, _] = transverse(a.vector);
                        let origin = g.basis.point(a.offset);
                        let v = g.basis.vector(u);
                        let axis =
                            screen(std::array::from_fn(|i| origin[i] + v[i])) - screen(origin);
                        if axis.length_sq() > 1. {
                            r.radius = round(
                                r.radius + f64::from(delta.dot(axis) / axis.length_sq()),
                                0.05,
                            )
                            .clamp(0., 128.);
                        } else {
                            self.message = "半径与视线重合，请转动视口".into()
                        }
                    } else {
                        let plane = |p| -> Option<V> {
                            let depth = map.local(g.pivot)?[g.axis] as f32;
                            let a = Sketch::on_plane(g.axis, depth, camera, rect, p, map)?;
                            Some(map.point(a.map(f64::from)))
                        };
                        let k = if g.lock > 0 { g.lock - 1 } else { g.axis };
                        for &key in &g.keys {
                            let e = r.edit(key);
                            match g.tool {
                                1 => {
                                    e.angle[k] =
                                        round(e.angle[k] + change * 0.8, 5.).clamp(-3600., 3600.)
                                }
                                2 => {
                                    e.scale = Some(
                                        round(e.scale.unwrap_or(1.) * (change * 0.009).exp(), 0.05)
                                            .clamp(0.01, 16.),
                                    )
                                }
                                _ if g.lock != 0 => {
                                    let mut pt = g.pivot;
                                    pt[k] += 1.;
                                    let axis = screen(pt) - screen(g.pivot);
                                    if axis.length_sq() > 1. {
                                        e.offset[k] = round(
                                            e.offset[k]
                                                + f64::from(delta.dot(axis) / axis.length_sq()),
                                            0.05,
                                        )
                                    }
                                }
                                _ => {
                                    if let (Some(from), Some(to)) = (plane(g.pos), plane(pos)) {
                                        e.offset = std::array::from_fn(|i| {
                                            round(e.offset[i] + to[i] - from[i], 0.05)
                                        });
                                    } else {
                                        self.message = "平面与视线平行，请切换编辑平面".into()
                                    }
                                }
                            }
                        }
                    }
                    self.apply_track(next, false);
                    self.rig.glow.grip = Some(g);
                    return;
                }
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
            && let Some((points, basis)) = self.handles_at(s, res.rect)
            && let Some(handle) = points
                .iter()
                .enumerate()
                .filter_map(|(i, &p)| {
                    if ed.air.page == 1 && ed.air.drawing && i < 4 {
                        return None;
                    }
                    let dist = screen(p).distance(pos);
                    (dist < 9.).then_some((i, dist))
                })
                .min_by(|l, r| l.1.total_cmp(&r.1))
                .map(|(i, _)| i)
        {
            self.rig.glow.grip = Some(Grip {
                original: s.clone(),
                layer: self.selected,
                before: self.snapshot.clone(),
                time: self.tick,
                pos,
                handle: if ed.air.page == 1 {
                    10 + handle
                } else {
                    handle
                },
                pivot: points[handle],
                keys: vec![],
                tool: ed.tool,
                lock: ed.axis,
                basis,
                index: if ed.air.page == 1 {
                    ed.air.zone
                } else {
                    ed.selected
                },
                axis: [2, 0, 1][self.rig.plane],
            });
            return;
        }
        if ed.air.page == 1 && payload.is_none() {
            if ed.air.drawing {
                self.draw_guide(s, pos, rect)
            } else {
                self.camera.navigate(res, self.invert_x);
            }
            return;
        }
        if payload.is_none()
            && !ed.append
            && let Some(r) = self.effect.accents(self.plume_id(), self.tick)
            && let Some(m) = r
                .members
                .iter()
                .filter(|m| m.grade.active())
                .filter_map(|m| {
                    let distance = screen(m.pose.center).distance(pos);
                    (distance < 11.).then_some((distance, m))
                })
                .min_by(|l, r| l.0.total_cmp(&r.0))
                .map(|(_, m)| m)
        {
            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
            let ed = &mut self.rig.glow;
            ed.selected = m.track;
            ed.points = s.plume.as_ref().unwrap().tracks[m.track].points;
            if ctrl || !ed.members.has(m.track, m.key) {
                ed.members.select(m.track, m.key, ctrl);
            }
            if !ctrl {
                ed.grip = Some(Grip {
                    original: s.clone(),
                    layer: self.selected,
                    before: self.snapshot.clone(),
                    time: self.tick,
                    pos,
                    handle: 6,
                    pivot: m.pose.center,
                    keys: ed.members.keys.iter().copied().collect(),
                    tool: ed.tool,
                    lock: ed.axis,
                    basis: map,
                    index: m.track,
                    axis: [2, 0, 1][self.rig.plane],
                });
            }
            return;
        }
        if payload.is_none()
            && !ed.append
            && let Some((j, member)) = self.mount_pick(pos, rect)
        {
            self.rig.glow.selected = j;
            if let Some(key) = member {
                self.rig.glow.members.select(j, key, false);
            }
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
    fn mount_pick(&self, pos: Pos2, rect: egui::Rect) -> Option<(usize, Option<Key>)> {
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
                (dist < 10.).then_some((dist, j, site.index))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, j, index)| {
                (
                    j,
                    self.effect
                        .accents(layer, self.tick)
                        .and_then(|r| r.members.iter().find(|m| m.includes(index)))
                        .map(|m| m.key),
                )
            })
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
        let solo =
            ed.members.solo && !ed.members.keys.is_empty() && ed.members.track == ed.selected;
        if (ed.focus || solo)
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
                    if solo
                        && !self.effect.accents(id, self.tick).is_some_and(|r| {
                            r.members
                                .iter()
                                .any(|m| ed.members.has(m.track, m.key) && m.includes(v.index))
                        })
                    {
                        continue;
                    }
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
        if ed.air.page > 0 {
            self.wind_overlay(ui, res, s);
            if ed.air.page == 1 {
                return;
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
        let range = if a.stream().is_some() {
            self.tick.saturating_sub(12)..=self.tick + 12
        } else if let Some(x) = &a.instance {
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
        if let Some(r) = self.effect.accents(id, self.tick) {
            for m in &r.members {
                let picked = ed.members.has(m.track, m.key);
                if !m.grade.active() || solo && !picked {
                    continue;
                }
                let at = screen(m.pose.center);
                let color = if picked {
                    GOLD
                } else if m.track == ed.selected {
                    MINT
                } else {
                    DIM
                };
                painter.circle_stroke(at, if picked { 9. } else { 5. }, (1.4, color));
                if picked || res.hover_pos().is_some_and(|p| p.distance(at) < 10.) {
                    painter.text(
                        at + vec2(10., 7.),
                        Align2::LEFT_TOP,
                        format!(
                            "{}t · #{}  {}",
                            m.key.tick,
                            m.key.ordinal + 1,
                            stream::label(m.grade)
                        ),
                        FontId::proportional(12.),
                        color,
                    );
                }
                if picked || ed.members.paths && m.track == ed.selected && m.key.ordinal < 8 {
                    let mut old = None;
                    for t in m.start..m.end {
                        if let Some(pos) = self
                            .effect
                            .accents(id, t)
                            .and_then(|p| {
                                p.members
                                    .iter()
                                    .find(|q| q.track == m.track && q.key == m.key)
                            })
                            .map(|q| screen(q.pose.center))
                        {
                            if let Some(prev) = old {
                                painter.line_segment(
                                    [prev, pos],
                                    (1.2, if t > self.tick { DIM } else { color }),
                                );
                            }
                            if t == m.key.tick {
                                painter.circle_stroke(pos, 4., (1.5, GOLD));
                            }
                            old = Some(pos);
                        }
                    }
                }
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
        if let Some((handles, basis)) = self.handles_at(s, res.rect) {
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
            if let (Some(r), Some(tip)) = (a.stream(), handles.get(5)) {
                let color = Color32::from_rgb(207, 148, 255);
                let [u, v] = transverse(a.vector);
                let at = |q: V| screen(basis.point(std::array::from_fn(|i| a.offset[i] + q[i])));
                let ring = |b: V, c: V, radius: f64, offset: V| {
                    let pts = (0..=40)
                        .map(|j| {
                            let (sn, cs) = (j as f64 * std::f64::consts::TAU / 40.).sin_cos();
                            at(std::array::from_fn(|i| {
                                offset[i] + radius * (cs * b[i] + sn * c[i])
                            }))
                        })
                        .collect();
                    painter.add(egui::Shape::line(pts, (1.2, color.gamma_multiply(0.8))));
                };
                if r.region == Region::Line {
                    painter.line_segment(
                        [at(u.map(|k| -k * r.radius)), at(u.map(|k| k * r.radius))],
                        (1.5, color),
                    );
                } else {
                    ring(u, v, r.radius, [0.; 3]);
                }
                if r.region == Region::Sphere {
                    ring([1., 0., 0.], [0., 1., 0.], r.radius, [0.; 3]);
                    ring([0., 0., 1.], [0., 1., 0.], r.radius, [0.; 3]);
                }
                if r.region == Region::Cone {
                    let axis: V = std::array::from_fn(|i| {
                        u[(i + 1) % 3] * v[(i + 2) % 3] - u[(i + 2) % 3] * v[(i + 1) % 3]
                    });
                    let (sn, cs) = r.cone.to_radians().sin_cos();
                    let end = axis.map(|k| k * cs * 1.2);
                    ring(u, v, sn * 1.2, end);
                    for q in [u, v, u.map(|k| -k), v.map(|k| -k)] {
                        painter.line_segment(
                            [start, at(std::array::from_fn(|i| end[i] + sn * 1.2 * q[i]))],
                            (1., color),
                        );
                    }
                }
                painter.rect_filled(
                    egui::Rect::from_center_size(screen(*tip), vec2(10., 10.)),
                    1.,
                    color,
                );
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
}
