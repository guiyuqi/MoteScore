use anyhow::Result;
use mcfx::effect::{Effect, formation::RelayStatus};
use serde_json::{Value, json};
fn source(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn keys(v: &mut Value) -> &mut Value {
    &mut v["emitters"][0]["emission"]["behaviors"][3]["formation"]["track"]["keys"]
}
#[test]
fn all_waves_and_every_tick_fit_original_budgets() -> Result<()> {
    for (old, new, peak, total) in [
        ("ever", "meteor", 351, 31484),
        ("six", "vesper", 176, 15472),
        ("gleam", "zephyr", 410, 54356),
    ] {
        let doc = source(new);
        let a = parse(&source(old))?;
        let b = parse(&doc)?;
        assert_eq!((b.counts.peak, b.counts.total), (peak, total));
        let mut problems = 0;
        for layer in doc["emitters"].as_array().unwrap() {
            let id = layer["id"].as_str().unwrap();
            let Some(info) = b.formation_report(id) else {
                continue;
            };
            let op = layer["emission"]["behaviors"]
                .as_array()
                .unwrap()
                .iter()
                .position(|x| x["kind"] == "guide")
                .unwrap();
            let m = b.guide_summary(id, op, 10000).unwrap();
            eprintln!(
                "{new} {id} {:?} missed {:?} ",
                info.beats,
                (m.off, m.missed, m.cut)
            );
            problems += m.off + m.missed + m.cut;
            let j = usize::from(new == "zephyr");
            for &due in info.beats.keys() {
                let s = b.stay_report(id, due, j).unwrap();
                let r = b.departure_report(id, due, j).unwrap();
                eprintln!(
                    "{new} {id} {due} hold {}+{} borrow {} exit {}..{} fit {} arrived {} borrowed {} missing {} peak {} silent {}",
                    s.alive_end,
                    s.protected,
                    s.borrowed,
                    r.start,
                    r.end,
                    r.compressed,
                    r.reached,
                    r.borrowed,
                    r.missing,
                    r.peak,
                    r.silent
                );
                problems += s.clipped
                    + s.extra
                    + s.missing
                    + r.missing
                    + r.extra
                    + r.clipped
                    + r.silent
                    + usize::from(r.reached == 0);
            }
        }
        let load = b.load_profile().unwrap();
        for t in (0..184).rev() {
            let frame = b.frame(t)?;
            assert_eq!(frame.len(), a.frame(t)?.len());
            assert_eq!(load[t as usize].requested as usize, frame.len());
            assert_eq!(load[t as usize].commands as usize, frame.len());
            for layer in doc["emitters"].as_array().unwrap() {
                let id = layer["id"].as_str().unwrap();
                let n = frame.iter().filter(|p| p.emitter == id).count();
                assert_eq!(
                    n,
                    b.layer_profile(id).unwrap()[t as usize].commands as usize
                );
            }
        }
        assert_eq!(problems, 0, "{new}");
    }
    Ok(())
}

#[test]
fn fading_guide_continues_the_same_tips_to_the_second_pose() -> Result<()> {
    let old = parse(&source("ever"))?;
    let absent = old.departure_report("disc_1", 80, 0).unwrap();
    assert_eq!(
        (absent.start, absent.end, absent.emitted, absent.silent),
        (100, 106, 0, 7)
    );
    let e = parse(&source("meteor"))?;
    let id = "disc_1";
    let r = e.departure_report(id, 80, 0).unwrap();
    assert_eq!(
        (r.start, r.end, r.borrowed, r.extra, r.reached, r.last_full),
        (100, 106, 78, 0, 6, Some(106))
    );
    assert_eq!(
        r.coverage.iter().map(|v| v.1).collect::<Vec<_>>(),
        [18, 18, 12, 12, 6, 6, 6]
    );
    let stage = e.formation_stage(id, 80, 1, 0.05).unwrap();
    assert_eq!((stage.alive, stage.relayed), (0, 6));
    assert_eq!(stage.links.iter().filter(|q| q.alive).count(), 6);
    let mut last = None;
    for tick in 99..=106 {
        let f = e.frame(tick)?;
        let points = e.stay_points(id, tick);
        let mut seen = std::collections::BTreeSet::new();
        for p in points.iter().filter(|p| p.protected) {
            assert!(seen.insert((p.birth, p.ordinal, p.index)));
            if tick > 99 {
                assert_eq!(p.status, RelayStatus::Borrowed);
                assert!(e.stay_points(id, tick - 1).iter().any(|q| q.protected
                    && (q.birth, q.ordinal, q.index) == (p.birth, p.ordinal, p.index)));
            }
            let matches: Vec<_> = f
                .iter()
                .filter(|q| q.emitter == id && q.position == p.position)
                .collect();
            assert_eq!(matches.len(), 1);
            assert_eq!(Some(matches[0].dust.color), p.color);
            if p.index == 0 {
                let a = matches[0].dust;
                if tick == 99 {
                    assert!(a.scale >= 0.46);
                }
                if tick == 106 {
                    assert!(a.scale <= 0.12);
                }
                if let Some(prev) = last {
                    assert_ne!(prev, p.position);
                }
                last = Some(p.position);
            }
        }
        let (spent, left) = e.stay_transfer("points_1", tick).unwrap();
        assert_eq!(spent + left, 64);
        assert!(left >= 32);
    }
    assert!(last.is_some());
    Ok(())
}

#[test]
fn chains_cross_a_bare_key_and_a_new_stay_owns_the_seam_once() -> Result<()> {
    let mut doc = source("meteor");
    keys(&mut doc).as_array_mut().unwrap().push(json!({
        "at":30,"pose":{"shape":"ring","radius":1.8},"mapping":"order",
        "stay":{"mode":"full","ticks":2,"donor":"points_1","limit":6,
        "color":[0.2,0.75,0.91],"exit":{"mode":"wind","ticks":3,"drift":[1,0.3,0]}}
    }));
    let e = parse(&doc)?;
    let id = "disc_1";
    let first = e.departure_report(id, 80, 0).unwrap();
    let second = e.departure_report(id, 80, 2).unwrap();
    assert_eq!(
        (
            first.end,
            first.reached,
            second.start,
            second.end,
            second.reached
        ),
        (110, 6, 113, 115, 6)
    );
    let ids = |t| {
        e.stay_points(id, t)
            .iter()
            .filter(|p| p.due == 80 && p.status == RelayStatus::Borrowed)
            .map(|p| (p.birth, p.ordinal))
            .collect::<std::collections::BTreeSet<_>>()
    };
    let tips = ids(109);
    for t in 110..=115 {
        assert_eq!(tips, ids(t));
    }
    for p in e.stay_points(id, 110).iter().filter(|p| p.due == 80) {
        assert_eq!(p.key, 2);
        assert_eq!(p.color, Some([0.2, 0.75, 0.91]));
        assert_eq!(
            e.frame(110)?
                .iter()
                .filter(|q| q.emitter == id && q.position == p.position)
                .count(),
            1
        );
    }
    let k = e.formation_stage(id, 80, 1, 0.1).unwrap();
    for p in e.stay_points(id, 106).iter().filter(|p| p.due == 80) {
        let link = k
            .links
            .iter()
            .find(|l| l.birth == p.birth && l.ordinal == p.ordinal)
            .unwrap();
        for (a, b) in p.position.into_iter().zip(link.to) {
            assert!((a - b).abs() < 1e-8);
        }
    }
    Ok(())
}

#[test]
fn budget_fits_only_free_tails_and_exposes_failed_requests() -> Result<()> {
    let mut doc = source("meteor");
    keys(&mut doc)[0]["stay"]["reserve"] = json!(64);
    let e = parse(&doc)?;
    let r = e.departure_report("disc_1", 80, 0).unwrap();
    assert_eq!(
        (r.end, r.missing, r.silent, r.first_gap, r.first_silent),
        (106, 78, 7, Some(100), Some(100))
    );
    assert_eq!(e.stay_transfer("points_1", 103), Some((0, 64)));
    let mut empty = source("vesper");
    keys(&mut empty)[0]["stay"]["reserve"] = json!(32);
    let r = parse(&empty)?.departure_report("disc_1", 80, 0).unwrap();
    assert_eq!((r.compressed, r.first_gap, r.silent), (0, Some(100), 11));
    let e = parse(&source("zephyr"))?;
    let tail = |t| e.departure_report("surface_stream_2", t, 1).unwrap();
    assert_eq!((tail(164).budget_cut, tail(164).end), (10, 170));
    assert_eq!(
        (tail(180).compressed, tail(180).budget_cut, tail(180).end),
        (13, 0, 183)
    );
    let mut doc = source("vesper");
    keys(&mut doc)[0]["stay"]["exit"]["fit"] = json!(false);
    keys(&mut doc)[0]["stay"]["exit"]["ticks"] = json!(80);
    let e = parse(&doc)?;
    let r = e.departure_report("disc_1", 128, 0).unwrap();
    assert_eq!((r.clipped, r.compressed, r.end), (44, 0, 227));
    Ok(())
}

#[test]
fn reject_invalid_exit_and_ambiguous_timing_marks() {
    let mut d = source("meteor");
    for bad in [
        json!({"ticks":0}),
        json!({"mode":"unknown"}),
        json!({"steps":1}),
        json!({"stagger":1}),
        json!({"middle_color":[0,0,2]}),
        json!({"end_size":0}),
        json!({"marks":[{"index":2},{"index":2}]}),
        json!({"marks":[{"delay":1}]}),
        json!({"marks":[{"delta":[0,0,200]}]}),
        json!({"speed":1}),
    ] {
        keys(&mut d)[0]["stay"]["exit"] = bad.clone();
        assert!(parse(&d).is_err(), "{bad}");
    }
}

#[test]
fn local_delays_move_only_the_painted_tip_and_preserve_appearance_progress() -> Result<()> {
    let mut d = source("vesper");
    keys(&mut d)[0]["stay"]["exit"] = json!({
        "mode":"path","drift":[1,0,0],"ticks":8,"middle_color":[0.2,0.4,0.7],
        "end_color":[0.3,0.8,0.4],"middle_size":0.76,"end_size":0.33
    });
    let baseline = parse(&d)?;
    keys(&mut d)[0]["stay"]["exit"]["marks"] = json!([{"index":0,"delay":0.5,"delta":[0,2,0]}]);
    let painted = parse(&d)?;
    let sample = |e: &Effect, t, index| {
        *e.stay_points("disc_1", t)
            .iter()
            .find(|p| p.due == 80 && p.index == index)
            .unwrap()
    };
    let initial = sample(&painted, 99, 0);
    let waiting = sample(&painted, 103, 0);
    assert_eq!(waiting.position, initial.position);
    assert_eq!(waiting.color, initial.color);
    for (tick, color, size) in [(105, [0.2, 0.4, 0.7], 0.76), (107, [0.3, 0.8, 0.4], 0.33)] {
        let tip = sample(&painted, tick, 0);
        let frame = painted.frame(tick)?;
        let site = frame
            .iter()
            .find(|s| s.emitter == "disc_1" && s.position == tip.position)
            .unwrap();
        assert!((site.dust.scale - size).abs() < 1e-8);
        for (a, b) in site.dust.color.into_iter().zip(color) {
            assert!((a - b).abs() < 1e-8);
        }
    }
    let end = sample(&painted, 107, 0);
    for ((a, b), delta) in end
        .position
        .into_iter()
        .zip(initial.position)
        .zip([1., 2., 0.])
    {
        assert!((a - b - delta).abs() < 1e-10);
    }
    for t in 99..=107 {
        for q in painted
            .stay_points("disc_1", t)
            .iter()
            .filter(|q| q.due == 80 && q.index != 0)
        {
            let p = sample(&baseline, t, q.index);
            assert_eq!(
                (q.position, q.color, q.status),
                (p.position, p.color, p.status)
            );
        }
    }
    Ok(())
}

#[test]
fn motion_presets_do_not_displace_the_authored_target_or_change_the_budget() -> Result<()> {
    let mut d = source("meteor");
    let mut endpoints = None;
    for mode in [
        "target", "fade", "radial", "gravity", "tangent", "spiral", "wind", "path",
    ] {
        let x = &mut keys(&mut d)[0]["stay"]["exit"];
        x["mode"] = json!(mode);
        x["order"] = json!("random");
        x["spin"] = json!(109);
        x["marks"] = json!([{"index":0,"delta":[2,0,0],"delay":0.5}]);
        let e = parse(&d)?;
        let frame: Vec<_> = e
            .stay_points("disc_1", 106)
            .iter()
            .filter(|p| p.due == 80)
            .map(|p| (p.index, p.position, p.status))
            .collect();
        assert_eq!(frame.len(), 6);
        assert_eq!(endpoints.get_or_insert_with(|| frame.clone()), &frame);
        assert_eq!((e.counts.peak, e.counts.total), (351, 31484));
        assert_eq!(e.departure_report("disc_1", 80, 0).unwrap().borrowed, 78);
    }
    Ok(())
}
