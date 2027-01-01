use anyhow::Result;
use mcfx::effect::{
    Effect,
    ride::visibility::{Request, layers},
};

#[test]
fn projection_distinguishes_delayed_and_muted_siblings() -> Result<()> {
    let mut doc: serde_json::Value =
        serde_json::from_slice(include_bytes!("../examples/rain85.mcfx.json"))?;
    let request = Request {
        event: doc["response_clips"][0]["events"][0]
            .as_str()
            .unwrap()
            .into(),
        occurrence: 2,
        offsets: vec![-1, 0, 1, 2, 9],
        ..Default::default()
    };
    let inspect = |doc: &serde_json::Value| {
        layers::inspect(&Effect::parse(&serde_json::to_vec(doc)?)?, &request)
    };
    let rows = inspect(&doc)?;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.iter().map(|v| v.assigned).sum::<u32>(), 410);
    for layer in rows {
        assert_eq!(layer.views.len(), 4);
        for v in layer.views {
            assert!(!v.frames[0].active);
            assert!(v.frames[3].active);
            assert_eq!(v.frames[1].active, layer.event == request.event);
            for f in v.frames {
                assert!(f.visible <= f.support + 1e-6 && f.interference <= f.occlusion + 1e-6);
            }
        }
    }
    doc["response_clips"][0]["edits"] = serde_json::json!([{"key":"k183","hidden":[1]}]);
    let muted = inspect(&doc)?;
    assert!(muted[1].views.is_empty());
    assert_eq!(muted[1].reason, "muted");
    assert_eq!(muted[0].assigned, 350);
    Ok(())
}
