//! Constrained edits shared by Studio's motion page and the MCP adapter.
//! Keep authored JSON outside the edited fields byte-for-value intact.
use super::*;
use anyhow::{Context, bail};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, tag = "op", rename_all = "snake_case")]
pub enum MotionEdit {
    Put {
        clip: StrokeMotion,
    },
    Remove {
        motion: String,
    },
    Extract {
        layer: String,
        motion: String,
        #[serde(default)]
        matching: bool,
        #[serde(default)]
        link_releases: bool,
    },
    Key {
        motion: String,
        from: Option<u32>,
        tick: u32,
        delta: Vec3,
    },
    DeleteKey {
        motion: String,
        tick: u32,
    },
    Marker {
        motion: String,
        name: String,
        tick: Option<u32>,
    },
    Switch {
        motion: String,
        enabled: Option<bool>,
        solo: Option<bool>,
    },
    Field {
        motion: String,
        field: Option<WindZone>,
    },
    Origin {
        motion: String,
        tick: u32,
        point: Vec3,
    },
    Bind {
        layer: String,
        drive: Drive,
    },
    Unbind {
        layer: String,
        motion: String,
    },
    Mask {
        layer: String,
        motion: String,
        arc: f64,
        radius: f64,
        weight: f64,
    },
    Release {
        layer: String,
        cue: Option<ReleaseCue>,
        tick: Option<u32>,
    },
    Local {
        layer: String,
        flex: Option<Flex>,
    },
}

pub fn motions(doc: &Value) -> Result<Vec<StrokeMotion>> {
    doc.get("stroke_motions")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map(|v| v.unwrap_or_default())
        .context("无法读取共享动作")
}

