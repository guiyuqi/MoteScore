use anyhow::Result;
use mcfx::flight::{
    Event, Flight, Target,
    chain::{Anchor, Asset, Content, Facing, Link, Seek},
};
use serde_json::json;
use std::{fs, path::Path};

#[test]
fn collection_is_portable_and_predicts_both_stress_runs() -> Result<()> {
    for d in (0..6).map(Flight::chain_demo).chain([
        Flight::chain_group(6, false),
        Flight::chain_group(8, true),
        Flight::chain_group(16, true),
    ]) {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("examples/chain/{}.flight.json", d.id));
        assert_eq!(Flight::parse(&fs::read(file)?)?, d);
        let a = d.compile(&format!("fx{}", d.id))?;
        let v = &a.stats["chain"];
        assert_eq!(v["spawned"], v["finished"]);
        assert_eq!(a.stats["dropped_sites"], 0);
        assert_eq!(a.stats["battle"]["chain"], true);
        if d.id == "chain" {
            assert_eq!(v["finished"], 17);
            assert_eq!(v["impacts"], 3);
            assert_eq!(a.stats["particle_commands"], 931);
        }
        if d.id == "link8" {
            assert_eq!(v["blocked"], 0);
            assert_eq!(v["finished"], 192);
        }
        if d.id == "link16" {
            assert_eq!(v["blocked"], 56);
            assert_eq!(v["peak_spawned"], 10);
            assert_eq!(v["finished"], 288);
        }
    }
    Ok(())
}
#[test]
fn delayed_scene_finishes_after_retirement_and_reserves_tail() -> Result<()> {
    let mut d = Flight::chain_demo(4);
    d.interval = 1;
    d.shots[0].links[0].delay = 48;
    d.rounds = 2;
    let r = d.simulate()?;
    let hit = r.rows.iter().position(|r| r.chain.spawned == 1).unwrap();
    assert_eq!(r.rows[hit + 1].active, 0);
    assert_eq!(r.rows[hit + 47].commands, 0);
    assert_eq!(r.rows[hit + 48].commands, 16);
    assert!(r.rows[hit + 47].chain.traces.is_empty());
    assert_eq!(r.rows[hit + 48].chain.traces[0].age, 0);
    assert_eq!(r.rows[hit + 57].chain.traces[0].outcome, Some(Event::End));
    assert_eq!(r.rows[hit + 57].chain.finished, 1);
    assert_eq!(r.stats["chain"]["finished"], 2);
    assert_eq!(r.rows.len(), 75);
    if let Content::Scene { patterns, .. } = &mut d.chain.assets.get_mut("bloom").unwrap().source {
        patterns.remove("core");
    }
    assert!(d.simulate().is_err());
    Ok(())
}
#[test]
fn ancestry_and_every_budget_are_independent() -> Result<()> {
    let mut d = Flight::chain_demo(5);
    for key in ["per_cast", "per_tick", "pending"] {
        let mut v = serde_json::to_value(&d)?;
        v["chain"][key] = json!(1);
        let f = Flight::parse(&serde_json::to_vec(&v)?)?;
        let r = f.simulate()?;
        assert_eq!(r.stats["chain"]["blocked"], 2);
        assert_eq!(r.stats["chain"]["finished"], 1);
    }
    d.shots.push(d.shots[0].clone());
    d.chain.per_cast = 1;
    d.budget = 1;
    let r = d.simulate()?;
    assert_eq!(r.stats["chain"]["finished"], 2);
    assert_eq!(r.stats["chain"]["blocked"], 4);
    assert_eq!(r.stats["events"]["end"], 2);
    assert!(r.rows.iter().all(|row| row.commands <= 1));
    let mut j = Flight::chain_demo(2);
    j.chain.depth = 1;
    let r = j.simulate()?;
    assert_eq!(r.stats["chain"]["blocked"], 2);
    assert_eq!(r.stats["chain"]["finished"], 1);
    Ok(())
}
#[test]
fn graph_rejects_bad_or_hidden_edges_and_expansion_bombs() -> Result<()> {
    let mut d = Flight::chain_demo(2);
    let mut dead = Asset::starter();
    dead.links.push(Link {
        enabled: false,
        ..Link::new(Event::End, "dead")
    });
    d.chain.assets.insert("dead".into(), dead);
    assert!(d.simulate().err().unwrap().to_string().contains("循环"));
    d.chain.assets.remove("dead");
    let original = d.shots[0].links[0].clone();
    for change in [
        Link::new(Event::Hit, "missing"),
        Link::new(Event::Trail, "jump"),
        Link {
            delay: u32::MAX,
            ..original.clone()
        },
        Link {
            facing: Facing::Normal,
            ..original.clone()
        },
    ] {
        d.shots[0].links[0] = change;
        assert!(d.simulate().is_err());
    }
    let mut d = Flight::chain_demo(2);
    d.shots[0].links = vec![
        Link {
            repeat: 8,
            ..original
        };
        12
    ];
    d.chain.assets.get_mut("jump").unwrap().links = vec![
        Link {
            repeat: 8,
            ..Link::new(Event::Hit, "echo")
        };
        12
    ];
    assert!(d.simulate().is_err());
    Ok(())
}
#[test]
fn chance_and_mute_do_not_cancel_the_parent() -> Result<()> {
    let mut d = Flight::chain_demo(5);
    let mut l = d.shots[0].links[0].clone();
    l.chance = 0;
    d.shots[0].links.push(l);
    let r = d.simulate()?;
    assert_eq!(r.stats["chain"]["skipped"], 3);
    d.shots[0].links[1].enabled = false;
    d.shots[0].links[0].chance = 50;
    let r = d.simulate()?;
    assert_eq!(r.stats, d.simulate()?.stats);
    assert_eq!(r.stats["events"]["end"], 1);
    let c = &r.stats["chain"];
    assert_eq!(
        c["spawned"].as_u64().unwrap() + c["skipped"].as_u64().unwrap(),
        3
    );
    Ok(())
}
#[test]
fn binding_tracks_moving_target_and_tint_after_the_hit() -> Result<()> {
    let mut d = Flight::chain_demo(0);
    let s = &mut d.shots[0];
    s.targets[0] = Target {
        from: [0., 1., 7.],
        to: [0.75, 1., 7.],
        travel: 24,
    };
    let r = d.simulate()?;
    let t = r.rows.iter().position(|x| x.chain.spawned > 0).unwrap() + 6;
    let pts = &r.rows[t].sites;
    let center = pts.iter().map(|p| p.position[0]).sum::<f64>() / pts.len() as f64;
    assert!((center - 0.75 * t as f64 / 24.).abs() < 1e-5);
    assert!(pts.iter().all(|p| p.dust.color == d.shots[0].color));
    d.shots[0].links[0].anchor = Anchor::Caster;
    let r = d.simulate()?;
    assert!(r.rows[t].sites.iter().all(|p| p.position[2] < -3.));
    Ok(())
}
#[test]
fn jump_stops_when_no_new_target_exists_and_return_uses_caster() -> Result<()> {
    let mut d = Flight::chain_demo(2);
    d.shots[0].targets.truncate(1);
    assert_eq!(d.simulate()?.stats["chain"]["lost"], 1);
    let r = Flight::chain_demo(3).simulate()?;
    assert_eq!(r.stats["chain"]["impacts"], 1);
    assert_eq!(r.stats["chain"]["finished"], 2);
    Ok(())
}
#[test]
fn orientation_speed_and_end_event_propagate_across_generations() -> Result<()> {
    let mut d = Flight::preset(0);
    d.shots[0].yaw = 90.;
    d.shots[0].speed = 0.6;
    d.shots[0].links = vec![Link {
        facing: Facing::Incoming,
        inherit_speed: true,
        inherit_color: true,
        ..Link::new(Event::Launch, "a")
    }];
    let mut a = Asset::bolt(Seek::Forward);
    a.source = Content::Bolt {
        ticks: 3,
        speed: 0.2,
        seek: Seek::Forward,
    };
    a.links.push(Link {
        inherit_color: true,
        ..Link::new(Event::End, "b")
    });
    d.chain.assets.insert("a".into(), a);
    d.chain.assets.insert("b".into(), Asset::starter());
    let r = d.simulate()?;
    assert_eq!(r.rows[2].chain.spawned, 1);
    let p = r.rows[2]
        .sites
        .iter()
        .find(|p| p.emitter == "bolt")
        .unwrap();
    assert!((p.position[0] + 1.8).abs() < 1e-6);
    assert_eq!(p.dust.color, d.shots[0].color);
    assert!(
        r.rows[4]
            .sites
            .iter()
            .filter(|p| p.emitter == "chain")
            .all(|p| p.dust.color == d.shots[0].color)
    );
    Ok(())
}

