//! Fit authored control values first. Protect actual contacts, per-tick counts,
//! visual phase scores and alive-risk before staging any candidate.
use super::*;
use ride::{modulation::Modulator, visibility::risk};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Goal {
    tick: u32,
    value: f64,
    #[serde(default)]
    hit: u32,
    #[serde(default)]
    position: [f64; 3],
    binding: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    id: String,
    goals: Vec<Goal>,
    #[serde(default)]
    max_shift: u32,
    #[serde(default)]
    lifetime: risk::Options,
    #[serde(rename = "receipt_revision")]
    _revision: Option<String>,
}
pub(super) fn schema() -> V {
    json!({"type":"object","additionalProperties":false,"required":["id","goals"],
    "description":"Fit this enabled unlocked track without changing contacts. Each goal fits its 0..1 signal or a mapped binding value (zero-based binding index). Provide hit for local or trigger clocks.",
    "properties":{"id":{"type":"string"},"max_shift":{"type":"integer","minimum":0,"maximum":32},
    "goals":{"type":"array","minItems":1,"maxItems":16,"items":{"type":"object","additionalProperties":false,
    "required":["tick","value"],"properties":{"tick":{"type":"integer","minimum":0},"hit":{"type":"integer","minimum":0},
    "binding":{"type":"integer","minimum":0},"value":{"type":"number"},
    "position":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}}}}}}})
}
fn loss(m: &Modulator, goals: &[Goal]) -> f64 {
    goals
        .iter()
        .map(|g| {
            let v = if let Some(i) = g.binding {
                m.value(&m.bindings[i], g.tick, g.hit, g.position)
            } else {
                m.sample(g.tick, g.hit, g.position, 0)
            };
            (v - g.value) * (v - g.value)
        })
        .sum::<f64>()
        / goals.len() as f64
}
fn verify(fx: &Effect, next: &Effect, old: &risk::Forecast, options: &risk::Options) -> Result<V> {
    let signature = |fx: &Effect| json!([fx.ride_plan.cues, fx.ride_plan.instances]);
    ensure!(
        signature(fx) == signature(next),
        "contact_or_allocation_changed"
    );
    let new = risk::paired_forecast(next, options, old)?;
    ensure!(
        old.ticks
            .iter()
            .zip(&new.ticks)
            .all(|(a, b)| a.births == b.births && b.guarded <= a.guarded.max(old.limit))
            && new.worst <= old.worst,
        "births_or_lifetime_risk"
    );
    let phases = risk::compare(fx, next)?;
    ensure!(!phases.iter().any(|p| p.regression), "phase_regression");
    Ok(
        json!({"fit":"improved","offline":if phases.is_empty() || phases.iter().any(|p|!p.measurable) {"insufficient"}else{"passed"},
              "observer":"unmeasured","lifetime_over_limit":new.worst>new.limit,"risk_ticks":new.risk_ticks,
              "checked":phases.len(),"measurable":phases.iter().filter(|p|p.measurable).count(),
              "guarded":[old.worst,new.worst],"before_after":phases}),
    )
}
pub(super) fn optimize(d: &V, opts: &V) -> Result<(V, Option<V>)> {
    let q: Search = serde_json::from_value(opts.clone())?;
    let n = d["timeline"]["duration_ticks"]
        .as_u64()
        .context("duration")? as u32;
    let fx = Effect::parse(&serde_json::to_vec(d)?)?;
    let (index, m) = fx
        .ride_plan
        .modulators
        .iter()
        .enumerate()
        .find(|(_, m)| m.id == q.id)
        .context("unknown modulator")?;
    ensure!(m.enabled && !m.locked, "disabled or locked modulator");
    for x in fx.ride_plan.instances.iter().filter(|x| x.locked) {
        ensure!(
            !m.bindings
                .iter()
                .any(|b| (b.key.is_none() || b.key.as_ref() == Some(&x.key))
                    && (b.layer.as_ref() == Some(&x.target)
                        || b.ride.is_some()
                        || fx.ride_plan.clips.iter().any(
                            |c| Some(&c.id) == b.clip.as_ref() && c.events.contains(&x.event)
                        ))),
            "locked event"
        );
    }
    ensure!(
        (1..=16).contains(&q.goals.len())
            && q.max_shift <= 32
            && q.goals.iter().all(|g| g.tick < n
                && g.hit < n
                && g.value.abs() <= 1e5
                && g.position.iter().all(|v| v.abs() <= 30_000_000.)
                && g.binding.is_none_or(|i| i < m.bindings.len())),
        "invalid modulation goal"
    );
    let initial = loss(m, &q.goals);
    let mut test = m.clone();
    let mut ranked = Vec::new();
    let shifts = q.max_shift as i32;
    for s in -shifts..=shifts {
        test.delay = m.delay + s;
        if test.delay.unsigned_abs() > 72000 {
            continue;
        }
        for a in [1., 0.95, 1.05, 0.9, 1.1, 0.8, 1.2, 0.75, 1.25] {
            test.gain = (m.gain * a).min(8.);
            for b in [0., -0.05, 0.05] {
                test.bias = (m.bias + b).clamp(-8., 8.);
                let cost = loss(&test, &q.goals);
                if cost + 1e-10 < initial {
                    ranked.push((cost, s, test.gain, test.bias))
                }
            }
        }
    }
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.abs().cmp(&b.1.abs())));
    let old = risk::forecast(&fx, &q.lifetime)?;
    let mut trials = vec![];
    for &(cost, s, gain, bias) in ranked.iter().take(8) {
        let mut next = d.clone();
        let row = &mut next["modulators"][index];
        row["gain"] = json!(gain);
        row["bias"] = json!(bias);
        row["delay"] = json!(m.delay + s);
        let mut item = json!({"error":cost,"gain":gain,"bias":bias,"delay":m.delay+s});
        let probe = Effect::parse(&serde_json::to_vec(&next)?)
            .and_then(|after| verify(&fx, &after, &old, &q.lifetime));
        match probe {
            Ok(proof) => {
                return Ok((
                    json!({"modulation":{"id":q.id,"original_error":initial,"selected":item,
                "better_candidates":ranked.len(),"rejected":trials,"proof":proof}}),
                    Some(next),
                ));
            }
            Err(e) => {
                item["blocked"] = json!(e.to_string());
                trials.push(item);
            }
        }
    }
    Ok((
        json!({"modulation":{"id":q.id,"original_error":initial,"selected":null,"rejected":trials}}),
        None,
    ))
}
