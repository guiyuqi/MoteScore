//! Baked distance variants. Select once per scheduled frame, at the moving
//! effect origin. Returning from a route never bypasses the outer clock.
use super::*;
use crate::quality::{Band, totals};

struct Level {
    band: Band,
    budget: Budget,
    frames: usize,
    total: usize,
}
impl Level {
    fn stats(&self, source: &Value) -> Value {
        let mut value = self.budget.summary(self.total);
        let m = totals(&self.budget.ticks);
        for name in ["peak_sites", "peak_tick", "particle_commands"] {
            value[name] = m[name].clone();
        }
        value["budget_mode"] = json!("enforce");
        value["events"] = json!(self.frames);
        value["dropped_sites"] =
            json!(source["particle_commands"].as_u64().unwrap() - self.total as u64);
        value["dropped_requested"] = json!(
            source["requested_particles"].as_u64().unwrap()
                - value["requested_particles"].as_u64().unwrap()
        );
        value
    }
}

// Keep long sparse timelines cheap, even in an empty dimension. Each tick runs
// at most four range tests per branch plus eight exact comparisons at the leaf.
pub(super) fn route(
    files: &mut Files,
    ns: &str,
    prefix: &str,
    entries: &[(u32, String)],
) -> (String, usize) {
    route_clock(files, ns, prefix, entries, "t")
}
pub(super) fn route_clock(
    files: &mut Files,
    ns: &str,
    prefix: &str,
    entries: &[(u32, String)],
    clock: &str,
) -> (String, usize) {
    if entries.len() <= 8 {
        return (
            entries.iter().map(|(_, cmd)| cmd.as_str()).collect(),
            entries.len(),
        );
    }
    let mut checks = 0;
    let mut body = String::new();
    let size = entries.len().div_ceil(4);
    let mut branches = 0;
    for chunk in entries.chunks(size) {
        let a = chunk[0].0;
        let b = chunk.last().unwrap().0;
        let (child, n) = route_clock(files, ns, prefix, chunk, clock);
        let name = format!("routes/{a}_{b}");
        function(files, ns, &name, &child);
        body.push_str(&format!(
            "execute if score @s {ns}.{clock} matches {a}..{b} run function {prefix}{name}\n"
        ));
        checks = checks.max(n);
        branches += 1;
    }
    (body, checks + branches)
}

pub(super) fn bake(
    files: &mut Files,
    ns: &str,
    prefix: &str,
    e: &Effect,
    p: &Policy,
) -> Result<(String, Value)> {
    let mut levels = vec![Band::Near];
    if p.distance_enabled() {
        levels.extend([Band::Middle, Band::Far]);
    }
    let mut levels: Vec<_> = levels
        .into_iter()
        .map(|band| Level {
            band,
            budget: Budget::new(e.duration, e.looping),
            frames: 0,
            total: 0,
        })
        .collect();
    let mut original = Budget::new(e.duration, e.looping);
    let mut unique = BTreeMap::new();
    let mut stored = 0;
    let mut entries = vec![];
    for t in 0..e.duration {
        let sites = e.raw_frame(t, true)?;
        if sites.is_empty() {
            continue;
        }
        original.observe(t, &sites);
        let mut choices = vec![];
        for (i, l) in levels.iter_mut().enumerate() {
            let mut ids = p.select(&sites, l.band);
            e.protect_branches(&sites, t, &mut ids);
            if ids.is_empty() {
                break;
            }
            l.total += ids.len();
            l.frames += 1;
            ensure!(l.total <= 1_000_000, "抽稀后单档超过 100 万点，请调低预算");
            let mut body = format!("scoreboard players add @s {ns}.frames 1\n");
            if p.distance_enabled() {
                writeln!(body, "scoreboard players set @s {ns}.lod {}", 3 - i)?;
            }
            for &idx in &ids {
                let s = &sites[idx as usize];
                l.budget.emit(t, 1, s.dust);
                body.push_str(&particle(s));
            }
            let id = unique.len();
            let frame = unique.entry(hash(body.as_bytes())).or_insert_with(|| {
                stored += ids.len();
                let path = format!("frames/{id}");
                function(files, ns, &path, &body);
                path
            });
            choices.push(frame.clone());
        }
        if choices.is_empty() {
            continue;
        }
        let path = if p.distance_enabled() {
            let c = p.culling;
            let mut body = String::new();
            for (r, path) in [c.near, c.middle, c.max_distance].into_iter().zip(&choices) {
                writeln!(
                    body,
                    "execute if entity @a[distance=..{r}] run return run function {prefix}{path}"
                )?;
            }
            writeln!(body, "scoreboard players set @s {ns}.lod 0")?;
            writeln!(
                body,
                "execute if entity @a[distance=0..] run return run scoreboard players add @s {ns}.out 1"
            )?;
            writeln!(body, "scoreboard players add @s {ns}.none 1")?;
            let name = format!("distance/{t}");
            function(files, ns, &name, &body);
            name
        } else {
            choices.remove(0)
        };
        let shift = if e.path().is_empty() {
            String::new()
        } else {
            let [x, y, z] = e.offset(t).map(num);
            format!(" positioned ~{x} ~{y} ~{z}")
        };
        entries.push((
            t,
            format!("execute if score @s {ns}.t matches {t}{shift} run function {prefix}{path}\n"),
        ));
    }
    let (events, checks) = route(files, ns, prefix, &entries);
    let source = totals(&original.ticks);
    let mut stats = levels[0].stats(&source);
    stats["before"] = source.clone();
    for level in &levels {
        let key = serde_json::to_value(level.band)?;
        stats["tiers"][key.as_str().unwrap()] = level.stats(&source);
    }
    stats["unique_frames"] = json!(unique.len());
    stats["stored_particle_commands"] = json!(stored);
    stats["dispatch_checks_per_instance_tick"] = json!(checks);
    stats["distance_checks_max"] = json!(if p.distance_enabled() { 4 } else { 0 });
    Ok((events, stats))
}
