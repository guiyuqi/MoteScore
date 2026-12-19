use anyhow::Result;
use mcfx::flight::{Event, Flight, Motion, Stamp, Target, Trail};
use serde_json::json;
use std::{fs, path::Path};

#[test]
fn shipped_sources_are_the_editor_presets() -> Result<()> {
    for doc in (0..6)
        .map(Flight::preset)
        .chain([Flight::group(6, false)])
        .chain([1, 4, 8, 16].map(|n| Flight::group(n, true)))
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("examples/volley/{}.flight.json", doc.id));
        assert_eq!(Flight::parse(&fs::read(path)?)?, doc);
        let run = doc.simulate()?;
        assert_eq!(run.stats["dropped_sites"], 0);
        assert_eq!(run.stats["launches"], doc.shots.len() * doc.rounds as usize);
        assert_eq!(run.rows.len(), 30);
    }
    let d = Flight::group(6, false);
    let run = d.simulate()?;
    assert_eq!(run.stats["events"], json!({"launch":6,"hit":7,"block":2}));
    assert_eq!(run.stats["probes"], 465);
    assert_eq!(run.stats["particle_commands"], 460);
    let stress = Flight::group(16, true).simulate()?;
    assert_eq!(stress.stats["duration_ticks"], 1200);
    assert_eq!(
        stress.stats["events"],
        json!({"launch":640,"hit":760,"block":200})
    );
    assert_eq!(stress.stats["peak_probes"], 244);
    Ok(())
}

#[test]
fn accelerated_distance_spacing_survives_tick_boundaries() -> Result<()> {
    let mut f = Flight::preset(0);
    let s = &mut f.shots[0];
    s.targets.clear();
    s.wall = None;
    s.range = 9.;
    s.speed = 0.21;
    s.accel = 0.113;
    s.spacing = 0.4;
    let run = f.simulate()?;
    let z: Vec<_> = run
        .rows
        .iter()
        .flat_map(|r| &r.sites)
        .filter(|p| p.emitter == "trail")
        .map(|p| p.position[2] + 6.)
        .collect();
    assert_eq!(z.len(), 22);
    for (i, x) in z.iter().enumerate() {
        assert!((x - 0.4 * (i + 1) as f64).abs() < 1e-4);
    }
    f.shots[0].trail = Trail::Local;
    assert!(
        f.simulate()?
            .rows
            .iter()
            .all(|r| r.sites.iter().filter(|p| p.emitter == "trail").count() <= 6)
    );
    f.shots[0].trail = Trail::Off;
    assert!(
        f.simulate()?
            .rows
            .iter()
            .all(|r| r.sites.iter().all(|p| p.emitter != "trail"))
    );
    Ok(())
}

#[test]
fn ray_stops_before_hidden_target_and_resolves_nearest_candidate() -> Result<()> {
    let mut d = Flight::preset(5);
    let hit = |z| Target {
        from: [0., 1., z],
        to: [0., 1., z],
        travel: 1,
    };
    let run = d.simulate()?;
    let c = &run.rows[0].contacts;
    assert_eq!(c.len(), 2);
    assert_eq!(c[1].event, Event::Block);
    assert!((c[1].pos[2] - 3.).abs() < 1e-5);
    d.shots[0].blocks = false;
    d.shots[0].targets = vec![hit(0.6), hit(0.23)];
    assert_eq!(d.simulate()?.rows[0].contacts[1].victim, Some(2));
    d.shots[0].targets = vec![hit(6.63)];
    d.shots[0].radius = 0.15;
    let run = d.simulate()?;
    assert_eq!(run.rows[0].contacts[1].event, Event::Hit);
    assert!(run.rows[0].probes > 20);
    Ok(())
}

#[test]
fn piercing_cooldown_and_budget_do_not_cancel_contacts() -> Result<()> {
    let mut d = Flight::preset(4);
    let hits = |d: &Flight| -> Result<Vec<usize>> {
        Ok(d.simulate()?
            .rows
            .iter()
            .enumerate()
            .filter_map(|(t, r)| {
                r.contacts
                    .iter()
                    .any(|c| c.event == Event::Hit)
                    .then_some(t)
            })
            .collect())
    };
    let times = hits(&d)?;
    assert_eq!(times.len(), 2);
    assert!(times[1] - times[0] >= 6);
    d.budget = 1;
    assert_eq!(hits(&d)?, times);
    assert!(d.simulate()?.stats["dropped_sites"].as_u64().unwrap() > 0);
    d.shots[0].cooldown = 0;
    assert_eq!(hits(&d)?.len(), 1);
    d.shots[0].cooldown = 90;
    assert_eq!(hits(&d)?.len(), 1);
    Ok(())
}

