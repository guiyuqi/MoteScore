use anyhow::Result;
use mcfx::{
    anchor::{Pose, Region},
    flight::Target,
    observer::{Profile, SkillAudit},
    skill::{Action, Breakpoint, Signal, Skill, StopOn, Verdict, Zone, breach::IDS},
};
use std::{fs, path::Path};

#[test]
fn five_rehearsals_have_reproducible_decisions() -> Result<()> {
    for (k, id) in IDS.iter().enumerate() {
        let skill = Skill::parse(&fs::read(format!("examples/breach/{id}.skill.json"))?)?;
        assert_eq!(skill, Skill::breach(k));
        let plan = skill.resolve(None)?;
        let run = plan.simulate()?;
        let s = &run.playback.stats;
        assert_eq!(plan.period, 44);
        assert_eq!(s["area_tests"], [4, 2, 5, 8, 288][k]);
        assert_eq!(s["area_hits"], [3, 1, 2, 4, 54][k]);
        assert_eq!(s["area_repeat"], [0, 0, 0, 3, 78][k]);
        assert_eq!(s["area_height"], [0, 0, 1, 0, 0][k]);
        let codes = run.codes(skill.training.rounds);
        assert_eq!(s["area_tests"], codes.len());
        assert_eq!(run.decisions[0].tick, 16);
        let mut silent = skill.clone();
        silent.budget = 1;
        let Action::Zone(z) = &mut silent.tracks[1].action else {
            unreachable!()
        };
        z.feedback = false;
        assert_eq!(
            silent
                .resolve(None)?
                .simulate()?
                .codes(skill.training.rounds),
            codes
        );
        assert_eq!(
            plan.compile(&format!("fx{id}"))?.stats["battle"]["decisions"],
            serde_json::json!(codes)
        );
    }
    Ok(())
}

#[test]
fn rotated_lane_and_cylinder_use_foot_position_and_inclusive_edges() {
    use Verdict::*;
    let p = Pose {
        pos: [-5., -1., -3.],
        yaw: -90.,
    };
    let e = 1. / 64.;
    let mut z = Zone {
        region: Region::Lane {
            length: 4.,
            width: 2.,
        },
        cooldown: 8,
        ..Default::default()
    };
    assert_eq!(z.test(p, [-1., 0.5, -4.], 10, None), Hit);
    assert_eq!(z.test(p, [-1., 0.5, -4. - e], 10, None), Outside);
    assert_eq!(z.test(p, [-5. - e, 0., -3.], 10, None), Outside);
    assert_eq!(z.test(p, [-1., 0.5 + e, -4.], 10, None), Height);
    assert_eq!(z.test(p, [-1., 0., -4.], 17, Some(10)), Repeat);
    assert_eq!(z.test(p, [-1., 0., -4.], 18, Some(10)), Hit);
    z.region = Region::Circle { radius: 5. };
    assert_eq!(z.test(p, [-8., -2.5, 1.], 10, None), Hit);
    assert_eq!(z.test(p, [-8., -2.5, 1. + e], 10, None), Outside);
}

#[test]
fn independent_hits_and_filtered_breakpoints_across_rounds() -> Result<()> {
    let skill = Skill::breach(4);
    let run = skill.resolve(None)?.simulate()?;
    let count = |t, v| {
        run.decisions
            .iter()
            .filter(|d| d.tick == t && d.target == 0 && d.verdict == v)
            .count()
    };
    assert_eq!(count(16, Verdict::Hit), 2);
    assert_eq!(count(20, Verdict::Repeat), 2);
    let bp = Breakpoint {
        on: StopOn::Decision(Some(Verdict::Repeat)),
        slot: Some(1),
        track: Some(1),
        target: Some(0),
    };
    let find = |from, to| run.breakpoint(&skill, bp, from, to).map(|s| s.tick);
    assert_eq!(find(17, 23), Some(20));
    assert_eq!(find(24, 24), Some(24));
    assert_eq!(find(25, 107), Some(64));
    assert_eq!(find(245, 400), None);
    assert!(
        run.breakpoint(
            &skill,
            Breakpoint {
                track: Some(0),
                ..bp
            },
            0,
            263
        )
        .is_none()
    );
    Ok(())
}