#[test]
fn observer_accounting_matches_both_sampling_modes() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_CHAIN_STUDY") else {
        return Ok(());
    };
    for folder in ["demo", "stress"] {
        let profile =
            mcfx::observer::Profile::open(&Path::new(&root).join(folder).join("profile.zip"))?;
        for row in &profile.report.rows {
            let doc = Flight::parse(&fs::read(format!("examples/chain/{}.flight.json", row.id))?)?;
            let v = doc.simulate()?.stats;
            assert!(row.battle.is_some() && !row.battle_live.is_empty());
            for b in row.battle.iter().chain(&row.battle_live) {
                assert!(b.flight && b.chain);
                assert_eq!(v["launches"], b.done);
                assert_eq!(v["peak_sites"], b.peak);
                assert_eq!(v["probes"], b.probes.unwrap());
                assert_eq!(v["chain"]["spawned"], b.children.unwrap());
                assert_eq!(v["chain"]["finished"], b.ended.unwrap());
                assert_eq!(v["chain"]["impacts"], b.impacts.unwrap());
                assert_eq!(v["chain"]["blocked"], b.blocked.unwrap());
                assert_eq!(v["chain"]["peak_pending"], b.chpeak.unwrap());
                assert_eq!(v["chain"]["peak_spawned"], b.born.unwrap());
            }
        }
    }
    Ok(())
}
