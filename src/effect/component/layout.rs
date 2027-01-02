use super::*;
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Layout {
    Line {
        count: usize,
        step: Vec3,
    },
    Ring {
        count: usize,
        radius: f64,
        #[serde(default)]
        face: bool,
    },
    Path {
        count: usize,
        points: Vec<Vec3>,
    },
    Scatter {
        count: usize,
        extent: Vec3,
        seed: u32,
    },
}
pub(super) fn sample(path: &[Vec3], count: usize) -> Result<Vec<Vec3>> {
    ensure!(
        (2..=256).contains(&path.len())
            && path[0] == [0.; 3]
            && path.iter().copied().all(valid_vec),
        "路径需要 2–256 个相对点，首点为零"
    );
    let mut lengths = vec![0.];
    for p in path.windows(2) {
        let r = libm::sqrt((0..3).map(|k| (p[1][k] - p[0][k]).powi(2)).sum());
        ensure!(r > 1e-8, "相邻路径点重合");
        lengths.push(lengths.last().unwrap() + r);
    }
    Ok((1..count)
        .map(|i| {
            let t = lengths.last().unwrap() * (i as f64 / (count - 1) as f64);
            let n = lengths.partition_point(|&x| x < t).clamp(1, path.len() - 1);
            let u = (t - lengths[n - 1]) / (lengths[n] - lengths[n - 1]);
            std::array::from_fn(|k| path[n - 1][k] + u * (path[n][k] - path[n - 1][k]))
        })
        .collect())
}
/// The original is the first sample, at the origin of the relative layout.
/// Re-layout preserves stable ids, overrides, and pinned positions.
pub fn arrange(d: &mut Value, id: &str, plan: &Value) -> Result<()> {
    let row = index(d, id)?;
    let source_pivot = definitions(d)?[row].pivot;
    let layout: Layout = serde_json::from_value(plan.clone())?;
    let count = match layout {
        Layout::Line { count, .. }
        | Layout::Ring { count, .. }
        | Layout::Path { count, .. }
        | Layout::Scatter { count, .. } => count,
    };
    ensure!((1..=32).contains(&count), "阵列应为 1–32 份（含源）");
    let mut face = false;
    let points = match layout {
        Layout::Line { step, .. } => (1..count).map(|i| step.map(|x| x * i as f64)).collect(),
        Layout::Path { points, .. } => sample(&points, count)?,
        Layout::Ring {
            radius,
            face: orient,
            ..
        } => {
            ensure!(radius > 0. && radius <= 10000., "半径越界");
            face = orient;
            (1..count)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / count as f64;
                    [libm::sin(a) * radius, 0., (libm::cos(a) - 1.) * radius]
                })
                .collect()
        }
        Layout::Scatter {
            extent, mut seed, ..
        } => {
            ensure!(
                valid_vec(extent) && extent.iter().all(|v| *v >= 0.),
                "范围无效"
            );
            (1..count)
                .map(|_| {
                    extent.map(|r| {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        r * (seed as f64 / u32::MAX as f64 * 2. - 1.)
                    })
                })
                .collect()
        }
    };
    let mut a = rows(&d["components"][row], "instances").to_vec();
    ensure!(
        a.iter()
            .skip(count - 1)
            .all(|v| v["locked"] != true && v["adopt"].is_null()),
        "阵列不能移除锁定或关联的实例"
    );
    a.truncate(count - 1);
    for (k, p) in points.into_iter().enumerate() {
        ensure!(valid_vec(p), "阵列坐标越界");
        if k == a.len() {
            let name = (1..)
                .map(|n| format!("{id}_{n}"))
                .find(|x| !a.iter().any(|b| b["id"] == *x))
                .unwrap();
            a.push(json!({"id":name}));
        }
        if a[k]["locked"] == true {
            continue;
        }
        ensure!(a[k].is_object(), "无效的实例");
        let delta = if let Some(pivot) = a[k].get("pivot") {
            let pivot: Vec3 = serde_json::from_value(pivot.clone())?;
            std::array::from_fn(|axis| p[axis] + (source_pivot[axis] - pivot[axis]))
        } else {
            p
        };
        ensure!(valid_vec(delta), "阵列支点偏移越界");
        a[k]["offset"] = json!(delta);
        if face {
            a[k]["yaw"] = json!(360. * (k + 1) as f64 / count as f64)
        }
    }
    d["components"][row]["instances"] = json!(a);
    Ok(())
}
