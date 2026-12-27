use anyhow::Result;
use mcfx::effect::{
    Effect,
    contact::independent::{EventGroup, GroupMotion, Score, Tier, cluster},
};
use serde_json::{Value, json};
fn water() -> Value {
    serde_json::from_slice(include_bytes!("../examples/hua64.mcfx.json")).unwrap()
}
fn read(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn score(doc: &mut Value) -> &mut Value {
    &mut doc["contacts"]["simulation"]["emitters"][0]["events"][2]["score"]
}
fn twins(a: &Effect) -> Vec<String> {
    let r = a.simulation_report().unwrap();
    let i = r
        .instances
        .iter()
        .position(|v| v.binding == 2 && v.start == 199)
        .unwrap();
    cluster(r, i, 0.01, 0)
}

#[test]
fn group_order_gaps_and_wildcard_masks_are_checked() -> Result<()> {
    let mut v = water();
    let a = read(&v)?;
    let keys = twins(&a);
    assert_eq!(keys.len(), 2);
    let mut s = Score::default();
    s.groups.push(EventGroup::default());
    s.assign(&keys, Some(0));
    s.groups.push(EventGroup::default());
    s.assign(&keys[..1], Some(1));
    assert_eq!(s.group(&keys[0]), Some(1));
    assert_eq!(s.group(&keys[1]), Some(0));
    s.assign(&keys, None);
    assert!(s.groups.is_empty());
    s.edit_mut(&keys[0]).locked = true;
    assert_eq!(s.missing(&keys[1..]), keys[..1]);
    for bad in [
        json!({"groups":[{"members":keys},{"members":keys}]}),
        json!({"groups":[{"members":keys,"unfold":999}]}),
        json!({"edits":[{"key":"hit","hidden":[8]}]}),
        json!({"edits":[{"key":"x","hidden":[1,1]}]}),
        json!({"edits":[{"key":"x","transform":{"scale":0}}]}),
        json!({"cap":16385}),
        json!({"avoid":-1}),
        json!({"unknown":1}),
    ] {
        *score(&mut v) = bad;
        assert!(read(&v).is_err())
    }
    Ok(())
}

#[test]
fn offsets_do_not_change_contact_or_retarget_by_queue_index() -> Result<()> {
    let mut v = water();
    let a = read(&v)?;
    let keys = twins(&a);
    *score(&mut v) = json!({"edits":[{"key":keys[0],"transform":{"delay":7,"offset":[0.8,0.0,0.0],"angle":43,"scale":0.91,"tint":[1,0,1]}}]});
    let b = read(&v)?;
    let (ar, br) = (
        a.simulation_report().unwrap(),
        b.simulation_report().unwrap(),
    );
    assert_eq!(
        serde_json::to_value(&ar.tracks)?,
        serde_json::to_value(&br.tracks)?
    );
    let mut seen = 0;
    for (i, inst) in br.instances.iter().enumerate() {
        if inst.binding != 2 {
            continue;
        }
        let j = ar
            .instances
            .iter()
            .position(|q| q.key == inst.key && q.binding == 2)
            .unwrap();
        if inst.key == keys[0] {
            seen += 1;
            assert_eq!(inst.signed_delay(), 7);
            assert_eq!(inst.start, 206);
            assert!(b.event_points(i, 199).is_empty());
            assert!(b.event_samples(i, 206).iter().all(|p| p.1[1] == 0.));
            let p = b.event_pose(inst.track, inst.event, 2, 206).unwrap();
            assert_eq!((p.scale, p.angle), (0.91, 43.));
            assert!((p.center[0] - p.origin[0] - 0.8).abs() < 1e-6);
        } else {
            assert_eq!(inst.start, ar.instances[j].start);
            // Capacity may change, but the pose of the original key never does.
            assert_eq!(
                b.event_pose(inst.track, inst.event, 2, inst.start),
                a.event_pose(inst.track, inst.event, 2, inst.start)
            );
        }
    }
    assert_eq!(seen, 1);
    v["contacts"]["simulation"]["emitters"][0]["seed"] = json!(24);
    let c = read(&v)?;
    let cr = c.simulation_report().unwrap();
    assert_eq!(cr.orphans, 1);
    assert!(cr.instances.iter().all(|i| i.signed_delay() == 0));
    Ok(())
}

#[test]
fn mirror_motion_stays_anchored_and_group_sharing_preserves_water_ring() -> Result<()> {
    let mut v = water();
    let a = read(&v)?;
    let keys = twins(&a);
    *score(&mut v) = json!({"groups":[{"members":keys,"motion":"mirror","spread":1.25,"unfold":10,"shared":[0]}]});
    let b = read(&v)?;
    let r = b.simulation_report().unwrap();
    let mut seen = 0;
    for (id, inst) in r
        .instances
        .iter()
        .enumerate()
        .filter(|(_, i)| i.group.is_some())
    {
        let sign = if inst.key == keys[0] { -1. } else { 1. };
        let first = b.event_pose(inst.track, inst.event, 2, 199).unwrap();
        assert_eq!(first.origin, first.center);
        let pose = b.event_pose(inst.track, inst.event, 2, 209).unwrap();
        assert!((pose.center[0] - first.center[0] - sign * 1.25).abs() < 1e-6);
        let ring = b.clip_pose(inst.track, inst.event, 2, 0, 204).unwrap();
        if sign < 0. {
            assert_eq!(b.clip_samples(id, 0, 204).len(), 8);
            assert!((ring.center[0] - first.center[0]).abs() < 1e-6);
        } else {
            assert_eq!(inst.shared, 16);
            assert!(b.clip_samples(id, 0, 204).is_empty());
            assert!(inst.layers[0].missed.is_empty());
        }
        seen += 1;
    }
    assert_eq!(seen, 2);
    Ok(())
}

#[test]
fn combined_budget_spreads_hits_and_tracks_redundant_dots() -> Result<()> {
    let mut v = water();
    let a = read(&v)?;
    let keys = twins(&a);
    for cap in [0, 1, 8, 24] {
        *score(&mut v) = json!({"smart":true,"cap":cap,"edits":[{"key":keys[1],"locked":true}]});
        let b = read(&v)?;
        let r = b.simulation_report().unwrap();
        let mut n = 0;
        let mut saved = 0;
        for (i, inst) in r
            .instances
            .iter()
            .enumerate()
            .filter(|(_, i)| i.group.is_none() && i.binding == 2 && i.start == 199)
        {
            let count = b.event_points(i, 199).len();
            if cap == 1 {
                assert_eq!(count, usize::from(inst.key == keys[1]));
            } else {
                assert!(count > 0);
            }
            n += count;
            saved += inst.saved;
            let actual = (inst.start..=inst.end)
                .map(|t| b.event_points(i, t).len())
                .sum::<usize>();
            assert_eq!(actual, inst.emitted);
            assert_eq!(inst.layers.iter().map(|l| l.emitted).sum::<usize>(), actual);
            if cap == 1 && count == 0 {
                assert!(inst.layers.iter().any(|l| !l.missed.is_empty()));
            }
        }
        if cap == 0 {
            assert!(saved > 50);
            assert!(n < 36);
        } else {
            assert!((1..=cap).contains(&n));
        }
        for t in 0..240 {
            assert!(b.frame(t)?.len() <= 90)
        }
    }
    Ok(())
}

#[test]
fn six_motions_are_deterministic_and_never_begin_before_impact() -> Result<()> {
    let mut v = water();
    let a = read(&v)?;
    let keys = twins(&a);
    for motion in [
        GroupMotion::Together,
        GroupMotion::Sequence,
        GroupMotion::Wave,
        GroupMotion::Relay,
        GroupMotion::Mirror,
        GroupMotion::Orbit,
    ] {
        *score(&mut v) = json!({"groups":[{"motion":motion,"members":keys,"stagger":5}],"edits":[{"key":keys[0],"transform":{"delay":-30}}]});
        let b = read(&v)?;
        let r = b.simulation_report().unwrap();
        assert_eq!(r.instances.iter().filter(|v| v.group.is_some()).count(), 2);
        for inst in r.instances.iter().filter(|i| i.group.is_some()) {
            let delay = inst.key == keys[1]
                && matches!(
                    motion,
                    GroupMotion::Sequence | GroupMotion::Wave | GroupMotion::Relay
                );
            assert_eq!(inst.start, if delay { 204 } else { 199 });
        }
        let c = read(&v)?;
        for t in [199, 204, 211, 219] {
            assert_eq!(
                serde_json::to_vec(&b.frame(t)?)?,
                serde_json::to_vec(&c.frame(t)?)?
            );
        }
    }
    *score(&mut v) = json!({"edits":[{"key":keys[0],"muted":true}]});
    let b = read(&v)?;
    let inst = b
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .find(|q| q.key == keys[0] && q.binding == 2)
        .unwrap();
    assert_eq!((inst.emitted, inst.tier), (0, Tier::Empty));
    Ok(())
}

#[test]
fn multiple_rules_share_one_ceiling_and_locks_do_not_bypass_it() -> Result<()> {
    let mut v = water();
    let keys = twins(&read(&v)?);
    *score(&mut v) = json!({"smart":true,"cap":12,"avoid":0.});
    let rules = v["contacts"]["simulation"]["emitters"][0]["events"]
        .as_array_mut()
        .unwrap();
    let mut copy = rules[2].clone();
    copy["score"] =
        json!({"smart":true,"cap":5,"avoid":0.,"edits":[{"key":keys[0],"locked":true}]});
    rules.push(copy);
    let a = read(&v)?;
    let report = a.simulation_report().unwrap();
    let mut total = [0usize; 240];
    let mut counts = vec![];
    for (i, v) in report
        .instances
        .iter()
        .enumerate()
        .filter(|(_, v)| v.binding >= 2)
    {
        for (t, slot) in total.iter_mut().enumerate() {
            *slot += a.event_points(i, t as u32).len();
        }
        if v.start == 199 {
            counts.push((v.binding, a.event_points(i, 199).len()))
        }
    }
    assert_eq!(total[199], 5);
    assert!(total.iter().all(|&n| n <= 5));
    assert_eq!(counts.len(), 4);
    assert!(counts.iter().all(|&(_, n)| n >= 1));
    // An inactive competitor must not impose its own limit.
    v["contacts"]["simulation"]["emitters"][0]["events"][3]["enabled"] = json!(false);
    let b = read(&v)?;
    let n = b
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .enumerate()
        .filter(|(_, v)| v.binding == 2)
        .map(|(i, _)| b.event_points(i, 199).len())
        .sum::<usize>();
    assert_eq!(n, 12);
    Ok(())
}

#[test]
fn scored_plain_marks_remain_on_the_moving_frame() -> Result<()> {
    let mut v = water();
    let base = read(&v)?;
    let r = base.simulation_report().unwrap();
    let fixed = r
        .instances
        .iter()
        .find(|x| x.binding == 1 && x.emitted > 0)
        .unwrap();
    v["contacts"]["simulation"]["emitters"][0]["events"][1]["score"] = json!({
        "edits":[{"key":fixed.key,"transform":{"offset":[0.5,0.0,0.0],"tint":[1,0,1]}}]
    });
    let b = read(&v)?;
    let (id, inst) = b
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .enumerate()
        .find(|(_, x)| x.binding == 1 && x.key == fixed.key)
        .unwrap();
    assert!(inst.layers.is_empty());
    let mut compared = 0;
    for t in inst.start..=inst.end {
        let (p, q) = (
            base.event_pose(inst.track, inst.event, 1, t).unwrap(),
            b.event_pose(inst.track, inst.event, 1, t).unwrap(),
        );
        assert_eq!(p.origin, q.origin);
        let d = (0..3)
            .map(|i| (p.center[i] - q.center[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!((d - 0.5).abs() < 1e-6);
        for (_, color, _) in b.event_samples(id, t) {
            assert_eq!(color[1], 0.);
            compared += 1;
        }
    }
    assert!(compared > 0);
    Ok(())
}

#[test]
fn muting_a_group_leader_moves_its_shared_layer_to_the_next_member() -> Result<()> {
    let mut v = water();
    let keys = twins(&read(&v)?);
    *score(&mut v) = json!({"groups":[{"members":keys,"motion":"mirror","shared":[0]}],
        "edits":[{"key":keys[0],"muted":true}]});
    let a = read(&v)?;
    let r = a.simulation_report().unwrap();
    let (i, other) = r
        .instances
        .iter()
        .enumerate()
        .find(|(_, v)| v.key == keys[1] && v.binding == 2)
        .unwrap();
    assert_eq!(a.clip_samples(i, 0, 199).len(), 8);
    assert_eq!(other.group, Some(0));
    assert_eq!(r.orphans, 0);
    Ok(())
}
