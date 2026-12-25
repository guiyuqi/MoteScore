//! One authored stroke can span multiple connected patches. Lower it to local
//! coats before compiling geometry. Neither preview nor the pack needs to stitch
//! per-frame fragments or guess their order from screen coordinates.
use super::{
    Effect, Emitter, Source,
    ink::{self, Flow, Kind, Layer, Mask, Motion, Span, Uv},
    morph::Settings,
    rig::{Edge, Seam},
    valid_id,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub surface: String,
    pub path: Vec<Uv>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<Mask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<ink::Domain>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    #[default]
    Fork,
    Relay,
    Gather,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub parent: String,
    pub mode: Link,
    pub at: f64,
    pub delay: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub id: String,
    pub parts: Vec<Section>,
    pub style: Layer,
    #[serde(default)]
    pub branch: Option<Branch>,
    #[serde(default)]
    pub adaptive: bool,
}
/// Map the common boundary in either direction. Never infer adjacency from
/// overlapping screen projections.
pub fn crossing(
    a: &str,
    sa: Option<&Seam>,
    b: &str,
    sb: Option<&Seam>,
) -> Option<(Edge, Edge, bool)> {
    if let Some(s) = sb.filter(|s| s.master == a) {
        Some((s.from, s.to, s.flip))
    } else {
        sa.filter(|s| s.master == b).map(|s| (s.to, s.from, s.flip))
    }
}

