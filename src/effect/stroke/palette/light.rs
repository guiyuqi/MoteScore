//! Spatial grading happens on the final material births. These lights do not
//! create sites, change world blocks, re-run admission, or recolour old dust.
use super::{Grade, Score, Tone, Vec3, between, distinct, ease, label, unit as in_unit};
use crate::effect::{
    Effect,
    focus::Role,
    stroke::{add, cross, distance, dot, lerp, mul, sub, unit},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
mod output;
pub use output::{Link, Part};
pub(crate) use output::{Signal, Stage};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    All,
    #[default]
    Sphere,
    Cylinder,
    Cone,
    Plane,
    Path,
}
impl Shape {
    pub const ALL: [Self; 6] = [
        Self::Sphere,
        Self::Cylinder,
        Self::Cone,
        Self::Plane,
        Self::Path,
        Self::All,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::All => "全域",
            Self::Sphere => "球形",
            Self::Cylinder => "圆柱",
            Self::Cone => "锥形",
            Self::Plane => "平面",
            Self::Path => "沿线",
        }
    }
    pub fn directional(self) -> bool {
        matches!(self, Self::Cone | Self::Cylinder | Self::Plane)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pose {
    pub center: Vec3,
    pub axis: Vec3,
    pub radius: f64,
    pub length: f64,
    pub feather: f64,
    pub amount: f64,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            center: [0., 3., 0.],
            axis: [0., 1., 0.],
            radius: 1.5,
            length: 3.,
            feather: 0.68,
            amount: 1.,
        }
    }
}
fn valid_pos(p: Vec3) -> bool {
    p.into_iter().all(|x| x.abs() <= 4096.)
}
fn direction(from: Vec3, to: Vec3, u: f64) -> Vec3 {
    let a = unit(from);
    let b = unit(to);
    let x = dot(a, b).clamp(-1., 1.);
    if x > 0.999999 {
        return unit(lerp(a, b, u));
    }
    // Antipodal axes need a stable intermediate direction even at half time.
    let tangent = if x < -0.999999 {
        unit(cross(
            a,
            if a[0].abs() < 0.8 {
                [1., 0., 0.]
            } else {
                [0., 1., 0.]
            },
        ))
    } else {
        unit(sub(b, mul(a, x)))
    };
    let (s, c) = libm::sincos(libm::acos(x) * u);
    add(mul(a, c), mul(tangent, s))
}
impl Pose {
    fn valid(self) -> bool {
        valid_pos(self.center)
            && valid_pos(self.axis)
            && dot(self.axis, self.axis) > 1e-12
            && (0.01..=1024.).contains(&self.radius)
            && (0.01..=1024.).contains(&self.length)
            && in_unit(self.feather)
            && in_unit(self.amount)
    }
    fn blend(self, b: Self, w: f64) -> Self {
        let l = |a: f64, b: f64| a + (b - a) * w;
        Self {
            center: lerp(self.center, b.center, w),
            axis: direction(self.axis, b.axis, w),
            radius: l(self.radius, b.radius),
            length: l(self.length, b.length),
            feather: l(self.feather, b.feather),
            amount: l(self.amount, b.amount),
        }
    }
    pub fn coverage(self, shape: Shape, route: &[Vec3], at: Vec3) -> f64 {
        let p = sub(at, self.center);
        let axis = unit(self.axis);
        let along = dot(p, axis);
        let radial = || distance(p, mul(axis, along));
        let d = match shape {
            Shape::All => 0.,
            Shape::Sphere => distance(p, [0.; 3]) / self.radius,
            Shape::Cylinder => (radial() / self.radius).max(2. * along.abs() / self.length),
            Shape::Plane => along.abs() / self.radius,
            Shape::Cone => {
                let s = along / self.length;
                if !(0.0..=1.).contains(&s) {
                    return 0.;
                }
                (radial() / (s * self.radius).max(1e-9)).max(s)
            }
            Shape::Path => route
                .windows(2)
                .map(|edge| {
                    let v = sub(edge[1], edge[0]);
                    let u = (dot(sub(p, edge[0]), v) / dot(v, v).max(1e-12)).clamp(0., 1.);
                    distance(p, add(edge[0], mul(v, u))) / self.radius
                })
                .fold(f64::INFINITY, f64::min),
        };
        if d >= 1. {
            0.
        } else if self.feather == 0. {
            self.amount
        } else {
            self.amount * ease(((1. - d) / self.feather).clamp(0., 1.))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpaceKey {
    pub tick: u32,
    pub pose: Pose,
    #[serde(default)]
    pub smooth: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub layer: String,
    pub arc: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Light {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub solo: bool,
    /// Empty targets applies to all eligible strokes. The role, if any,
    /// further intersects this set with the active visual focus cue.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    pub shape: Shape,
    pub pose: Pose,
    /// Relative to the moving centre. Distinct from animation keys.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub route: Vec<Vec3>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<SpaceKey>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow: Option<Anchor>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mask: Vec<(f64, f64)>,
    pub grade: Grade,
}
impl Default for Light {
    fn default() -> Self {
        Self {
            link: None,
            id: "light".into(),
            label: "暖光".into(),
            enabled: true,
            solo: false,
            layers: vec![],
            role: None,
            shape: Shape::Sphere,
            pose: Pose::default(),
            route: vec![],
            keys: vec![],
            follow: None,
            mask: vec![],
            grade: Grade {
                tone: Tone {
                    warmth: 0.34,
                    lightness: 0.12,
                    ..Default::default()
                },
                ..Default::default()
            },
        }
    }
}
impl Light {
    pub fn at(&self, t: u32) -> Pose {
        let i = self.keys.partition_point(|k| k.tick <= t);
        if i == 0 {
            return self.pose;
        }
        let a = self.keys[i - 1];
        let Some(b) = self.keys.get(i) else {
            return a.pose;
        };
        if t == a.tick {
            return a.pose;
        }
        let u = (t - a.tick) as f64 / (b.tick - a.tick) as f64;
        a.pose.blend(b.pose, if a.smooth { ease(u) } else { u })
    }
    pub fn key(&mut self, t: u32, pose: Pose) {
        match self.keys.binary_search_by_key(&t, |k| k.tick) {
            Ok(i) => self.keys[i].pose = pose,
            Err(i) => self.keys.insert(
                i,
                SpaceKey {
                    tick: t,
                    pose,
                    smooth: true,
                },
            ),
        }
    }
    pub fn origin(&self, fx: &Effect, t: u32) -> Option<Vec3> {
        if self.driven() {
            return fx.light_signal(self, t).map(|s| s.center);
        }
        if let Some(a) = &self.follow {
            fx.stroke_anchor(&a.layer, t, a.arc)
        } else {
            Some([0.; 3])
        }
    }
    pub fn world(&self, fx: &Effect, t: u32) -> Option<Pose> {
        let mut pose = self.at(t);
        if self.driven() {
            return fx.light_signal(self, t).map(|s| self.signal_pose(t, s));
        }
        pose.center = add(pose.center, self.origin(fx, t)?);
        Some(pose)
    }
    pub fn weight(&self, pose: Pose, position: Vec3, arc: f64) -> f64 {
        let w = between(&self.mask, arc, |a, b, u| a + (b - a) * u).unwrap_or(1.);
        w * pose.coverage(self.shape, &self.route, position)
    }
    fn validate(&self, score: &Score, d: u32) -> Result<()> {
        ensure!(
            label(&self.label)
                && self.pose.valid()
                && self.layers.len() <= 128
                && unique(&self.layers),
            "光色层名称、图层范围或空间参数无效。方向不可为零"
        );
        ensure!(
            self.keys.len() <= 128
                && self.keys.windows(2).all(|a| a[0].tick < a[1].tick)
                && self.keys.iter().all(|k| k.tick < d && k.pose.valid()),
            "空间帧应递增且在作品内，最多 128 帧"
        );
        ensure!(
            self.mask.len() <= 64
                && self.mask.windows(2).all(|m| m[0].0 < m[1].0)
                && self.mask.iter().all(|&(arc, x)| in_unit(arc) && in_unit(x)),
            "遮罩节点应沿弧长递增，弧长和权重为 0–1"
        );
        ensure!(
            self.route.len() <= 32
                && self.route.iter().copied().all(valid_pos)
                && (self.shape != Shape::Path
                    || self.route.windows(2).any(|w| distance(w[0], w[1]) > 1e-6)),
            "沿线光区需 2–32 个路径点且不能全部重合"
        );
        ensure!(
            self.follow.as_ref().is_none_or(|a| in_unit(a.arc)),
            "挂接弧长须在 0–1"
        );
        self.grade.validate(score, d)
    }
}
fn unique(ids: &[String]) -> bool {
    ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FocusKey {
    pub tick: u32,
    /// With no named subjects use the active roles from the composition track.
    pub subjects: Vec<String>,
    pub amount: f64,
    #[serde(default)]
    pub smooth: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Attention {
    pub enabled: bool,
    pub subject: Tone,
    pub background: Tone,
    pub keys: Vec<FocusKey>,
}
impl Default for Attention {
    fn default() -> Self {
        Self {
            enabled: false,
            subject: Tone {
                lightness: 0.09,
                warmth: 0.18,
                ..Default::default()
            },
            background: Tone {
                lightness: -0.095,
                saturation: 0.78,
                warmth: -0.1,
                ..Default::default()
            },
            keys: vec![],
        }
    }
}
impl Attention {
    pub fn put(&mut self, key: FocusKey) {
        match self.keys.binary_search_by_key(&key.tick, |k| k.tick) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }
    /// Subject and ground are mixed independently. A zero-amount key fades
    /// the entire adjustment to the underlying grade, including the ground.
    pub fn weights(&self, t: u32, id: &str, role: Option<Role>) -> [f64; 2] {
        if !self.enabled {
            return [0.; 2];
        }
        let from_role = match role {
            Some(Role::Subject | Role::Contour) => 1.,
            Some(Role::Secondary) => 0.45,
            _ => 0.,
        };
        if self.keys.is_empty() {
            return if role.is_some() {
                [from_role, 1. - from_role]
            } else {
                [0.; 2]
            };
        }
        let i = self.keys.partition_point(|k| k.tick <= t);
        if i == 0 {
            return [0.; 2];
        }
        let weights = |a: &FocusKey| {
            if a.subjects.is_empty() && role.is_none() {
                return [0.; 2];
            }
            let m = if a.subjects.is_empty() {
                from_role
            } else if a.subjects.iter().any(|s| s == id) {
                1.
            } else {
                0.
            };
            [m * a.amount, (1. - m) * a.amount]
        };
        let a = &self.keys[i - 1];
        let x = weights(a);
        let Some(b) = self.keys.get(i) else { return x };
        let u = (t - a.tick) as f64 / (b.tick - a.tick) as f64;
        let w = if a.smooth { ease(u) } else { u };
        let y = weights(b);
        std::array::from_fn(|i| x[i] + (y[i] - x[i]) * w)
    }
    fn paint(&self, t: u32, id: &str, role: Option<Role>, rgb: Vec3) -> Vec3 {
        let [a, b] = self.weights(t, id, role);
        let (a, b) = (a * self.subject.mix, b * self.background.mix);
        if a + b <= 0. {
            return rgb;
        }
        let grade = self.subject.blend(self.background, b / (a + b));
        let target = grade.paint(rgb);
        if target == rgb {
            return rgb;
        }
        crate::color::srgb(lerp(
            crate::color::oklab(rgb),
            crate::color::oklab(target),
            (a + b).min(1.),
        ))
    }
}

/// Author's inspection interval. This is measured in material coordinates
/// even after temporal repair. It never changes the light stack or sampling.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Watch {
    pub layer: String,
    pub arc: [f64; 2],
    pub start: u32,
    pub pin: u32,
    pub end: u32,
    pub tolerance: f64,
}
impl Watch {
    pub fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            self.arc.into_iter().all(in_unit)
                && self.arc[0] < self.arc[1]
                && self.pin > 0
                && self.start <= self.pin
                && self.pin < self.end
                && self.end <= duration
                && (0.0..=0.2).contains(&self.tolerance),
            "保护区要求递增的弧长区间、区间内的关注刻和 0–0.2 的可辨性容差"
        );
        Ok(())
    }
    pub fn contains(&self, arc: f64) -> bool {
        (self.arc[0]..=self.arc[1]).contains(&arc)
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lighting {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unified: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub watches: Vec<Watch>,
    pub layers: Vec<Light>,
    pub attention: Attention,
    pub protect: Vec<String>,
    pub respect_roles: bool,
}
impl Default for Lighting {
    fn default() -> Self {
        Self {
            unified: false,
            watches: vec![],
            layers: vec![],
            attention: Attention::default(),
            protect: vec![],
            respect_roles: true,
        }
    }
}
impl Lighting {
    pub(super) fn validate(&self, score: &Score, d: u32) -> Result<()> {
        ensure!(
            self.layers.len() <= 24 && distinct(self.layers.iter().map(|l| l.id.as_str())),
            "光色层最多 24 个，ID 需唯一且合法"
        );
        for x in &self.layers {
            if let Some(l) = &x.link {
                ensure!(
                    self.unified && l.valid() && (l.source.is_empty() || x.follow.is_none()),
                    "跨层联动需要统一光色、有效的强度和唯一的跟随方式"
                );
            }
            x.validate(score, d)
                .with_context(|| format!("光色层 {}", x.label))?;
        }
        ensure!(
            self.protect.len() <= 128 && unique(&self.protect),
            "保护列表重复或超过 128 笔"
        );
        ensure!(self.watches.len() <= 8, "一件作品最多 8 个局部保护区");
        for watch in &self.watches {
            watch.validate(d)?;
        }
        let a = &self.attention;
        a.subject.validate()?;
        a.background.validate()?;
        ensure!(
            a.keys.len() <= 128
                && a.keys.windows(2).all(|w| w[0].tick < w[1].tick)
                && a.keys.iter().all(|k| k.tick < d
                    && k.subjects.len() <= 128
                    && unique(&k.subjects)
                    && in_unit(k.amount)),
            "焦点帧最多 128 个，应递增且在作品内，权重为 0–1，主体不可重复"
        );
        Ok(())
    }
    pub fn check_targets<'a>(&self, strokes: impl Iterator<Item = &'a str>) -> Result<()> {
        let ids: BTreeSet<_> = strokes.collect();
        ensure!(
            self.unified || !ids.is_empty() || (self.layers.is_empty() && !self.attention.enabled),
            "请先创建书写笔触"
        );
        for id in self
            .protect
            .iter()
            .chain(self.watches.iter().map(|w| &w.layer))
            .chain(
                self.layers
                    .iter()
                    .filter_map(|x| x.link.as_ref().map(|l| &l.source))
                    .filter(|s| !s.is_empty()),
            )
            .chain(self.attention.keys.iter().flat_map(|k| &k.subjects))
            .chain(
                self.layers
                    .iter()
                    .flat_map(|x| x.layers.iter().chain(x.follow.iter().map(|a| &a.layer))),
            )
        {
            ensure!(
                ids.contains(id.as_str()),
                "光色或焦点引用了不可用的图层 {id}"
            );
        }
        Ok(())
    }
    pub fn solo(&self) -> bool {
        self.layers.iter().any(|l| l.solo && l.enabled)
    }
    pub fn active(&self) -> bool {
        self.attention.enabled || self.layers.iter().any(|l| l.enabled)
    }
    pub fn retain_targets(&mut self, remaining: &[&str]) {
        // Never allow removal of the final targeted stroke to convert a
        // restricted adjustment into a global one.
        let keep = |s: &String| remaining.contains(&s.as_str());
        let keyed = !self.attention.keys.is_empty();
        self.protect.retain(keep);
        self.watches.retain(|w| keep(&w.layer));
        self.attention.keys.retain_mut(|k| {
            let inherit = k.subjects.is_empty();
            k.subjects.retain(keep);
            inherit || !k.subjects.is_empty()
        });
        if keyed && self.attention.keys.is_empty() {
            self.attention.enabled = false;
        }
        self.layers.retain_mut(|l| {
            let global = l.layers.is_empty();
            l.layers.retain(keep);
            (global || !l.layers.is_empty())
                && l.follow.as_ref().is_none_or(|a| keep(&a.layer))
                && l.link
                    .as_ref()
                    .is_none_or(|x| x.source.is_empty() || keep(&x.source))
        });
    }
    pub fn work(&self) -> u64 {
        self.layers
            .iter()
            .filter(|x| x.enabled)
            .map(|l| {
                if l.shape == Shape::Path {
                    l.route.len() as u64
                } else {
                    1
                }
            })
            .sum()
    }
    pub(in crate::effect::stroke) fn frame<'a>(
        &'a self,
        fx: &Effect,
        t: u32,
    ) -> Result<LightingFrame<'a>> {
        let solo = self.solo();
        let mut layers = Vec::new();
        for x in &self.layers {
            if x.enabled && (!solo || x.solo) {
                let pose = x
                    .world(fx, t)
                    .with_context(|| format!("{} 需要可见的普通笔触作挂点", x.label))?;
                if pose.amount > 0. {
                    layers.push((x, pose));
                }
            }
        }
        Ok(LightingFrame {
            stack: self,
            layers,
            t,
        })
    }
}
pub(in crate::effect::stroke) struct LightingFrame<'a> {
    stack: &'a Lighting,
    layers: Vec<(&'a Light, Pose)>,
    t: u32,
}
impl LightingFrame<'_> {
    pub(in crate::effect::stroke) fn paint(
        &self,
        score: &Score,
        id: &str,
        arc: f64,
        pos: Vec3,
        cue: Option<(Role, bool, f64)>,
        mut rgb: Vec3,
    ) -> Vec3 {
        if self.stack.protect.iter().any(|x| x == id) {
            return rgb;
        }
        let role = cue.map(|c| c.0);
        if self.stack.respect_roles && cue.is_some_and(|(r, allow, _)| allow || r == Role::Contour)
        {
            return rgb;
        }
        for &(layer, pose) in &self.layers {
            if !layer.layers.is_empty() && !layer.layers.iter().any(|x| x == id) {
                continue;
            }
            let w = match layer.role {
                None => 1.,
                Some(k) if Some(k) == role => cue.map_or(0., |x| x.2),
                _ => continue,
            };
            rgb = layer
                .grade
                .paint(score, self.t, arc, rgb, w * layer.weight(pose, pos, arc));
        }
        self.stack.attention.paint(self.t, id, role, rgb)
    }
}
