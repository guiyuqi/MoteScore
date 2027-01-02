//! Draw the compiled world trajectory. Gesture previews are local to the viewport.
//! Rebuild the work once, at release, through the same operation as the inspector.
use crate::{
    studio::{DIM, MINT, Studio},
    view::Camera,
};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Ui, Vec2};
use mcfx::effect::ride::{Plan, Response, Track, Trigger, edit::Edit};
use std::f64::consts::TAU;

mod clip;
type Point = [f64; 3];
const AMBER: Color32 = Color32::from_rgb(255, 197, 105);
const BLUE: Color32 = Color32::from_rgb(117, 185, 255);

fn plus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
fn screen(camera: Camera, rect: Rect, p: Point) -> (Pos2, f32) {
    camera.project(rect, p.map(|x| x as f32))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    Key(usize),
    Socket,
    Instance(usize),
    Clip(usize),
    ClipScale(usize),
    ClipAngle(usize),
    Driver(usize, usize),
    Level,
    Center,
    Radius,
}
impl Grip {
    fn label(self) -> &'static str {
        match self {
            Self::Key(_) => "轨迹点",
            Self::Socket => "随动挂点",
            Self::Instance(_) => "本次偏移",
            Self::Clip(_) => "本组位置",
            Self::ClipScale(_) => "本组尺寸",
            Self::ClipAngle(_) => "本组朝向",
            Self::Driver(_, _) => "本次参数",
            Self::Level => "水平面",
            Self::Center => "球心",
            Self::Radius => "半径",
        }
    }
}

#[derive(Clone, Copy)]
struct Handle {
    grip: Grip,
    at: Point,
    tick: u32,
}

/// Equal-distance travel ignores interior key times. The handle still edits the
/// authored key, in the parent frame nearest its actual traversal.
fn controls(plan: &Plan, track: &Track) -> Vec<Handle> {
    let Some(first) = track.keys.first() else {
        return Vec::new();
    };
    let last = track.keys.last().unwrap();
    let mut lengths = vec![0.];
    if track.uniform {
        for pair in track.keys.windows(2) {
            let [a, b] = [pair[0].value, pair[1].value];
            let distance = a
                .into_iter()
                .zip(b)
                .map(|(x, y)| (x - y).powi(2))
                .sum::<f64>()
                .sqrt();
            lengths.push(lengths.last().unwrap() + distance);
        }
    }
    let total = *lengths.last().unwrap();
    track
        .keys
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let tick = if total > 1e-10 {
                first.tick + ((last.tick - first.tick) as f64 * lengths[i] / total).round() as u32
            } else {
                k.tick
            };
            Handle {
                grip: Grip::Key(i),
                tick,
                at: plan.parent(track, tick).point(k.value),
            }
        })
        .collect()
}

fn sphere_center(plan: &Plan, cue: &Response, t: u32) -> Point {
    cue.other
        .as_ref()
        .and_then(|id| plan.position(id, t))
        .unwrap_or_else(|| plan.report_map_at(&cue.id, t).point(cue.center))
}
// Event surfaces use the component's current local basis, including bank.
fn plane_anchor(plan: &Plan, cue: &Response, t: u32, world: Point) -> Point {
    let basis = plan.report_map_at(&cue.id, t);
    let mut local = basis.local(world).unwrap_or_default();
    local[1] = cue.level;
    basis.point(local)
}
fn display_scale(plan: &Plan, cue: &Response, t: u32) -> f64 {
    plan.report_map_at(&cue.id, t)
        .vector([0., 1., 0.])
        .into_iter()
        .map(|v| v * v)
        .sum::<f64>()
        .sqrt()
}
fn display_radius(plan: &Plan, cue: &Response, t: u32) -> f64 {
    cue.radius * display_scale(plan, cue, t)
}
fn range_handles(plan: &Plan, cue: &Response, t: u32, camera: Camera, rect: Rect) -> Vec<Handle> {
    let mut grips = Vec::new();
    let mut add = |grip, at| grips.push(Handle { grip, at, tick: t });
    match cue.kind {
        Trigger::Touch | Trigger::Leave => {
            let p = plan
                .cues
                .iter()
                .find(|c| c.id == cue.id)
                .and_then(|c| c.contact)
                .and_then(|h| plan.report_map_at(&cue.id, h.tick).local(h.position))
                .map(|local| plan.report_map_at(&cue.id, t).point(local))
                .or_else(|| plan.position(&cue.source, t))
                .unwrap_or_default();
            add(Grip::Level, plane_anchor(plan, cue, t, p));
        }
        Trigger::Enter | Trigger::Exit => {
            let c = sphere_center(plan, cue, t);
            if cue.other.is_none() {
                add(Grip::Center, c);
            }
            let reach =
                display_radius(plan, cue, t).max(26. / f64::from(screen(camera, rect, c).1));
            let right = camera
                .plane(Vec2::new(1., 0.))
                .map(|x| f64::from(x) * reach);
            add(Grip::Radius, plus(c, right));
        }
        _ => {}
    }
    grips
}

enum Subject {
    Path(Track),
    Event(Box<Response>),
}
impl Subject {
    fn read(app: &Studio) -> Option<Self> {
        if app.ride.events {
            let cue = app.doc["responses"].get(app.ride.cue)?;
            if cue["source"] != app.doc["rides"][app.ride.track]["id"] {
                return None;
            }
            serde_json::from_value(cue.clone()).ok().map(Self::Event)
        } else {
            serde_json::from_value(app.doc["rides"].get(app.ride.track)?.clone())
                .ok()
                .map(Self::Path)
        }
    }
    fn handles(&self, plan: &Plan, t: u32, camera: Camera, rect: Rect) -> Vec<Handle> {
        match self {
            Self::Path(track) => controls(plan, track),
            Self::Event(cue) => range_handles(plan, cue, t, camera, rect),
        }
    }
    fn grips(&self, app: &Studio, camera: Camera, rect: Rect) -> Vec<Handle> {
        let plan = &app.effect.ride_plan;
        if let Self::Event(cue) = self {
            if app.ride.page == super::Page::Clips
                && let Some(c) = app.current_clip()
            {
                return clip::grips(app, &c, cue, camera, rect);
            }
            if app.ride.page == super::Page::Socket {
                let p = plan.socket(&cue.id, app.tick);
                return p
                    .map(|m| Handle {
                        grip: Grip::Socket,
                        at: m.point(cue.socket.as_ref().map_or([0.; 3], |s| s.offset)),
                        tick: app.tick,
                    })
                    .into_iter()
                    .collect();
            }
            if app.ride.page == super::Page::Score
                && let Some(batch) = &cue.repeat
            {
                return plan
                    .instances
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| i.event == cue.id)
                    .map(|(j, i)| {
                        let offset = batch
                            .edits
                            .iter()
                            .find(|e| e.key == i.key)
                            .map_or([0.; 3], |e| e.transform.offset);
                        Handle {
                            grip: Grip::Instance(j),
                            at: plus(
                                i.contact.position,
                                plan.report_map_at(&cue.id, i.contact.tick).vector(offset),
                            ),
                            tick: i.contact.tick,
                        }
                    })
                    .collect();
            }
        }
        self.handles(plan, app.tick, camera, rect)
    }
    fn source(&self) -> &str {
        match self {
            Self::Path(track) => &track.id,
            Self::Event(cue) => &cue.source,
        }
    }
}

