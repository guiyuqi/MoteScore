//! Procedural strokes and wireframes. Vertex sites are shared by adjacent edges.
use super::{
    Curve, Fixed, Vec3,
    geometry::{check_pos, distance, lerp},
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::f64::consts::TAU;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Polygon {
    pub radius: Curve,
    pub count: Fixed<u32>,
    pub sides: Fixed<u32>,
    pub step: Fixed<u32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Prism {
    pub radius: Curve,
    pub count: Fixed<u32>,
    pub sides: Fixed<u32>,
    pub height_ratio: Fixed<f64>,
    pub top_ratio: Fixed<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stroke {
    pub count: Fixed<u32>,
    pub vertices: Fixed<Vec<Vec3>>,
    pub closed: Fixed<bool>,
}

fn corner(i: usize, n: usize, h: f64, r: f64) -> Vec3 {
    let (s, c) = libm::sincos(TAU * i as f64 / n as f64);
    [r * c, h, r * s]
}

// Reserve all joints first. Allocate the exact remaining budget by edge length
// with largest remainders, without connecting disjoint cycles of a star polygon.
pub(super) struct Wire {
    pub points: Vec<Vec3>,
    pub order: Vec<usize>,
}
fn wire(mut vertices: Vec<Vec3>, edges: &[(usize, usize)], count: u32) -> Result<Wire> {
    ensure!(
        (vertices.len()..=16384).contains(&(count as usize)),
        "图形至少需要 {} 个点，最多 16384 个",
        vertices.len()
    );
    let extra = count as usize - vertices.len();
    let mut lengths = Vec::with_capacity(edges.len());
    let mut longest = 0_f64;
    for &(i, j) in edges {
        let len = distance(vertices[i], vertices[j]);
        ensure!(len > 0., "相邻顶点不能重合");
        lengths.push(len);
        longest = longest.max(len);
    }
    // The last bits of equal geometric lengths can differ after trig.
    // Quantize relative weights, then use exact integer remainders and
    // stable edge order. 16384 * 10^12 fits comfortably in u64.
    let weights: Vec<u64> = lengths
        .into_iter()
        .map(|len| (len / longest * 1e12).round() as u64)
        .collect();
    let total: u64 = weights.iter().sum();
    let mut counts = vec![];
    let mut fractions = vec![];
    for (i, weight) in weights.into_iter().enumerate() {
        let numerator = extra as u64 * weight;
        counts.push((numerator / total) as usize);
        fractions.push((i, numerator % total));
    }
    fractions.sort_by_key(|&(_, remainder)| std::cmp::Reverse(remainder));
    for &(i, _) in fractions.iter().take(extra - counts.iter().sum::<usize>()) {
        counts[i] += 1;
    }
    let joints = vertices.len();
    let mut interiors = Vec::with_capacity(edges.len());
    for (&(a, b), n) in edges.iter().zip(counts) {
        interiors.push(vertices.len()..vertices.len() + n);
        for i in 1..=n {
            vertices.push(lerp(vertices[a], vertices[b], i as f64 / (n + 1) as f64));
        }
    }
    // Keep static site IDs intact. For drawing, walk connected edges first.
    // A star may contain multiple cycles. Restart at each unused edge without bridging.
    let mut outgoing = vec![Vec::new(); joints];
    for (i, &(a, _)) in edges.iter().enumerate().rev() {
        outgoing[a].push(i);
    }
    let mut order = Vec::with_capacity(vertices.len());
    let mut seen = vec![false; joints];
    for &(start, _) in edges {
        let mut a = start;
        while let Some(i) = outgoing[a].pop() {
            let (_, b) = edges[i];
            if !seen[a] {
                order.push(a);
                seen[a] = true;
            }
            order.extend(interiors[i].clone());
            if !seen[b] {
                order.push(b);
                seen[b] = true;
            }
            a = b;
        }
    }
    debug_assert_eq!(order.len(), vertices.len());
    Ok(Wire {
        points: vertices,
        order,
    })
}

pub(super) fn stroke(s: Stroke) -> Result<Wire> {
    let points = s.vertices.r#const;
    let n = points.len();
    let closed = s.closed.r#const;
    ensure!(
        (if closed { 3 } else { 2 }..=4096).contains(&n),
        "折线至少 2 个顶点，闭合需 3 个，上限 4096 个"
    );
    for &p in &points {
        check_pos(p)?;
    }
    let edges: Vec<_> = (0..if closed { n } else { n - 1 })
        .map(|i| (i, (i + 1) % n))
        .collect();
    wire(points, &edges, s.count.r#const)
}

pub(super) fn polygon(s: &Polygon) -> Result<Wire> {
    let n = s.sides.r#const as usize;
    let step = s.step.r#const as usize;
    ensure!(
        (3..=128).contains(&n) && step >= 1 && step * 2 < n,
        "边数需为 3–128，跨步需大于 0 且小于边数的一半"
    );
    let vertices = (0..n).map(|i| corner(i, n, 0., 1.)).collect();
    let edges: Vec<_> = (0..n).map(|i| (i, (i + step) % n)).collect();
    wire(vertices, &edges, s.count.r#const)
}

pub(super) fn solid(kind: &str, count: u32) -> Result<Wire> {
    if kind == "box" {
        let vertices = (0..8)
            .map(|i| std::array::from_fn(|j| if i & (1 << j) == 0 { -1. } else { 1. }))
            .collect();
        let mut edges = vec![];
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    edges.push((i, i | bit));
                }
            }
        }
        wire(vertices, &edges, count)
    } else {
        let vertices = vec![
            [1., 0., 0.],
            [-1., 0., 0.],
            [0., 1., 0.],
            [0., -1., 0.],
            [0., 0., 1.],
            [0., 0., -1.],
        ];
        let mut edges = vec![];
        for i in 0..6 {
            for j in i + 1..6 {
                if i / 2 != j / 2 {
                    edges.push((i, j));
                }
            }
        }
        wire(vertices, &edges, count)
    }
}

pub(super) fn prism(s: &Prism) -> Result<Wire> {
    let n = s.sides.r#const as usize;
    let h = s.height_ratio.r#const / 2.;
    let top = s.top_ratio.r#const;
    ensure!(
        (3..=128).contains(&n) && h > 0. && h <= 500. && (0.0..=1000.).contains(&top),
        "棱柱边数 3–128，高度比需为正，顶面半径比不能为负"
    );
    let mut vertices: Vec<_> = (0..n).map(|i| corner(i, n, -h, 1.)).collect();
    if top == 0. {
        vertices.push([0., h, 0.]);
    } else {
        vertices.extend((0..n).map(|i| corner(i, n, h, top)));
    }
    let mut edges = vec![];
    for i in 0..n {
        let j = (i + 1) % n;
        edges.push((i, j));
        edges.push((i, if top == 0. { n } else { n + i }));
        if top > 0. {
            edges.push((n + i, n + j));
        }
    }
    wire(vertices, &edges, s.count.r#const)
}

pub(super) fn random(seed: u64) -> impl FnMut() -> f64 {
    // SplitMix64 with a fixed per-document, per-layer stream. No frame-dependent jitter.
    let mut state = seed;
    move || {
        state = state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / ((1u64 << 53) as f64)
    }
}
pub(super) fn cloud(n: u32, seed: u64) -> Vec<Vec3> {
    let mut next = random(seed);
    (0..n)
        .map(|_| {
            let y = 2. * next() - 1.;
            let r = libm::cbrt(next());
            let (s, c) = libm::sincos(next() * TAU);
            let horizontal = r * (1. - y * y).sqrt();
            [horizontal * c, y * r, horizontal * s]
        })
        .collect()
}
