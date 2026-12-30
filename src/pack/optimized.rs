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

pub(super) use super::dispatch::route_clock;

/// The nearest present band chooses which frame to execute. Its ordered
/// points each carry their own outer radius, with no overlap at boundaries.
pub(super) fn append(body: &mut String, s: &Site, p: &Policy, id: u32, layers: &[Vec<u32>]) {
    body.push_str(&particle(s));
    if p.split_audience() {
        let c = p.culling;
        let distance = if layers[2].binary_search(&id).is_ok() {
            c.max_distance
        } else if layers[1].binary_search(&id).is_ok() {
            c.middle
        } else {
            c.near
        };
        body.pop();
        writeln!(body, " @a[distance=..{distance}]").unwrap();
    }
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
        let layers = levels
            .iter()
            .map(|l| p.select(e, t, &sites, l.band))
            .collect::<Vec<_>>();
        for (i, l) in levels.iter_mut().enumerate() {
            let ids = &layers[i];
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
            for &idx in ids {
                let s = &sites[idx as usize];
                l.budget.emit(t, 1, s.dust);
                append(&mut body, s, p, idx, &layers);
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
        entries.push((t, format!("{shift} run function {prefix}{path}")));
    }
    let source = totals(&original.ticks);
    let mut stats = levels[0].stats(&source);
    stats["before"] = source.clone();
    for level in &levels {
        let key = serde_json::to_value(level.band)?;
        stats["tiers"][key.as_str().unwrap()] = level.stats(&source);
    }
    stats["unique_frames"] = json!(unique.len());
    stats["stored_particle_commands"] = json!(stored);
    let events = dispatch::bake(files, ns, prefix, entries, e.duration, &mut stats);
    stats["distance_checks_max"] = json!(if p.distance_enabled() { 4 } else { 0 });
    Ok((events, stats))
}