pub(in crate::studio) struct Drag {
    before: Vec<u8>,
    selection: (bool, usize, usize, usize),
    tick: u32,
    handle: Handle,
    camera: Camera,
    rect: Rect,
    mouse: Pos2,
    depth: bool,
    draft: Option<Edit>,
}
fn selection(app: &Studio) -> (bool, usize, usize, usize) {
    (app.ride.events, app.ride.track, app.ride.key, app.ride.cue)
}
impl Drag {
    pub(super) fn draft(&self) -> Option<&Edit> {
        self.draft.as_ref()
    }
    fn valid(&self, app: &Studio, rect: Rect) -> bool {
        let camera = app.physics_camera();
        self.before == app.snapshot
            && self.selection == selection(app)
            && self.tick == app.tick
            && self.rect == rect
            && self.camera.yaw == camera.yaw
            && self.camera.pitch == camera.pitch
            && self.camera.zoom == camera.zoom
            && self.camera.target == camera.target
    }
    fn update(&self, app: &Studio, mouse: Pos2, snap: bool) -> Option<Edit> {
        let h = self.handle;
        let px = mouse - self.mouse;
        if px.length() < 1. {
            return None;
        }
        let d = px / screen(self.camera, self.rect, h.at).1;
        let movement = if self.depth {
            let (s, c) = self.camera.yaw.sin_cos();
            let (u, v) = self.camera.pitch.sin_cos();
            [s * v, u, c * v].map(|x| -x * d.y)
        } else {
            self.camera.plane(d)
        };
        let align = |x: f64| if snap { (x * 16.).round() / 16. } else { x };
        let world = std::array::from_fn(|i| {
            if movement[i] == 0. {
                h.at[i]
            } else {
                align(h.at[i] + f64::from(movement[i]))
            }
        });
        match Subject::read(app)? {
            Subject::Path(track) => {
                let Grip::Key(i) = h.grip else { return None };
                let mut key = *track.keys.get(i)?;
                if world == h.at {
                    return None;
                }
                key.value = app.effect.ride_plan.parent(&track, h.tick).local(world)?;
                Some(Edit::Key {
                    track: track.id,
                    key,
                })
            }
            Subject::Event(mut response) => {
                let plan = &app.effect.ride_plan;
                let map = plan.report_map_at(&response.id, h.tick);
                match h.grip {
                    Grip::Clip(j)
                    | Grip::ClipScale(j)
                    | Grip::ClipAngle(j)
                    | Grip::Driver(j, _) => {
                        return clip::change(app, self, j, world, px, snap);
                    }
                    Grip::Socket | Grip::Instance(_) if world == h.at => return None,
                    Grip::Socket => {
                        let basis = app.effect.ride_plan.socket(&response.id, h.tick)?;
                        response.socket.get_or_insert_default().offset = basis.local(world)?;
                    }
                    Grip::Instance(j) => {
                        let hit = plan.instances.get(j)?;
                        let edit = super::score::edit_for(response.repeat.as_mut()?, &hit.key);
                        let delta = std::array::from_fn(|i| world[i] - hit.contact.position[i]);
                        edit.transform.offset =
                            map.local_vector(delta)?.map(|x| x.clamp(-16., 16.));
                    }
                    Grip::Level => {
                        let dy = -(d.y / self.camera.pitch.cos().abs().max(0.25));
                        let level = align(
                            response.level + f64::from(dy) / display_scale(plan, &response, h.tick),
                        );
                        if level == response.level || dy == 0. {
                            return None;
                        }
                        response.level = level;
                    }
                    Grip::Center => {
                        if response.other.is_some() || world == h.at {
                            return None;
                        }
                        response.center = map.local(world)?;
                    }
                    Grip::Radius => {
                        let distance =
                            align(display_radius(plan, &response, h.tick) + f64::from(d.x));
                        let radius =
                            (distance / display_scale(plan, &response, h.tick)).clamp(1e-5, 1e6);
                        if radius == response.radius || d.x == 0. {
                            return None;
                        }
                        response.radius = radius;
                    }
                    _ => return None,
                }
                Some(Edit::Link { response })
            }
        }
    }
}

/// Bound viewport work independently of the simulation duration. This
/// decimation only affects guide lines, never physics, keys or contacts.
fn traces(
    app: &Studio,
    camera: Camera,
    rect: Rect,
    selected: &str,
    mut draw: impl FnMut(usize, &str, Vec<Pos2>),
) {
    let Some(paths) = app.doc["rides"].as_array() else {
        return;
    };
    let end =
        (app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32).saturating_sub(1);
    for (index, item) in paths.iter().enumerate() {
        let Some(id) = item["id"].as_str() else {
            continue;
        };
        let budget = if id == selected {
            1600
        } else {
            3200 / paths.len() as u32
        };
        let step = end.div_ceil(budget.max(1)).max(1);
        let line = (0..end)
            .step_by(step as usize)
            .chain([end])
            .filter_map(|tick| app.effect.ride_plan.position(id, tick))
            .map(|p| screen(camera, rect, p).0)
            .collect::<Vec<_>>();
        draw(index, id, line);
    }
}
fn pick_path(app: &Studio, camera: Camera, rect: Rect, pos: Pos2, selected: &str) -> Option<usize> {
    let mut nearest = 7.;
    let mut chosen = None;
    traces(app, camera, rect, selected, |i, _, points| {
        for pair in points.windows(2) {
            let d = pair[1] - pair[0];
            let u = ((pos - pair[0]).dot(d) / d.length_sq().max(1e-8)).clamp(0., 1.);
            let dist = pos.distance(pair[0] + u * d);
            if dist < nearest {
                nearest = dist;
                chosen = Some(i);
            }
        }
    });
    chosen
}

