//! Editing transactions are all-or-nothing; the live document is not mutated.
use super::{Asset, Pigment, Refine, Score, Track};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::BTreeSet;

fn duration(doc: &Value) -> Result<u32> {
    Ok(u32::try_from(
        doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少时长")?,
    )?)
}
fn stroke<'a>(doc: &'a mut Value, id: &str) -> Result<&'a mut Value> {
    doc["emitters"]
        .as_array_mut()
        .context("缺少笔触")?
        .iter_mut()
        .find(|e| e["id"] == id)
        .with_context(|| format!("笔触 {id} 不存在"))
}
impl Score {
    pub fn read(doc: &Value) -> Result<Self> {
        Ok(doc
            .get("color_score")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default())
    }
    pub fn write(&self, doc: &mut Value) -> Result<()> {
        let d = duration(doc)?;
        self.validate(d)?;
        self.check_targets(doc)?;
        for row in doc["emitters"].as_array().context("缺少笔触")? {
            if let Some(color) = row.get("refine").and_then(|x| x.get("color")) {
                serde_json::from_value::<Track>(color.clone())?.validate(self, d)?;
            }
        }
        doc["color_score"] = serde_json::to_value(self)?;
        Ok(())
    }
    pub fn check_targets(&self, doc: &Value) -> Result<()> {
        if let Some(light) = &self.lighting {
            light.check_targets(
                doc["emitters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|row| light.unified || row["source"]["kind"] == "ink_stroke")
                    .filter_map(|row| row["id"].as_str()),
            )?;
        }
        Ok(())
    }
    pub fn users<'a>(&self, doc: &'a Value, id: &str) -> Vec<&'a str> {
        doc["emitters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["refine"]["color"]["style"] == id)
            .filter_map(|e| e["id"].as_str())
            .collect()
    }
}
fn selection(ids: &[String]) -> Result<()> {
    ensure!(
        (1..=128).contains(&ids.len()) && ids.iter().collect::<BTreeSet<_>>().len() == ids.len(),
        "请选择 1–128 个不同的笔触"
    );
    Ok(())
}
/// Move a common locked finish into one definition. Only sweep phase may
/// differ. Reject mixed selections instead of dropping anyone's local paint.
pub fn extract(doc: &Value, ids: &[String], id: &str, label: &str) -> Result<Value> {
    selection(ids)?;
    let mut score = Score::read(doc)?;
    let mut next = doc.clone();
    let mut asset = Asset {
        id: id.into(),
        label: label.into(),
        ..Default::default()
    };
    for (i, key) in ids.iter().enumerate() {
        let row = stroke(&mut next, key)?;
        let mut r = Refine::read(row)?;
        ensure!(
            r.locked && r.reference.is_none() && r.color.is_none(),
            "请从没有关联或调色的锁点笔触提取，已有精修可用叠加关联"
        );
        if i == 0 {
            asset.ink = r.clone();
        }
        let mut sweep_delay = 0;
        if let (Some(known), Some(sweep)) = (asset.ink.sweep, r.sweep.as_mut()) {
            sweep_delay = sweep.start as i32 - known.start as i32;
            ensure!(
                sweep.end as i64 - i64::from(sweep_delay) == i64::from(known.end),
                "所选高光时长不同"
            );
            sweep.start = known.start;
            sweep.end = known.end;
        }
        ensure!(
            r == asset.ink,
            "{} 的精修不同，提取时只允许高光起点不同",
            key
        );
        let track = Track {
            style: id.into(),
            rank: i as u32,
            sweep_delay,
            ..Default::default()
        };
        row["refine"] = serde_json::to_value(Refine {
            color: Some(Box::new(track)),
            ..Default::default()
        })?;
    }
    score.assets.push(asset);
    score.write(&mut next)?;
    Ok(next)
}
/// Layer grades and original marks survive a change of shared asset.
pub fn bind(doc: &Value, ids: &[String], style: &str) -> Result<Value> {
    selection(ids)?;
    let score = Score::read(doc)?;
    let mut next = doc.clone();
    for (i, key) in ids.iter().enumerate() {
        let row = stroke(&mut next, key)?;
        let mut r = Refine::read(row)?;
        let track = r.color.get_or_insert_with(Default::default);
        if track.style != style {
            track.sweep_delay = 0;
        }
        track.style = style.into();
        if ids.len() > 1 {
            track.rank = i as u32;
        }
        row["refine"] = serde_json::to_value(r)?;
    }
    score.write(&mut next)?;
    Ok(next)
}
/// Break both the asset and the swatch links, preserve the clock and mask.
pub fn isolate(doc: &Value, layer: &str, new_id: &str) -> Result<Value> {
    let mut score = Score::read(doc)?;
    let mut next = doc.clone();
    let row = stroke(&mut next, layer)?;
    let mut r = Refine::read(row)?;
    let track = r.color.as_deref_mut().context("请选择已关联笔触")?;
    let mut a = score
        .asset(&track.style)
        .cloned()
        .context("请选择已关联笔触")?;
    a.id = new_id.into();
    a.label = format!("{} · 副本", a.label.chars().take(59).collect::<String>());
    a.origin = None;
    for stop in &mut a.grade.stops {
        stop.color = Pigment::Literal(stop.color.resolve(&score).context("缺少色板颜色")?);
    }
    track.style = new_id.into();
    row["refine"] = serde_json::to_value(r)?;
    score.assets.push(a);
    score.write(&mut next)?;
    Ok(next)
}