impl Route {
    pub fn allocation(&self, weights: &[f64], available: &[usize]) -> Result<Vec<usize>> {
        self.apportion(weights, available, &(0..weights.len()).collect::<Vec<_>>())
    }
    fn apportion(&self, weights: &[f64], available: &[usize], ids: &[usize]) -> Result<Vec<usize>> {
        let m = weights.len();
        ensure!(
            m > 0 && m == available.len() && weights.iter().all(|x| x.is_finite() && *x > 0.),
            "路径权重无效"
        );
        let min = if self.style.tracking { 3 } else { 2 };
        let total = self.style.samples;
        ensure!(
            (min * m..=4095).contains(&total),
            "跨面描线至少分配 {} 点，全线最多 4095 点",
            min * m
        );
        let mut free = vec![0; ids.iter().max().unwrap() + 1];
        for (&id, &limit) in ids.iter().zip(available) {
            free[id] = limit;
        }
        for &id in ids {
            free[id] = free[id]
                .checked_sub(min)
                .context("面片余量不足，请减少描线或增大面点数")?;
        }
        let mut out = vec![min; m];
        // Apportion in stable path order. Saturated patches give their excess
        // to the longest remaining intervals, keeping the exact total.
        for _ in min * m..total {
            let mut best = None;
            for (i, &n) in out.iter().enumerate() {
                if free[ids[i]] > 0 {
                    let score = weights[i] / (n as f64 - min as f64 + 0.5);
                    if best.is_none_or(|(_, x)| score > x) {
                        best = Some((i, score))
                    }
                }
            }
            let at = best.context("采样预算不足，请减少描线或增大面点数")?.0;
            out[at] += 1;
            free[ids[at]] -= 1;
        }
        Ok(out)
    }
}
/// Split a painted patch before reconnecting the halves. Promote each
/// contour to one editable route, even when it crosses the cut repeatedly.
pub fn subdivide(
    mut source: Settings,
    vertical: bool,
    ids: [&str; 2],
    routes: &mut Vec<Route>,
) -> Result<[Settings; 2]> {
    let first = source
        .paint
        .iter()
        .position(|l| l.kind == Kind::Line)
        .unwrap_or(source.paint.len());
    let lines = source.paint.split_off(first);
    ensure!(
        lines.iter().all(|l| l.kind == Kind::Line),
        "请把描线移到普通色层上方再细分，保持叠色顺序"
    );
    source.count = source
        .count
        .checked_sub(lines.iter().map(Layer::reserved).sum())
        .context("细分点数不足")?;
    let mut halves = source.halves(vertical)?;
    let axis = usize::from(!vertical);
    let mut added = vec![];
    for mut style in lines {
        let mut sections: Vec<(usize, Vec<Uv>)> = vec![];
        let mut segment = |a: Uv, b: Uv| {
            if a == b {
                return;
            }
            let side = usize::from(a[axis] + b[axis] > 1.);
            let local = |mut q: Uv| {
                q[axis] = 2. * q[axis] - side as f64;
                q
            };
            if let Some((prev, points)) = sections.last_mut()
                && *prev == side
            {
                points.push(local(b));
            } else {
                sections.push((side, vec![local(a), local(b)]));
            }
        };
        for p in style.path.windows(2) {
            let (a, b) = (p[0], p[1]);
            if (a[axis] - 0.5) * (b[axis] - 0.5) < 0. {
                let mut mid = a;
                mid[axis] = 0.5;
                mid[1 - axis] +=
                    (b[1 - axis] - a[1 - axis]) * (0.5 - a[axis]) / (b[axis] - a[axis]);
                segment(a, mid);
                segment(mid, b);
            } else {
                segment(a, b);
            }
        }
        let id = (1..)
            .map(|n| format!("path_{n}"))
            .find(|id| !routes.iter().chain(added.iter()).any(|r| &r.id == id))
            .unwrap();
        let mut parts = vec![];
        let mut lengths = vec![];
        let masks = std::mem::take(&mut style.masks);
        let domain = style.domain.take().unwrap_or_default();
        style.path.clear();
        for (side, path) in &sections {
            lengths.push(ink::arc(&halves[*side].reference, path)?.length);
            parts.push(Section {
                surface: ids[*side].into(),
                path: path.clone(),
                masks: masks.clone(),
                domain: Some(domain.half(axis, *side)),
            });
        }
        let route = Route {
            id,
            parts,
            style,
            adaptive: false,
            branch: None,
        };
        let split = route.allocation(&lengths, &vec![4095; lengths.len()])?;
        if route.style.visible {
            for ((side, _), n) in sections.iter().zip(split) {
                halves[*side].count += n;
            }
        }
        added.push(route);
    }
    routes.extend(added);
    Ok(halves)
}
fn resolve(
    routes: &[Route],
    i: usize,
    stack: &mut Vec<usize>,
    flows: &mut HashMap<usize, Flow>,
    duration: u32,
) -> Result<Flow> {
    if let Some(f) = flows.get(&i) {
        return Ok(f.clone());
    }
    ensure!(!stack.contains(&i), "流光分支不能循环引用");
    stack.push(i);
    let route = &routes[i];
    let mut f = route.style.flow.clone().context("分支需要沿线动画")?;
    f.validate(duration)?;
    if let Some(branch) = &route.branch {
        let j = routes
            .iter()
            .position(|x| x.id == branch.parent)
            .context("找不到上游纹路")?;
        let p = resolve(routes, j, stack, flows, duration)?;
        ensure!(
            matches!(p.motion, Motion::Along)
                && matches!(f.motion, Motion::Along)
                && (0.0..=1.).contains(&branch.at)
                && branch.delay.unsigned_abs() <= duration,
            "分支须以有效的沿线动画连接"
        );
        let a = f64::from(p.keys[0].tick);
        let b = f64::from(p.keys.last().unwrap().tick);
        let span = (b - a) / f64::from(p.cycles);
        let start = match branch.mode {
            Link::Fork => a + span * branch.at,
            Link::Relay => b,
            Link::Gather => a + span * branch.at,
        };
        let origin = (start - p.clock[1]) / p.clock[0] + f64::from(branch.delay);
        // Anchor the arriving key in the child's own clock units.
        let anchor = if branch.mode == Link::Gather {
            f.keys.last().unwrap()
        } else {
            &f.keys[0]
        };
        f.clock[1] = f64::from(anchor.tick) - origin * f.clock[0];
        if branch.mode == Link::Gather {
            f.reverse = true
        }
        f.validate(duration)?;
    }
    stack.pop();
    flows.insert(i, f.clone());
    Ok(f)
}
fn bends(path: &[Uv]) -> f64 {
    let mut sum = 0.;
    for p in path.windows(3) {
        let [ax, ay] = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
        let [bx, by] = [p[2][0] - p[1][0], p[2][1] - p[1][1]];
        sum += libm::atan2((ax * by - ay * bx).abs(), ax * bx + ay * by);
    }
    sum.min(3.)
}
pub(super) fn expand(layers: &mut [Emitter], routes: &[Route], duration: u32) -> Result<()> {
    ensure!(routes.len() <= 128, "最多 128 条跨面纹路");
    let mut surfaces = HashMap::<usize, Settings>::new();
    let mut flows = HashMap::new();
    let mut total_parts = 0;
    for (index, route) in routes.iter().enumerate() {
        total_parts += route.parts.len();
        ensure!(
            (1..=128).contains(&route.parts.len())
                && total_parts <= 1024
                && valid_id(&route.id)
                && routes[..index].iter().all(|r| r.id != route.id),
            "纹路 ID 重复、无效或路径段过多"
        );
        let style = &route.style;
        ensure!(
            style.span.is_none()
                && style.domain.is_none()
                && style.masks.is_empty()
                && style.path.is_empty()
                && style.kind != Kind::Fill,
            "纹路坐标与遮罩应保存在所属面片上"
        );
        let flow = if style.flow.is_some() || route.branch.is_some() {
            Some(resolve(routes, index, &mut vec![], &mut flows, duration)?)
        } else {
            None
        };
        let mut ids = vec![];
        let mut lengths = vec![];
        let mut weights = vec![];
        for (k, part) in route.parts.iter().enumerate() {
            ensure!(
                ink::valid_path(&part.path) && part.path.len() >= 2,
                "跨面笔迹必须包含 2–256 个有效坐标"
            );
            let i = layers
                .iter()
                .position(|l| l.id == part.surface)
                .context("纹路引用了不存在的面片")?;
            let l = &layers[i];
            if let Some(&last) = ids.last() {
                let a: &Emitter = &layers[last];
                let (x, y, flip) = crossing(&a.id, a.seam.as_ref(), &l.id, l.seam.as_ref())
                    .context("纹路不能跨越未连接的曲面")?;
                let p = *route.parts[k - 1].path.last().unwrap();
                let q = part.path[0];
                let t = x.parameter(p);
                let u = if flip { 1. - t } else { t };
                ensure!(
                    x.distance(p) < 1e-5
                        && y.distance(q) < 1e-5
                        && (y.parameter(q) - u).abs() < 1e-5,
                    "跨面笔迹在接缝处断开"
                );
            }
            if let std::collections::hash_map::Entry::Vacant(entry) = surfaces.entry(i) {
                let Source::Generator { kind, settings } = &l.source else {
                    bail!("纹路需要曲面")
                };
                ensure!(kind == "surface", "纹路需要曲面");
                let s: Settings = serde_json::from_value(settings.clone())?;
                ensure!(
                    (1..=super::morph::MAX_SITES).contains(&s.count),
                    "面点数须在 1–4096 内"
                );
                ink::base_count(&s.paint, s.count, duration)?;
                entry.insert(s);
            }
            let length = ink::arc(&surfaces[&i].reference, &part.path)?.length;
            ids.push(i);
            lengths.push(length);
            weights.push(
                length
                    * if route.adaptive {
                        1. + bends(&part.path) * 0.38
                    } else {
                        1.
                    },
            );
        }
        let points = if style.kind == Kind::Line {
            let caps = ids
                .iter()
                .map(|i| {
                    let s = &surfaces[i];
                    if !style.visible {
                        return 4095;
                    }
                    s.count
                        .saturating_sub(1 + s.paint.iter().map(Layer::reserved).sum::<usize>())
                })
                .collect::<Vec<_>>();
            route.apportion(&weights, &caps, &ids)?
        } else {
            ensure!(style.samples == 0, "只有描线使用点数");
            vec![0; ids.len()]
        };
        let total = lengths.iter().sum::<f64>();
        let mut offset = 0.;
        let closed = route.parts[0].surface == route.parts.last().unwrap().surface
            && route.parts[0].path.first() == route.parts.last().unwrap().path.last();
        for (k, &i) in ids.iter().enumerate() {
            let mut layer = style.clone();
            let p = &route.parts[k];
            layer.path = p.path.clone();
            if layer.kind == Kind::Gradient {
                layer.path = vec![p.path[0], *p.path.last().unwrap()];
            }
            layer.masks = p.masks.clone();
            layer.domain = p.domain;
            layer.samples = points[k];
            layer.flow = flow.clone();
            layer.span = Some(Span {
                route: route.id.clone(),
                start: offset / total,
                end: (offset + lengths[k]) / total,
                omit_end: k + 1 < ids.len() || closed,
            });
            offset += lengths[k];
            surfaces.get_mut(&i).unwrap().paint.push(layer);
        }
    }
    for (i, s) in surfaces {
        if let Source::Generator { settings, .. } = &mut layers[i].source {
            *settings = serde_json::to_value(s)?;
        }
    }
    Ok(())
}

