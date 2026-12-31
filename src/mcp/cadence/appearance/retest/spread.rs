//! Never use an improvement in a single projection to select the whole test.
//! A receipt is a hint only when feedback::reference matched the exact edit.
use super::*;
use std::collections::BTreeMap;

struct Picks<'a> {
    changes: &'a [f64],
    views: &'a [String],
    rows: BTreeMap<u32, Vec<V>>,
    cap: usize,
    reserved: BTreeSet<u32>,
}
impl Picks<'_> {
    fn support(&self, t: u32) -> bool {
        let n = t as usize + 1;
        t > 0
            && n <= self.changes.len()
            && self.changes[n.saturating_sub(MEMORY)..n]
                .iter()
                .any(|v| *v > 0.)
    }
    fn add(&mut self, t: u32, reason: &str, view: Option<&str>, force: bool) -> bool {
        if self.reserved.contains(&t)
            || view.is_some_and(|v| !self.views.iter().any(|x| x == v))
            || (!force && !self.support(t))
            || (self.rows.len() >= self.cap && !self.rows.contains_key(&t))
        {
            return false;
        }
        let row = self.rows.entry(t).or_default();
        let value = json!({"reason":reason,"view":view});
        if !row.contains(&value) {
            row.push(value)
        }
        true
    }
    fn separated(&self, t: u32, d: u32) -> bool {
        self.rows.keys().all(|x| x.abs_diff(t) >= d)
    }
    fn signals(&mut self, review: &V, kind: &str) {
        let mut rows = review["signals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["kind"] == kind && v["value"].as_f64().is_some_and(|x| x > 0.))
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| {
            b["value"]
                .as_f64()
                .unwrap()
                .total_cmp(&a["value"].as_f64().unwrap())
        });
        for gap in [5, 0] {
            for v in &rows {
                let t = v["tick"].as_u64().unwrap_or_default() as u32;
                if self.separated(t, gap) && self.add(t, kind, v["view"].as_str(), false) {
                    return;
                }
            }
        }
    }
}

