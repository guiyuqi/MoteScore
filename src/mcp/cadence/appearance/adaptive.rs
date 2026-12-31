//! Frontier selection is opt-in. Keep projection costs and actual A/B/A
//! losses separate; an absent recording never earns a better score.
use super::*;
pub(super) type Ranked = (u64, u64, String, String);

pub(super) fn configure(request: &mut V, color: bool) -> Result<Option<Strategy>> {
    let Some(value) = request.get("strategy") else {
        return Ok(None);
    };
    ensure!(color, "strategy requires mode=color");
    let strategy: Strategy = serde_json::from_value(value.clone())?;
    if request.get("guard").is_none() {
        request["guard"] = json!(strategy.guard());
    }
    if strategy == Strategy::Conservative && request.get("tolerance").is_none() {
        request["tolerance"] = json!(0.005);
    }
    Ok(Some(strategy))
}

pub(super) fn measured_veto(strategy: Strategy, proof: &V) -> bool {
    // An actual loss may veto a recommendation only for the recorded edit.
    // It must not become an invented numeric penalty for other variants.
    ["vanilla", "shader"].iter().any(|&environment| {
        if strategy == Strategy::Vanilla && environment != "vanilla" {
            return false;
        }
        let measured = &proof[environment];
        let loss = |key: &str| measured[key].as_array().is_some_and(|r| !r.is_empty());
        let density = loss("density_drops_beyond_repeat");
        let contrast = loss("contrast_drops_beyond_repeat");
        match strategy {
            Strategy::Contour => density,
            Strategy::Atmosphere => contrast,
            Strategy::Conservative => density || contrast || loss("unmeasured"),
            _ => density || contrast,
        }
    })
}

pub(super) fn screen(
    source: Option<Objectives>,
    strategy: Strategy,
    options: &[(String, Objectives)],
    ranked: &mut Vec<Ranked>,
    trials: &mut [V],
    out: &mut V,
) {
    let mut set = Vec::new();
    if let Some(s) = source {
        set.push((None, s));
    }
    for (token, objectives) in options {
        if ranked.iter().any(|r| &r.3 == token) {
            set.push((Some(token), *objectives));
        }
    }
    let mut front = vec![];
    for (token, value) in &set {
        let dominated = set.iter().any(|(_, other)| other.dominates(*value));
        if !dominated {
            front.push(json!(token));
        }
        if let Some(id) = token
            && let Some(row) = trials.iter_mut().find(|r| r["proposal"] == **id)
        {
            row["pareto"] = json!(!dominated);
            if dominated {
                row["rankable"] = json!(false);
                row["screened"] = json!("dominated");
            }
        }
    }
    ranked.retain(|r| front.iter().any(|k| k == &r.3));
    out["frontier"] = json!({"basis":"offline_projection","weights":strategy.weights(),"source":source,
        "original_included":source.is_some(),"members":front,"original_marker":"null",
        "recordings":"Only exact matched A/B/A losses can veto a candidate. No shader prediction."});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive821_defaults_are_opt_in_and_do_not_override_authored_settings() -> Result<()> {
        let mut q = json!({"guard":"subject"});
        assert_eq!(configure(&mut q, true)?, None);
        assert_eq!(q, json!({"guard":"subject"}));
        q["strategy"] = json!("conservative");
        assert!(configure(&mut q, false).is_err());
        assert_eq!(configure(&mut q, true)?, Some(Strategy::Conservative));
        assert_eq!(q["guard"], "subject");
        assert_eq!(q["tolerance"], 0.005);
        let mut bad = json!({"strategy":"all"});
        assert!(configure(&mut bad, true).is_err());
        Ok(())
    }

    #[test]
    fn adaptive821_unsafe_edit_cannot_eliminate_safe_candidates() {
        let baseline = Objectives {
            glare: 0.2,
            contrast: 0.3,
            ..Default::default()
        };
        let a = Objectives {
            glare: 0.1,
            restraint: 0.01,
            ..baseline
        };
        let opts: [(String, Objectives); 4] = [
            ("a".into(), a),
            (
                "b".into(),
                Objectives {
                    contrast: 0.2,
                    restraint: 0.01,
                    ..baseline
                },
            ),
            ("c".into(), Objectives { contrast: 0.4, ..a }),
            ("unsafe".into(), Objectives::default()),
        ];
        let mut trials = opts
            .iter()
            .map(|(t, _)| json!({"proposal":t}))
            .collect::<Vec<_>>();
        let mut ranked = opts[..3]
            .iter()
            .map(|(t, _)| (1, 0, t.clone(), t.clone()))
            .collect::<Vec<_>>();
        let mut out = json!({});
        screen(
            Some(baseline),
            Strategy::Balanced,
            &opts,
            &mut ranked,
            &mut trials,
            &mut out,
        );
        assert_eq!(out["frontier"]["members"], json!([null, "a", "b"]));
        assert_eq!(ranked.len(), 2);
        assert_eq!(trials[2]["screened"], "dominated");
        assert!(trials[3].get("pareto").is_none());
    }

    #[test]
    fn adaptive821_evidence_vetoes_depend_on_metric_and_renderer() {
        let proof = json!({"shader":{"density_drops_beyond_repeat":[{"tick":1}]}});
        for s in Strategy::ALL {
            assert_eq!(
                measured_veto(s, &proof),
                matches!(
                    s,
                    Strategy::Contour | Strategy::Conservative | Strategy::Balanced
                )
            );
        }
        assert!(measured_veto(
            Strategy::Atmosphere,
            &json!({"vanilla":{"contrast_drops_beyond_repeat":[{}]}})
        ));
        assert!(measured_veto(
            Strategy::Conservative,
            &json!({"shader":{"unmeasured":[{}]}})
        ));
    }
}