#[test]
fn bounded_turn_loss_and_curves() -> Result<()> {
    let mut d = Flight::preset(1);
    d.shots[0].turn = 1.;
    let first = d.simulate()?.rows[0].heads[0].1;
    let yaw = -first[0].atan2(first[2] + 6.).to_degrees();
    assert!((yaw - 20.).abs() < 0.01);
    d.shots[0].targets.clear();
    let run = d.simulate()?;
    assert_eq!(run.rows[0].contacts[1].event, Event::Lost);
    assert_eq!(run.stats["probes"], 0);
    for m in Motion::ALL {
        let s = &mut d.shots[0];
        s.motion = m;
        s.blocks = false;
        s.pitch = -17.;
        s.yaw = 30.;
        let v = s.inverse_control(s.control(s.curve[0]));
        assert!(v.iter().zip(s.curve[0]).all(|(x, y)| (x - y).abs() < 1e-7));
        let run = d.simulate()?;
        assert!(!run.paths[0].is_empty());
        assert!(run.paths[0].windows(2).all(|p| {
            p[0].iter()
                .zip(p[1])
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                <= 0.22001f64.powi(2)
        }));
        d.compile("trial")?;
    }
    Ok(())
}

#[test]
fn embedded_pattern_hook_and_file_guards() -> Result<()> {
    let mut doc = Flight::preset(0);
    let fx = serde_json::from_slice(include_bytes!("../examples/wisp.mcfx.json"))?;
    doc.patterns.insert("custom".into(), fx);
    doc.shots[0].stamps.insert(
        Event::Hit,
        Stamp {
            pattern: "custom".into(),
            tick: 0,
        },
    );
    doc.shots[0]
        .callbacks
        .insert(Event::Hit, "skill:hit".into());
    let a = doc.compile("flight")?;
    let dir = std::env::temp_dir().join(format!(
        "mcfx-flight-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&dir)?;
    a.write(&dir, false)?;
    a.write(&dir, true)?;
    let s = fs::read_to_string(dir.join("data/flight/function/event/1/hit.mcfunction"))?;
    fs::remove_dir_all(dir)?;
    assert!(s.contains("flight.real") && s.find("skill:hit").unwrap() < s.find("#free").unwrap());
    assert_ne!(s.matches("particle minecraft:").count(), 14);
    for bad in ["flight:dispatch", "skill:../bad", "a:b\nkill @s"] {
        doc.shots[0].callbacks.insert(Event::Hit, bad.into());
        assert!(doc.compile("flight").is_err());
    }
    doc.shots[0].callbacks.clear();
    doc.shots[0].stamps.get_mut(&Event::Hit).unwrap().tick = 999;
    assert!(doc.simulate().is_err());
    doc.shots[0].stamps.clear();
    doc.rounds = 80;
    assert!(doc.simulate().is_err());
    doc.rounds = 1;
    doc.shots[0].spacing = 0.;
    assert!(doc.simulate().is_err());
    let mut overload = Flight::group(16, false);
    for s in &mut overload.shots {
        s.motion = Motion::Ray;
        s.range = 48.;
    }
    assert!(overload.simulate().is_err());
    Ok(())
}

#[test]
fn observer_studies_match_compiled_zip_stats() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_VOLLEY_STUDY") else {
        return Ok(());
    };
    for folder in ["demo", "small", "large"] {
        let report =
            mcfx::observer::Profile::open(&Path::new(&root).join(folder).join("profile.zip"))?;
        for row in &report.report.rows {
            let doc = Flight::parse(&fs::read(format!(
                "examples/volley/{}.flight.json",
                row.id
            ))?)?;
            let expected = doc.simulate()?.stats;
            for b in row.battle.iter().chain(&row.battle_live) {
                assert!(b.flight);
                assert_eq!(expected["launches"], b.done);
                assert_eq!(expected["probes"], b.probes.unwrap());
                assert_eq!(expected["peak_sites"], b.peak);
                assert_eq!(expected["events"]["hit"], b.hits.unwrap());
                assert_eq!(b.dropped, Some(0));
            }
        }
    }
    Ok(())
}