#[test]
fn debug_contact_gates_cut_and_delayed_impact_center() -> Result<()> {
    let mut skill = Skill::frost(0);
    let run = skill.resolve(None)?.simulate()?;
    let hit = run.events.iter().find(|c| c.signal == Signal::Hit).unwrap();
    let contact = Breakpoint {
        on: StopOn::Contact(Signal::Hit),
        ..Default::default()
    };
    assert_eq!(run.breakpoint(&skill, contact, 0, 60).unwrap().tick, 20);
    let i = skill.index("zone");
    skill.tracks[i].action = Action::Zone(Zone {
        region: Region::Circle { radius: 1.65 },
        offset_y: -1.,
        ..Default::default()
    });
    let [x, y, z] = hit.pos;
    let from = [x, y - 1., z + 6.];
    skill.training.targets = vec![
        Target {
            from,
            to: from,
            travel: 1,
        },
        Target {
            from,
            to: [x + 3., y - 1., z + 6.],
            travel: 30,
        },
    ];
    let run = skill.resolve(None)?.simulate()?;
    let d = &run.decisions;
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].pivot.pos, [x, y - 1., z]);
    assert_eq!(
        (d[0].tick, d[0].verdict, d[1].verdict),
        (30, Verdict::Hit, Verdict::Outside)
    );
    skill.tracks[i].min_power = 121;
    let run = skill.resolve(None)?.simulate()?;
    assert!(run.decisions.is_empty());
    assert_eq!(
        run.breakpoint(
            &skill,
            Breakpoint {
                on: StopOn::Power,
                ..contact
            },
            0,
            60
        )
        .unwrap()
        .tick,
        30
    );
    skill.training.interrupt = Some(8);
    let run = skill.resolve(None)?.simulate()?;
    assert!(run.breakpoint(&skill, contact, 0, 60).is_none());
    assert_eq!(
        run.breakpoint(
            &skill,
            Breakpoint {
                on: StopOn::Cut,
                ..contact
            },
            0,
            60
        )
        .unwrap()
        .tick,
        8
    );
    Ok(())
}

#[test]
fn malformed_and_overloaded_rehearsals_fail_before_simulation() {
    let mut s = Skill::breach(0);
    s.training.targets[0].travel = 0;
    assert!(s.resolve(None).is_err());
    let mut s = Skill::breach(0);
    s.tracks[1].action = Action::Zone(Zone {
        interval: 0,
        ..Default::default()
    });
    assert!(s.resolve(None).is_err());
    s.tracks[1].action = Action::Zone(Zone {
        duration: 160,
        ..Default::default()
    });
    s.training.targets.resize(12, s.training.targets[0].clone());
    s.training.instances = 16;
    assert!(s.resolve(None).is_err());
    s.training.instances = 1;
    assert!(s.resolve(None).is_ok());
    s.training.targets.push(s.training.targets[0].clone());
    assert!(s.resolve(None).is_err());
}

#[test]
fn audit_preserves_multiplicity_and_ticks() {
    let a = 16 * 49152 + 3;
    let b = a + 4;
    let mut audit = SkillAudit::default();
    audit.compare_codes("top", &[a, b, a], &[a, a, b]);
    assert_eq!(audit.differences, 0);
    audit.compare_codes("top", &[a, a, b], &[a, b, b]);
    assert_eq!(audit.differences, 2);
    assert_eq!(audit.first.unwrap().0, Some(16));
}

#[test]
fn observer_replays_and_pack_identity() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_BREACH_STUDY") else {
        return Ok(());
    };
    for (k, case) in ["demo", "demo", "edges", "edges", "stress"]
        .iter()
        .enumerate()
    {
        let mut p = Profile::open(&Path::new(&root).join(case).join("profile.zip"))?;
        let mut skill = Skill::breach(k);
        let audit = p.compare_skill(&skill.resolve(None)?)?;
        assert_eq!(audit.differences, 0, "{}", audit.summary());
        assert_eq!(audit.runs, 4);
        assert_eq!(audit.ticks, 4 * (44 * skill.training.rounds as usize + 100));
        assert_eq!(audit.decisions, 4 * [4, 2, 5, 8, 288][k]);
        skill.training.targets[0].from[0] += 0.5;
        assert!(p.compare_skill(&skill.resolve(None)?).is_err());
    }
    Ok(())
}
