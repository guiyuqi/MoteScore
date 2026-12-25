use anyhow::Result;
use mcfx::{
    effect::{Effect, skeleton::*},
    project::ActionClip,
};
use serde_json::{Value, json};
fn src(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
fn rig() -> Skeleton {
    serde_json::from_value(src("dragon")["emitters"][0]["source"]["settings"].clone()).unwrap()
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn simple() -> Skeleton {
    let mut s = rig();
    s.views = [false; 3];
    s.actions.clear();
    s.joints.truncate(2);
    for (i, b) in s.joints.iter_mut().enumerate() {
        b.pivot = [i as f64, 0., 0.];
        b.poses.clear();
        b.gain = 1.;
    }
    s.points.truncate(2);
    s.points[0].at = [0.; 3];
    s.points[1].at = [2., 0., 0.];
    s.edges.truncate(1);
    s
}
fn near(a: [f64; 3], b: [f64; 3]) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < 1e-8, "{a:?} vs {b:?}");
    }
}
#[test]
fn pose_skin_and_curved_edge_share_the_same_bind_space() {
    let mut s = simple();
    s.joints[1].poses = vec![
        Pose {
            tick: 0,
            angle: [0.; 3],
        },
        Pose {
            tick: 10,
            angle: [0., 0., 180.],
        },
    ];
    s.edges[0].bend = [0., 1., 0.];
    near(s.frame(0).dots[2], [1., 0.5, 0.]);
    s.points[1].weight = 0.;
    near(s.frame(5).dots[1], [2., 0., 0.]);
    s.points[1].weight = 0.5;
    near(s.frame(5).dots[1], [1.5, 0.5, 0.]);
    s.points[1].weight = 1.;
    let f = s.frame(5);
    near(f.dots[1], [1., 1., 0.]);
    assert_eq!(f.dots.len(), s.style().len());
    s.joints[0].bias = [0., 0., 90.];
    near(s.frame(5).pivots[1], [0., 1., 0.]);
    near(s.frame(5).dots[1], [-1., 1., 0.]);
}
#[test]
fn actions_use_local_ticks_and_exclusive_end() {
    let mut s = simple();
    let mut a = rig().actions[0].clone();
    a.period = 4;
    a.delay = 0.;
    a.start = 6;
    a.end = Some(10);
    s.joints[1].gain = 0.;
    for mode in [
        Mode::Wave,
        Mode::Breath,
        Mode::Flap,
        Mode::Follow,
        Mode::Open,
    ] {
        a.mode = mode;
        a.amplitude = [50., 0., 90.];
        s.actions = vec![a.clone()];
        near(s.frame(5).dots[1], [2., 0., 0.]);
        assert_ne!(s.frame(7).dots[1], [2., 0., 0.]);
        near(s.frame(10).dots[1], [2., 0., 0.]);
    }
}
#[test]
fn projected_spacing_is_bounded_deterministic_and_budget_neutral() {
    let mut s = rig();
    for t in [0, 42, 90, 132, 183] {
        s.views = [false; 3];
        let raw = s.frame(t);
        s.views = [true; 3];
        let done = s.frame(t);
        assert_eq!(done.dots, s.frame(t).dots);
        assert_eq!(done.dots.len(), 97);
        assert!(done.remaining(s.gap).iter().sum::<usize>() < raw.overlaps.iter().sum());
        for (i, (p, q)) in raw.dots.iter().zip(done.dots).enumerate() {
            assert!(
                p.iter()
                    .zip(q)
                    .map(|(x, y)| (x - y).powi(2))
                    .sum::<f64>()
                    .sqrt()
                    <= 0.45 * s.gap + 1e-8
            );
            assert!(!raw.keep[i] || done.keep[i]);
        }
    }
}
#[test]
fn malformed_topology_actions_and_work_limits_fail_before_baking() {
    let mut s = rig();
    s.joints[1].parent = Some(2);
    assert!(s.validate(184).is_err());
    s = rig();
    s.joints[0].poses[1].tick = 0;
    assert!(s.validate(184).is_err());
    s = rig();
    s.edges.push(Edge {
        ends: [1, 0],
        samples: 0,
        bend: [0.; 3],
    });
    assert!(s.validate(184).is_err());
    s = rig();
    s.actions[0].end = Some(0);
    assert!(s.validate(184).is_err());
    s = rig();
    s.points[0].weight = 1.1;
    assert!(s.validate(184).is_err());
    s = rig();
    s.points[0].joint = 999;
    assert!(s.validate(184).is_err());
    let mut d = src("dragon");
    for e in d["emitters"][0]["source"]["settings"]["edges"]
        .as_array_mut()
        .unwrap()
    {
        e["samples"] = json!(64);
    }
    assert!(parse(&d).is_err());
    d = src("dragon");
    d["timeline"]["duration_ticks"] = json!(20000);
    assert!(format!("{:#}", parse(&d).err().unwrap()).contains("骨架"));
}
#[test]
fn rebinding_and_deleting_repair_indices() -> Result<()> {
    let mut s = rig();
    s.bind_nearest();
    for (i, p) in s.points.iter().take(13).enumerate() {
        assert_eq!(p.joint, i);
    }
    for _ in 0..6 {
        s.remove_joint(1);
        s.remove_point(4);
        s.validate(184)?;
    }
    Ok(())
}
#[test]
fn clips_are_portable_validated_snapshots() -> Result<()> {
    let path = std::env::temp_dir().join(format!("mcfx-actions-test-{}", std::process::id()));
    std::fs::create_dir(&path)?;
    let mut clip = ActionClip {
        format: "mcfx-action-v1".into(),
        id: "swim".into(),
        label: "游动".into(),
        actions: rig().actions,
    };
    clip.save_new(&path)?;
    assert!(clip.save_new(&path).is_err());
    assert_eq!(ActionClip::list(&path)?, ["swim"]);
    clip.actions.clear();
    assert_eq!(ActionClip::open(&path, "swim")?.actions, rig().actions);
    assert!(ActionClip::open(&path, "../swim").is_err());
    assert!(clip.validate().is_err());
    std::fs::remove_dir_all(&path)?;
    Ok(())
}
#[test]
fn rig51_preserves_river_parent_and_peak() -> Result<()> {
    let original = src("jin");
    for (name, total, peak) in [
        ("dragon", 17848, 97),
        ("inkline", 4416, 24),
        ("carp_n", 31363, 351),
        ("carp", 31379, 351),
    ] {
        let mut d = src(name);
        let e = parse(&d)?;
        assert_eq!((e.counts.total, e.counts.peak), (total, peak));
        if name.starts_with("carp") {
            let ptr = "/emitters/0/emission/events/rules/0/pattern";
            *d.pointer_mut(ptr).unwrap() = original.pointer(ptr).unwrap().clone();
            for k in ["id", "label"] {
                d[k] = original[k].clone();
            }
            assert!(d == original);
        }
    }
    Ok(())
}
