//! Three-tick redraw window for interleaved strokes. A second, age-weighted
//! history is projected at birth coordinates, never transported with its owner.
use super::*;
use crate::effect::{ParticleIR, focus::survival};

#[derive(Clone, Copy)]
struct Point {
    at: Vec3,
    layer: usize,
    age: u32,
    dust: ParticleIR,
}
#[derive(Clone, Copy, Default)]
struct Pixel {
    x: f64,
    y: f64,
    r: f64,
}
#[derive(Clone, Copy)]
struct Particle {
    at: Vec3,
    layer: usize,
    old: bool,
    life: f64,
    pixels: [Pixel; 4],
}
struct Camera {
    eye: Vec3,
    pitch: [f64; 2],
    side: bool,
}
fn cameras() -> [Camera; 4] {
    [
        ([0., 3.22, 8.], 0.501),
        ([-14., 3.22, 0.], 0.286),
        ([0., 19.62, 0.], 90.),
        ([0., 3.62, 6.], 4.479),
    ]
    .map(|(eye, deg): (Vec3, f64)| {
        let a = deg.to_radians();
        Camera {
            eye,
            pitch: [libm::cos(a), libm::sin(a)],
            side: eye[0] != 0.,
        }
    })
}
impl Camera {
    fn project(&self, at: Vec3, r: f64) -> Pixel {
        let [x, y, z] = sub(at, self.eye);
        let (dx, f) = if self.side { (z, x) } else { (x, -z) };
        let [c, s] = self.pitch;
        let depth = f * c - y * s;
        if depth < 0.05 {
            return Pixel::default();
        }
        let k = 360. / (libm::tan(38.5_f64.to_radians()) * depth);
        let x = dx * k;
        let y = (y * c + f * s) * k;
        let r = (r * k).max(0.75);
        if x.abs() > 640. + r || y.abs() > 360. + r {
            return Pixel::default();
        }
        Pixel { x, y, r }
    }
}
pub(super) struct Study {
    pub n: usize,
    pub ids: Vec<String>,
    pub locked: Vec<bool>,
    pub centers: Vec<Vec<Vec3>>,
    poses: Vec<motion::Placement>,
    rows: Vec<Vec<Vec<Point>>>,
    layers: Vec<String>,
    peak: usize,
    total: usize,
    upper: u64,
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pair {
    pub i: usize,
    pub j: usize,
    pub space: f64,
    pub projected: [f64; 4],
    pub trail: [f64; 4],
    pub distance: f64,
    pub allowed: bool,
    layers: [[usize; 2]; 5],
}
impl Pair {
    pub fn visual(self, k: usize) -> f64 {
        self.projected[k].max(self.trail[k] * 0.82)
    }
    pub fn risk(self, k: usize) -> f64 {
        if self.allowed {
            0.
        } else {
            self.space.max(self.visual(k))
        }
    }
    fn layers(self, k: usize) -> [usize; 2] {
        self.layers[if self.space >= self.visual(k) { 4 } else { k }]
    }
}
// Check the frame against every birth, even when the pairwise comparison
// needs subsampling. Counting once per birth avoids weighting by lifetime.
#[derive(Clone, Copy, Default)]
pub(super) struct Framing {
    clipped: usize,
    loss: f64,
    count: usize,
    worst: Option<(f64, usize, usize, usize)>,
}
impl Framing {
    fn loss(self, margin: f64) -> f64 {
        if margin == 0. || self.count == 0 {
            return 0.;
        }
        let worst = self.worst.map_or(0., |v| (1. - v.0 / margin).clamp(0., 1.));
        worst * 0.8 + self.loss * 0.2 / self.count as f64
    }
    fn see(&mut self, pixel: Pixel, tick: usize, id: usize, layer: usize, margin: f64) {
        let gap = if pixel.r == 0. {
            -1.
        } else {
            (640. - pixel.x.abs()).min(360. - pixel.y.abs()) - pixel.r
        };
        if margin > 0. {
            self.loss += (1. - gap / margin).clamp(0., 1.);
            self.count += 1;
        }
        self.clipped += usize::from(gap < 0.);
        if self.worst.is_none_or(|(m, _, _, _)| gap < m) {
            self.worst = Some((gap, tick, id, layer))
        }
    }
}
pub(super) struct Evaluation {
    pub pairs: Vec<Vec<Pair>>,
    pub edge_pressure: Vec<Vec<f64>>,
    pub score: f64,
    movement: framing::Movement,
    windows: [framing::Windows; 4],
    by_tick: Vec<[[f64; 3]; 4]>,
    pub space: f64,
    views: [f64; 4],
    framing: [Framing; 4],
    peaks: [(f64, usize, Pair); 4],
    closest: Option<(usize, Pair)>,
    pub clipped: usize,
    thinned: bool,
}
pub(super) fn primary(s: &Settings) -> usize {
    VIEWS.iter().position(|v| *v == s.view).unwrap_or(0)
}
impl Evaluation {
    pub fn stays_in_frame(&self, previous: &Value) -> bool {
        self.framing.iter().enumerate().all(|(v, f)| {
            f.clipped as u64 <= previous["views"][v]["cut_births"].as_u64().unwrap_or(0)
        })
    }
    pub fn report(&self, study: &Study, s: &Settings) -> Value {
        let k = primary(s);
        let mut retest = Vec::new();
        let mut worst = Value::Null;
        let mut high = 0.;
        let pair_names = |p: Pair, l: [usize; 2]| {
            if p.i == p.j {
                [""; 4]
            } else {
                [
                    study.ids[p.i].as_str(),
                    study.ids[p.j].as_str(),
                    study.layers[l[0]].as_str(),
                    study.layers[l[1]].as_str(),
                ]
            }
        };
        let mut frames = Vec::with_capacity(study.n);
        for (tick, pairs) in self.pairs.iter().enumerate() {
            let p = pairs
                .iter()
                .max_by(|a, b| {
                    a.risk(k).total_cmp(&b.risk(k)).then_with(|| {
                        a.space
                            .max(a.visual(k))
                            .total_cmp(&b.space.max(b.visual(k)))
                    })
                })
                .copied()
                .unwrap_or_default();
            let [a, b, la, lb] = pair_names(p, p.layers(k));
            let row = json!({"tick":tick,"windows":self.by_tick[tick],"a":a,"b":b,"layer_a":la,"layer_b":lb,"space":p.space,"overlap":p.projected[k],"trail":p.trail[k],"score":p.risk(k),"allowed":p.allowed});
            if p.risk(k) > high {
                high = p.risk(k);
                worst = row.clone();
            }
            frames.push(row);
        }
        let views =
            VIEWS
                .iter()
                .enumerate()
                .map(|(v, view)| {
                    let (peak, tick, p) = self.peaks[v];
                    let [a, b, la, lb] = pair_names(p, p.layers[v]);
                    let frame = self.framing[v];
                    let windows=self.windows[v];
                    let edge=frame.worst.map(|(margin,t,i,l)|json!({
                "tick":t,"member":study.ids[i],"layer":study.layers[l],"margin_px":margin, "watch":margin<s.margin
            }));
                    if peak > 0. {
                        retest.push(
                            json!({"view":view,"tick":tick,"from":tick.saturating_sub(3),
                    "to":(tick+3).min(study.n-1),"a":a,"b":b,"layer_a":la,"layer_b":lb}),
                        );
                    }
                    json!({"view":view,"mean":self.views[v],"peak":peak,"tick":tick,"a":a,"b":b,
                "layer_a":la,"layer_b":lb,"cut_births":frame.clipped,"edge":edge,
                "fresh":windows.mean[0],"redraw":windows.mean[1],"tail":windows.mean[2],"margin_loss":frame.loss(s.margin),
                "peak_ticks":windows.tick,"peak_risks":windows.high})
                })
                .collect::<Vec<_>>();
        let closest=self.closest.map(|(t,p)|{
            let [a,b,la,lb]=pair_names(p,p.layers[4]);
            json!({"tick":t,"a":a,"b":b,"layer_a":la,"layer_b":lb,"distance":p.distance,"allowed":p.allowed})
        });
        let protected = study
            .ids
            .iter()
            .zip(&study.locked)
            .filter_map(|(id, lock)| lock.then_some(id))
            .collect::<Vec<_>>();
        json!({"window_order":["fresh","redraw","tail"],"view_order":VIEWS,"method":"birth_contours_091","peak":study.peak,"total":study.total,"upper":study.upper,"score":self.score,
   "compactness":self.movement.compactness,"speed":self.movement.speed,"acceleration":self.movement.acceleration,
   "deviation":self.movement.deviation,"turn":self.movement.bend,"preference":s.preference,"margin":s.margin,"space_mean":self.space,"closest":closest,"views":views,"frames":frames,"worst":worst,"protected":protected,"view":s.view,
   "sampled":self.thinned,"outside":self.clipped,"retest":retest,"redraw_ticks":3,"history_ticks":12,"estimated":true})
    }
}

impl Study {
    pub(super) fn new(d: &Value, id: &str, s: &Settings, fx: &Effect) -> Result<Self> {
        ensure!(
            fx.duration <= 4096 && fx.counts.total <= 100000,
            "交会分析最多 4096 刻、10 万发射点"
        );
        let c = &definitions(d)?[index(d, id)?];
        s.validate(c, fx.duration)?;
        let n = fx.duration as usize;
        let graph = Graph::closed(d, &c.layers)?;
        let paths = motion::prepare(c, fx.duration)?;
        let mut ids = vec![id.to_string()];
        let mut locked = vec![true];
        let mut indices = vec![0];
        let mut owner = BTreeMap::new();
        let mut layers = Vec::new();
        let mut assign = |layer: String, i: usize| {
            owner.insert(layer.clone(), (i, layers.len()));
            layers.push(layer);
        };
        for layer in &c.layers {
            assign(layer.clone(), 0);
        }
        for (j, q) in c.instances.iter().enumerate().filter(|(_, q)| q.enabled) {
            let names = graph.names(c, q)?;
            let mut pin = q.locked || s.locked.contains(&q.id);
            for l in &c.layers {
                let key = &names[l];
                pin |= d["sampling"]["locks"].get(key).is_some();
                assign(key.clone(), ids.len());
            }
            locked.push(pin);
            ids.push(q.id.clone());
            indices.push(j + 1);
        }
        let m = ids.len();
        ensure!(
            n * m * m <= 1_400_000,
            "交会对数过多，请缩短作品或减少参与成员"
        );
        let centers = indices
            .iter()
            .map(|i| (0..fx.duration).map(|t| paths[*i].position(t)).collect())
            .collect();
        let mut rows = vec![vec![Vec::new(); m]; n];
        for (t, row) in rows.iter_mut().enumerate() {
            for q in fx.body_frame(t as u32)? {
                if let Some(&(i, layer)) = owner.get(q.emitter) {
                    row[i].push(Point {
                        at: q.position,
                        layer,
                        age: 0,
                        dust: q.dust,
                    });
                }
            }
        }
        Ok(Self {
            n,
            ids,
            locked,
            centers,
            poses: indices.iter().map(|i| paths[*i].clone()).collect(),
            rows,
            layers,
            peak: fx.counts.peak,
            total: fx.counts.total,
            upper: fx.lifetime_range().context("寿命分析超限")?.upper,
        })
    }
    pub(super) fn evaluate(&self, s: &Settings, tracks: &Tracks) -> Result<Evaluation> {
        self.evaluate_from(s, tracks, None)
    }
    pub(super) fn evaluate_from(
        &self,
        s: &Settings,
        tracks: &Tracks,
        reference: Option<&Self>,
    ) -> Result<Evaluation> {
        if let Some(earlier) = reference {
            ensure!(
                earlier.ids == self.ids && earlier.n == self.n,
                "动作比较需要相同成员和时长"
            );
        }
        let cams = cameras();
        let m = self.ids.len();
        let k = primary(s);
        let max_points = ((libm::sqrt(9_000_000. / (self.n * m * m) as f64)) as usize).clamp(3, 40);
        let trial: Vec<_> = self
            .poses
            .iter()
            .zip(&self.ids)
            .map(|(p, id)| tracks.get(id).map(|ks| p.trial(ks)))
            .collect();
        let mut cache = vec![Vec::<Point>::new(); m];
        let mut clouds = vec![Vec::new(); m];
        let mut births = vec![Vec::new(); m];
        let mut ev = Evaluation {
            pairs: Vec::with_capacity(self.n),
            edge_pressure: vec![vec![0.; self.n]; m],
            score: 0.,
            windows: [framing::Windows::default(); 4],
            movement: framing::Movement::track(
                &self.poses,
                &trial,
                self.n,
                reference.map(|r| r.poses.as_slice()),
            ),
            by_tick: Vec::with_capacity(self.n),
            space: 0.,
            views: [0.; 4],
            framing: [Framing::default(); 4],
            peaks: [(0., 0, Pair::default()); 4],
            closest: None,
            clipped: 0,
            thinned: false,
        };
        let mut space_peak: f64 = 0.;
        for (t, row) in self.rows.iter().enumerate() {
            for (i, sites) in row.iter().enumerate() {
                let prev = &mut cache[i];
                prev.retain_mut(|p| {
                    p.age += 1;
                    p.age <= 12 && survival(p.dust.kind, p.dust.scale, p.age) > 0.01
                });
                let remap = trial[i]
                    .as_ref()
                    .filter(|_| !sites.is_empty())
                    .map(|x| self.poses[i].remap(x, t as u32));
                // Sample births independently. A sparse update following a dense
                // refresh can otherwise disappear from the instantaneous window.
                births[i].clear();
                let take = sites.len().min(max_points);
                for (ord, p) in sites.iter().enumerate() {
                    let at = remap.as_ref().map_or(p.at, |f| f(p.at));
                    let radius = (0.14 * p.dust.scale).clamp(0.055, 0.5);
                    let pixels = std::array::from_fn(|v| cams[v].project(at, radius));
                    if take > 0 && ord == ((2 * births[i].len() + 1) * sites.len()) / (take * 2) {
                        births[i].push(Particle {
                            at,
                            layer: p.layer,
                            old: false,
                            life: 1.,
                            pixels,
                        });
                    }
                    for (v, pixel) in pixels.iter().copied().enumerate() {
                        ev.framing[v].see(pixel, t, i, p.layer, s.margin);
                        if s.margin > 0. {
                            let clearance = if pixel.r == 0. {
                                -1.
                            } else {
                                (640. - pixel.x.abs()).min(360. - pixel.y.abs()) - pixel.r
                            };
                            ev.edge_pressure[i][t] = ev.edge_pressure[i][t]
                                .max((1. - clearance / s.margin).clamp(0., 1.));
                        }
                    }
                    prev.push(Point { at, ..*p });
                }
                let cloud = &mut clouds[i];
                cloud.clear();
                let split = prev.partition_point(|p| p.age >= 3);
                let fresh = (prev.len() - split).min(max_points * 3 / 4);
                let old = split.min(max_points - fresh);
                ev.thinned |= old + fresh < prev.len();
                for (pool, take) in [(&prev[split..], fresh), (&prev[..split], old)] {
                    for ord in 0..take {
                        let p = pool[((2 * ord + 1) * pool.len()) / (take * 2)];
                        let life = survival(p.dust.kind, p.dust.scale, p.age);
                        let radius = (0.14 * p.dust.scale).clamp(0.055, 0.5);
                        let pixels = std::array::from_fn(|v| cams[v].project(p.at, radius));
                        ev.clipped += usize::from(pixels[k].r == 0.);
                        cloud.push(Particle {
                            at: p.at,
                            layer: p.layer,
                            life,
                            old: p.age >= 3,
                            pixels,
                        });
                    }
                }
            }
            let mut pairs = Vec::new();
            let mut frame_space: f64 = 0.;
            let mut windows = [[0_f64; 3]; 4];
            let mut seen = [0_f64; 4];
            for i in 0..m {
                for j in i + 1..m {
                    if clouds[i].is_empty() || clouds[j].is_empty() {
                        continue;
                    }
                    let mut p = measure(&clouds[i], &clouds[j], s.gap);
                    p.i = i;
                    p.j = j;
                    p.allowed = s.allowed(t as u32, &self.ids[i], &self.ids[j]);
                    if p.distance.is_finite()
                        && ev.closest.is_none_or(|(_, q)| p.distance < q.distance)
                    {
                        ev.closest = Some((t, p));
                    }
                    if !p.allowed {
                        frame_space = frame_space.max(p.space);
                        let now = if births[i].is_empty() || births[j].is_empty() {
                            Pair::default()
                        } else {
                            measure(&births[i], &births[j], 0.)
                        };
                        for (v, x) in seen.iter_mut().enumerate() {
                            for (q, value) in windows[v].iter_mut().zip([
                                now.projected[v],
                                p.projected[v],
                                p.trail[v],
                            ]) {
                                *q = q.max(value);
                            }
                            *x = x.max(p.visual(v));
                            if p.visual(v) > ev.peaks[v].0 {
                                ev.peaks[v] = (p.visual(v), t, p);
                            }
                        }
                    }
                    pairs.push(p);
                }
            }
            for (sum, v) in ev.views.iter_mut().zip(seen) {
                *sum += v;
            }
            for (w, values) in ev.windows.iter_mut().zip(windows) {
                w.record(t, values)
            }
            ev.space += frame_space;
            space_peak = space_peak.max(frame_space);
            ev.pairs.push(pairs);
            ev.by_tick.push(windows);
        }
        // Divide only once so a fully superimposed shot never reports >100%.
        for w in &mut ev.windows {
            w.normalize(self.n);
        }
        ev.space /= self.n as f64;
        ev.views = ev.views.map(|s| s / self.n as f64);
        let space = ev.space * 0.8 + space_peak * 0.2;
        let visual = |v: usize| ev.views[v] * 0.8 + ev.peaks[v].0 * 0.2;
        ev.score = if s.mode == "space" {
            space
        } else {
            0.4 * space
                + 0.45 * visual(k)
                + 0.05 * (0..4).filter(|v| *v != k).map(visual).sum::<f64>()
        };
        if s.preference != "legacy" && s.mode != "space" {
            let views = ev.windows.map(|w| w.cost());
            let visual = views[k] * 0.44 + views.iter().sum::<f64>() * 0.14;
            let losses = ev.framing.map(|f| f.loss(s.margin));
            let edge = losses.iter().copied().fold(0., f64::max) * 0.65
                + losses.iter().sum::<f64>() * 0.0875;
            ev.score = ev.movement.cost(s, space, visual, edge);
        }
        Ok(ev)
    }
}

// Bidirectional soft coverage of the two sampled contours. One close beak should not count as two fully superimposed birds.
fn measure(a: &[Particle], b: &[Particle], gap: f64) -> Pair {
    let mut p = Pair {
        distance: f64::INFINITY,
        ..Default::default()
    };
    let mut sums = [[0.; 2]; 4];
    let mut strongest = [0.; 4];
    let mut reverse = [[[0_f64; 2]; 4]; 40];
    for u in a {
        let mut hit = [[0_f64; 2]; 4];
        for (j, v) in b.iter().enumerate() {
            let old = usize::from(u.old || v.old);
            if old == 0 {
                let d = length(sub(u.at, v.at));
                if d < p.distance {
                    p.distance = d;
                    p.layers[4] = [u.layer, v.layer];
                }
            }
            for (k, z) in hit.iter_mut().enumerate() {
                let x = u.pixels[k];
                let y = v.pixels[k];
                if x.r * y.r == 0. {
                    continue;
                }
                let dx = x.x - y.x;
                let dy = x.y - y.y;
                let span = x.r + y.r + 1.;
                let d2 = dx * dx + dy * dy;
                if d2 >= span * span {
                    continue;
                }
                let w = (1. - d2 / (span * span)) * u.life.min(v.life);
                z[old] = z[old].max(w);
                reverse[j][k][old] = reverse[j][k][old].max(w);
                if w > strongest[k] {
                    strongest[k] = w;
                    p.layers[k] = [u.layer, v.layer];
                }
            }
        }
        for (sum, match_) in sums.iter_mut().zip(hit) {
            for i in 0..2 {
                sum[i] += match_[i];
            }
        }
    }
    p.space = if gap == 0. {
        0.
    } else {
        (1. - p.distance / gap).clamp(0., 1.)
    };
    let fresh = a.iter().filter(|u| !u.old).count().max(1) as f64;
    let fresh_b = b.iter().filter(|u| !u.old).count().max(1) as f64;
    for (v, sum) in sums.iter().enumerate() {
        let other = |j: usize| reverse[..b.len()].iter().map(|row| row[v][j]).sum::<f64>();
        p.projected[v] = libm::sqrt((sum[0] / fresh + other(0) / fresh_b) * 0.5).min(1.);
        p.trail[v] =
            libm::sqrt((sum[1] / a.len() as f64 + other(1) / b.len() as f64) * 0.5).min(1.);
    }
    p
}
