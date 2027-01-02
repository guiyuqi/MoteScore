//! Check corrected world-space references without depending on discarded
//! screenshots. The paired command history is also checked against 0.88.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::{Value, json};

fn puff() -> Value {
    serde_json::from_str(include_str!("../examples/puff88.mcfx.json")).unwrap()
}

#[test]
fn copies_are_measured_in_the_frame_of_their_actual_births() -> Result<()> {
    let mut doc = puff();
    for projection in [false, true] {
        doc["emitters"][0]["cadence"]["component_projection"] = json!(projection);
        let fx = Effect::parse(&serde_json::to_vec(&doc)?)?;
        assert!(fx.has_component_layout());
        let report = fx.cadence_report().unwrap();
        assert_eq!((report.after.peak, report.after.total), (45, 9138));
        for id in ["stem", "mid_stem", "east_stem"] {
            let layer = report.layer(id).unwrap();
            let m = &layer.screen.as_ref().unwrap().frames[135];
            assert!(m.active && m.after < 0.95 && !m.vanished, "{id}: {m:?}");
            let ledger = layer.contour.as_ref().unwrap();
            assert_eq!(
                ledger.transfers.iter().map(|q| q.count as u64).sum::<u64>(),
                layer.borrowed as u64
            );
            for (tick, frame) in ledger.frames.iter().enumerate() {
                let booked = |incoming: bool| {
                    ledger
                        .transfers
                        .iter()
                        .filter(|q| {
                            if incoming {
                                q.to as usize == tick
                            } else {
                                q.from as usize == tick
                            }
                        })
                        .map(|q| q.count)
                        .sum::<u32>()
                };
                assert_eq!(
                    (frame.donated, frame.received),
                    (booked(false), booked(true))
                );
            }
            let contour = &layer.contour.as_ref().unwrap().frames[135];
            assert!(contour.after.gap[0] < 1., "{id}: {contour:?}");
            let views = fx.refine_views(
                &[id.to_string()],
                &mcfx::effect::cadence::screen::standard_cameras(),
            )?;
            assert!(
                views
                    .iter()
                    .all(|v| v.visible_births > 0 && v.mean_gap < 1.),
                "{id}: {views:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn retimed_layer_exposures_start_when_the_local_stroke_appears() -> Result<()> {
    let mut doc = puff();
    doc["components"][0]["instances"][0]["timing"] = json!({"start":9,"to":300});
    let fx = Effect::parse(&serde_json::to_vec(&doc)?)?;
    let layer = fx.cadence_report().unwrap().layer("mid_stem").unwrap();
    let frames = &layer.screen.as_ref().unwrap().frames;
    assert_eq!(frames.len(), 320);
    let phases = &layer.screen.as_ref().unwrap().phases;
    assert_eq!(
        phases
            .iter()
            .flat_map(|p| p.start..p.end)
            .collect::<Vec<_>>(),
        frames
            .iter()
            .enumerate()
            .filter(|(_, m)| m.active)
            .map(|(i, _)| i as u32)
            .collect::<Vec<_>>()
    );
    assert!(!frames[..19].iter().any(|m| m.active));
    assert!(frames[135].active && frames[135].after < 0.95);
    for (t, f) in layer.frames.iter().enumerate() {
        let expected = fx
            .frame(t as u32)?
            .iter()
            .filter(|s| s.emitter == "mid_stem")
            .count();
        assert_eq!(
            (f.before, f.after),
            (expected as u32, expected as u32),
            "{t}"
        );
    }
    Ok(())
}

#[test]
fn old_cadence_data_does_not_acquire_an_opt_in_flag() -> Result<()> {
    use mcfx::effect::cadence::Settings;
    let mut settings: Settings = serde_json::from_value(puff()["emitters"][0]["cadence"].clone())?;
    assert!(!settings.component_projection);
    assert!(
        serde_json::to_value(&settings)?
            .get("component_projection")
            .is_none()
    );
    settings.component_projection = true;
    assert_eq!(
        serde_json::to_value(settings)?["component_projection"],
        true
    );
    Ok(())
}