/// Directly visible change of the emitted RGB after the complete layer stack.
/// A lifetime estimate is kept separate from exact emission gaps.
#[derive(Clone, Debug, Default)]
pub struct Continuity {
    pub counts: Vec<Option<usize>>,
    pub gaps: Vec<u32>,
    pub cloud_gaps: Vec<u32>,
    pub minimum: usize,
    pub peak: usize,
}
impl Effect {
    pub fn continuity(
        &self,
        surface: &str,
        slot: usize,
        route: Option<&str>,
        threshold: f64,
        afterglow: u32,
    ) -> Result<Continuity> {
        ensure!((0.0..=1.).contains(&threshold), "色差应在 0–1 内");
        let mut result = Continuity {
            counts: vec![None; self.duration as usize],
            ..Default::default()
        };
        let mut work = 0usize;
        // Policy::select stores indices in raw-frame order. A surface comes
        // after its emitter stream. Count those runs once without allocating
        // positions or simulating a separate approximation of the quality tier.
        let mut offsets = vec![0usize; self.duration as usize];
        for emitter in &self.emitters {
            if self.output.is_some() {
                for (t, end) in offsets.iter_mut().enumerate() {
                    emitter.runs(t as u32, |n, _| *end += n);
                }
            }
            if route.is_none() && emitter.id != surface {
                continue;
            }
            let Some(s) = emitter.geometry.surface.as_deref() else {
                continue;
            };
            for (i, l) in s.settings.paint.iter().enumerate() {
                if !l.visible
                    || !route.map_or(i == slot, |id| {
                        l.span.as_ref().is_some_and(|p| p.route == id)
                    })
                {
                    continue;
                }
                let f = l.flow.as_ref().context("请先选择流光")?;
                ensure!(
                    matches!(
                        f.motion,
                        Motion::Along
                            | Motion::Sweep
                            | Motion::Across
                            | Motion::Radial
                            | Motion::Spark
                    ),
                    "请选择移动光带"
                );
                work = work.saturating_add(self.duration as usize * s.settings.count);
                ensure!(work <= 8_000_000, "检查范围过大，请缩短时间轴或减少点数");
                for t in 0..self.duration {
                    if !f.active(t)
                        || f.sample(f.time(t)).strength == 0.
                        || f.draw.is_some_and(|d| f.time(t) <= d[0] as f64)
                    {
                        continue;
                    }
                    let n = result.counts[t as usize].get_or_insert(0);
                    if !emitter.schedule.hits(t) || !emitter.show_source() {
                        continue;
                    }
                    let selection = emitter.selection(t);
                    if selection.total == 0 {
                        continue;
                    }
                    if !emitter.dust.kind.tint() {
                        continue;
                    }
                    let base = emitter.appearance.color.at(t);
                    for (slot, j) in selection.indices(0).enumerate() {
                        if let Some(out) = &self.output {
                            let k = offsets[t as usize] - selection.total + slot;
                            if out.kept[t as usize].binary_search(&(k as u32)).is_err() {
                                continue;
                            }
                        }
                        let index = emitter.geometry.order.get(j).copied().unwrap_or(j);
                        if s.contrast(t, index, base, i) > threshold {
                            *n += 1;
                        }
                    }
                }
            }
        }
        let mut last = None;
        let mut seen = false;
        for (t, &count) in result.counts.iter().enumerate() {
            let Some(n) = count else { continue };
            let t = t as u32;
            result.minimum = if seen { result.minimum.min(n) } else { n };
            result.peak = result.peak.max(n);
            seen = true;
            if n == 0 {
                result.gaps.push(t);
                if last.is_none_or(|u| t - u > afterglow) {
                    result.cloud_gaps.push(t)
                }
            } else {
                last = Some(t)
            }
        }
        ensure!(seen, "当前范围没有启用的光带");
        Ok(result)
    }
}
