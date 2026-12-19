use anyhow::Result;
use mcfx::{
    planning::View,
    scene::{Library, Mix, Scene, Source, runtime::Exit},
};
use std::path::Path;

fn demo() -> Result<Scene> {
    Scene::parse(include_bytes!("../examples/verdict.scene.json"))
}
fn library(doc: &Scene) -> Result<Library> {
    doc.load(|key| Source::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples"), key))
}
#[test]
fn three_routes_share_one_timeline_and_match_every_birth() -> Result<()> {
    let d = demo()?;
    let lib = library(&d)?;
    assert_eq!(Scene::parse(&d.document_bytes()?)?, d);
    let near = View::Uniform(Some(0.));
    let report = d.runtime.report(&d, &Mix::new(&d, &lib, Some(0.))?)?;
    for (i, (duration, commands, peak, pulses)) in [
        (240, 150316, 1277, 1),
        (540, 378271, 1526, 6),
        (142, 73014, 1219, 1),
    ]
    .into_iter()
    .enumerate()
    {
        let script = &d.runtime.demos[i];
        let run = d.runtime.trace(&d, Some(script))?;
        assert_eq!(run.len(), duration);
        let mut counts = vec![];
        for (t, c) in run.iter().enumerate() {
            assert_eq!(c.elapsed as usize, t);
            counts.push(d.instance_frame(&lib, c, near, None)?.len());
        }
        assert_eq!(counts.iter().sum::<usize>(), commands);
        assert_eq!(counts.iter().max(), Some(&peak));
        let summary = &report["demos"][i];
        assert_eq!(summary["particle_commands"], commands);
        assert_eq!(summary["peak_sites"], peak);
        assert_eq!(summary["callbacks"]["pulse"], pulses);
        if i == 2 {
            assert_eq!(run[78].pos, 240);
            assert_eq!(summary["callbacks"]["cancel"], 1);
            assert!(summary["callbacks"].get("impact").is_none());
        } else {
            assert_eq!(run[duration - 72].pos, 168);
            assert_eq!(summary["callbacks"]["impact"], 1);
            assert_eq!(summary["callbacks"]["finish"], 1);
        }
    }
    Ok(())
}

#[test]
fn jump_and_clock_are_independent_and_params_are_per_cast() -> Result<()> {
    let d = demo()?;
    let lib = library(&d)?;
    let mut a = d.runtime.cursor();
    let mut b = a.clone();
    for _ in 0..640 {
        a.advance(&d);
    }
    assert_eq!((a.pos, a.elapsed), (40, 640));
    b.pos = a.pos;
    a.values[0] = 1;
    b.values[0] = 3;
    let frame = |c| d.instance_frame(&lib, c, View::Uniform(Some(0.)), None);
    assert!(frame(&a)?.len() < frame(&b)?.len());
    a.pos = 240;
    a.advance(&d);
    assert_eq!((a.pos, b.pos), (241, 40));
    assert_eq!(d.runtime.cursor().values[0], 2);
    Ok(())
}

#[test]
fn callback_follows_cue_even_on_empty_frame() -> Result<()> {
    let mut d = demo()?;
    let n = d
        .runtime
        .hooks
        .iter()
        .position(|h| h.id == "impact")
        .unwrap();
    d.move_cue("strike", 169)?;
    assert_eq!(d.runtime.hooks[n].at(&d), Some(169));
    let lib = library(&d)?;
    let report = d.runtime.report(&d, &Mix::new(&d, &lib, Some(0.))?)?;
    assert!(d.frame(&lib, 239, None)?.is_empty());
    assert_eq!(report["demos"][0]["callbacks"]["finish"], 1);
    Ok(())
}
#[test]
fn reject_unsafe_or_unreachable_interactions() -> Result<()> {
    let d = demo()?;
    let bad = |f: fn(&mut Scene)| {
        let mut x = d.clone();
        f(&mut x);
        assert!(x.check().is_err());
    };
    bad(|x| x.runtime.stages[1].start = 0);
    bad(|x| x.runtime.stages[3].exit = Exit::Hold);
    bad(|x| x.runtime.stages[0].exit = Exit::End);
    bad(|x| x.runtime.demos[0].section = "missing".into());
    bad(|x| x.runtime.demos[0].changes[0].value = 9);
    bad(|x| x.runtime.hooks[0].function = "other:test\nsay nope".into());
    bad(|x| x.runtime.hooks[0].function = "other:run/../tick".into());
    bad(|x| x.runtime.hooks[0].cue = Some("strike".into()));
    bad(|x| x.runtime.params.clear());
    bad(|x| x.runtime.autoplay = Some("unknown".into()));
    bad(|x| x.looping = true);
    Ok(())
}
