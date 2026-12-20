use anyhow::Result;
use mcfx::{
    flight::Frame,
    observer::Profile,
    pack,
    skill::{
        Run, Skill,
        fidelity::{Contour, Mode, Quality},
        veil::{self, STEMS},
    },
};
use std::{fs, path::Path};

fn points(row: &Frame) -> Vec<[u64; 3]> {
    let mut r = row
        .sites
        .iter()
        .map(|s| s.position.map(f64::to_bits))
        .collect::<Vec<_>>();
    r.sort_unstable();
    r
}
fn decisions(r: &Run) -> Vec<DecisionKey> {
    r.decisions
        .iter()
        .map(|a| (a.tick, a.slot, a.target, a.verdict))
        .collect()
}
type DecisionKey = (u32, usize, usize, mcfx::skill::Verdict);

#[test]
fn fifteen_rehearsals_keep_hit_timing_and_bound_both_currencies() -> Result<()> {
    for (i, stem) in STEMS.iter().enumerate() {
        let raw = Skill::veil(i, 0).resolve(None)?.simulate()?;
        for (v, key) in ["r", "s", "d"].iter().enumerate() {
            let file = fs::read(format!("examples/veil/{stem}{key}.skill.json"))?;
            let doc = Skill::parse(&file)?;
            assert_eq!(doc, Skill::veil(i, v));
            let plan = doc.resolve(None)?;
            let r = plan.simulate()?;
            let s = &r.playback.stats;
            assert_eq!(decisions(&raw), decisions(&r));
            assert_eq!(s["area_hits"], [1, 1, 1, 24, 48][i]);
            assert_eq!(s["dropped_sites"], 0);
            if let Some(q) = doc.quality {
                assert!(
                    s["particle_commands"].as_u64()
                        < raw.playback.stats["particle_commands"].as_u64()
                );
                assert!(r.quality.iter().all(|l| l.missing == 0));
                for row in &r.playback.rows {
                    assert!(row.commands <= doc.budget && row.requested <= q.requests);
                    assert_eq!(
                        row.requested,
                        row.sites.iter().map(|s| s.dust.count.max(1)).sum::<u32>()
                    );
                }
            }
            let pack = plan.compile("v")?;
            assert_eq!(pack.stats["particle_commands"], s["particle_commands"]);
        }
    }
    Ok(())
}
#[test]
fn levels_are_nested_full_recovers_every_source_point() -> Result<()> {
    let mut doc = Skill::veil(1, 0);
    let raw = doc.resolve(None)?.simulate()?;
    let mut prev = vec![vec![]; raw.playback.rows.len()];
    let mut last = 0;
    for level in 0..5 {
        doc.quality = Some(Quality {
            level,
            mode: Mode::Static,
            ..Default::default()
        });
        let r = doc.resolve(None)?.simulate()?;
        let total = r.playback.stats["particle_commands"].as_u64().unwrap();
        assert!(total > last);
        last = total;
        for (i, row) in r.playback.rows.iter().enumerate() {
            let mut now = points(row);
            for p in &prev[i] {
                now.remove(now.binary_search(p).unwrap());
            }
            prev[i] = points(row);
            if level == 4 {
                assert_eq!(prev[i], points(&raw.playback.rows[i]));
            }
        }
    }
    Ok(())
}

