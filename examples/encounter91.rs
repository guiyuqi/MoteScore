//! Read-only JSON interchange for reproducible offline composition studies.
//! Usage: cargo run --example encounter91 -- source.mcfx.json group [settings.json]
//! Without settings, inspect the actual document as displayed. With settings,
//! emit both the report and the proposed source. Never overwrite a project.
use anyhow::{Context, Result};
use mcfx::effect::component::encounter;
use serde_json::{Value, json};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let d: Value = serde_json::from_slice(&std::fs::read(args.next().context("缺少作品路径")?)?)?;
    let id = args.next().context("缺少组件 ID")?;
    let data = if let Some(path) = args.next() {
        let settings = serde_json::from_slice(&std::fs::read(path)?)?;
        let (report, doc) = encounter::plan(&d, &id, &settings)?;
        json!({"review":report,"document":doc})
    } else {
        encounter::diagnose(&d, &id, &encounter::settings(&d, &id)?)?
    };
    let mut buf = std::io::BufWriter::new(std::io::stdout().lock());
    if std::env::var_os("MCFX_ENCOUNTER_DOCUMENT").is_some() {
        serde_json::to_writer_pretty(&mut buf, data.get("document").context("需要交会方案")?)?;
    } else {
        serde_json::to_writer(&mut buf, &data)?;
    }
    std::io::Write::flush(&mut buf)?;
    Ok(())
}
