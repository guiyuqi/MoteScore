//! Emit authored layer identity alongside the same birth sites the compiler
//! sees. Stream to stdout; offline camera reviews can opt into this large trace.
use anyhow::{Context, Result, ensure};
use mcfx::effect::Effect;
use serde::Serialize;
use std::io::Write;

#[derive(Serialize)]
struct Birth<'a> {
    layer: &'a str,
    position: [f64; 3],
    scale: f64,
}
#[derive(Serialize)]
struct Frame<'a> {
    tick: u32,
    points: Vec<Birth<'a>>,
}
fn main() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .context("site_trace <file.mcfx.json>")?;
    let fx = Effect::parse(&std::fs::read(path)?)?;
    ensure!(fx.counts.total <= 1_000_000, "作品超出跟踪上限");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    out.write_all(b"[")?;
    for tick in 0..fx.load_profile().context("无法读取时长")?.len() as u32 {
        if tick > 0 {
            out.write_all(b",")?;
        }
        let points = fx
            .frame(tick)?
            .into_iter()
            .map(|q| Birth {
                layer: q.emitter,
                position: q.position,
                scale: q.dust.scale,
            })
            .collect();
        serde_json::to_writer(&mut out, &Frame { tick, points })?;
    }
    out.write_all(b"]\n")?;
    out.flush()?;
    Ok(())
}