impl Studio {
    pub(in crate::studio) fn ride_input(&mut self, ui: &Ui, r: &egui::Response) {
        if self.ride.page == super::Page::Component {
            return self.component_input(ui, r);
        }
        if self.ride.signal.open {
            return self.signal_input(ui, r);
        }
        if let Some(asset) = r.dnd_release_payload::<super::clips::DropAsset>() {
            self.place_response_asset(&asset);
            return;
        }
        if self.ride.events
            && self.ride.page == super::Page::Clips
            && self.ride.drag.is_none()
            && r.clicked()
            && let Some(p) = r.interact_pointer_pos()
            && clip::pick(self, self.physics_camera(), r.rect, p)
        {
            return;
        }
        let (press, down, release, cancel, mouse, mods) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.pointer.interact_pos(),
                i.modifiers,
            )
        });
        if cancel
            || self
                .ride
                .drag
                .as_ref()
                .is_some_and(|d| !d.valid(self, r.rect) || (!down && !release))
        {
            if self.ride.drag.take().is_some() {
                self.message = "已取消拖动".into();
            }
            return;
        }
        let camera = self.physics_camera();
        if press
            && r.contains_pointer()
            && !mods.alt
            && self.ride.drag.is_none()
            && let Some(m) = mouse
            && let Some(subject) = Subject::read(self)
        {
            let nearest = subject
                .grips(self, camera, r.rect)
                .into_iter()
                .map(|h| (h, screen(camera, r.rect, h.at).0.distance(m)))
                .filter(|(_, d)| *d <= 11.)
                .min_by(|(a, d), (b, e)| {
                    d.total_cmp(e).then_with(|| {
                        let active = Grip::Key(self.ride.key);
                        (b.grip == active).cmp(&(a.grip == active))
                    })
                });
            if let Some((handle, _)) = nearest {
                self.running = false;
                if let Grip::Key(i) = handle.grip {
                    self.ride.key = i;
                    self.jump(handle.tick);
                }
                if let Grip::Instance(j)
                | Grip::Clip(j)
                | Grip::ClipAngle(j)
                | Grip::ClipScale(j)
                | Grip::Driver(j, _) = handle.grip
                {
                    self.ride.instance = self.effect.ride_plan.instances[j].key.clone();
                    self.jump(handle.tick);
                }
                self.ride.drag = Some(Drag {
                    before: self.snapshot.clone(),
                    selection: selection(self),
                    tick: self.tick,
                    handle,
                    camera,
                    rect: r.rect,
                    mouse: m,
                    depth: mods.ctrl || mods.command,
                    draft: None,
                });
            } else if !self.ride.events
                && let Some(index) = pick_path(self, camera, r.rect, m, subject.source())
                && self.ride.track != index
            {
                self.ride.track = index;
                self.ride.key = 0;
                self.running = false;
            }
        }
        let Some(mut drag) = self.ride.drag.take() else {
            self.camera.navigate(r, self.invert_x);
            return;
        };
        if let Some(p) = mouse {
            drag.draft = drag.update(self, p, mods.shift);
        }
        if down {
            self.ride.drag = Some(drag);
        } else if release
            && mouse.is_some()
            && let Some(op) = drag.draft
        {
            self.ride_apply(vec![op]);
        }
    }
}

fn note(draw: &Painter, p: Pos2, text: &str, tint: Color32) {
    let font = FontId::proportional(13.);
    draw.text(
        p + Vec2::splat(1.),
        Align2::LEFT_CENTER,
        text,
        font.clone(),
        Color32::BLACK,
    );
    draw.text(p, Align2::LEFT_CENTER, text, font, tint);
}
fn circle(draw: &Painter, p: Pos2, tint: Color32, active: bool) {
    draw.circle_filled(p, if active { 6. } else { 4. }, tint);
    draw.circle_stroke(p, if active { 7. } else { 5. }, (1.5, Color32::BLACK));
}
fn draw_range(
    draw: &Painter,
    camera: Camera,
    rect: Rect,
    app: &Studio,
    cue: &Response,
    handles: &[Handle],
    preview: bool,
) {
    let plan = &app.effect.ride_plan;
    let project = |p| screen(camera, rect, p).0;
    let color = if !cue.enabled {
        DIM
    } else if preview {
        AMBER
    } else {
        BLUE
    };
    let wire = color.gamma_multiply(0.8);
    if matches!(cue.kind, Trigger::Touch | Trigger::Leave) {
        let Some(h) = handles.first() else { return };
        let radius = (105. / f64::from(screen(camera, rect, h.at).1)).clamp(0.5, 48.);
        for s in [-1_f64, -0.5, 0., 0.5, 1.] {
            let at = |x: f64, z: f64| {
                let r = radius / display_scale(plan, cue, h.tick);
                project(plus(
                    h.at,
                    plan.report_map_at(&cue.id, h.tick)
                        .vector([x * r, 0., z * r]),
                ))
            };
            let pen = (
                1.,
                wire.gamma_multiply(if s.abs() == 1. { 1. } else { 0.55 }),
            );
            draw.line_segment([at(s, -1.), at(s, 1.)], pen);
            draw.line_segment([at(-1., s), at(1., s)], pen);
        }
        let p = project(h.at);
        circle(draw, p, color, true);
        note(
            draw,
            p + Vec2::new(12., 15.),
            &format!("局部平面  Y {:.3}", cue.level),
            color,
        );
    } else if matches!(cue.kind, Trigger::Enter | Trigger::Exit) {
        let c = sphere_center(plan, cue, app.tick);
        let radius = display_radius(plan, cue, app.tick);
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let line = (0..=48)
                .map(|k| {
                    let mut p = c;
                    let (s, v) = (TAU * f64::from(k) / 48.).sin_cos();
                    p[i] += s * radius;
                    p[j] += v * radius;
                    project(p)
                })
                .collect();
            draw.add(egui::Shape::line(line, (1.15, wire)));
        }
        if let Some(id) = &cue.other {
            draw.circle_stroke(project(c), 5., (1.8, color));
            note(
                draw,
                project(c) + Vec2::new(10., 14.),
                &format!("跟随  {id}"),
                color,
            );
        }
        for h in handles {
            let p = project(h.at);
            if h.grip == Grip::Radius {
                draw.line_segment([project(c), p], (1., wire));
                note(
                    draw,
                    p + Vec2::new(10., 0.),
                    &format!("半径  {radius:.3}"),
                    color,
                );
            }
            circle(draw, p, color, h.grip == Grip::Center);
        }
    }
    if preview {
        return;
    }
    if let Some(found) = plan.cues.iter().find(|r| r.id == cue.id)
        && let Some(hit) = found.contact
    {
        let p = project(hit.position);
        let color = if found.active { AMBER } else { DIM };
        draw.circle_stroke(p, 10., (2., color));
        let time = if hit.tick == 0 {
            0.
        } else {
            f64::from(hit.tick - 1) + hit.fraction
        };
        let state = if !cue.enabled {
            "已停用"
        } else if found.active {
            "触发"
        } else {
            "未播放"
        };
        note(
            draw,
            p + Vec2::new(12., -15.),
            &format!("{state}  {time:.2} 刻"),
            color,
        );
        // For a moving sphere the target may already have left the hit
        // location. Show the exact centre-to-contact distance at swept time.
        if let Some(id) = cue.other.as_deref()
            && let Some(a) = plan.position(id, hit.tick.saturating_sub(1))
            && let Some(b) = plan.position(id, hit.tick)
        {
            let center = project(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * hit.fraction));
            draw.line_segment([center, p], (1.6, color));
            draw.circle_stroke(center, 3., (1.5, color));
        }
    }
}

