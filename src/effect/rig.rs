//! Editable surface families. Resolve copies before validation, budgeting,
//! emission and baking. A seam constrains control rows at evaluation time.
use super::{
    Emitter, LayerMap, Vec3,
    geometry::lerp,
    morph::{Easing, Net, Settings},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{array::from_fn, collections::HashMap, sync::Arc};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Instance {
    pub id: String,
    pub mirror: bool,
    pub rotation: Vec3,
    pub pivot: Vec3,
    pub translation: Vec3,
    pub scale: f64,
    pub delay: i32,
    pub rate: f64,
    pub reverse: bool,
    pub tint: Vec3,
}
impl Default for Instance {
    fn default() -> Self {
        Self {
            id: String::new(),
            mirror: false,
            rotation: [0.; 3],
            pivot: [0.; 3],
            translation: [0.; 3],
            scale: 1.,
            delay: 0,
            rate: 1.,
            reverse: false,
            tint: [1.; 3],
        }
    }
}
impl Instance {
    /// The very same expansion is used for "make independent" in Studio.
    pub fn detach(&self, master: &Value, duration: u32) -> Result<Value> {
        ensure!(
            master["source"]["kind"] == "surface" && master.get("seam").is_none(),
            "请先解除从面接缝，再创建关联副本"
        );
        ensure!(
            super::valid_id(&self.id)
                && (0.01..=100.).contains(&self.scale)
                && (0.01..=100.).contains(&self.rate)
                && self.tint.iter().all(|x| (0.0..=1.).contains(x))
                && [self.rotation, self.translation, self.pivot]
                    .into_iter()
                    .all(super::composition::valid_vec),
            "副本名称、比例、速度、颜色或变换无效"
        );
        let mut s: Settings = serde_json::from_value(master["source"]["settings"].clone())?;
        let first = s.keys.first().context("缺少源形变帧")?.tick;
        let last = s.keys.last().unwrap().tick;
        ensure!(
            s.keys.windows(2).all(|w| w[0].tick < w[1].tick) && last < duration,
            "源面形变帧时间无效"
        );
        let axes = LayerMap::rotation(self.rotation);
        let vector = |mut p: Vec3| {
            if self.mirror {
                p[0] *= -1.;
            }
            axes.vector(p.map(|x| x * self.scale))
        };
        let point = |p: Vec3| {
            let r = vector(from_fn(|i| p[i] - self.pivot[i]));
            from_fn(|i| self.pivot[i] + self.translation[i] + r[i])
        };
        s.reference = s.reference.map(point);
        let mut keys = Vec::new();
        for j in 0..s.keys.len() {
            let i = if self.reverse {
                s.keys.len() - 1 - j
            } else {
                j
            };
            let mut k = s.keys[i].clone();
            let elapsed = if self.reverse {
                last - k.tick
            } else {
                k.tick - first
            };
            let t = i64::from(first)
                + i64::from(self.delay)
                + (f64::from(elapsed) / self.rate).round() as i64;
            ensure!(
                (0..i64::from(duration)).contains(&t),
                "副本 {} 的形变帧超出时间轴，请减小时差或延长时间",
                self.id
            );
            k.tick = t as u32;
            k.net = k.net.map(point);
            for p in &mut k.offsets {
                *p = vector(*p);
            }
            // Wind and scatter are in the common layer space.
            if self.reverse && i > 0 {
                k.easing = match s.keys[i - 1].easing {
                    Easing::EaseIn => Easing::EaseOut,
                    Easing::EaseOut => Easing::EaseIn,
                    Easing::Step => {
                        let next = (f64::from(last - s.keys[i - 1].tick) / self.rate).round()
                            as i64
                            + i64::from(first)
                            + i64::from(self.delay);
                        if next > t + 1 {
                            let mut hold = k.clone();
                            hold.easing = Easing::Step;
                            keys.push(hold);
                            k = s.keys[i - 1].clone();
                            k.tick = t as u32 + 1;
                            k.net = k.net.map(point);
                            for p in &mut k.offsets {
                                *p = vector(*p);
                            }
                        }
                        Easing::Step
                    }
                    e => e,
                };
            }
            keys.push(k);
        }
        ensure!(
            keys.windows(2).all(|w| w[0].tick < w[1].tick),
            "副本帧重叠，请降低播放速度"
        );
        s.keys = keys;
        let tint = |c: Vec3| -> Vec3 { from_fn(|i| c[i] * self.tint[i]) };
        s.tip = s.tip.map(tint);
        let factor = if self.reverse { -self.rate } else { self.rate };
        let origin = f64::from(if self.reverse { last } else { first })
            - (f64::from(first) + f64::from(self.delay)) * factor;
        for l in &mut s.paint {
            l.instance(self.tint, factor, origin);
        }
        let mut layer = master.clone();
        layer.as_object_mut().context("无效源面")?.remove("copies");
        layer["id"] = json!(self.id);
        layer["label"] = json!(format!(
            "{} · {}",
            master["label"].as_str().unwrap_or("曲面"),
            self.id
        ));
        layer["source"]["settings"] = json!(s);
        if self.tint != [1.; 3] {
            let color = layer
                .pointer_mut("/output/config/color")
                .context("仅有颜色的粒子支持染色")?;
            if let Some(c) = color.get_mut("const") {
                *c = json!(tint(serde_json::from_value(c.clone())?));
            } else if let Some(keys) = color["keyframes"].as_array_mut() {
                for k in keys {
                    k["value"] = json!(tint(serde_json::from_value(k["value"].clone())?));
                }
            }
        }
        Ok(layer)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Left,
    Right,
    Base,
    Tip,
}
impl Edge {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Base, Self::Tip];
    pub fn uv(self, t: f64) -> [f64; 2] {
        match self {
            Self::Left => [0., t],
            Self::Right => [1., t],
            Self::Base => [t, 0.],
            Self::Tip => [t, 1.],
        }
    }
    pub fn parameter(self, [u, v]: [f64; 2]) -> f64 {
        if matches!(self, Self::Left | Self::Right) {
            v
        } else {
            u
        }
    }
    pub fn distance(self, q: [f64; 2]) -> f64 {
        let p = self.uv(self.parameter(q));
        (p[0] - q[0]).abs() + (p[1] - q[1]).abs()
    }
    pub fn index(self, i: usize, inner: usize) -> usize {
        match self {
            Self::Left => i * 4 + inner,
            Self::Right => i * 4 + 3 - inner,
            Self::Base => i + inner * 4,
            Self::Tip => i + 12 - inner * 4,
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Seam {
    pub master: String,
    pub from: Edge,
    pub to: Edge,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub smooth: bool,
}
impl Seam {
    pub fn bind(&self, net: &mut Net, parent: &Net) {
        for i in 0..4 {
            let j = if self.flip { 3 - i } else { i };
            let p = parent[self.from.index(j, 0)];
            net[self.to.index(i, 0)] = p;
            if self.smooth {
                net[self.to.index(i, 1)] = lerp(parent[self.from.index(j, 1)], p, 2.);
            }
        }
    }
}
/// Links ordered from this patch to the root. Each source is stored once.
pub(super) type Chain = Vec<(Seam, Arc<Settings>)>;
pub(super) type Joints = HashMap<String, Chain>;
pub(super) fn resolve(bytes: &[u8], layers: &mut Vec<Emitter>, duration: u32) -> Result<Joints> {
    let mut joints = Joints::new();
    if layers
        .iter()
        .all(|e| e.copies.is_empty() && e.seam.is_none())
    {
        return Ok(joints);
    }
    ensure!(
        layers.len() + layers.iter().map(|e| e.copies.len()).sum::<usize>() <= 128,
        "含关联副本最多 128 层"
    );
    let doc: Value = serde_json::from_slice(bytes)?;
    let mut sources = HashMap::new();
    let mut extra = vec![];
    let mut size = 0;
    for (i, e) in layers.iter().enumerate() {
        let l = &doc["emitters"][i];
        let mut chain = Vec::new();
        let mut cursor = i;
        while let Some(seam) = &layers[cursor].seam {
            ensure!(chain.len() < layers.len(), "曲面接缝不能形成循环");
            let m = layers
                .iter()
                .position(|p| p.id == seam.master)
                .context("接缝源面不存在，请先解开接缝")?;
            let p = &doc["emitters"][m];
            ensure!(
                m != i && p["source"]["kind"] == "surface" && l["source"]["kind"] == "surface",
                "接缝必须连接不同曲面，不能形成循环"
            );
            ensure!(
                layers[cursor].copies.is_empty(),
                "请将从面的关联副本转为独立曲面后再连接"
            );
            ensure!(
                ["transform", "group", "modifiers"]
                    .iter()
                    .all(|&k| l[k] == p[k]),
                "共边曲面须使用同一变换、分组和阵列"
            );
            if let std::collections::hash_map::Entry::Vacant(entry) = sources.entry(m) {
                let settings: Settings = serde_json::from_value(p["source"]["settings"].clone())?;
                entry.insert(Arc::new(settings.lower(duration)?.settings));
            }
            chain.push((seam.clone(), Arc::clone(&sources[&m])));
            cursor = m;
        }
        if !chain.is_empty() {
            joints.insert(e.id.clone(), chain);
        }
        for instance in &e.copies {
            let copy = instance.detach(l, duration)?;
            size += serde_json::to_vec(&copy)?.len();
            ensure!(size <= 32 * 1024 * 1024, "副本展开后超过 32 MiB");
            extra.push(serde_json::from_value::<Emitter>(copy)?);
        }
    }
    layers.extend(extra);
    Ok(joints)
}

// Exact half split of each cubic control polygon, including the reference surface.
pub fn split(net: Net, vertical: bool) -> [Net; 2] {
    let mut halves = [net; 2];
    let index = |i, j| if vertical { i * 4 + j } else { j * 4 + i };
    let mid = |a, b| lerp(a, b, 0.5);
    for i in 0..4 {
        let [a, b, c, d] = from_fn(|j| net[index(i, j)]);
        let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
        let (l, r) = (mid(ab, bc), mid(bc, cd));
        let center = mid(l, r);
        for (side, row) in [[a, ab, l, center], [center, r, cd, d]]
            .into_iter()
            .enumerate()
        {
            for (j, p) in row.into_iter().enumerate() {
                halves[side][index(i, j)] = p;
            }
        }
    }
    halves
}
impl Settings {
    pub fn halves(&self, vertical: bool) -> Result<[Self; 2]> {
        ensure!(
            self.count >= 2 && self.keys.iter().all(|k| k.offsets.is_empty()),
            "细分至少需要两点，请先解除点云绑定"
        );
        ensure!(
            self.paint
                .iter()
                .all(|l| l.kind != super::ink::Kind::Line && l.span.is_none()),
            "请将描线转换为跨面纹路后再细分"
        );
        let mut out = [self.clone(), self.clone()];
        for (i, s) in out.iter_mut().enumerate() {
            s.count = (self.count + i) / 2;
            for l in &mut s.paint {
                l.domain = Some(l.domain.unwrap_or_default().half(usize::from(!vertical), i));
            }
            s.reference = split(self.reference, vertical)[i];
            // Subdivide both the scalar mask and the already weighted
            // displacement field. Reconstruct unlocked controls without
            // dividing by a vanishing weight or applying the mask twice.
            s.weights = self
                .weights
                .map(|w| split(w.map(|a| [a; 3]), vertical)[i].map(|p| p[0]));
            for k in &mut s.keys {
                let delta: Net = from_fn(|j| {
                    from_fn(|axis| {
                        (k.net[j][axis] - self.reference[j][axis])
                            * self.weights.map_or(1., |w| w[j])
                    })
                });
                let half = split(delta, vertical)[i];
                k.net = from_fn(|j| {
                    let w = s.weights.map_or(1., |weights| weights[j]);
                    if w == 0. {
                        s.reference[j]
                    } else {
                        from_fn(|axis| s.reference[j][axis] + half[j][axis] / w)
                    }
                });
            }
        }
        Ok(out)
    }
}
