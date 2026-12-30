//! Authoring in world space, inspection in screen space. A single set of
//! decisions is baked for every viewer. Never feed edits back into motion.
use super::{Effect, PROTECTED_INDEX, ParticleIR, RELEASE_INDEX, Site, Vec3};
use crate::budget::Demand;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
pub mod vision;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Subject,
    Contour,
    Secondary,
    Decoration,
    Ambient,
    Glow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cue {
    pub emitter: String,
    pub track: Option<usize>,
    pub point: Option<u32>,
    pub body: bool,
    pub role: Role,
    pub start: u32,
    pub end: u32,
    pub fade: u32,
    pub allow: bool,
    pub gain: f64,
    pub grain: f64,
}
impl Default for Cue {
    fn default() -> Self {
        Self {
            emitter: String::new(),
            track: None,
            point: None,
            body: false,
            role: Role::Subject,
            start: 0,
            end: 1,
            fade: 0,
            allow: false,
            gain: 1.,
            grain: 1.,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct View {
    pub name: String,
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f64,
    pub aspect: f64,
}
impl Default for View {
    fn default() -> Self {
        Self {
            name: "正面".into(),
            eye: [0., 3.22, 8.],
            target: [0., 3.15, 0.],
            fov: 70.,
            aspect: 16. / 9.,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Program {
    pub smart: bool,
    pub clearance: f64,
    pub softness: f64,
    pub recovery: u32,
    pub history: u32,
    pub strength: f64,
    pub budget: u32,
    pub views: Vec<View>,
    pub cues: Vec<Cue>,
}
impl Default for Program {
    fn default() -> Self {
        let views = [
            ("正面", [0., 3.22, 8.]),
            ("侧面", [-14., 3.22, 0.]),
            ("近景", [0., 3.62, 6.]),
            ("俯视", [0., 19.62, 0.]),
        ]
        .into_iter()
        .map(|(name, eye)| View {
            name: name.into(),
            eye,
            ..View::default()
        })
        .collect();
        Self {
            smart: true,
            clearance: 0.55,
            softness: 0.35,
            recovery: 6,
            history: 12,
            strength: 0.85,
            budget: 0,
            views,
            cues: vec![],
        }
    }
}
#[derive(Default, Debug, Clone, Serialize)]
pub struct Stats {
    pub risk: f64,
    pub glow: f64,
    pub clipped: u32,
    pub subject: u32,
    pub blocker: String,
}
#[derive(Default, Debug, Clone, Serialize)]
pub struct Report {
    pub views: Vec<Vec<Stats>>,
    pub before: Vec<Vec<Stats>>,
    pub removed: u32,
    pub adjusted: u32,
    pub over_budget: u32,
}
#[derive(Debug, Clone)]
pub struct Mark {
    pub position: Vec3,
    pub color: Vec3,
    pub scale: f64,
    pub age: u32,
    pub role: Option<Role>,
    pub weight: f64,
    pub risk: Vec<f64>,
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
struct Camera {
    eye: Vec3,
    x: Vec3,
    y: Vec3,
    z: Vec3,
    lens: f64,
    aspect: f64,
}
impl View {
    fn camera(&self) -> Camera {
        let d = sub(self.target, self.eye);
        let len = libm::sqrt(dot(d, d)).max(1e-8);
        let z = d.map(|k| k / len);
        let h = libm::sqrt(z[0] * z[0] + z[2] * z[2]);
        let x = if h < 1e-8 {
            [1., 0., 0.]
        } else {
            [-z[2] / h, 0., z[0] / h]
        };
        let y = [-x[2] * z[1], x[2] * z[0] - x[0] * z[2], x[0] * z[1]];
        Camera {
            eye: self.eye,
            x,
            y,
            z,
            lens: 1. / libm::tan(self.fov.to_radians() * 0.5),
            aspect: self.aspect,
        }
    }
    /// NDC, positive Y up, and vertical NDC per block. Behind the eye is None.
    pub fn project(&self, pos: Vec3) -> Option<([f64; 2], f64)> {
        self.camera()
            .project(pos)
            .map(|p| ([p.x / self.aspect, p.y], p.k))
    }
}
#[derive(Clone, Copy)]
struct Projection {
    x: f64,
    y: f64,
    k: f64,
}
impl Camera {
    fn project(&self, pos: Vec3) -> Option<Projection> {
        let d = sub(pos, self.eye);
        let z = dot(d, self.z);
        if z <= 1e-5 {
            return None;
        }
        let k = self.lens / z;
        Some(Projection {
            x: dot(d, self.x) * k,
            y: dot(d, self.y) * k,
            k,
        })
    }
}
/// Mounted index bits 7..9, 15 and 26..27 encode instance slots.
pub fn track(index: u32) -> Option<usize> {
    (index & (RELEASE_INDEX | 1 << 25) == 1 << 25).then_some(((index >> 10) & 31) as usize)
}
fn smooth(a: f64) -> f64 {
    let a = a.clamp(0., 1.);
    a * a * (3. - 2. * a)
}
impl Cue {
    pub fn matches(&self, s: &Site<'_>, t: u32, rig: bool) -> bool {
        if self.emitter != s.emitter || !(self.start..self.end).contains(&t) {
            return false;
        }
        if let Some(id) = self.track {
            return track(s.index) == Some(id);
        }
        if self.body || self.point.is_some() {
            if track(s.index).is_some() || s.index & RELEASE_INDEX != 0 {
                return false;
            }
            return self
                .point
                .is_none_or(|p| p == s.index & if rig { 65535 } else { !PROTECTED_INDEX });
        }
        true
    }
    fn envelope(&self, t: u32) -> f64 {
        if self.fade == 0 {
            1.
        } else {
            smooth((t - self.start + 1).min(self.end - t) as f64 / self.fade as f64)
        }
    }
}
impl Program {
    fn validate(&self, e: &Effect) -> Result<()> {
        ensure!(
            (1..=8).contains(&self.views.len()) && self.cues.len() <= 128,
            "视觉焦点需要 1 至 8 个机位，最多 128 段"
        );
        ensure!(
            (0.01..=5.).contains(&self.clearance)
                && (0.01..=5.).contains(&self.softness)
                && self.recovery <= 40
                && self.history <= 40
                && (0.0..=1.).contains(&self.strength)
                && self.budget <= 16384,
            "动态留白范围、强度、时长或预算无效"
        );
        for v in &self.views {
            let d = sub(v.eye, v.target);
            ensure!(
                !v.name.trim().is_empty()
                    && v.name.len() <= 64
                    && (10.0..=150.).contains(&v.fov)
                    && (0.2..=5.).contains(&v.aspect)
                    && v.eye
                        .iter()
                        .chain(&v.target)
                        .all(|x| x.abs() <= 30_000_000.)
                    && dot(d, d) > 1e-8,
                "无效焦点机位，请检查视角与观察距离"
            );
        }
        for c in &self.cues {
            ensure!(
                c.start < c.end
                    && c.end <= e.duration
                    && c.fade <= 72000
                    && (0.05..=2.).contains(&c.gain)
                    && (0.05..=2.).contains(&c.grain),
                "{} 的焦点区间或外观倍率无效",
                c.emitter
            );
            ensure!(
                c.body as usize + c.track.is_some() as usize + c.point.is_some() as usize <= 1,
                "只能选择本体、轨道、单点中的一种"
            );
            let Some(r) = e.emitters.iter().find(|r| r.id == c.emitter) else {
                continue;
            };
            if let Some(i) = c.track {
                ensure!(
                    r.accents
                        .as_ref()
                        .is_some_and(|p| p.reports.iter().any(|x| i < x.signals.len())),
                    "{} 的随动轨道不存在",
                    c.emitter
                )
            }
            if let Some(i) = c.point {
                ensure!(
                    i <= 65535 && (i as usize) < r.geometry.samples.len(),
                    "{} 的焦点采样点不存在",
                    c.emitter
                )
            }
        }
        Ok(())
    }
}

// Match budget::Budget's Java dust quantization including the age-one floor.
pub(super) fn survival(kind: crate::particle::Kind, scale: f64, age: u32) -> f64 {
    if age == 0 {
        return 1.;
    }
    if kind.dust() {
        if age == 1 {
            return 1.;
        }
        let s = ((scale * 1e6).round() / 1e6) as f32;
        let mut k = (age as f32 / s).ceil().clamp(8., 41.) as u32;
        if k > 8 && (k - 1) as f32 * s >= age as f32 {
            k -= 1
        }
        if (k as f32 * s) < age as f32 {
            k += 1
        }
        (10. / k as f64 - 0.25).clamp(0., 1.)
    } else if kind == crate::particle::Kind::EndRod {
        (72u32.saturating_sub(age) as f64 / 12.).min(1.)
    } else {
        kind.survival(age as usize)
    }
}
#[derive(Clone, Copy, Default)]
struct Edit {
    gain: f64,
    grain: f64,
    skip: bool,
    principal: bool,
}
impl Edit {
    fn apply(self, s: &mut Site<'_>) {
        if s.dust.kind.tint() {
            s.dust.color = s.dust.color.map(|v| (v * self.gain).clamp(0., 1.))
        }
        if s.dust.kind.dust() {
            s.dust.scale = (s.dust.scale * self.grain).clamp(0.01, 4.)
        }
    }
}
pub(super) struct Plan {
    program: Program,
    edits: Vec<Vec<Edit>>,
    origins: Vec<Vec<u32>>,
    // Store compact runs to serve layer and total load charts without ever
    // re-expanding trajectories or doing a second projection pass.
    pub(super) costs: HashMap<String, Vec<(usize, u32, Demand)>>,
    report: Option<Report>,
    pub(super) vision: Option<vision::Plan>,
}
impl Plan {
    pub(super) fn color_cue(
        &self,
        t: u32,
        site: &Site<'_>,
        rig: bool,
    ) -> Option<(Role, bool, f64)> {
        self.program
            .cues
            .iter()
            .rev()
            .find(|c| c.matches(site, t, rig))
            .map(|c| (c.role, c.allow, c.envelope(t)))
    }
    pub(super) fn temporal_gain(&self, t: u32, source: usize) -> f64 {
        self.edits[t as usize][source].gain
    }
    pub(super) fn material_grain(&self, t: u32, source: usize) -> f64 {
        self.edits[t as usize][source].grain
    }
    pub(super) fn apply(&self, t: u32, sites: &mut Vec<Site<'_>>, quality: bool) {
        let mut edits = self.edits[t as usize].iter();
        sites.retain_mut(|s| {
            let edit = edits.next().unwrap();
            edit.apply(s);
            // Advertise focus to the existing downstream LOD selector only.
            if quality && edit.principal {
                s.index |= PROTECTED_INDEX;
            }
            !edit.skip
        });
        if let Some(v) = &self.vision {
            v.finish(t, sites);
        }
    }
}
struct Dot<'a> {
    layer: &'a str,
    index: u32,
    cue: Option<&'a Cue>,
    pos: Vec3,
    dust: ParticleIR,
    mix: f64,
    edit: Edit,
    pressure: f64,
}
impl<'a> Dot<'a> {
    fn new(p: &'a Program, s: &Site<'a>, t: u32, rig: bool, manual: bool) -> Self {
        let cue = p.cues.iter().rev().find(|c| c.matches(s, t, rig));
        let mix = cue.map_or(0., |c| c.envelope(t));
        let edit = Edit {
            gain: 1.,
            grain: 1.,
            skip: false,
            principal: cue.is_some_and(|c| matches!(c.role, Role::Subject | Role::Contour)),
        };

        let mut dot = Self {
            layer: s.emitter,
            index: s.index,
            cue,
            pos: s.position,
            dust: s.dust,
            mix,
            edit,
            pressure: 0.,
        };
        if manual {
            dot.apply_cue();
        }
        dot
    }
    fn apply_cue(&mut self) {
        if let Some(c) = self.cue {
            self.edit.gain += self.mix * (c.gain - 1.);
            self.edit.grain += self.mix * (c.grain - 1.);
        }
    }
    fn role(&self) -> Option<Role> {
        self.cue.map(|c| c.role)
    }
    // Separate subjects can obscure one another even though both stay in
    // the pack. Never report the unbroken contour of one subject as clutter.
    fn group(&self) -> (&str, Option<(usize, u32)>) {
        (
            self.layer,
            track(self.index).map(|i| {
                (
                    i,
                    self.index & ((7 << 7) | (1 << 15) | (3 << 26) | (511 << 16)),
                )
            }),
        )
    }
    fn subject(&self) -> bool {
        matches!(self.role(), Some(Role::Subject | Role::Contour))
    }
    fn allow(&self) -> bool {
        self.cue.is_some_and(|c| c.allow)
    }
    fn size(&self) -> f64 {
        if self.dust.kind.dust() {
            (self.dust.scale * self.edit.grain).clamp(0.01, 4.)
        } else {
            self.dust.scale
        }
    }
    fn color(&self) -> Vec3 {
        if self.dust.kind.tint() {
            self.dust.color.map(|x| (x * self.edit.gain).min(1.))
        } else {
            self.dust.color
        }
    }
    fn protect(&self) -> bool {
        self.index & PROTECTED_INDEX != 0 || self.subject() || self.allow() || self.cue.is_none()
    }
    fn source(&self) -> String {
        match track(self.index) {
            Some(k) => format!("{} · 轨 {}", self.layer, k + 1),
            None => self.layer.into(),
        }
    }
}

struct Target<'a> {
    layer: &'a str,
    part: Option<(usize, u32)>,
    landmark: bool,
    pos: Projection,
    size: f64,
    color: Vec3,
    weight: f64,
}
impl Camera {
    fn subjects<'a>(&self, row: &[Dot<'a>], stats: &mut Stats) -> Vec<Target<'a>> {
        row.iter()
            .filter(|s| s.subject())
            .filter_map(|s| {
                stats.subject += 1;
                let Some(pos) = self.project(s.pos) else {
                    stats.clipped += 1;
                    return None;
                };
                let size = s.size() * 0.11 * pos.k;
                if pos.x.abs() + size > self.aspect || pos.y.abs() + size > 1. {
                    stats.clipped += 1;
                }
                if s.allow() || pos.x.abs() > self.aspect + size || pos.y.abs() > 1. + size {
                    return None;
                }
                Some(Target {
                    layer: s.layer,
                    part: s.group().1,
                    landmark: s.cue.is_some_and(|c| c.point.is_some()),
                    pos,
                    size,
                    color: s.color(),
                    weight: s.mix,
                })
            })
            .collect()
    }
    // Measure coverage in subject-space blocks. Further decoration still
    // contributes contrast loss, but foreground particles cover more.
    fn overlap(&self, p: &Program, d: &Dot<'_>, targets: &[Target<'_>]) -> (f64, f64) {
        let Some(q) = self.project(d.pos) else {
            return (0., 0.);
        };
        let size = d.size() * 0.11 * q.k;
        if q.x.abs() > self.aspect + size || q.y.abs() > 1. + size {
            return (0., 0.);
        }
        let mut pressure = 0.0_f64;
        let mut risk = 0.0_f64;
        let same_subject = d.subject().then(|| d.group());
        for s in targets {
            if same_subject == Some((s.layer, s.part)) {
                continue;
            }
            // A lone landmark belongs to the unassigned body around it. The
            // author can still opt into clearance by assigning the body a role.
            if d.cue.is_none() && s.landmark && s.layer == d.layer && track(d.index).is_none() {
                continue;
            }
            let dx = q.x - s.pos.x;
            let dy = q.y - s.pos.y;
            let d2 = dx * dx + dy * dy;
            let radius = size + s.size;
            let far = radius + (p.clearance + p.softness) * s.pos.k;
            if d2 > far * far {
                continue;
            }
            let gap = (libm::sqrt(d2) - radius) / s.pos.k;
            let depth = if q.k >= s.pos.k { 1. } else { 0.78 };
            pressure =
                pressure.max(s.weight * depth * smooth(1. - (gap - p.clearance) / p.softness));
            let c = d.color();
            let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            let diff = sub(c, s.color);
            let affinity = 1. - 0.22 * libm::sqrt(dot(diff, diff));
            let coverage = smooth(1. - gap / 0.25) * (size / s.size.max(1e-9)).min(1.);
            risk = risk.max(s.weight * depth * affinity * coverage * (0.3 + 0.7 * light));
        }
        (pressure, risk)
    }
}
impl Program {
    // First pass looks ahead from each birth to nearby subjects. A trail
    // already sent to the client cannot be removed when a subject arrives.
    fn scan(
        &self,
        rows: &mut [Vec<Dot<'_>>],
        looping: bool,
        first: bool,
    ) -> Result<Vec<Vec<Stats>>> {
        let mut out = Vec::new();
        let mut work = 120_000_000usize;
        for view in &self.views {
            let camera = view.camera();
            let mut results = vec![Stats::default(); rows.len()];
            for (t, stat) in results.iter_mut().enumerate() {
                let targets = camera.subjects(&rows[t], stat);
                if targets.is_empty() {
                    continue;
                }
                let mut worst = 0.;
                for age in 0..=self.history as usize {
                    if !looping && age > t {
                        break;
                    }
                    let idx = (t + rows.len() - age % rows.len()) % rows.len();
                    let row = &mut rows[idx];
                    work = work.checked_sub(row.len() * targets.len()).ok_or_else(|| {
                        anyhow::anyhow!(
                            "构图分析超过 1.2 亿次投影比较，请减少主体采样、机位或余辉时长"
                        )
                    })?;
                    for d in row {
                        if d.edit.skip || d.allow() {
                            continue;
                        }
                        let w = survival(d.dust.kind, d.size(), age as u32);
                        if w <= 0. {
                            continue;
                        }
                        let (a, b) = camera.overlap(self, d, &targets);
                        if first {
                            d.pressure = d.pressure.max(a * libm::sqrt(w));
                        }
                        let r = b * w;
                        stat.risk += r;
                        if age > 0 {
                            stat.glow += r
                        }
                        if r > worst {
                            worst = r;
                            stat.blocker = d.source()
                        }
                    }
                }
                let norm = 1. / libm::sqrt(targets.len() as f64);
                stat.risk = 1. - libm::exp(-stat.risk * norm);
                stat.glow = 1. - libm::exp(-stat.glow * norm);
            }
            out.push(results);
        }
        Ok(out)
    }
    fn grade(&self, rows: &mut [Vec<Dot<'_>>], report: &mut Report, looping: bool) {
        let mut memory = HashMap::new();
        let length = rows.len();
        let pre = if looping { self.recovery as usize } else { 0 };
        for time in 0..length + pre {
            let row = &mut rows[(time + length - pre % length) % length];
            let mut candidates = Vec::new();
            let mut kept = row.len();
            for (i, d) in row.iter_mut().enumerate() {
                if !self.smart || d.allow() || d.subject() || d.cue.is_none() {
                    continue;
                }
                let key = (d.layer, d.index & !PROTECTED_INDEX);
                let last = memory.entry(key).or_insert((0usize, 0.0_f64));
                let recovery =
                    last.1 * (1. - (time - last.0) as f64 / (1. + self.recovery as f64)).max(0.);
                if d.pressure >= recovery {
                    *last = (time, d.pressure)
                }
                if time < pre {
                    continue;
                }
                let role = match d.role().unwrap() {
                    Role::Secondary => 0.66,
                    Role::Decoration => 0.9,
                    Role::Ambient | Role::Glow => 1.,
                    _ => 0.,
                };
                let a = self.strength * role * d.mix * d.pressure.max(recovery);
                // Keep mandatory contour sites, and avoid tick-dependent noise.
                d.edit.gain *= 1. - 0.79 * a;
                d.edit.grain *= 1. - 0.68 * a;
                let rank = ((d.index.wrapping_mul(2654435761) >> 16) as f64 + 0.5) / 65536.;
                if !d.protect() {
                    if rank < 0.55 * smooth((a - 0.46) / 0.54) && role > 0.7 {
                        d.edit.skip = true;
                        kept -= 1;
                    } else {
                        candidates.push((a + role * 0.6 - rank * 0.12, i));
                    }
                }
            }
            if time < pre {
                continue;
            }
            if self.budget > 0 && kept > self.budget as usize {
                if self.smart {
                    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
                    for (_, i) in candidates.into_iter().take(kept - self.budget as usize) {
                        row[i].edit.skip = true;
                        kept -= 1
                    }
                }
                if kept > self.budget as usize {
                    report.over_budget += 1
                }
            }
            report.removed += (row.len() - kept) as u32;
            report.adjusted += row
                .iter()
                .filter(|d| !d.edit.skip && (d.edit.gain != 1. || d.edit.grain != 1.))
                .count() as u32;
        }
    }
}
impl Effect {
    pub(super) fn prepare_focus(
        &mut self,
        focus: Option<Program>,
        vision: Option<vision::Program>,
    ) -> Result<()> {
        let explicit = focus.is_some();
        let p = focus.unwrap_or_default();
        p.validate(self)?;
        ensure!(
            self.counts.total <= 500_000
                && self.duration as usize * self.emitters.len() <= 1_000_000,
            "视觉分析上限为 50 万点、100 万图层刻，请缩短作品或降低采样"
        );
        if let Some(v) = &vision {
            v.validate(self, p.views.len())?;
        }
        let (edits, report, costs, vision) = {
            let mut rows = Vec::new();
            let rigs: HashMap<_, _> = self
                .emitters
                .iter()
                .map(|e| (e.id.as_str(), e.geometry.skeleton.is_some()))
                .collect();
            for t in 0..self.duration {
                let sites = self.unfocused_frame(t)?;
                rows.push(
                    sites
                        .iter()
                        .map(|s| Dot::new(&p, s, t, rigs[s.emitter], p.smart))
                        .collect::<Vec<_>>(),
                );
            }
            let mut report = explicit.then(Report::default);
            if let Some(r) = &mut report {
                r.before = p.scan(&mut rows, self.looping, true)?;
                // The before side is raw for manual grading, manual for smart.
                if !p.smart {
                    for d in rows.iter_mut().flatten() {
                        d.apply_cue();
                    }
                }
                p.grade(&mut rows, r, self.looping);
            }
            let vision = vision
                .map(|v| v.plan(self, &p.views, &mut rows))
                .transpose()?;
            if let Some(r) = &mut report {
                r.views = p.scan(&mut rows, self.looping, false)?;
            }
            let mut costs: HashMap<_, Vec<(usize, u32, Demand)>> =
                self.layer_ids().map(|id| (id.to_owned(), vec![])).collect();
            for (t, row) in rows.iter().enumerate() {
                for dot in row.iter().filter(|d| !d.edit.skip) {
                    let runs = costs.get_mut(dot.layer).unwrap();
                    let cost = Demand {
                        kind: dot.dust.kind,
                        count: dot.dust.count,
                        force: dot.dust.force,
                        scale: dot.size(),
                    };
                    if let Some((n, at, prev)) = runs.last_mut()
                        && *at == t as u32
                        && *prev == cost
                    {
                        *n += 1;
                    } else {
                        runs.push((1, t as u32, cost))
                    }
                }
            }
            let edits: Vec<Vec<Edit>> = rows
                .into_iter()
                .map(|r| r.into_iter().map(|d| d.edit).collect())
                .collect();
            (edits, report, costs, vision)
        };
        // Store original sampling ordinals only for frames where thinning
        // changed them. F6 can then reuse exactly the same per-site seed.
        let origins = edits
            .iter()
            .map(|row| {
                if row.iter().any(|s| s.skip) {
                    row.iter()
                        .enumerate()
                        .filter_map(|(n, s)| (!s.skip).then_some(n as u32))
                        .collect()
                } else {
                    vec![]
                }
            })
            .collect();
        let loads: Vec<_> = edits
            .iter()
            .map(|row| row.iter().filter(|s| !s.skip).count())
            .collect();
        self.focus = Some(Plan {
            origins,
            costs,
            program: p,
            edits,
            report,
            vision,
        });
        self.counts = super::SiteCounts {
            total: loads.iter().sum(),
            peak: loads.iter().copied().max().unwrap_or(0),
            events: loads.iter().filter(|n| **n > 0).count(),
        };
        self.profile.take();
        self.live_range.take();
        self.lives.take();
        self.types.take();
        for r in &mut self.emitters {
            r.profile.take();
        }
        Ok(())
    }
    pub(crate) fn focus_origin(&self, t: u32, index: usize) -> usize {
        self.focus
            .as_ref()
            .and_then(|p| p.origins.get(t as usize)?.get(index))
            .map_or(index, |n| *n as usize)
    }
    pub fn focus_report(&self) -> Option<&Report> {
        self.focus.as_ref()?.report.as_ref()
    }
    pub fn unfocused_frame(&self, t: u32) -> Result<Vec<Site<'_>>> {
        let mut sites = self.source_frame(t, false)?;
        self.temporal.apply(t, &mut sites, true);
        let offset = self.offset(t);
        for s in &mut sites {
            for (x, d) in s.position.iter_mut().zip(offset) {
                *x += d
            }
        }
        Ok(sites)
    }
    pub fn focus_frame(&self, t: u32) -> Result<Vec<Mark>> {
        ensure!(t < self.duration, "焦点预览超出时间轴");
        let Some(plan) = self.focus.as_ref().filter(|p| p.report.is_some()) else {
            return Ok(vec![]);
        };
        let p = &plan.program;
        let mut marks = Vec::new();
        let mut targets = Vec::new();
        let cameras: Vec<_> = p.views.iter().map(View::camera).collect();
        for age in 0..=p.history {
            if !self.looping && age > t {
                break;
            }
            let tick = (t + self.duration - age % self.duration) % self.duration;
            let sites = self.frame(tick)?;
            let row: Vec<_> = sites
                .iter()
                .map(|s| {
                    let rig = self
                        .emitters
                        .iter()
                        .any(|e| e.id == s.emitter && e.geometry.skeleton.is_some());
                    Dot::new(p, s, tick, rig, false)
                })
                .collect();
            if age == 0 {
                targets = cameras
                    .iter()
                    .map(|c| c.subjects(&row, &mut Stats::default()))
                    .collect::<Vec<_>>();
            }
            for d in row {
                let weight = survival(d.dust.kind, d.size(), age);
                if weight == 0. {
                    continue;
                }
                let risk = cameras
                    .iter()
                    .zip(&targets)
                    .map(|(c, s)| {
                        if d.allow() {
                            0.
                        } else {
                            c.overlap(p, &d, s).1 * weight
                        }
                    })
                    .collect();
                marks.push(Mark {
                    position: d.pos,
                    color: d.color(),
                    scale: d.size(),
                    age,
                    role: d.role(),
                    weight,
                    risk,
                });
            }
        }
        Ok(marks)
    }
}