fn layer_mut<'a>(doc: &'a mut Value, id: &str) -> Result<&'a mut Value> {
    let layer = doc["emitters"]
        .as_array_mut()
        .context("缺少图层")?
        .iter_mut()
        .find(|e| e["id"] == id && e["source"]["kind"] == "ink_stroke")
        .with_context(|| format!("没有找到笔触 {id}"))?;
    Ok(&mut layer["source"]["settings"])
}
fn assign<T: Serialize>(obj: &mut Value, k: &str, value: Option<T>) -> Result<()> {
    let map = obj.as_object_mut().context("需要笔触配置")?;
    if let Some(v) = value {
        map.insert(k.into(), serde_json::to_value(v)?);
    } else {
        map.remove(k);
    }
    Ok(())
}
fn drives(s: &Value) -> Result<Vec<Drive>> {
    Ok(s.get("drives")
        .cloned()
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default())
}
fn replace(assets: &mut Vec<StrokeMotion>, m: StrokeMotion) -> Result<()> {
    m.validate()?;
    if let Some(a) = assets.iter_mut().find(|a| a.id == m.id) {
        *a = m;
    } else {
        assets.push(m);
    }
    Ok(())
}
fn extract(
    doc: &mut Value,
    id: &str,
    key: &str,
    matching: bool,
    link: bool,
) -> Result<StrokeMotion> {
    let mut keys: Vec<Bend> = serde_json::from_value(layer_mut(doc, id)?["flex"]["keys"].clone())
        .context("请先给当前笔触添加局部柔性帧")?;
    let (i, k) = (0..keys.len())
        .flat_map(|i| (0..3).map(move |k| (i, k)))
        .max_by(|&(a, b), &(c, d)| keys[a].delta[b].abs().total_cmp(&keys[c].delta[d].abs()))
        .context("没有可提取的局部动作")?;
    let peak = keys[i].delta[k];
    ensure!(peak.abs() > 1e-9, "局部动作还没有位移");
    let crest = keys[i].tick;
    // Normalize only if multiplying the keys back gives exactly the same values.
    let normalized = peak.abs() <= 8.
        && keys
            .iter()
            .flat_map(|k| k.delta)
            .all(|q| q / peak * peak == q);
    if normalized {
        for a in &mut keys {
            a.delta = a.delta.map(|q| q / peak);
        }
    }
    let mut picked = false;
    for e in doc["emitters"].as_array_mut().context("缺少图层")? {
        let selected = e["id"] == id;
        if (!selected && !matching) || e["source"]["kind"] != "ink_stroke" {
            continue;
        }
        let s = &mut e["source"]["settings"];
        let Ok(local) = serde_json::from_value::<Vec<Bend>>(s["flex"]["keys"].clone()) else {
            continue;
        };
        if local.len() != keys.len() {
            continue;
        }
        let gain = local[i].delta[k] / keys[i].delta[k];
        if gain.abs() > 8.
            || gain == 0.
            || !local
                .iter()
                .zip(&keys)
                .all(|(a, b)| a.tick == b.tick && a.delta == mul(b.delta, gain))
        {
            continue;
        }
        let mut stack = drives(s)?;
        if !stack.is_empty() {
            continue;
        }
        stack.push(Drive {
            motion: key.into(),
            gain,
            ..Default::default()
        });
        assign(s, "drives", Some(stack))?;
        s["flex"]["keys"] = json!([]);
        if link && let Some(release) = s["bind"]["release"].as_i64() {
            let offset = i32::try_from(release - i64::from(crest))?;
            let b = &mut s["bind"];
            assign::<u32>(b, "release", None)?;
            b["cue"] = json!({"motion":key,"marker":"crest","offset":offset});
        }
        picked |= selected;
    }
    ensure!(picked, "请先选择尚未绑定共享动作的笔触");
    Ok(StrokeMotion {
        id: key.into(),
        label: "提取的动作".into(),
        keys,
        markers: [("crest".into(), crest)].into(),
        ..Default::default()
    })
}
impl MotionEdit {
    fn apply(&self, doc: &mut Value, assets: &mut Vec<StrokeMotion>) -> Result<()> {
        let find = |id: &str| {
            assets
                .iter()
                .position(|m| m.id == id)
                .with_context(|| format!("动作不存在 {id}"))
        };
        match self {
            Self::Put { clip } => replace(assets, clip.clone())?,
            Self::Remove { motion } => {
                let i = find(motion)?;
                assets.remove(i);
            }
            Self::Extract {
                layer,
                motion,
                matching,
                link_releases,
            } => {
                ensure!(!assets.iter().any(|m| m.id == *motion), "动作 ID 已被使用");
                let m = extract(doc, layer, motion, *matching, *link_releases)?;
                replace(assets, m)?;
            }
            Self::Bind { layer, drive } => {
                drive.validate()?;
                let s = layer_mut(doc, layer)?;
                let mut list = drives(s)?;
                if let Some(d) = list.iter_mut().find(|d| d.motion == drive.motion) {
                    *d = drive.clone();
                } else {
                    list.push(drive.clone());
                }
                assign(s, "drives", Some(list))?;
            }
            Self::Unbind { layer, motion } => {
                let s = layer_mut(doc, layer)?;
                let mut list = drives(s)?;
                let i = list
                    .iter()
                    .position(|d| d.motion == *motion)
                    .context("此笔尚未绑定动作")?;
                list.remove(i);
                assign(s, "drives", (!list.is_empty()).then_some(list))?;
                if s["bind"]["cue"]["motion"] == *motion {
                    assign::<ReleaseCue>(&mut s["bind"], "cue", None)?;
                }
            }
            Self::Mask {
                layer,
                motion,
                arc,
                radius,
                weight,
            } => {
                ensure!(
                    (0.0..=1.).contains(arc)
                        && (0.02..=1.).contains(radius)
                        && (0.0..=1.).contains(weight),
                    "遮罩位置、半径或权重超限"
                );
                let s = layer_mut(doc, layer)?;
                let mut list = drives(s)?;
                let d = list
                    .iter_mut()
                    .find(|d| d.motion == *motion)
                    .context("请先绑定要绘制遮罩的动作")?;
                d.paint(*arc, *radius, *weight);
                assign(s, "drives", Some(list))?;
            }
            Self::Release { layer, cue, tick } => {
                ensure!(cue.is_none() || tick.is_none(), "请选择固定刻或动作事件");
                let s = layer_mut(doc, layer)?;
                ensure!(s["bind"].is_object(), "离枝事件需要已有挂点");
                assign(&mut s["bind"], "cue", cue.as_ref())?;
                assign(&mut s["bind"], "release", *tick)?;
            }
            Self::Local { layer, flex } => assign(layer_mut(doc, layer)?, "flex", flex.as_ref())?,
            Self::Key {
                motion,
                from,
                tick,
                delta,
            } => {
                let i = find(motion)?;
                assets[i].key(*from, *tick, *delta)?;
            }
            Self::DeleteKey { motion, tick } => {
                let i = find(motion)?;
                assets[i].delete_key(*tick)?;
            }
            Self::Marker { motion, name, tick } => {
                let i = find(motion)?;
                if let Some(t) = tick {
                    assets[i].markers.insert(name.clone(), *t);
                } else {
                    assets[i]
                        .markers
                        .remove(name)
                        .context("找不到待删除的标记")?;
                }
            }
            Self::Switch {
                motion,
                enabled,
                solo,
            } => {
                let i = find(motion)?;
                if let Some(v) = enabled {
                    assets[i].enabled = *v;
                }
                if let Some(v) = solo {
                    assets[i].solo = *v;
                }
            }
            Self::Field { motion, field } => {
                let i = find(motion)?;
                assets[i].field = field.clone();
            }
            Self::Origin {
                motion,
                tick,
                point,
            } => {
                let i = find(motion)?;
                assets[i]
                    .field
                    .as_mut()
                    .context("请先添加风场")?
                    .move_origin(*tick, *point);
            }
        }
        Ok(())
    }
}

