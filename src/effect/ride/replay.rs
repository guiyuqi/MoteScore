//! Expand an authored layer on independent local clocks. Geometry is lowered
//! once. Counts, rendering, visibility and the vanilla exporter consume the
//! same admitted sites. No response is fed back into the contact detector.
use super::super::{EmitterIR, Parents, ParticleIR, trajectory::Mark};
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EventBudget {
    pub peak: u32,
    pub total: u32,
}
pub(in crate::effect) type Rows = BTreeMap<u32, Vec<Mark>>;

struct Pulse {
    index: usize,
    layer: usize,
    local: u32,
    tick: u32,
    count: usize,
    take: usize,
    first: bool,
    rule: usize,
}

impl Plan {
    /// Frame indices survive final quality thinning. Members within an
    /// overlapping event keep separate masks for targeted Observer trials.
    pub fn owns(&self, event: &str, occurrence: u32, t: u32, index: u32) -> bool {
        let Some(owner) = self.owners.get(event) else {
            return true;
        };
        owner
            .get(&t)
            .and_then(|v| v.get((index & !super::super::PROTECTED_INDEX) as usize))
            == Some(&occurrence)
    }
    pub(in crate::effect) fn render_instances(
        &mut self,
        rules: &[Response],
        caps: EventBudget,
        layers: &mut [EmitterIR],
        parents: &Parents,
        duration: u32,
        remaining: &mut usize,
    ) -> Result<()> {
        ensure!(
            caps.peak <= 16384 && caps.total <= 1_000_000,
            "联合事件预算超限"
        );
        let mut pulses = Vec::new();
        let mut work = 1_000_000usize;
        for (rule, r) in rules.iter().enumerate() {
            if r.repeat.is_none() || !r.enabled {
                continue;
            }
            let Some(layer) = layers.iter().position(|l| l.id == r.target) else {
                for x in self.instances.iter_mut().filter(|i| i.event == r.id) {
                    x.active = false;
                    x.reason = "disabled".into();
                }
                if let Some(c) = self.cues.get_mut(rule) {
                    c.active = false
                }
                continue;
            };
            let e = &mut layers[layer];
            ensure!(
                e.path.is_none()
                    && e.stream.is_none()
                    && e.accents.is_none()
                    && e.cadence.is_none()
                    && e.parent_surface.is_none()
                    && e.placement.bound.is_empty()
                    && e.placement.copies() == 1
                    && e.dust.kind.dust()
                    && e.dust.count == 1,
                "重复事件需要普通彩尘点集或生成器。请先解除目标的发射、阵列与单独节奏"
            );
            e.instances = Some(BTreeMap::new());
            self.owners.insert(r.id.clone(), BTreeMap::new());
            for (index, x) in self
                .instances
                .iter_mut()
                .enumerate()
                .filter(|(_, x)| x.event == r.id && x.active)
            {
                work = work
                    .checked_sub(e.schedule.ticks().len())
                    .context("事件实例展开超过一百万次")?;
                let begin = pulses.len();
                x.span = e
                    .schedule
                    .ticks()
                    .last()
                    .unwrap_or(r.at)
                    .saturating_sub(r.at);
                for local in e.schedule.ticks() {
                    let Some(tick) = x
                        .start
                        .checked_add_signed(x.motion.offset(local as i32 - r.at as i32, x.span))
                        .filter(|&t| t < duration)
                    else {
                        x.clipped = true;
                        continue;
                    };
                    let count = e.selection(local).total;
                    if count == 0 {
                        continue;
                    }
                    *remaining = remaining
                        .checked_sub(count)
                        .context("事件实例采样过多，请减少每次点数或触发上限")?;
                    pulses.push(Pulse {
                        index,
                        layer,
                        local,
                        tick,
                        count,
                        take: 0,
                        first: false,
                        rule,
                    });
                    x.limit += count as u32;
                }
                let slice = &mut pulses[begin..];
                if !slice.is_empty() {
                    let i = slice
                        .iter()
                        .position(|p| p.local >= r.at)
                        .unwrap_or(slice.len() - 1);
                    slice[i].first = true;
                }
            }
        }
        if self.owners.is_empty() {
            return Ok(());
        }
        let mut totals = vec![0; rules.len()];
        let mut group_totals = vec![0; self.clips.len()];
        let mut group_peaks = BTreeMap::<(usize, u32), u32>::new();
        let groups: Vec<_> = rules
            .iter()
            .map(|r| self.groups.get(&r.id).copied())
            .collect();
        let mut peaks = BTreeMap::new();
        let mut shared = vec![0; duration as usize];
        let mut total = 0;
        let room = |used: u32, max: u32| max == 0 || used < max;
        // Reserve an outline at every birth before allocating later pulses.
        // Space decisions over the source timeline and the perimeter. A
        // large, fast impact can use more detail than a receding tail.
        let mut ranked: Vec<_> = (0..pulses.len()).collect();
        ranked.sort_by_key(|&i| {
            let p = &pulses[i];
            let x = &self.instances[p.index];
            let age = p.local.abs_diff(rules[p.rule].at);
            let rank = (age as f64 * 128. / x.scale.clamp(0.125, 8.)) as u32;
            let priority = groups[p.rule]
                .and_then(|g| self.clips[g].priorities.get(&x.event))
                .copied()
                .unwrap_or(50);
            (!p.first, !x.locked, 100 - priority, rank, p.tick, p.index)
        });
        let mut priority = Vec::new();
        for first in [true, false] {
            priority.extend(ranked.iter().copied().filter(|&i| pulses[i].first == first));
            while !priority.is_empty() && room(total, caps.total) {
                priority.retain(|&i| {
                    let p = &mut pulses[i];
                    let cfg = rules[p.rule].repeat.as_ref().unwrap();
                    let at = peaks.entry((p.rule, p.tick)).or_default();
                    let all = &mut shared[p.tick as usize];
                    if !room(*at, cfg.peak)
                        || !room(totals[p.rule], cfg.total)
                        || !room(*all, caps.peak)
                        || !room(total, caps.total)
                    {
                        return false;
                    }
                    if let Some(group) = groups[p.rule] {
                        let cap = &self.clips[group];
                        let used = group_peaks.entry((group, p.tick)).or_default();
                        if !room(*used, cap.peak) || !room(group_totals[group], cap.total) {
                            return false;
                        }
                        group_totals[group] += 1;
                        *used += 1;
                    }
                    *at += 1;
                    *all += 1;
                    totals[p.rule] += 1;
                    total += 1;
                    p.take += 1;
                    p.take < p.count
                });
            }
            priority.clear();
        }
        if rules
            .iter()
            .any(|r| r.repeat.as_ref().is_some_and(|v| !v.shares.is_empty()))
        {
            self.rebalance(rules, &mut pulses);
        }
        let links: Vec<_> = rules
            .iter()
            .enumerate()
            .map(|(i, r)| {
                modulation::links(
                    &self.modulators,
                    Some(&r.target),
                    groups[i].map(|g| self.clips[g].id.as_str()),
                    None,
                )
            })
            .collect();
        let mut fuel = 8_000_000usize;
        for p in pulses.into_iter().filter(|p| p.take > 0) {
            let x = &mut self.instances[p.index];
            let r = &rules[p.rule];
            let cfg = r.repeat.as_ref().unwrap();
            let look = cfg.looks.get(&x.key).cloned().unwrap_or_default();
            let inherited = if cfg.inherit_color > 0. {
                let source = r
                    .socket
                    .as_ref()
                    .and_then(|s| s.layer.as_deref())
                    .context("借色需要图层挂点")?;
                Some(
                    layers
                        .iter()
                        .find(|e| e.id == source)
                        .context("借色图层未启用")?
                        .appearance
                        .color
                        .at(x.contact.tick),
                )
            } else {
                None
            };
            let e = &mut layers[p.layer];
            let owners = self
                .owners
                .get_mut(&x.event)
                .unwrap()
                .entry(p.tick)
                .or_default();
            ensure!(
                owners.len() + p.take <= 16384,
                "本刻事件点数过多，请开启联合预算"
            );
            let contact = x.contact;
            let drift = mul(
                contact.velocity,
                r.velocity * p.tick.saturating_sub(x.start) as f64,
            );
            let bindings = &links[p.rule];
            fuel = fuel
                .checked_sub(bindings.iter().map(|(m, _)| m.smooth as usize + 1).sum())
                .context("重复事件调制计算量过大")?;
            let f = modulation::Frame::at(
                bindings,
                p.tick,
                contact.tick,
                contact.position,
                Some(&x.key),
            );
            let origin = add(add(add(contact.position, x.offset), drift), f.offset);
            let stretch = if cfg.channel == "stretch" { x.gain } else { 1. };
            let h = if cfg.channel == "height" { x.gain } else { 1. };
            let axes = LayerMap::rotation([look.tilt, x.angle + f.turn, 0.])
                .resized(x.scale)
                .compose(LayerMap::basis([
                    [stretch * x.motion.width * f.width, 0., 0.],
                    [0., h * x.motion.height * f.height, 0.],
                    [0., 0., x.motion.width * f.width],
                ]));
            let layer = axes.shift(sub(origin, axes.vector(r.anchor)));
            let parent = parents.at(e.group, p.tick);
            let (map, _) = e
                .placement
                .at(p.local, (parent.0.compose(layer), parent.1.compose(axes)))
                .map(0);
            let mut dot = ParticleIR {
                color: e.appearance.color.at(p.local),
                scale: e.appearance.scale.at(p.local),
                ..e.dust
            };
            let selection = e.selection(p.local);
            let mut row = Vec::with_capacity(p.take);
            for j in 0..p.take {
                let slot = selection.slot(j * p.count / p.take).1;
                let id = e.geometry.order.get(slot).copied().unwrap_or(slot);
                let sample = &e.geometry.samples[id];
                dot.color = sample.color.unwrap_or_else(|| {
                    let c = e.appearance.color.at(p.local);
                    e.geometry
                        .surface
                        .as_ref()
                        .map_or(c, |s| s.color_at(p.local, id, c))
                });
                dot.scale = e.appearance.scale.at(p.local);
                if let Some(rig) = &e.geometry.skeleton {
                    dot.scale = (dot.scale * rig.size[id]).clamp(0.01, 4.);
                }
                if let Some(brush) = &e.geometry.stroke {
                    brush.appearance(p.local, id, &mut dot);
                }
                let size = if cfg.channel == "size" { x.gain } else { 1. };
                dot.scale = (dot.scale * look.grain * size * x.motion.grain).clamp(0.01, 4.);
                if let Some(c) = inherited {
                    dot.color = if cfg.inherit_color == 1. {
                        c
                    } else {
                        dot.color.between(c, cfg.inherit_color)
                    };
                }
                dot.color = std::array::from_fn(|k| {
                    (dot.color[k] * x.tint[k] * x.motion.color[k]).clamp(0., 1.)
                });
                let position = map.point(e.local_point(p.local, id));
                ensure!(
                    position.iter().all(|v| v.abs() <= 30_000_000.),
                    "事件坐标越界"
                );
                row.push(Mark {
                    position,
                    dust: if bindings.is_empty() {
                        dot
                    } else {
                        f.paint(dot)
                    },
                });
                owners.push(x.occurrence);
            }
            e.instances
                .as_mut()
                .unwrap()
                .entry(p.tick)
                .or_default()
                .extend(row);
            x.assigned += p.take as u32;
        }
        for (k, r) in rules
            .iter()
            .enumerate()
            .filter(|(_, r)| r.enabled && r.repeat.is_some())
        {
            let c = &mut self.cues[k];
            c.active = false;
            for x in self
                .instances
                .iter_mut()
                .filter(|x| x.event == r.id && x.active)
            {
                c.clipped |= x.clipped;
                if x.assigned == 0 {
                    x.active = false;
                    x.reason = if x.limit > 0 {
                        "budget"
                    } else if x.clipped {
                        "clipped"
                    } else {
                        "empty"
                    }
                    .into();
                } else {
                    if x.assigned < x.limit {
                        x.reason = "thinned".into();
                    }
                    if !c.active {
                        c.contact = Some(x.contact);
                        c.start = Some(x.start)
                    }
                    c.active = true;
                }
            }
        }
        Ok(())
    }
}

