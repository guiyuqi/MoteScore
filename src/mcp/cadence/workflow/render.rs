//! Sparse emission-point proof sheet. Only the MCP image block carries binary
//! data. The text and structured answers contain compact per-panel metadata.
use super::super::Source;
use super::{BTreeSet, Selection, V};
use anyhow::{Context, Result, ensure};
use flate2::{Compression, Crc, write::ZlibEncoder};
use mcfx::{
    effect::{Effect, cadence::screen},
    quality::Band,
};
use serde_json::json;
use std::io::Write;

const W: usize = 640;
const H: usize = 360;
const MAX_SITES: usize = 16_384;

pub(super) fn draw(src: &Source, bytes: &[u8], s: &Selection<'_>, args: &V) -> Result<V> {
    let ticks: Vec<u32> = match args.get("ticks") {
        Some(a) => serde_json::from_value(a.clone())?,
        None => vec![s.tick],
    };
    let views: Vec<usize> = match args.get("cameras") {
        Some(a) => serde_json::from_value(a.clone())?,
        None => vec![usize::try_from(args["camera"].as_u64().unwrap_or(0))?],
    };
    let cameras = Selection::settings(s.layers[0])?.cameras;
    let count = ticks.len() * views.len();
    let history = u32::try_from(args["history_ticks"].as_u64().unwrap_or(0))?;
    ensure!(
        (1..=8).contains(&count) && history <= 12,
        "provide 1–8 panels and 0–12 history ticks"
    );
    ensure!(
        ticks.iter().collect::<BTreeSet<_>>().len() == ticks.len()
            && ticks.iter().all(|t| *t < s.duration),
        "duplicate tick or tick out of range"
    );
    ensure!(
        views.iter().collect::<BTreeSet<_>>().len() == views.len()
            && views.iter().all(|v| *v < cameras.len()),
        "duplicate or unknown camera index"
    );

    let mut fx = Effect::parse(bytes)?;
    fx.set_output(&src.policy, Band::Near)?;
    let cols = count.min(2);
    let width = cols * W;
    let height = count.div_ceil(cols) * H;
    let mut pixels = vec![[11, 19, 31]; width * height];
    let mut panels = Vec::new();

    for tick in ticks {
        let mut sites = Vec::new();
        let mut total = 0;
        let mut births = 0;
        // Prioritize this tick, then the most recent history on large frames.
        for birth in (tick.saturating_sub(history)..=tick).rev() {
            let age = tick - birth;
            for mut site in fx.frame(birth)? {
                if !s.ids.iter().any(|id| id == site.emitter) {
                    continue;
                }
                total += 1;
                if age == 0 {
                    births += 1;
                }
                if sites.len() < MAX_SITES {
                    let alpha = if age == 0 {
                        1.
                    } else if site.dust.kind.dust() {
                        site.position[1] += f64::from(age) * 0.003;
                        0.68 * screen::survival(&fx, site.dust.scale, age)
                            * (1. - f64::from(age) / f64::from(history + 1))
                    } else {
                        0.
                    };
                    sites.push((site, alpha));
                }
            }
        }
        for &view in &views {
            let camera = &cameras[view];
            let focal = 180. / libm::tan(camera.fov.to_radians() * 0.5);
            let x0 = panels.len() % cols * W;
            let y0 = panels.len() / cols * H;
            let mut visible = 0;
            for (site, opacity) in sites.iter().rev() {
                if *opacity <= 0. {
                    continue;
                }
                let Some([x, y, z]) = camera.project(site.position, tick, s.duration) else {
                    continue;
                };
                let (x, y) = ((x + 0.5) * 0.5, (y + 0.5) * 0.5);
                if !(0.0..W as f64).contains(&x) || !(0.0..H as f64).contains(&y) {
                    continue;
                }
                visible += 1;
                let radius = (site.dust.scale * 0.06 * focal / z).clamp(1.2, 7.);
                let lo = |v: f64| (v - radius - 1.) as usize;
                let hi = |v: f64, n: usize| ((v + radius + 1.) as usize).min(n - 1);
                for j in lo(y)..=hi(y, H) {
                    for i in lo(x)..=hi(x, W) {
                        let d = (i as f64 + 0.5 - x).abs().max((j as f64 + 0.5 - y).abs());
                        let alpha = (radius + 0.5 - d).clamp(0., 1.) * opacity;
                        let pixel = &mut pixels[(j + y0) * width + i + x0];
                        for (p, c) in pixel.iter_mut().zip(site.dust.color) {
                            *p = (f64::from(*p) * (1. - alpha) + 255. * c * alpha).round() as u8;
                        }
                    }
                }
            }
            for x in x0..x0 + W {
                pixels[y0 * width + x] = [37, 54, 77];
            }
            for y in y0..y0 + H {
                pixels[y * width + x0] = [37, 54, 77];
            }
            panels.push(json!({"tick":tick,"camera":view,"name":camera.name,
                "rect":[x0,y0,W,H],"new_sites":births,"visible_marks":visible,"truncated":total>MAX_SITES}));
        }
    }
    let png = png(width, height, &pixels)?;
    Ok(
        json!({"id":src.id,"input_sha256":src.stamp.resolved,"emitters":s.ids,
        "evidence":"offline_projection","history_ticks":history,
        "note":"Near-tier birth centers. Faded earlier dust uses predicted survival and estimated vertical drift. No game textures, occlusion or shaders.",
        "width":width,"height":height,"panels":panels,"image_png":base64(&png)}),
    )
}

// One RGB scanline format, no filesystem access or data-dependent dimensions.
fn png(w: usize, h: usize, pixels: &[[u8; 3]]) -> Result<Vec<u8>> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |tag: &[u8; 4], body: &[u8]| -> Result<()> {
        let mut crc = Crc::new();
        crc.update(tag);
        crc.update(body);
        out.extend(u32::try_from(body.len())?.to_be_bytes());
        out.extend(tag);
        out.extend(body);
        out.extend(crc.sum().to_be_bytes());
        Ok(())
    };
    let mut header = Vec::with_capacity(13);
    header.extend(u32::try_from(w)?.to_be_bytes());
    header.extend(u32::try_from(h)?.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &header)?;
    let mut data = ZlibEncoder::new(Vec::new(), Compression::fast());
    for row in pixels.chunks_exact(w) {
        data.write_all(&[0])?;
        data.write_all(row.as_flattened())?;
    }
    chunk(b"IDAT", &data.finish().context("encode preview")?)?;
    chunk(b"IEND", &[])?;
    Ok(out)
}

fn base64(bytes: &[u8]) -> String {
    const SYMBOLS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for block in bytes.chunks(3) {
        let bits = block
            .iter()
            .enumerate()
            .fold(0usize, |n, (i, b)| n | (usize::from(*b) << (16 - i * 8)));
        for i in 0..4 {
            out.push(if i > block.len() {
                '='
            } else {
                SYMBOLS[(bits >> (18 - i * 6)) & 63] as char
            });
        }
    }
    out
}

#[test]
fn image_encoding_keeps_base64_padding() {
    assert_eq!(base64(b"M"), "TQ==");
    assert_eq!(base64(b"MC"), "TUM=");
    assert_eq!(base64(b"MCFX"), "TUNGWA==");
}