impl Studio {
    pub(in crate::studio) fn ride_overlay(&self, ui: &Ui, r: &egui::Response, camera: Camera) {
        if self.ride.page == super::Page::Component {
            return self.component_overlay(ui, r, camera);
        }
        if self.ride.signal.open {
            return self.signal_overlay(ui, r, camera);
        }
        let rect = r.rect;
        let draw = ui.painter_at(rect);
        let Some(mut subject) = Subject::read(self) else {
            let help = if self.ride.events {
                "添加响应以检查触发范围"
            } else {
                "创建轨迹或提取共同位移"
            };
            note(&draw, rect.left_top() + Vec2::new(18., 50.), help, DIM);
            return;
        };
        let plan = &self.effect.ride_plan;
        let project = |p| screen(camera, rect, p).0;
        let drag = self.ride.drag.as_ref();
        let draft = drag.and_then(Drag::draft);
        if let Some(Edit::Link { response }) = draft {
            subject = Subject::Event(response.clone());
        }
        let selected = subject.source();
        traces(self, camera, rect, selected, |_, id, line| {
            let chosen = id == selected;
            let stroke = if chosen {
                (1.9, MINT)
            } else {
                (1.1, DIM.gamma_multiply(0.58))
            };
            draw.add(egui::Shape::line(line, stroke));
            if let Some(p) = plan.position(id, self.tick) {
                let center = project(p);
                draw.circle_stroke(center, if chosen { 10. } else { 4. }, stroke);
            }
        });
        let mut handles = subject.grips(self, camera, rect);
        if let Subject::Path(track) = &subject {
            if let Some(Edit::Key { key, .. }) = draft
                && let Some(h) = handles.get_mut(self.ride.key)
            {
                // Keep the same parent transform throughout the gesture.
                h.at = plan.parent(track, h.tick).point(key.value);
                for neighbor in [self.ride.key.checked_sub(1), self.ride.key.checked_add(1)]
                    .into_iter()
                    .flatten()
                {
                    if let Some(other) = handles.get(neighbor) {
                        draw.line_segment(
                            [project(handles[self.ride.key].at), project(other.at)],
                            (1.6, AMBER),
                        );
                    }
                }
            }
            for h in &handles {
                let selected = h.grip == Grip::Key(self.ride.key);
                let p = project(h.at);
                if rect.expand(10.).contains(p) {
                    circle(&draw, p, if selected { AMBER } else { MINT }, selected);
                    if selected {
                        let label = if draft.is_some() {
                            let [x, y, z] = h.at;
                            format!("X {x:.3}   Y {y:.3}   Z {z:.3}")
                        } else {
                            format!("点 {}   ·   {} 刻", self.ride.key + 1, h.tick)
                        };
                        note(&draw, p + Vec2::new(12., -14.), &label, AMBER);
                    }
                }
            }
        } else if let Subject::Event(cue) = &subject {
            if self.ride.page == super::Page::Clips && self.current_clip().is_some() {
                clip::draw(self, cue, &draw, rect, draft, camera);
            } else if self.ride.page == super::Page::Socket {
                if let Some(h) = handles.first() {
                    // The member can rotate around the path, so the centreline
                    // alone does not explain when the tip crosses the plane.
                    let offset = cue.socket.as_ref().map_or([0.; 3], |s| s.offset);
                    let end = (self.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32)
                        .saturating_sub(1);
                    let path = (0..end)
                        .step_by(end.div_ceil(480).max(1) as usize)
                        .chain([end])
                        .filter_map(|t| plan.socket(&cue.id, t))
                        .map(|b| project(b.point(offset)))
                        .collect::<Vec<_>>();
                    draw.add(egui::Shape::line(path, (1.25, BLUE)));
                    if matches!(cue.kind, Trigger::Touch | Trigger::Leave) {
                        let base = plane_anchor(plan, cue, h.tick, h.at);
                        draw.line_segment([project(base), project(h.at)], (1., AMBER));
                        for axis in [0, 2] {
                            let mut along = [0.; 3];
                            along[axis] = 0.4 / display_scale(plan, cue, h.tick);
                            let delta = plan.report_map_at(&cue.id, h.tick).vector(along);
                            let a = plus(base, delta);
                            let b = plus(base, delta.map(|x| -x));
                            draw.line_segment([project(a), project(b)], (1., AMBER));
                        }
                    }
                    let p = project(h.at);
                    if let Some(origin) = plan.position(&cue.source, self.tick) {
                        draw.line_segment([project(origin), p], (1.5, MINT));
                    }
                    circle(&draw, p, MINT, true);
                    let [x, y, z] = h.at;
                    note(
                        &draw,
                        p + Vec2::new(12., -16.),
                        &format!("挂点   {x:.2} / {y:.2} / {z:.2}"),
                        MINT,
                    );
                    for hit in plan.instances.iter().filter(|i| i.event == cue.id) {
                        draw.circle_stroke(project(hit.contact.position), 8., (1.25, AMBER));
                    }
                }
            } else if self.ride.page == super::Page::Score && cue.repeat.is_some() {
                let mut focus = None;
                for h in &handles {
                    let Grip::Instance(j) = h.grip else {
                        continue;
                    };
                    let hit = &plan.instances[j];
                    let chosen = hit.key == self.ride.instance;
                    let tint = if !hit.active {
                        DIM
                    } else if chosen {
                        AMBER
                    } else {
                        MINT
                    };
                    let p = project(h.at);
                    draw.line_segment([project(hit.contact.position), p], (1., tint));
                    draw.circle_stroke(p, if chosen { 12. } else { 8. }, (1.2, tint));
                    circle(&draw, p, tint, chosen);
                    if chosen && rect.contains(p) {
                        focus = Some((p, hit, tint));
                    }
                }
                // The trajectory can fold over itself from a side view. Keep
                // just one caption, outside the marker, above the grid.
                if let Some((p, hit, tint)) = focus {
                    let caption = format!(
                        "第 {} 次 · {}t · {} 点",
                        hit.occurrence, hit.start, hit.assigned
                    );
                    let text = draw.layout_no_wrap(caption, FontId::proportional(14.), tint);
                    let size = text.size() + Vec2::new(16., 8.);
                    let left = rect.left() + 4.;
                    let x =
                        (p.x - size.x * 0.5).clamp(left, (rect.right() - size.x - 4.).max(left));
                    let y = if p.y + size.y + 27. > rect.bottom() {
                        p.y - size.y - 19.
                    } else {
                        p.y + 19.
                    };
                    let ink = Rect::from_min_size(Pos2::new(x, y), size);
                    draw.rect_filled(ink, 4., Color32::from_rgb(17, 27, 41));
                    draw.galley(ink.min + Vec2::new(8., 4.), text, tint);
                }
            } else {
                draw_range(&draw, camera, rect, self, cue, &handles, draft.is_some());
            }
        }
        let help = if let Some(d) = drag {
            format!(
                "{}草稿   ·   松开重算   ·   Shift 吸附   ·   Esc 取消",
                d.handle.grip.label()
            )
        } else if self.ride.events
            && self.ride.page == super::Page::Clips
            && self.current_clip().is_some()
        {
            "整组 · 中心移动 · 黄柄缩放 · 蓝柄转向 · 淡圈为相邻层 +9t".to_owned()
        } else if self.ride.events && self.ride.page == super::Page::Socket {
            "蓝线为挂点路径   ·   拖青点改偏移   ·   Ctrl 纵深   ·   金圈为接触点".to_owned()
        } else if self.ride.events
            && self.ride.page == super::Page::Score
            && matches!(&subject, Subject::Event(c) if c.repeat.is_some())
        {
            "拖动触点调整本次偏移   ·   拖动色条错拍   ·   双击色条编辑源图层".to_owned()
        } else if self.ride.events {
            match subject {
                Subject::Event(c) if matches!(c.kind, Trigger::Touch | Trigger::Leave) => {
                    "上下拖动水平面   ·   金环标出接触点".to_owned()
                }
                Subject::Event(c)
                    if matches!(c.kind, Trigger::Enter | Trigger::Exit) && c.other.is_some() =>
                {
                    "拖动半径   ·   球心跟随另一轨迹".to_owned()
                }
                Subject::Event(c) if matches!(c.kind, Trigger::Enter | Trigger::Exit) => {
                    "拖动球心或半径   ·   Ctrl 拖动球心改变纵深".to_owned()
                }
                _ => "金环标出触发点   ·   拖动空白处旋转视角".to_owned(),
            }
        } else {
            "点选轨迹   ·   拖动关键点   ·   Ctrl 纵深   ·   Shift 吸附".to_owned()
        };
        note(&draw, rect.left_top() + Vec2::new(18., 50.), &help, DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;
    use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput};
    use serde_json::json;

    fn frame(ctx: &Context, app: &mut Studio, events: Vec<Event>) {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(880., 620.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.viewport(ui).unwrap());
            },
        );
    }
    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }
    fn init(ctx: &Context, kind: &str) -> Result<Studio> {
        let layer = |id: &str| {
            json!({"id":id,"source":{"type":"generator","kind":"ring","settings":{"count":{"const":8},"radius":{"const":0.5}}},
            "schedule":{"type":"once","at_tick":0},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.25,0.]},"scale":{"const":0.5}}}})
        };
        let doc = json!({"format":"mc-particle-effect","id":"viewport83","schema_version":1,"minecraft_version":"1.21.8",
            "timeline":{"duration_ticks":12,"loop":false},"emitters":[layer("lamp"),layer("wave")],
            "rides":[{"id":"fall","members":[{"layer":"lamp"}],"orient":true,
                "keys":[{"tick":0,"value":[0.,2.,0.]},{"tick":10,"value":[0.,-2.,0.]}]},
                {"id":"leaf","members":[],"parent":"fall","uniform":true,
                "keys":[{"tick":0,"value":[0.,0.,0.]},{"tick":7,"value":[0.,0.,1.]},{"tick":10,"value":[0.,0.,2.]}]}],
            "responses":[{"id":"ripples","source":"fall","target":"wave","at":0,"anchor":[0.,0.,0.],
               "kind":kind,"level":0.0,"radius":1.0}]});
        let mut app = Studio::fresh()?;
        app.load(&serde_json::to_vec(&doc)?)?;
        app.open_ride();
        app.camera = Camera::default();
        app.jump(3);
        for _ in 0..3 {
            frame(ctx, &mut app, vec![]);
        }
        Ok(app)
    }
    fn point(app: &Studio, g: Grip) -> Pos2 {
        let camera = app.physics_camera();
        let rect = app.editor.rect.unwrap();
        let p = Subject::read(app)
            .unwrap()
            .handles(&app.effect.ride_plan, app.tick, camera, rect)
            .into_iter()
            .find(|h| h.grip == g)
            .unwrap()
            .at;
        screen(camera, rect, p).0
    }
    fn press(ctx: &Context, app: &mut Studio, at: Pos2) {
        frame(ctx, app, vec![Event::PointerMoved(at), button(at, true)]);
        assert!(app.editing());
    }
    fn move_without_commit(ctx: &Context, app: &mut Studio, at: Pos2) {
        let old = app.snapshot.clone();
        frame(ctx, app, vec![Event::PointerMoved(at)]);
        assert!(app.ride.drag.as_ref().unwrap().draft().is_some());
        assert_eq!(app.snapshot, old);
    }
    fn release(ctx: &Context, app: &mut Studio, to: Pos2) {
        frame(ctx, app, vec![Event::PointerMoved(to), button(to, false)]);
        assert!(!app.editing());
    }

    #[test]
    fn component88_adopted_path_event_and_clip_use_world_handles_and_local_edits() -> Result<()> {
        use super::super::Page;
        let mut doc: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../examples/hl88_c.mcfx.json"))?;
        // Move the eastern bell away from its authored centre, turn it and
        // enlarge it. Its sampling anchor still crosses the wind at 231 t.
        let east = &mut doc["components"][0]["instances"][1];
        east["scale"] = json!(1.5);
        east["yaw"] = json!(90.);
        east["offset"] = json!([0.36, 0.4, -0.15]);
        let mut app = Studio::fresh()?;
        app.load(&serde_json::to_vec(&doc)?)?;
        app.open_ride();
        app.ride.track = 2;
        app.ride.cue = 6;
        app.jump(231);
        let before = app.snapshot.clone();
        let camera = Camera::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(880., 620.));
        let near = |a: Point, b: Point| {
            assert!(
                a.into_iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6),
                "{a:?} != {b:?}"
            );
        };
        let drag = |app: &Studio, grip: Grip| {
            let handle = Subject::read(app)
                .unwrap()
                .grips(app, camera, rect)
                .into_iter()
                .find(|h| h.grip == grip)
                .unwrap();
            let (mouse, px) = screen(camera, rect, handle.at);
            let delta = Vec2::new(21., 0.);
            let moved = plus(handle.at, camera.plane(delta / px).map(f64::from));
            let gesture = Drag {
                before: before.clone(),
                selection: selection(app),
                tick: app.tick,
                handle,
                camera,
                rect,
                mouse,
                depth: false,
                draft: None,
            };
            (
                handle.at,
                moved,
                gesture.update(app, mouse + delta, false).unwrap(),
            )
        };
        app.ride.events = false;
        let plan = &app.effect.ride_plan;
        let (at, moved, edit) = drag(&app, Grip::Key(0));
        near(at, [2.88, 2.79, 0.75]);
        near(at, plan.position("east_swing", 2).unwrap());
        let Edit::Key { key, .. } = edit else {
            panic!()
        };
        near(plan.report_map("east_swing").point(key.value), moved);
        app.ride.events = true;
        app.ride.page = Page::Cue;
        let (at, moved, edit) = drag(&app, Grip::Center);
        near(at, [2.88, 3.12, 0.75]);
        let Edit::Link { mut response } = edit else {
            panic!()
        };
        near(sphere_center(plan, &response, 231), moved);
        assert!((display_radius(plan, &response, 231) - 1.02).abs() < 1e-6);
        response.level = 2.72;
        assert!((plane_anchor(plan, &response, 231, [0.; 3])[1] - 3.12).abs() < 1e-6);
        let (at, _, edit) = drag(&app, Grip::Radius);
        let Edit::Link { response } = edit else {
            panic!()
        };
        let expected = 1.02 + f64::from(21. / screen(camera, rect, at).1);
        assert!((display_radius(plan, &response, 231) - expected).abs() < 1e-6);
        let i = plan
            .instances
            .iter()
            .position(|h| h.event == "east_pulse")
            .unwrap();
        let hit = plan.instances[i].contact;
        assert_eq!(hit.tick, 231);
        let map = plan.report_map("east_pulse");
        app.ride.page = Page::Score;
        let (at, moved, edit) = drag(&app, Grip::Instance(i));
        near(at, hit.position);
        let Edit::Link { response } = edit else {
            panic!()
        };
        let edit = &response.repeat.as_ref().unwrap().edits[0];
        near(plus(hit.position, map.vector(edit.transform.offset)), moved);
        app.ride.page = Page::Clips;
        let (at, moved, edit) = drag(&app, Grip::Clip(i));
        near(at, hit.position);
        let Edit::ClipInstance { edit, .. } = edit else {
            panic!()
        };
        near(plus(hit.position, map.vector(edit.transform.offset)), moved);
        assert_eq!(app.snapshot, before);
        Ok(())
    }

    #[test]
    fn ride83_viewport_parent_space_click_drag_cancel_and_undo() -> Result<()> {
        let ctx = Context::default();
        let mut app = init(&ctx, "touch")?;
        let old = app.snapshot.clone();
        // Pick the child's guide, then its second control. Equal-distance
        // motion reaches it at 5 even though the authored key time is 7.
        app.ride.track = 1;
        let p = point(&app, Grip::Key(1));
        app.ride.track = 0;
        frame(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(p), button(p, true)],
        );
        release(&ctx, &mut app, p);
        assert_eq!(app.ride.track, 1);
        let q = p + Vec2::new(25., -12.);
        press(&ctx, &mut app, p);
        assert_eq!(app.tick, 5);
        move_without_commit(&ctx, &mut app, q);
        frame(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        release(&ctx, &mut app, q);
        assert_eq!(app.snapshot, old);
        press(&ctx, &mut app, p);
        move_without_commit(&ctx, &mut app, q);
        let end = p + Vec2::new(10., -4.);
        move_without_commit(&ctx, &mut app, end);
        release(&ctx, &mut app, end);
        assert_ne!(app.snapshot, old);
        let track = app.current_ride().unwrap();
        assert_eq!(track.keys[1].tick, 7);
        let dragged = app
            .effect
            .ride_plan
            .parent(&track, 5)
            .point(track.keys[1].value);
        assert!(
            screen(app.camera, app.editor.rect.unwrap(), dragged)
                .0
                .distance(end)
                < 0.1
        );
        app.history(true);
        assert_eq!(app.snapshot, old);
        Ok(())
    }

    #[test]
    fn ride83_timeline_moves_keys_and_finds_the_new_event() -> Result<()> {
        let ctx = Context::default();
        let mut app = init(&ctx, "touch")?;
        let old = app.snapshot.clone();
        let tick_frame = |app: &mut Studio, events: Vec<Event>| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 360.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.ride_lane(ui, 160., 12));
                },
            );
        };
        tick_frame(&mut app, vec![]);
        tick_frame(&mut app, vec![]);
        let rect = app.ride.lane_rect.unwrap();
        let v = app.tools.view;
        let marker = |t, f| {
            Pos2::new(
                v.x(t, rect.left() + 71., rect.width() - 87.),
                rect.top() + rect.height() * f,
            )
        };
        let p = marker(10, 0.57);
        let q = marker(6, 0.57);
        tick_frame(&mut app, vec![Event::PointerMoved(p), button(p, true)]);
        tick_frame(&mut app, vec![Event::PointerMoved(q)]);
        assert_eq!(app.snapshot, old);
        tick_frame(&mut app, vec![button(q, false)]);
        assert_eq!(app.doc["rides"][0]["keys"][1]["tick"], 6);
        assert_eq!(app.doc["rides"][0]["keys"][1]["uid"], 10);
        assert_eq!(app.effect.ride_plan.instances[0].key, "k10");
        assert_eq!(app.effect.ride_plan.cues[0].start, Some(3));
        let event = marker(3, 0.84);
        tick_frame(
            &mut app,
            vec![Event::PointerMoved(event), button(event, true)],
        );
        tick_frame(&mut app, vec![button(event, false)]);
        assert!(app.ride.events);
        assert_eq!(app.tick, 3);
        app.history(true);
        assert_eq!(app.snapshot, old);
        assert_eq!(app.effect.ride_plan.cues[0].start, Some(5));
        Ok(())
    }

    #[test]
    fn ride83_timeline_adjacent_trigger_and_response_are_separately_selectable() -> Result<()> {
        let ctx = Context::default();
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/dip83.mcfx.json"))?;
        app.open_ride();
        let old = app.snapshot.clone();
        let draw = |app: &mut Studio, events: Vec<Event>| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 360.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.ride_lane(ui, 160., 320));
                },
            );
        };
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        let r = app.ride.lane_rect.unwrap();
        for t in [184, 183, 184] {
            let m = Pos2::new(
                app.tools.view.x(t, r.left() + 71., r.width() - 87.),
                r.top() + r.height() * 0.84,
            );
            draw(&mut app, vec![Event::PointerMoved(m), button(m, true)]);
            draw(&mut app, vec![button(m, false)]);
            assert_eq!(app.tick, t);
            assert!(app.ride.events);
            assert_eq!(app.snapshot, old);
        }
        app.ride.retime = Some((0, 3, "flight".to_owned(), 0));
        assert!(app.editing());
        app.history(true);
        assert!(app.ride.retime.is_none());
        Ok(())
    }

    #[test]
    fn ride83_viewport_level_and_sphere_recompute_swept_hit_only_on_release() -> Result<()> {
        for (kind, g, delta) in [
            ("touch", Grip::Level, Vec2::new(0., -16.)),
            ("enter", Grip::Radius, Vec2::new(16., 0.)),
            ("enter", Grip::Center, Vec2::new(0., -10.)),
        ] {
            let ctx = Context::default();
            let mut app = init(&ctx, kind)?;
            app.ride.events = true;
            let before = app.snapshot.clone();
            let hit = app.effect.ride_plan.cues[0].contact.unwrap().position;
            let p = point(&app, g);
            let q = p + delta;
            press(&ctx, &mut app, p);
            assert_eq!(app.ride.drag.as_ref().unwrap().handle.grip, g);
            move_without_commit(&ctx, &mut app, q);
            assert_eq!(app.effect.ride_plan.cues[0].contact.unwrap().position, hit);
            release(&ctx, &mut app, q);
            let after = app.effect.ride_plan.cues[0].contact.unwrap().position;
            assert!(after[1] > hit[1]);
            app.history(true);
            assert_eq!(app.snapshot, before);
        }
        Ok(())
    }

    #[test]
    fn ride83_viewport_bound_sphere_cannot_drag_its_center_and_stale_edits_abort() -> Result<()> {
        let ctx = Context::default();
        let mut app = init(&ctx, "enter")?;
        app.ride.events = true;
        let Subject::Event(mut cue) = Subject::read(&app).unwrap() else {
            panic!()
        };
        cue.other = Some("leaf".into());
        assert!(app.ride_apply(vec![Edit::Link { response: cue }]));
        let camera = app.physics_camera();
        let rect = app.editor.rect.unwrap();
        let handles =
            Subject::read(&app)
                .unwrap()
                .handles(&app.effect.ride_plan, app.tick, camera, rect);
        assert_eq!(handles.len(), 1);
        assert_eq!(handles[0].grip, Grip::Radius);
        let p = point(&app, Grip::Radius);
        let q = p + Vec2::new(12., 0.);
        let old = app.snapshot.clone();
        press(&ctx, &mut app, p);
        move_without_commit(&ctx, &mut app, q);
        app.jump(7);
        release(&ctx, &mut app, q);
        assert_eq!(app.snapshot, old);
        Ok(())
    }

    fn pearl(ctx: &Context, page: super::super::Page) -> Result<Studio> {
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/three84.mcfx.json"))?;
        app.open_ride();
        app.ride.events = true;
        app.ride.page = page;
        app.jump(135);
        app.camera = Camera::default();
        for _ in 0..3 {
            frame(ctx, &mut app, vec![]);
        }
        Ok(app)
    }
    fn grip_at(app: &Studio, grip: Grip) -> Pos2 {
        let camera = app.physics_camera();
        let rect = app.editor.rect.unwrap();
        let handle = Subject::read(app)
            .unwrap()
            .grips(app, camera, rect)
            .into_iter()
            .find(|h| h.grip == grip)
            .unwrap();
        screen(camera, rect, handle.at).0
    }
    #[test]
    fn ride84_socket_grip_controls_contact_and_undo_restores_source() -> Result<()> {
        let ctx = Context::default();
        let mut app = pearl(&ctx, super::super::Page::Socket)?;
        let snapshot = app.snapshot.clone();
        assert_eq!(app.effect.ride_plan.instances.len(), 3);
        let p = grip_at(&app, Grip::Socket);
        let q = p - Vec2::new(0., 22.);
        press(&ctx, &mut app, p);
        move_without_commit(&ctx, &mut app, q);
        release(&ctx, &mut app, q);
        assert!(app.effect.ride_plan.instances.is_empty());
        app.history(true);
        assert_eq!(app.snapshot, snapshot);
        assert_eq!(app.effect.ride_plan.instances.len(), 3);
        Ok(())
    }
    #[test]
    fn ride84_instance_drag_targets_only_selected_impact() -> Result<()> {
        let ctx = Context::default();
        let mut app = pearl(&ctx, super::super::Page::Score)?;
        let snapshot = app.snapshot.clone();
        let p = grip_at(&app, Grip::Instance(1));
        let q = p + Vec2::new(31., 3.);
        press(&ctx, &mut app, p);
        move_without_commit(&ctx, &mut app, q);
        release(&ctx, &mut app, q);
        assert_eq!(app.doc["responses"][0]["repeat"]["edits"][0]["key"], "k135");
        let hits = &app.effect.ride_plan.instances;
        assert_eq!(hits[0].offset, [0.; 3]);
        assert_ne!(hits[1].offset, [0.; 3]);
        assert_eq!(hits[2].offset, [0.; 3]);
        app.history(true);
        assert_eq!(app.snapshot, snapshot);
        Ok(())
    }
    #[test]
    fn ride84_instance_lane_slips_one_response_and_keeps_trigger_time() -> Result<()> {
        let ctx = Context::default();
        let mut app = pearl(&ctx, super::super::Page::Score)?;
        let snapshot = app.snapshot.clone();
        let lane = |app: &mut Studio, events: Vec<Event>| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 360.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.ride_lane(ui, 160., 240));
                },
            );
        };
        lane(&mut app, vec![]);
        lane(&mut app, vec![]);
        let rect = app.ride.lane_rect.unwrap();
        let x = |t| {
            Pos2::new(
                app.tools.view.x(t, rect.left() + 71., rect.width() - 87.),
                rect.center().y,
            )
        };
        let (p, q) = (x(135), x(141));
        lane(&mut app, vec![Event::PointerMoved(p), button(p, true)]);
        lane(&mut app, vec![Event::PointerMoved(q)]);
        assert_eq!(snapshot, app.snapshot);
        lane(&mut app, vec![button(q, false)]);
        let hits = &app.effect.ride_plan.instances;
        assert_eq!(
            hits.iter().map(|i| i.start).collect::<Vec<_>>(),
            vec![90, 141, 171]
        );
        assert_eq!(hits[1].contact.tick, 135);
        app.history(true);
        assert_eq!(app.snapshot, snapshot);
        for _ in 0..2 {
            lane(&mut app, vec![Event::PointerMoved(p), button(p, true)]);
            lane(&mut app, vec![button(p, false)]);
        }
        assert!(!app.ride_open());
        assert_eq!(app.ride.return_tick, Some(135));
        assert_eq!(app.tick, 90);
        assert_eq!(app.doc["emitters"][app.selected]["id"], "water");
        assert_eq!(app.snapshot, snapshot);
        Ok(())
    }
    #[test]
    fn ride84_inspect_all_pages_does_not_change_edited_impact() -> Result<()> {
        use super::super::Page;
        let ctx = Context::default();
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/win84_c.mcfx.json"))?;
        app.open_ride();
        app.ride.events = true;
        app.jump(183);
        let snapshot = app.snapshot.clone();
        let original = app.doc.clone();
        for page in [Page::Socket, Page::Cue, Page::Score, Page::Audit] {
            app.ride.page = page;
            for _ in 0..3 {
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(294., 960.))),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            app.ride_header(ui);
                            app.ride_inspector(ui, 320);
                        });
                    },
                );
            }
            assert_eq!(snapshot, app.snapshot);
            assert_eq!(original, app.doc);
        }
        Ok(())
    }
    #[test]
    fn clip85_viewport_group_handles_commit_only_selected_contact_and_escape_cancels() -> Result<()>
    {
        let ctx = Context::default();
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/pearl84.mcfx.json"))?;
        let clip = mcfx::effect::ride::clip::Clip {
            id: "pool".into(),
            events: vec!["splash".into(), "foam".into()],
            params: vec![serde_json::from_value(serde_json::json!({
                "id":"impact","handle":true,
                "bindings":[{"channel":"scale","curve":[[0,0.5],[2,1.5]]}]
            }))?],
            ..Default::default()
        };
        assert!(app.ride_apply(vec![Edit::Clip { clip }]));
        app.jump(183);
        assert!(app.focus_first_clip());
        app.camera = Camera::default();
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        let index = app
            .effect
            .ride_plan
            .instances
            .iter()
            .position(|h| h.event == "splash" && h.key == "k183")
            .unwrap();
        let before = app.snapshot.clone();
        let effects = |app: &Studio| {
            app.effect
                .ride_plan
                .instances
                .iter()
                .map(|h| (h.key.clone(), h.scale, h.angle, h.offset))
                .collect::<Vec<_>>()
        };
        let original = effects(&app);
        let p = grip_at(&app, Grip::Clip(index));
        let q = p + Vec2::new(20., 12.);
        press(&ctx, &mut app, p);
        move_without_commit(&ctx, &mut app, q);
        frame(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        release(&ctx, &mut app, q);
        assert_eq!(before, app.snapshot);
        for grip in [
            Grip::Clip(index),
            Grip::ClipScale(index),
            Grip::ClipAngle(index),
            Grip::Driver(index, 0),
        ] {
            let p = grip_at(&app, grip);
            let q = p + Vec2::new(20., 10.);
            press(&ctx, &mut app, p);
            move_without_commit(&ctx, &mut app, q);
            release(&ctx, &mut app, q);
            let result = effects(&app);
            assert_eq!(result.len(), 6);
            for (a, b) in original.iter().zip(&result) {
                if a.0 != "k183" {
                    assert_eq!(a, b);
                    continue;
                }
                match grip {
                    Grip::Clip(_) => assert_ne!(a.3, b.3),
                    Grip::ClipScale(_) => assert!(a.1 < b.1),
                    Grip::ClipAngle(_) => assert_ne!(a.2, b.2),
                    Grip::Driver(_, _) => {
                        assert!(a.1 > b.1);
                        let c = app.current_clip().unwrap();
                        assert_eq!(c.params[0].overrides.len(), 1);
                        assert!(c.params[0].overrides["k183"] < 1.);
                    }
                    _ => unreachable!(),
                }
            }
            app.history(true);
            assert_eq!(app.snapshot, before);
        }
        Ok(())
    }
}
