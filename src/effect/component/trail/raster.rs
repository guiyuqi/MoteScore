use super::*;
pub(super) const VIEWS: [&str; 4] = ["front", "side", "top", "detail"];
const WIDTH: i32 = 1280;
const HEIGHT: i32 = 720;
const R: i32 = 6;
struct Camera {
    eye: Vec3,
    sy: f64,
    cy: f64,
    sp: f64,
    cp: f64,
    f: f64,
}
impl Camera {
    fn new(i: usize) -> Self {
        let (eye, y, p): (_, f64, f64) = [
            ([0., 3.22, 8.], -180., 0.501),
            ([-14., 3.22, 0.], -90., 0.286),
            ([0., 19.62, 0.], -180., 90.),
            ([0., 3.62, 6.], -180., 4.479),
        ][i];
        let (sy, cy) = libm::sincos(y.to_radians());
        let (sp, cp) = libm::sincos(p.to_radians());
        Self {
            eye,
            sy,
            cy,
            sp,
            cp,
            f: 360. / libm::tan(38.5f64.to_radians()),
        }
    }
    fn disk(&self, point: Vec3, margin: &mut i32) -> Vec<usize> {
        let [x, y, z]: Vec3 = std::array::from_fn(|i| point[i] - self.eye[i]);
        let h = -x * self.cy - z * self.sy;
        let f = -x * self.sy + z * self.cy;
        let depth = f * self.cp - y * self.sp;
        if depth < 0.05 {
            *margin = (*margin).min(-1);
            return vec![];
        }
        let k = self.f / depth;
        let x = (639.5 + h * k).round_ties_even().clamp(-4096., 4096.) as i32;
        let y = (359.5 - (y * self.cp + f * self.sp) * k)
            .round_ties_even()
            .clamp(-4096., 4096.) as i32;
        *margin = (*margin).min(x.min(y).min(WIDTH - 1 - x).min(HEIGHT - 1 - y) - R);
        let mut ids = Vec::with_capacity(113);
        for j in (y - R).max(0)..=(y + R).min(HEIGHT - 1) {
            for i in (x - R).max(0)..=(x + R).min(WIDTH - 1) {
                if (i - x) * (i - x) + (j - y) * (j - y) <= R * R {
                    ids.push((j * WIDTH + i) as usize);
                }
            }
        }
        ids
    }
}
#[derive(Default)]
struct Risk {
    mean: f64,
    peak: f64,
    short: f64,
    high: f64,
    margin: i32,
    tick: u32,
    focus: f64,
}
pub(super) struct Scan {
    pub report: Value,
    pub cost: f64,
    views: Vec<Risk>,
    speed: f64,
    acceleration: f64,
}
struct Birth {
    owner: usize,
    t: u32,
    at: Vec3,
    px: Vec<usize>,
}
fn ratio(a: usize, b: usize) -> f64 {
    a as f64 / b.max(1) as f64
}
impl Scan {
    pub fn safe(&self, base: &Self) -> bool {
        self.speed <= base.speed * 1.12 + 0.025
            && self.acceleration <= base.acceleration * 1.15 + 0.035
            && self.views.iter().zip(&base.views).all(|(a, b)| {
                a.margin >= b.margin.min(24)
                    && a.peak <= b.peak + 1e-9
                    && a.mean <= b.mean + 1e-9
                    && a.short <= b.short + 1e-9
                    && a.high <= b.high + 1e-9
                    && a.focus <= b.focus + 1e-9
            })
    }
    pub fn read(d: &Value, id: &str, q: &Request, fx: &Effect) -> Result<Self> {
        let c = &definitions(d)?[index(d, id)?];
        let names = [&q.member, &q.other];
        let mut layers = BTreeMap::new();
        for (i, name) in names.iter().enumerate() {
            for k in super::layers(d, c, name)?.0 {
                layers.insert(k, i);
            }
        }
        let m = std::iter::once(&c.id)
            .chain(c.instances.iter().map(|v| &v.id))
            .position(|s| s == &q.member)
            .context("成员不存在")?;
        let path = &motion::prepare(c, fx.duration)?[m];
        let first = q.start.saturating_sub(11);
        let last = (q.end + 11).min(fx.duration - 1);
        let mut rows = vec![];
        let (mut speed, mut acceleration) = (0_f64, 0_f64);
        let mut prev = None;
        let len = |v: Vec3| libm::sqrt(v.iter().map(|x| x * x).sum());
        for tick in first..=last {
            if tick > 0 {
                let (a, b) = (path.position(tick - 1), path.position(tick));
                let v: Vec3 = std::array::from_fn(|i| b[i] - a[i]);
                speed = speed.max(len(v));
                if let Some(p) = prev {
                    let p: Vec3 = p;
                    acceleration = acceleration.max(len(std::array::from_fn(|i| v[i] - p[i])));
                }
                prev = Some(v);
            }
            for site in fx.body_frame(tick)? {
                if let Some(&owner) = layers.get(site.emitter) {
                    rows.push((tick, owner, site.position));
                    ensure!(
                        rows.len() <= 24000,
                        "局部余辉窗口超过 24000 点，请缩短检查范围"
                    );
                }
            }
        }
        let mut views = vec![];
        let mut reports = vec![];
        let mut focus = Value::Null;
        let mut series = vec![];
        let mut cost = 0.;
        let mut mask = vec![[0u8; 2]; (WIDTH * HEIGHT) as usize];
        let mut touched = vec![];
        for (index, view) in VIEWS.iter().enumerate() {
            let cam = Camera::new(index);
            let mut r = Risk {
                tick: q.start,
                margin: 360,
                ..Default::default()
            };
            let births = rows
                .iter()
                .map(|&(t, owner, at)| Birth {
                    t,
                    owner,
                    at,
                    px: cam.disk(at, &mut r.margin),
                })
                .collect::<Vec<_>>();
            for t in q.start..=last {
                let lo = births.partition_point(|p| p.t + 11 < t);
                let hi = births.partition_point(|p| p.t <= t);
                let visible = &births[lo..hi];
                // Most recent birth per member wins. Ages 1..3 mean current,
                // 4..12 mean historical. Zero is outside that member's disk.
                for b in visible {
                    for &k in &b.px {
                        if mask[k] == [0, 0] {
                            touched.push(k);
                        }
                        mask[k][b.owner] = (t + 1 - b.t) as u8;
                    }
                }
                let area = touched.len();
                let selected = q.view == *view;
                let mut counts = [0usize; 4];
                let mut short_area = 0;
                let mut origin = [[0usize; 12]; 2];
                for &k in &touched {
                    let [a, b] = mask[k];
                    if (1..=3).contains(&a) || (1..=3).contains(&b) {
                        short_area += 1;
                    }
                    if a == 0 || b == 0 {
                        continue;
                    }
                    counts[usize::from(a > 3) + 2 * usize::from(b > 3)] += 1;
                    if selected && t == q.tick {
                        origin[0][a as usize - 1] += 1;
                        origin[1][b as usize - 1] += 1;
                    }
                }
                let total = ratio(counts.iter().sum(), area);
                let recent = ratio(counts[0], area);
                let short = ratio(counts[0], short_area);
                r.mean += total;
                r.short += short;
                r.high = r.high.max(short);
                if r.peak < total {
                    r.peak = total;
                    r.tick = t;
                }
                if t == q.tick {
                    r.focus = total;
                }
                if selected {
                    series.push(json!({"tick":t,"recent":recent,"short":short,"tail":total-recent,"total":total}));
                    if t == q.tick {
                        let mut origins = vec![];
                        for (i, bins) in origin.iter().enumerate() {
                            for (age, count) in bins.iter().enumerate().filter(|(_, x)| **x > 0) {
                                origins.push(
                                    json!({"member":names[i],"tick":t-age as u32,"pixels":count}),
                                );
                            }
                        }
                        origins.sort_by_key(|v| std::cmp::Reverse(v["pixels"].as_u64()));
                        let points = visible
                            .iter()
                            .step_by(visible.len().div_ceil(1024).max(1))
                            .map(|b| {
                                json!({"at":b.at,"tick":b.t,"member":names[b.owner],
                                "overlap":b.px.iter().any(|&k|mask[k][1-b.owner]>0)})
                            })
                            .collect::<Vec<_>>();
                        focus = json!({"tick":t,"view":view,"member":q.member,"other":q.other,"recent":recent,
                           "mine_old":ratio(counts[1],area),"other_old":ratio(counts[2],area),"both_old":ratio(counts[3],area),
                           "area":area,"counts":counts,"short":short,"total":total,"origins":origins,"points":points});
                    }
                }
                for k in touched.drain(..) {
                    mask[k] = [0, 0];
                }
            }
            r.mean /= (last - q.start + 1) as f64;
            r.short /= (last - q.start + 1) as f64;
            cost += (if q.view == *view { 0.58 } else { 0.14 })
                * (0.32 * r.peak + 0.28 * r.mean + 0.18 * r.focus + 0.12 * r.high + 0.1 * r.short);
            reports.push(json!({"view":view,"mean":r.mean,"peak":r.peak,"peak_tick":r.tick,"short_mean":r.short,"short_peak":r.high,"margin_px":r.margin}));
            views.push(r);
        }
        let report = json!({"views":reports,"focus":focus,"series":series,"score":cost,"speed":speed,"acceleration":acceleration,
            "estimated":true,"radius":R,"history":12,"last":last});
        Ok(Self {
            report,
            cost,
            views,
            speed,
            acceleration,
        })
    }
}