// Keep the first pass exactly as authored. Redistribute only samples already
// granted to a (rule,tick), never borrow from another layer or a locked key.
impl Plan {
    fn rebalance(&self, rules: &[Response], pulses: &mut [Pulse]) {
        let mut bins = BTreeMap::<(usize, u32), Vec<(usize, f64)>>::new();
        for (i, p) in pulses.iter().enumerate() {
            let x = &self.instances[p.index];
            let r = &rules[p.rule];
            let Some(&weight) = r.repeat.as_ref().and_then(|s| s.shares.get(&x.key)) else {
                continue;
            };
            if x.locked || p.take == 0 {
                continue;
            }
            let age = p.local.abs_diff(r.at);
            let priority = if p.first {
                4.
            } else {
                weight / (1. + age as f64 / 12.)
            };
            bins.entry((p.rule, p.tick))
                .or_default()
                .push((i, priority));
        }
        for mut group in bins.into_values().filter(|g| g.len() > 1) {
            group.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut left = 0;
            let mut right = group.len() - 1;
            while left < right {
                let (a, weak) = group[left];
                let (b, strong) = group[right];
                if strong < 1.15 * weak {
                    break;
                }
                let donor = &pulses[a];
                let free = if donor.first { 0 } else { donor.take / 3 };
                if free == 0 {
                    left += 1;
                    continue;
                }
                let need = pulses[b].count - pulses[b].take;
                if need == 0 {
                    right -= 1;
                    continue;
                }
                let amount = free.min(need);
                pulses[a].take -= amount;
                pulses[b].take += amount;
                left += 1;
            }
        }
    }
}