/// Return a new draft. Every instruction is scoped to the motion editor.
/// Resolve all references after the batch so coordinated edits can move a cue.
pub fn edit_motions(original: &Value, edits: &[MotionEdit]) -> Result<Value> {
    ensure!(
        (1..=128).contains(&edits.len()),
        "每批动作编辑需要 1 至 128 个步骤"
    );
    let mut doc = original.clone();
    let mut assets = motions(&doc)?;
    for (i, edit) in edits.iter().enumerate() {
        edit.apply(&mut doc, &mut assets)
            .with_context(|| format!("动作编辑第 {} 步", i + 1))?;
        ensure!(assets.len() <= 64, "作品最多容纳 64 个共享动作");
    }
    let d = u32::try_from(
        doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("作品缺少时长")?,
    )?;
    ensure!((1..=72000).contains(&d), "作品时长不合法");
    if assets != motions(original)? {
        assign(
            &mut doc,
            "stroke_motions",
            (!assets.is_empty()).then_some(&assets),
        )?;
    }
    let mut bank = motion::Bank::new(&assets)?;
    for e in doc["emitters"].as_array().context("缺少图层")? {
        if e["source"]["kind"] == "ink_stroke" {
            let pen: Stroke = serde_json::from_value(e["source"]["settings"].clone())?;
            pen.validate(d)?;
            bank.register(e["id"].as_str().context("笔触缺少 ID")?, &pen, d)?;
        }
    }
    if serde_json::to_vec(&doc)?.len() > 4_000_000 {
        bail!("动作编辑后作品超过 4 MB")
    }
    Ok(doc)
}

/// Return every directly driven pen and every potentially moving descendant.
pub fn motion_layers(before: &Value, after: &Value) -> Result<Vec<String>> {
    let old = motions(before)?;
    let new = motions(after)?;
    let changed = old
        .iter()
        .chain(&new)
        .filter(|m| !old.contains(m) || !new.contains(m))
        .map(|m| m.id.as_str())
        .collect::<BTreeSet<_>>();
    let solo = |list: &[StrokeMotion]| list.iter().any(|m| m.enabled && m.solo);
    let all = solo(&old) != solo(&new);
    let mut touched = BTreeSet::new();
    let layers = after["emitters"].as_array().context("缺少图层")?;
    for (i, e) in layers.iter().enumerate() {
        if e["source"]["kind"] != "ink_stroke" {
            continue;
        }
        let s = &e["source"]["settings"];
        if s != &before["emitters"][i]["source"]["settings"]
            || drives(s)?
                .iter()
                .any(|d| all || changed.contains(d.motion.as_str()))
        {
            touched.insert(e["id"].as_str().context("缺少笔触 ID")?.to_owned());
        }
    }
    loop {
        let n = touched.len();
        for e in layers {
            if let Some(p) = e["source"]["settings"]["bind"]["parent"].as_str()
                && touched.contains(p)
            {
                touched.insert(e["id"].as_str().context("缺少笔触 ID")?.to_owned());
            }
        }
        if n == touched.len() {
            break;
        }
    }
    Ok(touched.into_iter().collect())
}
