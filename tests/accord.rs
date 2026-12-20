use anyhow::Result;
use mcfx::{
    accord::{Accord, Policy},
    observer::Profile,
    skill::Signal,
};
use std::{fs, path::Path};

#[test]
fn fifteen_scores_only_change_visual_spending() -> Result<()> {
    for i in 0..5 {
        let mut baseline = None;
        for policy in Policy::ALL {
            let d = Accord::demo(i, policy);
            let path = format!("examples/accord/{}.accord.json", d.id);
            assert_eq!(Accord::parse(&fs::read(path)?)?, d);
            let p = d.resolve(None)?;
            let r = p.simulate();
            let decisions = p
                .lanes
                .iter()
                .map(|l| (l.start, l.end, l.run.codes(l.plan.doc.training.rounds)))
                .collect::<Vec<_>>();
            if let Some(b) = &baseline {
                assert_eq!(&decisions, b);
            } else {
                baseline = Some(decisions);
            }
            for (f, t) in r.playback.rows.iter().zip(r.ticks) {
                assert_eq!(t.missing, 0);
                assert_eq!(t.lanes.iter().map(|v| v.requests).sum::<u32>(), f.requested);
                assert_eq!(t.lanes.iter().map(|v| v.commands).sum::<u32>(), f.commands);
                assert_eq!(f.commands as usize, f.sites.len());
                if policy != Policy::Independent {
                    assert!(f.commands <= d.commands && f.requested <= d.requests);
                    assert!(
                        t.lanes
                            .iter()
                            .all(|l| l.commands >= l.minimum && l.requests >= l.min_requests)
                    );
                } else {
                    assert_eq!(f.commands, t.demand);
                }
            }
            let z = p.compile("sample")?;
            assert_eq!(
                z.stats["particle_commands"],
                r.playback.stats["particle_commands"]
            );
            assert_eq!(p.baked, i != 2 && policy == Policy::Fair);
            assert_eq!(z.stats["strategy"], p.strategy());
        }
    }
    Ok(())
}

#[test]
fn arbitration_rotates_per_tier_without_file_order_bias() -> Result<()> {
    let mut d = Accord::demo(1, Policy::Fair);
    d.cues[1].skill = d.cues[0].skill.clone();
    let p = d.resolve(None)?;
    assert_eq!(p.order(0), [0, 1]);
    assert_eq!(p.order(1), [0, 1]);
    assert_eq!(p.order(2), [1, 0]);
    d.cues.reverse();
    let q = d.resolve(None)?;
    assert_eq!(q.order(0), [1, 0]);
    for (a, b) in p.simulate().ticks.iter().zip(q.simulate().ticks) {
        assert_eq!(a.lanes[0].commands, b.lanes[1].commands);
    }
    d.cues[0].boost = Some([0, 1]);
    assert_eq!(d.resolve(None)?.order(0), [0, 1]);
    d.commands = 1;
    assert!(d.resolve(None)?.compile("limit").is_err());
    d.commands = 999;
    d.requests = 1;
    assert!(d.resolve(None)?.compile("limit").is_err());
    Ok(())
}

#[test]
fn event_relative_followup_is_gated_and_latched() -> Result<()> {
    let mut d = Accord::demo(2, Policy::Fair);
    d.cues[1].start = 7;
    let p = d.resolve(None)?;
    let hit = p.lanes[0]
        .run
        .events
        .iter()
        .find(|e| e.signal == Signal::Hit)
        .unwrap();
    assert_eq!(p.lanes[1].start, hit.tick + 7);
    let z = p.compile("gate")?;
    assert_eq!(z.stats["members"][1]["start"], hit.tick + 7);
    d.cues[1].after.as_mut().unwrap().signal = Signal::Block;
    assert_eq!(d.resolve(None)?.lanes.len(), 2);
    d.cues[1].after.as_mut().unwrap().cue = "c2".into();
    assert!(d.resolve(None).is_err());
    Ok(())
}
#[test]
fn auto_does_not_change_draws_and_stagger_keeps_anchors() -> Result<()> {
    let mut d = Accord::demo(0, Policy::Fair);
    let p = d.resolve(None)?;
    let before = p.simulate();
    d.auto = false;
    let q = d.resolve(None)?;
    assert!(!q.baked);
    assert_eq!(
        before.timeline()["allocation"],
        q.simulate().timeline()["allocation"]
    );
    assert!(
        p.compile("test")?.stats["runtime_function_lines"]
            .as_u64()
            .unwrap()
            < q.compile("test")?.stats["runtime_function_lines"]
                .as_u64()
                .unwrap()
    );
    assert!(d.stagger(65, None).is_err());
    d.stagger(12, None)?;
    assert_eq!(d.cues[0].start, 0);
    assert!(d.cues[1].start <= 17 && d.cues[2].start <= 21);
    assert!(
        d.resolve(None)?.simulate().playback.stats["peak_demand"]
            .as_u64()
            .unwrap()
            < 75
    );
    d.cues[0].start = 2199;
    assert!(d.resolve(None).is_err());
    Ok(())
}

#[test]
fn observer_profiles_match_lane_by_lane() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_ACCORD_STUDY") else {
        return Ok(());
    };
    let mut sums = [0; 3];
    for (i, groups) in [[4, 4, 3], [5, 5, 6], [7, 7, 6], [2, 2, 3], [1, 1, 0]]
        .iter()
        .enumerate()
    {
        for (policy, n) in Policy::ALL.into_iter().zip(groups) {
            let d = Accord::demo(i, policy);
            let mut profile = Profile::open(&Path::new(&root).join(format!("p{n}/profile.zip")))?;
            let a = profile.compare_accord(&d.resolve(None)?)?;
            assert_eq!(a.differences, 0, "{}", a.summary());
            sums[0] += a.runs;
            sums[1] += a.ticks;
            sums[2] += a.decisions;
        }
    }
    assert_eq!(sums, [30, 8024, 618]);
    Ok(())
}
