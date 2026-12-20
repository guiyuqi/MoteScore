//! Five reproducible rehearsals. The asset graph and hit track are identical
//! for every take of the same choreography.
use super::*;
use crate::{
    effect::trajectory::{Form, Settings},
    flight::Target,
    style::Look,
};
use fidelity::{Contour, Mode, Quality};
pub const NAMES: [&str; 5] = ["轻斩", "曲刃", "断空", "剑雨", "八方交锋"];
pub const VERSIONS: [&str; 3] = ["原始", "静态优化", "动态调度"];
pub const STEMS: [&str; 5] = ["vlight", "vcurve", "vbreak", "vrain", "veight"];
pub const PATTERNS: [&str; 4] = ["vthin", "vbend", "vrush", "vfall"];

pub fn pattern(i: usize) -> Value {
    let mut doc = shade::pattern(0);
    doc["id"] = json!(PATTERNS[i]);
    doc["label"] = json!(format!("藏锋 · {}", NAMES[i]));
    let mut s = Settings {
        spacing: 0.095,
        edge_density: 0.82,
        colors: [[0.32, 0.85, 1.], [1.; 3], [1., 0.79, 0.42]],
        ..Settings::default()
    };
    match i {
        0 => {
            s.angle = 72.;
            s.start = -36.;
            s.width = [0.02, 0.13, 0.02];
            s.rows = 1;
            s.spacing = 0.107;
            s.rise = 0.48;
            s.sizes = [0.55, 1.25, 0.65];
            doc["emitters"][1]["output"]["count"] = json!({"const":5});
        }
        1 => {
            s.form = Form::Spline;
            s.sweep = 8;
            s.spacing = 0.082;
            s.tail = 2;
            s.points = vec![
                [-1.8, -0.74, 1.5],
                [-1., -0.43, 2.1],
                [0., 0., 2.7],
                [0.51, 0.79, 2.65],
                [0.15, 1.35, 2.33],
                [-0.59, 1.26, 2.02],
                [-0.8, 0.68, 1.9],
                [0.62, 0.24, 1.68],
                [1.8, 0.5, 1.37],
            ];
            s.width = [0.02, 0.22, 0.04];
            s.sizes = [0.6, 1.18, 0.6];
        }
        2 => {
            s.sweep = 3;
            s.tail = 5;
            s.start = -52.;
            s.angle = 104.;
            s.tilt = 24.;
            s.rise = 0.3;
            s.spacing = 0.084;
            s.cap = 140;
            s.width = [0.05, 0.39, 0.025];
            s.reverse = true;
        }
        _ => {
            s.form = Form::Ribbon;
            s.sweep = 6;
            s.tail = 3;
            s.spacing = 0.088;
            s.width = [0.02, 0.24, 0.03];
            s.points = vec![
                [-1.4, 3.7, 1.],
                [-0.7, 1.73, 2.],
                [-0.2, 0.32, 2.6],
                [0., 0., 2.78],
                [0.64, -0.9, 2.91],
            ];
            s.colors = [[0.39, 0.6, 1.], [0.9, 0.96, 1.], [1., 0.94, 0.53]];
        }
    }
    doc["emitters"][0] = shade::layer(&s, s.sweep);
    doc
}
pub fn proof() -> Skill {
    let mut d = Skill::shade(4);
    d.id = "vproof".into();
    d.label = "掠影 · 同源降本".into();
    d.budget = 56;
    d.quality = Some(Quality {
        adaptive: true,
        requests: 88,
        ..Quality::default()
    });
    d
}
impl Skill {
    pub fn veil(i: usize, v: usize) -> Self {
        let mut d = Self::temper(0);
        d.id = format!("{}{}", STEMS[i], ["r", "s", "d"][v]);
        d.label = format!("藏锋 · {} · {}", NAMES[i], VERSIONS[v]);
        let n = match i {
            3 => 4,
            4 => 8,
            _ => 1,
        };
        let tr = &mut d.training;
        tr.instances = n;
        tr.rounds = if n > 1 { 6 } else { 1 };
        tr.spacing = if n == 8 { 3.35 } else { 4. };
        tr.targets.clear();
        d.assets.clear();
        let hit = d.tracks.pop().unwrap();
        d.tracks.clear();
        for j in 0..n {
            let x = (j as f64 - (n - 1) as f64 * 0.5) * tr.spacing;
            let from = [x, 0., 2.75];
            tr.targets.push(Target {
                from,
                to: from,
                travel: 1,
            });
            let k = if i == 4 {
                [3, 1, 0, 2, 2, 0, 1, 3][j as usize]
            } else {
                i
            };
            let key = PATTERNS[k];
            d.assets
                .entry(key.into())
                .or_insert_with(|| Binding::copy(Kind::Pattern, key, Payload::single(pattern(k))));
            let id = if j == 0 {
                "cut".into()
            } else {
                format!("blade{j}")
            };
            let mut track = Track::new(
                &id,
                &format!("{} {}", NAMES[k], j + 1),
                12,
                Action::Visual {
                    asset: key.into(),
                    scale: 1.,
                    offset: [0.; 3],
                },
            );
            track
                .looks
                .push(Look::Copy(Box::new(shade::theme(if n == 1 {
                    [0, 2, 1][k]
                } else {
                    [0, 2, 1, 3][j as usize % 4]
                }))));
            if n > 1 {
                track.paint_slot = Some(j + 1);
            }
            track.contour = Some(Contour {
                points: if k == 2 { 5 } else { 3 },
                priority: if k == 2 { 2 } else { 1 },
            });
            d.tracks.push(track);
        }
        d.tracks.push(hit);
        if v > 0 {
            d.budget = if v == 1 {
                960
            } else {
                [10, 24, 38, 72, 172][i]
            };
            d.quality = Some(Quality {
                mode: if v == 1 { Mode::Static } else { Mode::Dynamic },
                level: if v == 1 { 3 } else { 4 },
                adaptive: true,
                requests: if v == 1 {
                    4096
                } else {
                    [16, 34, 48, 94, 204][i]
                },
            });
        }
        d
    }
}
