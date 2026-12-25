//! Parent transforms stay separate from per-layer curves and from path translation.
//! A clip is editable source material. Only keys applied to a node affect playback.
use super::{Curve, LayerMap, Transform, Vec3, enabled, valid_id};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub(super) fn valid_vec(v: Vec3) -> bool {
    v.iter().all(|n| n.abs() <= 1_000_000.)
}
impl Transform {
    pub(super) fn validate(&self, duration: u32) -> Result<()> {
        self.translation
            .validate(duration, "translation", valid_vec)?;
        self.rotation_deg
            .validate(duration, "rotation_deg", valid_vec)?;
        self.scale.validate(duration, "scale", valid_vec)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Group {
    id: String,
    #[serde(rename = "label")]
    _label: Option<String>,
    #[serde(default = "enabled")]
    enabled: bool,
    #[serde(default)]
    pivot: Vec3,
    #[serde(default)]
    transform: Transform,
}

pub(super) struct Parents {
    whole: Transform,
    pivot: Vec3,
    groups: Vec<Group>,
}
impl Parents {
    pub fn new(whole: Transform, pivot: Vec3, groups: Vec<Group>, duration: u32) -> Result<Self> {
        ensure!(valid_vec(pivot), "pivot out of range");
        whole.validate(duration).context("whole effect")?;
        ensure!(groups.len() <= 128, "最多 128 个分组");
        let mut ids = HashSet::new();
        for (i, g) in groups.iter().enumerate() {
            ensure!(
                valid_id(&g.id) && ids.insert(&g.id),
                "groups[{i}].id invalid or duplicate"
            );
            ensure!(valid_vec(g.pivot), "groups[{i}].pivot out of range");
            g.transform
                .validate(duration)
                .with_context(|| format!("groups[{i}]"))?;
        }
        Ok(Self {
            whole,
            pivot,
            groups,
        })
    }
    pub fn index(&self, id: &str) -> Result<usize> {
        self.groups
            .iter()
            .position(|g| g.id == id)
            .with_context(|| format!("分组 {id} 不存在"))
    }
    pub fn enabled(&self, index: Option<usize>) -> bool {
        index.is_none_or(|i| self.groups[i].enabled)
    }
    pub fn at(&self, index: Option<usize>, tick: u32) -> (LayerMap, LayerMap) {
        let (outer, axes) = self.whole.maps(tick, self.pivot);
        if let Some(i) = index {
            let g = &self.groups[i];
            let (inner, orient) = g.transform.maps(tick, g.pivot);
            (outer.compose(inner), axes.compose(orient))
        } else {
            (outer, axes)
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clip {
    label: String,
    duration_ticks: u32,
    tracks: BTreeMap<String, Value>,
}
pub(super) fn validate_clips(clips: Vec<Clip>) -> Result<()> {
    ensure!(clips.len() <= 128, "最多 128 个动画片段");
    for (i, c) in clips.into_iter().enumerate() {
        let n = c.duration_ticks;
        ensure!(
            (2..=72000).contains(&n)
                && !c.tracks.is_empty()
                && !c.label.trim().is_empty()
                && c.label.chars().count() <= 64,
            "clips[{i}] invalid name, duration or tracks"
        );
        for (key, b) in c.tracks {
            let name = format!("clips[{i}].{key}");
            let keys = b["keyframes"].as_array().with_context(|| name.clone())?;
            ensure!(
                keys.first().is_some_and(|k| k["tick"] == 0)
                    && keys.last().is_some_and(|k| k["tick"] == n - 1),
                "{name} must span all clip ticks"
            );
            let ratio = |v: f64| (0.0..=1.0).contains(&v);
            match key.as_str() {
                "morph" => {
                    ensure!(
                        b.as_object().is_some_and(|v| v.len() == 1),
                        "无效的形变片段"
                    );
                    let keys: Vec<super::morph::Key> =
                        serde_json::from_value(b["keyframes"].clone())?;
                    let count = keys
                        .iter()
                        .map(|k| k.offsets.len())
                        .max()
                        .unwrap_or(1)
                        .max(1);
                    super::morph::Settings {
                        reference: keys[0].net,
                        keys,
                        layout: super::morph::Layout::Grid,
                        count,
                        seed: 0,
                        tip: None,
                        weights: None,
                        paint: vec![],
                    }
                    .lower(n)?;
                }
                "translation" | "rotation_deg" | "scale" => {
                    Curve::<Vec3>::deserialize(b)?.validate(n, &name, valid_vec)?
                }
                "color" => Curve::<Vec3>::deserialize(b)?
                    .validate(n, &name, |v| v.into_iter().all(ratio))?,
                "reveal" | "density" => Curve::<f64>::deserialize(b)?.validate(n, &name, ratio)?,
                "radius" => {
                    Curve::<f64>::deserialize(b)?.validate(n, &name, |v| v > 0. && v <= 1e6)?
                }
                "rate" => Curve::<f64>::deserialize(b)?
                    .validate(n, &name, |v| (0.0..=16384.).contains(&v))?,
                "speed" => Curve::<f64>::deserialize(b)?
                    .validate(n, &name, |v| (0.0..=100.).contains(&v))?,
                "cone_deg" => Curve::<f64>::deserialize(b)?
                    .validate(n, &name, |v| (0.0..=180.).contains(&v))?,
                "size" => Curve::<f64>::deserialize(b)?
                    .validate(n, &name, |v| (0.01..=4.).contains(&v))?,
                _ => anyhow::bail!("unsupported clip track {name}"),
            }
        }
    }
    Ok(())
}
