//! Synchronous instances at a common, possibly moving, anchor. Distances are
//! measured relative to that anchor. Recipients are a ceiling: vanilla can
//! reject a distant *particle*, even if the anchor is in the viewer's tier.
use crate::{
    budget::{LifetimeRange, LoadTick},
    effect::Effect,
    pack,
    quality::{Band, Mode, Policy, Quality, totals},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};

pub const INSTANCES: [u32; 4] = [1, 4, 8, 16];
pub const DISTANCES: [f64; 4] = [12., 20., 24., 25.];

/// A measured recommendation is applicable only to the two original sources
/// and original station layout. Never project local timings onto another pack.
fn reference(bytes: &[u8], distances: &[f64]) -> Result<Option<Value>> {
    if distances != DISTANCES {
        return Ok(None);
    }
    let study: Value = serde_json::from_str(include_str!("../docs/playback-0781.json"))?;
    let digest = pack::hash(bytes);
    let Some(id) = ["snow78", "ear78"]
        .into_iter()
        .find(|id| study["builds"][*id]["linear"]["source"] == digest)
    else {
        return Ok(None);
    };
    let rows = study["matrix"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["name"] == id)
        .map(|r| {
            json!({"instances":r["instances"],"mode":r["mode"],"bytes":r["bytes"],
                       "packets":r["packets"],"tick_ms":r["tickMs"],"emission_ms":r["emissionMs"]})
        })
        .collect::<Vec<_>>();
    let live = study["graphics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["name"] == id)
        .collect::<Vec<_>>();
    Ok(Some(
        json!({"version":"0.78.1","archive_sha256":study["archiveSha256"],
        "name":id,"rounds":study["rounds"],"measurements":rows,"measured_split_policy":study["policy"],
        "front_single_client":live,"profile_sha256":study["profiles"][id],
        "scope":"仅对应归档版本的普通导出与实测 12/20/24 格分档。当前预算可能不同。图形客户端另用单实例正面机位。"}),
    ))
}

fn tier(b: Band) -> usize {
    match b {
        Band::Near => 0,
        Band::Middle => 1,
        Band::Far => 2,
        Band::Culled => 3,
    }
}

fn levels(effect: &mut Effect, p: &Policy) -> Result<Vec<Vec<LoadTick>>> {
    let mut levels = Vec::new();
    for band in [Band::Near, Band::Middle, Band::Far] {
        effect.set_output(p, band)?;
        levels.push(effect.predict(1, 0)?);
        if !p.distance_enabled() {
            break;
        }
    }
    if p.distance_enabled() {
        levels.push(vec![LoadTick::default(); levels[0].len()]);
    }
    Ok(levels)
}

fn matrix(effect: &mut Effect, p: &Policy, distances: &[f64]) -> Result<Value> {
    let profiles = levels(effect, p)?;
    let bands = distances
        .iter()
        .map(|&d| p.band(Some(d)))
        .collect::<Vec<_>>();
    let nearest = *bands.iter().min_by_key(|b| tier(**b)).unwrap();
    let chosen = if p.split_audience() {
        bands
    } else {
        vec![nearest; distances.len()]
    };
    let mut counts = [0u32; 4];
    for &b in &chosen {
        counts[tier(b)] += 1;
    }
    let mut messages = vec![0u64; profiles[0].len()];
    for (ticks, viewers) in profiles.iter().zip(counts) {
        for (total, tick) in messages.iter_mut().zip(ticks) {
            *total += tick.commands * u64::from(viewers);
        }
    }
    let per_cycle = messages.iter().sum::<u64>();
    let peak = messages.iter().copied().max().unwrap_or_default();
    let server = totals(&profiles[tier(nearest)]);
    let rows = INSTANCES.map(|n| {
        let summaries = profiles.iter().map(|ticks|{
            let multiplied = ticks.iter().map(|row|row.copies(n)).collect::<Vec<_>>();
            let costs = totals(&multiplied);
            let life = LifetimeRange::estimate(&multiplied, effect.looping);
            json!({"packets":costs["particle_commands"],"peak_packets":costs["peak_sites"],
                "requests":costs["requested_particles"],"peak_requested":costs["peak_requested"],
                "lifetime":life,"queue_upper":costs["queue_upper"]})
        }).collect::<Vec<_>>();
        let viewers = distances.iter().zip(&chosen).map(|(d,&b)| {
            let mut metrics = summaries[tier(b)].clone();
            metrics["distance"]=json!(d);
            metrics["tier"]=json!(b);
            metrics
        }).collect::<Vec<_>>();
        json!({"instances":n,"server_particles":server["particle_commands"].as_u64().unwrap()*u64::from(n),
               "peak_server_particles":server["peak_sites"].as_u64().unwrap()*u64::from(n),
               "packet_ceiling":per_cycle*u64::from(n),"peak_packet_ceiling":peak*u64::from(n),
               "viewers": viewers})
    });
    Ok(json!({"policy":p,"nearest":nearest,"matrix":rows}))
}

/// Return a suggestion and its entire policy without modifying the sidecar.
/// A candidate must not silently turn down the original near view.
pub fn analyze(bytes: &[u8], p: &Policy, distances: &[f64]) -> Result<Value> {
    ensure!(
        (1..=32).contains(&distances.len())
            && distances
                .iter()
                .all(|d| d.is_finite() && (0.0..=4096.0).contains(d)),
        "请给出 1 到 32 位同维度观众，距离需在 0 到 4096 格之间"
    );
    p.validate()?;
    let dispatch = pack::compile_with(bytes, "audit", p)?.stats["dispatch"].clone();
    let mut effect = Effect::parse(bytes)?;
    let current = matrix(&mut effect, p, distances)?;
    let mut split = p.clone();
    if !p.active() {
        split.mode = Mode::Enforce;
        split.quality = Quality::High;
        split.commands = 16_384;
        split.requested = 1_000_000;
    }
    split.culling.enabled = true;
    split.per_viewer = true;
    let mut shared = split.clone();
    shared.per_viewer = false;
    let common = if p == &shared {
        current.clone()
    } else {
        matrix(&mut effect, &shared, distances)?
    };
    let separate = if p == &split {
        current.clone()
    } else {
        matrix(&mut effect, &split, distances)?
    };
    let packets = |v: &Value| v["matrix"][0]["packet_ceiling"].as_u64().unwrap();
    let savings = packets(&common) as i64 - packets(&separate) as i64;
    let recommend = if savings > 0 {
        "compare_per_viewer"
    } else {
        "shared"
    };
    Ok(
        json!({"input_sha256":pack::hash(bytes),"dispatch":dispatch,"current":current,
        "reference":reference(bytes, distances)?,
        "shared":common,"per_viewer":separate,"suggestion":recommend,"packet_savings_per_instance":savings,
        "assumptions":"同维度、同起点、同步播放，距离相对移动原点恒定。消息为投递上限，未扣原版逐点可见距离与客户端设置。逐人选择器亦有服务端开销。"}),
    )
}