pub(super) fn select(
    review: &V,
    changes: &[f64],
    args: &V,
    seed: &str,
    views: &[String],
) -> Result<V> {
    let cap = args
        .get("max_ticks")
        .map(|v| v.as_u64().context("integer max_ticks"))
        .transpose()?
        .unwrap_or(10) as usize;
    ensure!((3..=12).contains(&cap), "max_ticks must be 3–12");
    let held_views = holdouts::views(args, views)?;
    let training = views
        .iter()
        .filter(|v| !held_views.contains(v))
        .cloned()
        .collect::<Vec<_>>();
    let mut held = holdouts::explicit(args)?;
    let adaptive = review["strategy"].is_string() || !held.is_empty() || !held_views.is_empty();
    let mut picks = Picks {
        changes,
        views: &training,
        rows: BTreeMap::new(),
        cap: cap - usize::from(!adaptive),
        reserved: BTreeSet::new(),
    };
    let mut cursor = seed
        .bytes()
        .fold(0u64, |x, b| x.wrapping_mul(131).wrapping_add(b as u64));
    if adaptive {
        if held.is_empty() {
            // Use only the source seed, edit support and independently known
            // exclusions. Do not select on local contrast or prior drops.
            let mut pool = (1..changes.len() as u32)
                .filter(|&t| picks.support(t) && holdouts::check(review, &[t]).is_ok())
                .collect::<Vec<_>>();
            for _ in 0..if cap >= 5 { 2 } else { 1 } {
                if pool.len() <= 1 {
                    break;
                }
                cursor = cursor.wrapping_mul(6364136223846793005).wrapping_add(1);
                let t = pool[cursor as usize % pool.len()];
                held.push(t);
                pool.retain(|x| x.abs_diff(t) >= 5);
            }
            held.sort_unstable();
        }
        holdouts::check(review, &held)?;
        ensure!(
            !held.is_empty() && held.len() < cap,
            "need independent holdout and training ticks"
        );
        for &t in &held {
            ensure!(
                picks.add(t, "holdout", None, false),
                "holdout tick has no changed support"
            );
            picks.reserved.insert(t);
        }
    }
    let time = &review["time_review"];
    for r in time["protected"].as_array().into_iter().flatten() {
        let t = r["watch"]["pin"]
            .as_u64()
            .context("missing protection tick")? as u32;
        // Tick zero cannot be captured. Report this explicitly, never silently clamp.
        ensure!(
            t > 0 && picks.add(t, "author", None, true),
            "author pins exceed the tick budget or include tick zero; specify ticks"
        );
    }
    // Count independent, verified sources of evidence per (camera,tick).
    let mut drops = BTreeMap::<(&str, u32), usize>::new();
    for mode in ["vanilla", "shader"] {
        for metric in [
            "contrast_drops_beyond_repeat",
            "density_drops_beyond_repeat",
        ] {
            for x in review["observer_reference"][mode][metric]
                .as_array()
                .into_iter()
                .flatten()
            {
                if let (Some(k), Some(t)) = (x["view"].as_str(), x["tick"].as_u64()) {
                    *drops.entry((k, t as u32)).or_default() += 1;
                }
            }
        }
    }
    let mut entries: Vec<_> = drops.into_iter().collect();
    entries.sort_by_key(|x| std::cmp::Reverse(x.1));
    for ((view, t), _) in &entries {
        if picks.add(*t, "recorded_loss", Some(view), false) {
            break;
        }
    }
    for r in time["protected"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["veto"] == true)
    {
        if let Some(t) = r["worst"]["tick"].as_u64() {
            picks.add(t as u32, "protected_loss", r["view"].as_str(), false);
        }
    }
    for r in time["risk_windows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["veto"] == true)
    {
        if picks.add(
            r["tick"].as_u64().unwrap_or_default() as u32,
            "veto",
            r["view"].as_str(),
            false,
        ) {
            break;
        }
    }
    let mut peak = (0., 0);
    for t in 1..changes.len() {
        let v = changes[..=t]
            .iter()
            .rev()
            .take(10)
            .enumerate()
            .map(|(i, x)| x * (10 - i) as f64)
            .sum::<f64>();
        if v > peak.0 {
            peak = (v, t as u32);
        }
    }
    picks.add(peak.1, "strongest_change", None, false);
    for k in ["loss", "low_contrast", "overlap", "jump"] {
        picks.signals(time, k);
    }
    for ((view, t), _) in entries {
        picks.add(t, "recorded_loss", Some(view), false);
    }
    // One stratified audit point per remaining slot. Select independently of
    // measured contrast; the last one is kept out of iterative fitting.
    for gap in [9, 4, 1] {
        while picks.rows.len() < picks.cap {
            let next = (1..changes.len() as u32)
                .filter(|&t| picks.support(t) && picks.separated(t, gap))
                .max_by_key(|t| picks.rows.keys().map(|x| x.abs_diff(*t)).min().unwrap_or(0));
            let Some(t) = next else { break };
            picks.add(t, "coverage", None, false);
        }
    }
    let points = |p: &Picks<'_>| {
        p.rows
            .iter()
            .map(|(t, r)| json!({"tick":t,"reasons":r}))
            .collect::<Vec<_>>()
    };
    if adaptive {
        ensure!(
            picks
                .rows
                .keys()
                .any(|t| !picks.reserved.contains(t) && picks.support(*t)),
            "no supported training ticks remain"
        );
        return Ok(
            json!({"holdout":held.first(),"holdout_ticks":held,"holdout_views":held_views,"points":points(&picks)}),
        );
    }
    picks.cap = cap;
    let mut holdout = None;
    for gap in [5, 1] {
        let pool: Vec<_> = (1..changes.len() as u32)
            .filter(|&t| picks.support(t) && picks.separated(t, gap))
            .collect();
        if !pool.is_empty() {
            cursor = cursor.wrapping_mul(6364136223846793005).wrapping_add(1);
            let t = pool[(cursor % pool.len() as u64) as usize];
            picks.add(t, "holdout", None, false);
            holdout = Some(t);
            break;
        }
    }
    ensure!(
        picks.rows.keys().any(|t| picks.support(*t)),
        "no changed region available; increase max_ticks"
    );
    Ok(json!({"holdout":holdout,"points":points(&picks)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adaptive821_reserve_before_risk_and_never_train_on_held_camera() -> Result<()> {
        let changes = vec![0.25; 130];
        let views = ["front".into(), "side".into()];
        let review = json!({"strategy":"balanced","repair":{"ticks":[37]},"observer_reference":{"ticks":[14]},
            "time_review":{"protected":[{"watch":{"pin":67}}],"signals":[{"view":"side","tick":20,"value":1.,"kind":"jump"}]}});
        let args = json!({"holdout_views":["side"]});
        let a = select(&review, &changes, &args, "seed", &views)?;
        let held = a["holdout_ticks"].as_array().unwrap();
        assert_eq!(held.len(), 2);
        for t in held {
            assert!(![14, 37, 67].contains(&t.as_u64().unwrap()));
        }
        let mut risk = review.clone();
        risk["time_review"]["signals"] =
            json!([{"view":"front","tick":held[0],"value":1.0,"kind":"loss"}]);
        let b = select(&risk, &changes, &args, "seed", &views)?;
        assert_eq!(b["holdout_ticks"], a["holdout_ticks"]);
        for row in a["points"].as_array().unwrap() {
            if held.contains(&row["tick"]) {
                assert_eq!(row["reasons"], json!([{"reason":"holdout","view":null}]));
            }
            assert!(
                row["reasons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|s| s["view"] != "side")
            );
        }
        assert_eq!(a["holdout_views"], json!(["side"]));
        assert_eq!(a["points"].as_array().unwrap().len(), 10);
        for t in [14, 37, 67, 130] {
            assert!(
                select(
                    &review,
                    &changes,
                    &json!({"holdout_ticks":[t]}),
                    "seed",
                    &views
                )
                .is_err()
            );
        }
        assert!(holdouts::manual(&review, &args, &views, &[22, 23], &changes)?.is_object());
        let args = json!({"holdout_ticks":[23,22],"holdout_views":["side"]});
        assert!(holdouts::manual(&review, &args, &views, &[22, 23], &changes).is_err());
        let m = holdouts::manual(&review, &args, &views, &[20, 22, 23], &changes)?;
        assert_eq!(m["holdout_ticks"], json!([22, 23]));
        assert!(holdouts::views(&json!({"holdout_views":views}), &views).is_err());
        Ok(())
    }

    #[test]
    fn repeat_loss_beats_a_good_average_and_preserves_holdout() -> Result<()> {
        let mut changes = vec![0.02; 120];
        changes[79] = 4.;
        let proof = json!({"contrast_drops_beyond_repeat":[{"view":"front","tick":37}]});
        let data = json!({"observer_reference":{"vanilla":proof,"shader":proof},"time_review":{"protected":[{"watch":{"pin":56}}],"signals":[{"view":"side","tick":14,"value":0.5,"kind":"low_contrast"}]}});
        let views = ["front".into(), "side".into()];
        let r = select(&data, &changes, &json!({}), "fixed", &views)?;
        let ticks: Vec<_> = r["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["tick"].as_u64().unwrap())
            .collect();
        for t in [14, 37, 56, 79] {
            assert!(ticks.contains(&t))
        }
        assert_eq!(ticks.len(), 10);
        assert!(r["holdout"].is_number());
        assert_eq!(r, select(&data, &changes, &json!({}), "fixed", &views)?);
        assert!(select(&data, &changes, &json!({"max_ticks":13}), "fixed", &views).is_err());
        Ok(())
    }
}
