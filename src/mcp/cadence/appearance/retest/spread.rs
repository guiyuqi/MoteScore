//! Never use an improvement in a single projection to select the whole test.
//! A receipt is a hint only when feedback::reference matched the exact edit.
use super::*;
use std::collections::BTreeMap;

struct Picks<'a> {
    changes: &'a [f64],
    views: &'a [String],
    rows: BTreeMap<u32, Vec<V>>,
    cap: usize,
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
        if view.is_some_and(|v| !self.views.iter().any(|x| x == v))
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
    let mut picks = Picks {
        changes,
        views,
        rows: BTreeMap::new(),
        cap: cap - 1,
    };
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
    let mut cursor = seed
        .bytes()
        .fold(0u64, |x, b| x.wrapping_mul(131).wrapping_add(b as u64));
    for gap in [9, 4, 1] {
        while picks.rows.len() < cap - 1 {
            let next = (1..changes.len() as u32)
                .filter(|&t| picks.support(t) && picks.separated(t, gap))
                .max_by_key(|t| picks.rows.keys().map(|x| x.abs_diff(*t)).min().unwrap_or(0));
            let Some(t) = next else { break };
            picks.add(t, "coverage", None, false);
        }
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
    Ok(
        json!({"holdout":holdout,"points":picks.rows.iter().map(|(t,r)|json!({"tick":t,"reasons":r})).collect::<Vec<_>>()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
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
