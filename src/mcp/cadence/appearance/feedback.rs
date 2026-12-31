//! Relative changes use the same cost as ranking. Keep these predictions separate
//! from actual Observer stills, which have a different camera set and denominator.
use super::{Fidelity, V, cost, json};
use std::slice::from_ref;
use std::sync::LazyLock;

pub(super) fn changes(before: &[Fidelity], after: &[Fidelity]) -> V {
    let mut rows = Vec::new();
    let mut worse = Vec::new();
    let mut missing = Vec::new();
    for a in before {
        let Some(b) = after.iter().find(|v| v.camera == a.camera) else {
            missing.push(&a.camera);
            continue;
        };
        let (x, y) = (&a.readability, &b.readability);
        if a.exposures == 0 || b.exposures == 0 || x.frames == 0 || y.frames == 0 {
            missing.push(&a.camera);
            continue;
        }
        let value = |r: &Fidelity| cost(from_ref(r), r.mean_gap, r.longest_px);
        let (old, new) = (value(a), value(b));
        if (new * 1e8).round() > (old * 1e8).round() {
            worse.push(&a.camera);
        }
        rows.push(json!({
            "camera":a.camera, "cost_change":new-old,
            "contrast_change":y.contrast-x.contrast, "weak_fraction_change":y.weak_fraction-x.weak_fraction,
            "glare_change":y.glare-x.glare, "flicker_change":y.flicker-x.flicker,
            "effective_coverage_change":y.effective_coverage-x.effective_coverage,
            "weak_tick":y.weak_tick
        }));
    }
    json!({"compared":rows.len(),"higher_cost":worse,"missing":missing,"views":rows})
}

static CAPTURE: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../docs/grading-0800.json"))
        .expect("invalid embedded Observer grade record")
});

static LIGHT: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../docs/grading-0810.json"))
        .expect("invalid embedded Observer light record")
});

static UNIFIED: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../docs/grading-0820.json"))
        .expect("invalid embedded unified retest")
});
static CORRECTION: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../docs/grading-0811.json"))
        .expect("invalid embedded correction retest")
});

fn recent(digest: &str, request: &V, review: &V) -> Option<V> {
    for record in [&*UNIFIED, &*CORRECTION] {
        if record["original"] != digest
            || review["input_sha256"] != record["candidate"]
            || record["id"] != request["id"]
            || record["sampling"] != review["sampling"]
            || request["scope"] != "light"
        {
            continue;
        }
        let mut env = Vec::new();
        for mode in ["vanilla", "shader"] {
            let run = &record[mode];
            let mut m = measured(run)?;
            m["plan_sha256"] = run["plan_sha256"].clone();
            env.push(m);
        }
        return Some(
            json!({"evidence":"observer_exact_stills","views":record["views"],
            "ticks":record["shots"],"holdout":record["holdout"],"recommended":V::Null,
            "vanilla":env[0],"shader":env[1],
            "scope":"Exact original and candidate only. A/B/A repetition spread is descriptive. No playback or global verdict."}),
        );
    }
    None
}

/// Receipts cover one specific additive lightness edit each. Verify the edit
/// separately from GradePatch and keep real stills out of the ranking score.
pub(super) fn reference(digest: &str, doc: &V, edited: &V, request: &V, review: &V) -> Option<V> {
    if request["strategy"].is_string()
        && let Some(r) = recent(digest, request, review)
    {
        return Some(r);
    }
    let (record, format, collection) = match request["scope"].as_str()? {
        "shared" if request["guard"].is_null() => {
            (&*CAPTURE, "mcfx-colour-a-b-a-v1", &["assets"][..])
        }
        "light" if review["time_review"]["safe"] == true && review["rankable"] == true => {
            (&*LIGHT, "mcfx-light-a-b-a-v1", &["lighting", "layers"][..])
        }
        _ => return None,
    };
    let evaluation = &record["evaluation"];
    let query = &evaluation["query"];
    if record["format"] != format
        || digest != record["original"]
        || !query.as_object()?.iter().all(|(k, v)| {
            if k == "span" {
                request["guard_settings"].get(k) == Some(v)
            } else {
                request.get(k) == Some(v)
            }
        })
        || review["name"] != evaluation["recommended"]
        || review["sampling"]["output_recolored"] != record["recolored"]
        || review["sampling"]["compared"] != record["compared"]
        || review["sampling"]["first_output_appearance"] != record["first"]
    {
        return None;
    }
    if query["scope"] == "light"
        && (review["input_sha256"] != record["candidate"]
            || review["conditions"] != evaluation["conditions"]
            || request["guard_settings"]["tolerance"] != evaluation["tolerance"])
    {
        return None;
    }
    let chosen = evaluation["variants"]
        .as_array()?
        .iter()
        .find(|v| v["name"] == review["name"])?;
    if chosen["delta"] != review["delta"] {
        return None;
    }
    let mut expected = doc.clone();
    let mut items = &mut expected["color_score"];
    for key in collection {
        items = items.get_mut(*key)?;
    }
    let tone = &mut items
        .as_array_mut()?
        .iter_mut()
        .find(|a| a["id"] == query["style"])?["grade"]["tone"];
    tone["lightness"] = json!(tone["lightness"].as_f64()? + chosen["delta"]["lightness"].as_f64()?);
    if expected != *edited {
        return None;
    }
    Some(json!({
        "evidence":"observer_exact_stills","pack_sha256":record["packs"],
        "views":record["views"],"ticks":record["shots"],"recommended":V::Null,
        "vanilla":measured(&record["vanilla"])?,"shader":measured(&record["shader"])?,
        "scope":"Four studio cameras, original / grade / original. Fixed changed-pixel region. Repeat spread is descriptive. Local stills cannot approve an edit or evaluate playback performance."
    }))
}

