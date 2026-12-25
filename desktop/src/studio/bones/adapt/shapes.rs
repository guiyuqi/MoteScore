//! Rest shapes only. All movement is supplied through the same workbench as
//! project assets. Redistribute existing line samples for the longer train.
use super::*;
use mcfx::effect::skeleton::{
    Influence,
    animation::{Animation, Part},
};
pub(super) fn avian(fine: bool) -> Skeleton {
    let mut r = bird::body(fine);
    let old = std::mem::take(&mut r.joints);
    let meta = r.animation.take().unwrap().parts;
    let index = |i: usize| i + usize::from(i >= 7) + usize::from(i >= 13);
    let size = |j, p: V| {
        let [x, y, z] = p;
        match j {
            5..=7 | 11..=13 => [x * 1.18, y * 1.04, z * 1.22],
            1..=3 => [x * 0.96, y * 0.87, z],
            _ => p.map(|v| v * 0.84),
        }
    };
    let mut a = Animation::empty(21);
    for (i, mut j) in old.into_iter().enumerate() {
        let k = index(i);
        j.pivot = size(i, j.pivot);
        j.parent = j.parent.map(index);
        if i == 7 || i == 13 {
            let other = if i == 7 { 14 } else { 7 };
            let prev = r.joints[k - 2].pivot;
            let at = std::array::from_fn(|c| (prev[c] + j.pivot[c]) * 0.5);
            r.joints.push(forms::joint(at, Some(k - 2), 1.));
            a.parts[k - 1] = Part {
                id: format!("plume{k}"),
                name: if i == 7 {
                    "左翼中节"
                } else {
                    "右翼中节"
                }
                .into(),
                mirror: Some(other),
                ..Part::numbered(k - 1)
            };
            j.parent = Some(k - 1);
        }
        r.joints.push(j);
        a.parts[k] = meta[i].clone();
        a.parts[k].mirror = meta[i].mirror.map(index);
    }
    for (i, p) in r.points.iter_mut().enumerate() {
        p.at = size(p.joint, p.at);
        p.joint = index(p.joint);
        p.color = if matches!(i, 4 | 5 | 9) && (fine || i != 9) || p.color[1] == 0.635 {
            [1., 0.78, 0.31]
        } else if p.pin || !fine {
            [0.86, 1., 0.96]
        } else if p.color[0] < 0.5 {
            [0.17, 0.45, 1.]
        } else {
            [0.08, 0.87, 0.85]
        };
        if matches!(p.joint, 6 | 8 | 13 | 15) {
            let middle = if p.at[2] > 0. { 7 } else { 14 };
            let f = (1. - (p.at[2].abs() - 2.43).abs() / 1.45).max(0.) * 0.67;
            if f > 0.01 {
                p.assign([
                    Influence {
                        joint: p.joint,
                        weight: 1. - f,
                    },
                    Influence {
                        joint: middle,
                        weight: f,
                    },
                ]);
            }
        }
    }
    r.points[7].at = [-3.90, 0.61, 0.];
    r.points[7].color = [1., 0.83, 0.35];
    if fine {
        r.points[9].at = [0.64, 1.92, 0.];
    }
    for (side, k, i) in [
        (1., 19, if fine { 23 } else { 13 }),
        (-1., 20, if fine { 38 } else { 22 }),
    ] {
        a.parts[k] = Part {
            id: format!("train{k}"),
            name: if k == 19 { "左尾翎" } else { "右尾翎" }.into(),
            mirror: Some(39 - k),
            ..Part::numbered(k)
        };
        r.joints
            .push(forms::joint([-1.56, 0.2, 0.42 * side], Some(4), 1.));
        let p = &mut r.points[i];
        p.joint = k;
        p.weights.clear();
        p.at = [-2.93, 0.95, 1.29 * side];
        p.color = [0.20, 0.94, 0.96];
        if !fine {
            r.edges.retain(|e| !e.ends.contains(&i));
            edge(&mut r, 6, i);
            r.edges.last_mut().unwrap().samples = 0;
        }
    }
    for e in &mut r.edges {
        if e.ends[0] == 6 {
            e.bend = [-0.19, -0.54, 0.];
            if fine {
                e.samples += 2
            }
        } else if fine
            && (e.ends.contains(&8) || matches!(e.ends, [1, 2] | [2, 3] | [10, 11] | [25, 26]))
        {
            e.samples -= 1;
        }
    }
    r.animation = Some(Box::new(a));
    r
}
pub(super) fn whelp() -> Skeleton {
    let mut r = original(false);
    for j in [11, 8, 6, 4, 2] {
        r.remove_joint(j);
    }
    let a = r.edit_animation();
    a.take = Animation::empty(10).take;
    for (i, p) in a.parts.iter_mut().enumerate() {
        p.id = format!("young{i}");
        if (1..=6).contains(&i) {
            p.name = format!("幼龙脊节 {i}");
        }
    }
    let scale = |j: usize, [x, y, z]: V| {
        let f = if j == 0 || j >= 8 { 1.10 } else { 0.76 };
        [1.99 + (x - 2.62) * f, y * f, z * f]
    };
    for (i, b) in r.joints.iter_mut().enumerate() {
        b.poses.clear();
        b.pivot = scale(i, b.pivot);
    }
    for p in &mut r.points {
        p.at = scale(p.joint, p.at);
        p.color = if p.color[0] > p.color[2] {
            [1., 0.86, 0.49]
        } else if p.pin {
            [0.86, 1., 1.]
        } else {
            [0.31, 0.66, 1.]
        };
        if (1..7).contains(&p.joint) {
            let j = p.joint;
            let a = r.joints[j].pivot[0];
            let b = r.joints[j + 1].pivot[0];
            let w = ((p.at[0] - a) / (b - a)).clamp(0., 1.);
            if w > 0.01 {
                p.assign([
                    Influence {
                        joint: j,
                        weight: 1. - w,
                    },
                    Influence {
                        joint: j + 1,
                        weight: w,
                    },
                ]);
            }
        }
    }
    r
}
