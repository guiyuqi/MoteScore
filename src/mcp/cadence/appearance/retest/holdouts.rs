//! Reserve future checks before scoring risk. A whole held tick is excluded
//! from every camera; a held camera is excluded at every tick.
use super::*;

pub(super) fn views(args: &V, views: &[String]) -> Result<Vec<String>> {
    let Some(raw) = args.get("holdout_views") else {
        return Ok(vec![]);
    };
    let picked: Vec<String> = serde_json::from_value(raw.clone())?;
    ensure!(
        !picked.is_empty()
            && picked.len() < views.len()
            && picked.iter().all(|v| views.contains(v))
            && picked.iter().collect::<BTreeSet<_>>().len() == picked.len(),
        "holdout_views must be a nonempty proper subset of views"
    );
    Ok(picked)
}

pub(super) fn explicit(args: &V) -> Result<Vec<u32>> {
    let Some(raw) = args.get("holdout_ticks") else {
        return Ok(vec![]);
    };
    let mut picked: Vec<u32> = serde_json::from_value(raw.clone())?;
    picked.sort_unstable();
    ensure!(
        (1..=6).contains(&picked.len()) && picked.windows(2).all(|v| v[0] < v[1]),
        "choose 1–6 distinct holdout ticks"
    );
    Ok(picked)
}

pub(super) fn check(review: &V, held: &[u32]) -> Result<()> {
    ensure!(
        !review["repair"]["ticks"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(
                review["observer_reference"]["ticks"]
                    .as_array()
                    .into_iter()
                    .flatten()
            )
            .chain(
                review["time_review"]["protected"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|w| &w["watch"]["pin"])
            )
            .any(|x| x.as_u64().is_some_and(|t| held.contains(&(t as u32)))),
        "a holdout cannot reuse a previous measurement, correction or author pin"
    );
    Ok(())
}

pub(super) fn manual(
    review: &V,
    args: &V,
    views: &[String],
    ticks: &[u32],
    changes: &[f64],
) -> Result<V> {
    let held = explicit(args)?;
    let cameras = self::views(args, views)?;
    if held.is_empty() && cameras.is_empty() {
        return Ok(V::Null);
    }
    check(review, &held)?;
    let support = |t: u32| {
        let n = t as usize + 1;
        changes[n.saturating_sub(MEMORY)..n].iter().any(|x| *x > 0.)
    };
    ensure!(
        held.iter().all(|t| ticks.contains(t) && support(*t))
            && ticks.iter().any(|t| !held.contains(t) && support(*t)),
        "holdout ticks need changed support and a separate training tick"
    );
    Ok(json!({"holdout":held.first(),"holdout_ticks":held,"holdout_views":cameras}))
}