fn measured(run: &V) -> Option<V> {
    let mut contrast = Vec::new();
    let mut density = Vec::new();
    let mut omitted = Vec::new();
    let mut loss = 0.;
    let mut usable = 0;
    for row in run["frames"].as_array()? {
        if row["pixels"].as_u64()? < 32 {
            omitted.push(json!({"view":row["view"],"tick":row["tick"]}));
            continue;
        }
        usable += 1;
        for (metric, drops) in [("contrast", &mut contrast), ("density", &mut density)] {
            let [a, b, c] = ["A", "B", "C"].map(|k| row[k][metric].as_f64());
            let (a, b, c) = (a?, b?, c?);
            let delta = b - (a + c) * 0.5;
            if delta < -(a - c).abs() {
                let excess = -delta - (a - c).abs();
                loss += excess;
                drops.push(
                    json!({"view":row["view"],"tick":row["tick"],"change":delta,"excess":excess}),
                );
            }
        }
    }
    let summary = run.get("summary").unwrap_or(run);
    Some(
        json!({"compared":usable,"contrast":summary["contrast"],"visible_fraction":summary["density"],
               "loss_beyond_repeat":(usable>0).then_some(loss),
               "contrast_drops_beyond_repeat":contrast, "density_drops_beyond_repeat":density,
               "unmeasured":omitted, "archive_sha256":run["profile"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive821_recordings_need_exact_source_candidate_and_sampling() {
        for record in [&*UNIFIED, &*CORRECTION] {
            let query = json!({"scope":"light","id":record["id"],"strategy":"balanced"});
            let mut review =
                json!({"sampling":record["sampling"],"input_sha256":record["candidate"]});
            let digest = record["original"].as_str().unwrap();
            let feedback = recent(digest, &query, &review).unwrap();
            for renderer in ["vanilla", "shader"] {
                assert_eq!(
                    feedback[renderer]["archive_sha256"],
                    record[renderer]["profile"]
                );
                assert_eq!(
                    feedback[renderer]["plan_sha256"],
                    record[renderer]["plan_sha256"]
                );
                assert!(feedback[renderer]["loss_beyond_repeat"].is_number());
            }
            assert!(recent("altered", &query, &review).is_none());
            review["input_sha256"] = json!("other");
            assert!(recent(digest, &query, &review).is_none());
            review["input_sha256"] = record["candidate"].clone();
            review["sampling"]["compared"] = json!(0);
            assert!(recent(digest, &query, &review).is_none());
        }
    }

    #[test]
    fn one_regressing_camera_and_an_unmeasured_view_survive_a_mean_gain() {
        let view = |name: &str, n, ratio| {
            let mut f = Fidelity {
                camera: name.to_owned(),
                exposures: 1,
                ..Default::default()
            };
            f.readability.frames = n;
            f.readability.available = ratio;
            f
        };
        let a = [
            view("side", 1, 0.5),
            view("top", 1, 0.5),
            view("front", 1, 0.5),
        ];
        let b = [
            view("front", 1, 0.95),
            view("side", 1, 0.42),
            view("top", 0, 0.),
        ];
        let rows = changes(&a, &b);
        assert_eq!(rows["higher_cost"], json!(["side"]));
        assert_eq!(rows["missing"], json!(["top"]));
        assert_eq!(rows["compared"], 2);
        assert!(rows["views"][0]["cost_change"].as_f64().unwrap() > 0.);
        assert!(rows["views"][1]["cost_change"].as_f64().unwrap() < 0.);
    }
}