#[test]
fn no_cliff_at_89_and_reordering_tracks_preserves_the_result() -> Result<()> {
    let mut s = Skill::shade(4);
    let raw = s.resolve(None)?.simulate()?;
    s.budget = 89;
    assert_eq!(
        s.resolve(None)?.simulate()?.playback.stats["dropped_sites"],
        120
    );
    s.quality = Some(Quality::default());
    for n in [89, 64] {
        s.budget = n;
        let r = s.resolve(None)?.simulate()?;
        let row = &r.playback.rows[16];
        assert_eq!(row.dropped, 0);
        assert!(row.commands <= n && row.commands > n - 5);
        assert_eq!(decisions(&raw), decisions(&r));
        let mut swapped = s.clone();
        swapped.tracks.swap(0, 3);
        let other = swapped.resolve(None)?.simulate()?;
        for (a, b) in r.playback.rows.iter().zip(&other.playback.rows) {
            assert_eq!(points(a), points(b));
        }
    }
    let r = veil::proof().resolve(None)?.simulate()?;
    assert_eq!(r.playback.stats["particle_commands"], 2586);
    assert_eq!(decisions(&raw), decisions(&r));
    Ok(())
}
#[test]
fn reject_silent_starvation_and_invalid_settings() -> Result<()> {
    let mut d = Skill::veil(4, 2);
    let good = d.resolve(None)?.simulate()?;
    for cap in [true, false] {
        let mut s = d.clone();
        if cap {
            s.budget = 1;
        } else {
            s.quality.as_mut().unwrap().requests = 1;
        }
        let p = s.resolve(None)?;
        let r = p.simulate()?;
        assert_eq!(decisions(&good), decisions(&r));
        assert!(r.quality.iter().any(|l| l.missing > 0));
        assert_eq!(r.playback.stats["quality"]["minimum_requests"], 74);
        assert_eq!(r.playback.stats["quality"]["minimum_commands"], 60);
        assert!(p.compile("bad").is_err());
    }
    d.quality.as_mut().unwrap().mode = Mode::Static;
    assert!(d.resolve(None)?.compile("fixed").is_err());
    d.quality.as_mut().unwrap().level = 5;
    assert!(d.resolve(None).is_err());
    d.quality = None;
    d.tracks.last_mut().unwrap().contour = Some(Contour::default());
    assert!(d.resolve(None).is_err());
    Ok(())
}

#[test]
fn group_has_one_tick_root_and_reserves_every_floor_before_details() -> Result<()> {
    let plan = |i| Skill::veil(i, 2).resolve(None);
    let plans = [plan(1)?, plan(2)?];
    let a = pack::ensemble("vs", &plans, 23, 30)?;
    assert_eq!(a.stats["minimum_commands"], 17);
    assert_eq!(a.stats["minimum_requests"], 19);
    assert!(pack::ensemble("vs", &plans, 16, 30).is_err());
    assert!(pack::ensemble("vs", &plans, 23, 18).is_err());
    assert!(pack::ensemble("vs", &[plan(1)?, plan(1)?], 100, 200).is_err());
    assert!(
        pack::ensemble(
            "vs",
            &[plan(1)?, Skill::veil(0, 1).resolve(None)?],
            100,
            200
        )
        .is_err()
    );
    assert_eq!(
        a.zip_sha256()?,
        pack::ensemble("vs", &plans, 23, 30)?.zip_sha256()?
    );
    Ok(())
}
#[test]
fn recheck_all_new_observer_captures() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_VEIL_STUDY") else {
        return Ok(());
    };
    let mut totals = [0, 0, 0];
    for (i, batches) in [
        [5, 5, 4],
        [6, 6, 7],
        [8, 8, 7],
        [3, 2, 3],
        [1, 2, 1],
        [0, 0, 0],
    ]
    .iter()
    .enumerate()
    {
        for (v, n) in batches.iter().enumerate() {
            let doc = if i == 5 {
                veil::proof()
            } else {
                Skill::veil(i, v)
            };
            let mut profile = Profile::open(&Path::new(&root).join(format!("p{n}/profile.zip")))?;
            let a = profile.compare_skill(&doc.resolve(None)?)?;
            assert_eq!(a.differences, 0, "{}", a.summary());
            totals[0] += a.runs;
            totals[1] += a.ticks;
            totals[2] += a.decisions;
            if i == 5 {
                break;
            }
        }
    }
    assert_eq!(totals, [34, 8756, 3282]);
    Ok(())
}
