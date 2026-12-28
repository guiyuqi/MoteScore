use super::*;
use std::f64::consts::TAU;

struct Canvas<'a> {
    e: &'a Effect,
    program: &'a Program,
    frames: Vec<Vec<Dot>>,
    templates: HashMap<usize, Vec<(u32, Dot)>>,
    candidates: usize,
    emitted: usize,
    dropped: usize,
    secondary: usize,
    clipped: usize,
}
impl Canvas<'_> {
    fn put(&mut self, t: u32, mut d: Dot) -> Result<()> {
        self.candidates += 1;
        ensure!(
            self.candidates <= 1_000_000,
            "接触子效果候选超过百万，请减少次数或寿命"
        );
        let Some(row) = self.frames.get_mut(t as usize) else {
            self.clipped += 1;
            return Ok(());
        };
        if self.program.budget > 0 && row.len() >= self.program.budget as usize {
            self.dropped += 1;
            return Ok(());
        }
        ensure!(
            row.len() < 16384 && self.emitted < 500_000,
            "接触输出超过工作上限，请设置每刻预算"
        );
        d.position = delta(d.position, self.e.offset(t));
        validate_point(d.position, self.e.offset(t))?;
        row.push(d);
        self.emitted += 1;
        Ok(())
    }
    fn draw(&mut self, id: usize, hit: &Hit) -> Result<()> {
        let r = &self.program.rules[hit.rule];
        let first = hit.tick + r.delay;
        let (x, z) = basis(hit.normal);
        let k = 1. + r.gain * ((norm(hit.velocity) * 8.).clamp(0.5, 2.) - 1.);
        if let Some(name) = &r.template {
            let layer = idx(self.e, name)?;
            for i in 0..self.templates[&layer].len() {
                let (age, mut d) = self.templates[&layer][i];
                let rotate = |[u, v, w]: Vec3| add(mul(x, u), add(mul(hit.normal, v), mul(z, w)));
                if d.dust.count == 0 {
                    d.dust.delta = rotate(d.dust.delta);
                }
                d.position = add(
                    hit.position,
                    add(
                        mul(rotate(d.position), k),
                        mul(hit.velocity, r.inherit * f64::from(age)),
                    ),
                );
                self.put(first + age, d)?;
            }
            return Ok(());
        }
        if r.style == Style::None {
            return Ok(());
        }
        let layer = idx(self.e, &r.source)?;
        let dust = ParticleIR {
            role: crate::style::Role::Impact,
            kind: Kind::Dust,
            params: Params::Plain,
            color: r.color,
            scale: r.scale,
            count: 1,
            delta: [0.; 3],
            speed: 0.,
            force: false,
        };
        let index = CHILD_INDEX | (1 << 27) | ((id as u32) << 10);
        let arc = |theta: f64| add(mul(x, libm::cos(theta)), mul(z, libm::sin(theta)));
        // Golden-angle ordering gives partial bursts coverage in every quadrant.
        for j in 0..r.count {
            let radial = |angle: f64| mul(arc(angle), k * r.radius);
            let phi = f64::from(j) * 2.399963229728653 + id as f64;
            let spoke = radial(phi);
            let end = add(
                mul(spoke, 0.55 + 0.45 * libm::sin(phi * 3.).abs()),
                mul(
                    delta(hit.velocity, mul(hit.normal, dot(hit.velocity, hit.normal))),
                    r.inherit * r.life as f64,
                ),
            );
            let mut d = Dot {
                layer,
                index: index + j,
                position: hit.position,
                dust,
            };
            for age in 0..r.life {
                let u = age as f64 / (r.life - 1).max(1) as f64;
                let diff = match r.style {
                    Style::Ripple => mul(
                        radial(TAU * (j as f64 + u * 1.5) / r.count as f64),
                        0.1 + u * (1.6 - 0.7 * u),
                    ),
                    Style::Splash => add(
                        mul(end, u),
                        mul(
                            hit.normal,
                            k * r.radius * (1.4 + 1.2 * libm::cos(phi).abs()) * u * (1. - u),
                        ),
                    ),
                    Style::Spark => add(
                        mul(end, u),
                        mul(
                            hit.normal,
                            k * r.radius * u * (1.15 - u + 0.35 * libm::cos(phi)),
                        ),
                    ),
                    Style::Flash => mul(spoke, 0.24 * u),
                    Style::None => unreachable!(),
                };
                d.position = add(hit.position, diff);
                d.dust.scale = (r.scale * (1. - 0.78 * u * u)).clamp(0.01, 4.);
                self.put(first + age, d)?;
            }
            // Exactly one non-recursive child per droplet. The endpoint is on
            // the tangent plane even when the incoming velocity is oblique.
            if r.style == Style::Splash && r.secondary {
                self.secondary += 1;
                for age in 0..9 {
                    let u = age as f64 / 9.;
                    for b in 0..3 {
                        let v = mul(radial(TAU * (b as f64 / 3. + u)), 0.32 * (u + 0.1));
                        d.index = index + 128 + 3 * j + b;
                        d.position = add(hit.position, add(end, v));
                        d.dust.scale = (r.scale * 0.68 * (1. - u)).max(0.01);
                        self.put(first + r.life + age, d)?;
                    }
                }
            }
        }
        Ok(())
    }
}
pub(super) fn bake(
    e: &Effect,
    program: &Program,
    report: &mut Report,
    changes: &Changes,
    material: &mut HashMap<u32, Vec<MaterialSlot>>,
) -> Result<Vec<Vec<Dot>>> {
    let mut canvas = Canvas {
        e,
        program,
        frames: Vec::with_capacity(e.duration as usize),
        templates: HashMap::new(),
        candidates: 0,
        emitted: 0,
        dropped: 0,
        secondary: 0,
        clipped: 0,
    };
    let mut anchors = HashMap::new();
    for name in program.rules.iter().filter_map(|r| r.template.as_ref()) {
        let i = idx(e, name)?;
        let t = e.emitters[i]
            .schedule
            .ticks()
            .next()
            .context("模板没有起始时刻")?;
        anchors.insert(i, (t, e.layer_map(name, t).unwrap().point([0.; 3])));
        canvas.templates.insert(i, vec![]);
    }
    let hidden = program
        .surfaces
        .iter()
        .filter_map(|s| s.design.as_ref())
        .filter(|d| d.replace)
        .map(|d| idx(e, &d.source))
        .collect::<Result<Vec<_>>>()?;
    let takeover = program
        .simulation
        .iter()
        .flat_map(|sim| &sim.emitters)
        .filter(|v| v.origin == independent::Origin::Stream)
        .map(|v| idx(e, &v.source))
        .collect::<Result<Vec<_>>>()?;
    let layers: HashMap<_, _> = e.layer_ids().enumerate().map(|(i, id)| (id, i)).collect();
    for tick in 0..e.duration {
        let mut frame = vec![];
        let mut slots = vec![];
        let base = e.base_frame(
            tick,
            false,
            Some(changes),
            &takeover,
            &hidden,
            Some(&mut slots),
        )?;
        let mut direct = slots.into_iter().peekable();
        for (n, s) in base.into_iter().enumerate() {
            let slot = direct.next_if(|slot| slot.ordinal == n);
            let layer = layers[s.emitter];
            let mut d = Dot {
                layer,
                index: s.index,
                position: s.position,
                dust: s.dust,
            };
            if let Some(&(start, origin)) = anchors.get(&layer) {
                if tick >= start {
                    d.position = delta(add(d.position, e.offset(tick)), origin);
                    canvas
                        .templates
                        .get_mut(&layer)
                        .unwrap()
                        .push((tick - start, d));
                }
                continue;
            }
            if let Some(mut slot) = slot {
                slot.ordinal = frame.len();
                material.entry(tick).or_default().push(slot);
            }
            frame.push(d);
        }
        report.over_budget +=
            usize::from(program.budget > 0 && frame.len() > program.budget as usize);
        canvas.frames.push(frame);
    }
    // Ties use authored rule and sample order. Never let visual admission
    // drive subsequent collisions or alter the physical response.
    report.hits.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| b.strength.total_cmp(&a.strength))
    });
    let mut accepted = vec![];
    let mut total = 0;
    let mut prev = None;
    for h in &mut report.hits {
        if prev != Some(h.tick) {
            accepted.clear();
            prev = Some(h.tick)
        }
        if total >= program.max_events as usize || accepted.len() >= program.per_tick as usize {
            report.limited += 1;
            continue;
        }
        if program.merge > 0.
            && accepted
                .iter()
                .any(|&(rule, p)| rule == h.rule && norm(delta(p, h.position)) <= program.merge)
        {
            report.merged += 1;
            continue;
        }
        accepted.push((h.rule, h.position));
        h.accepted = true;
        canvas.draw(total, h)?;
        total += 1;
    }
    report.emitted = canvas.emitted;
    report.dropped = canvas.dropped;
    report.secondary = canvas.secondary;
    report.clipped = canvas.clipped;
    Ok(canvas.frames)
}
