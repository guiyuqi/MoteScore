//! Coordinates live on the material. A mark is scoped to one patch, including
//! its linked copies, even when a stroke spans several route sections.
use super::super::ink::{self, Uv};
use super::*;
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Region,
    Thin,
    Recover,
    Gradient,
    Direction,
    Speed,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mark {
    patch: String,
    mode: Mode,
    path: Vec<Uv>,
    radius: f64,
    strength: f64,
}
pub(super) struct Field {
    pub region: f64,
    pub density: f64,
    pub speed: f64,
    pub vector: Uv,
}
pub(super) fn validate(marks: &[Mark]) -> Result<()> {
    ensure!(
        marks.len() <= 128
            && marks.iter().map(|m| m.path.len()).sum::<usize>() <= 4096
            && marks.iter().all(|m| super::super::valid_id(&m.patch)
                && !m.path.is_empty()
                && ink::valid_path(&m.path)
                && (0.001..=2.).contains(&m.radius)
                && (0.0..=if m.mode == Mode::Speed { 3. } else { 1. }).contains(&m.strength)),
        "发射笔迹超出范围或过长"
    );
    Ok(())
}
pub(super) fn anchors<'a>(marks: &'a [Mark], patch: &'a str) -> impl Iterator<Item = Uv> + 'a {
    marks
        .iter()
        .filter(move |m| m.patch == patch && m.mode == Mode::Region && m.radius < 0.025)
        .flat_map(|m| m.path.iter().copied())
}
pub(super) fn width(marks: &[Mark]) -> f64 {
    marks.iter().map(|m| m.radius).fold(1., f64::min)
}
pub(super) fn sample(marks: &[Mark], patch: &str, uv: Uv, density: f64) -> Field {
    let mut f = Field {
        region: if marks.iter().any(|m| m.mode == Mode::Region) {
            0.
        } else {
            1.
        },
        density,
        speed: 1.,
        vector: [0.; 2],
    };
    for m in marks.iter().filter(|m| m.patch == patch) {
        let (d, along) = ink::nearest(uv, &m.path);
        if d >= m.radius {
            continue;
        }
        let a = ((1. - d / m.radius) * 3.).min(1.);
        let k = a * m.strength;
        match m.mode {
            Mode::Region => f.region = f.region.max(k),
            Mode::Thin => f.density *= 1. - k,
            Mode::Recover => f.density += (1. - f.density) * k,
            Mode::Gradient => f.density *= 1. - (1. - along) * k,
            Mode::Speed => f.speed += (m.strength - f.speed) * a,
            Mode::Direction => {
                let Some(pair) = m
                    .path
                    .windows(2)
                    .min_by(|a, b| ink::nearest(uv, a).0.total_cmp(&ink::nearest(uv, b).0))
                else {
                    continue;
                };
                let u = pair[1][0] - pair[0][0];
                let v = pair[1][1] - pair[0][1];
                let n = libm::hypot(u, v);
                if n > 1e-8 {
                    for (x, c) in f.vector.iter_mut().zip([u, v]) {
                        *x += (c / n - *x) * k;
                    }
                }
            }
        }
    }
    f
}
