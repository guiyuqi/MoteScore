//! Preview-only, bounded local reads. No resource extraction, search paths or
//! serialization. Only the active session owns the decoded texture.
use anyhow::{Context, Result, bail, ensure};
use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, pos2};
use mcfx::particle::{BLOCKS, ITEMS, Kind, Params, catalog};
use std::{
    fs::File,
    io::{Cursor, Read, Seek},
    path::Path,
};
use zip::{ZipArchive, result::ZipError};

const LIMIT: u64 = 1 << 20;
const DIM: usize = 256;
const FRAMES: usize = 16;
pub(super) type Source = (String, Frames);
type Frames = Vec<Vec<ColorImage>>;

pub(super) struct Atlas {
    pub texture: TextureHandle,
    pub name: String,
    frames: Vec<Vec<Rect>>,
    custom: Vec<bool>,
}
impl Atlas {
    pub fn tile(&self, kind: Kind, params: Params) -> (usize, bool) {
        if let Params::Resource(id) = params
            && let Some(i) = BLOCKS.iter().chain(ITEMS).position(|&s| s == id)
            && self.custom.get(Kind::ALL.len() + i) == Some(&true)
        {
            return (Kind::ALL.len() + i, true);
        }
        (kind as usize, self.custom[kind as usize])
    }
    pub fn uv(&self, slot: usize, age: usize, life: usize) -> Rect {
        let frames = &self.frames[slot];
        frames[age.min(life) * (frames.len() - 1) / life.max(1)]
    }
    pub fn upload(ctx: &egui::Context, source: Option<Source>) -> Self {
        let (name, mut images) =
            source.unwrap_or_else(|| ("程序材质".to_string(), vec![vec![]; Kind::ALL.len()]));
        let custom = images.iter().map(|s| !s.is_empty()).collect();
        for &kind in Kind::ALL {
            let set = &mut images[kind as usize];
            if set.is_empty() {
                set.push(sprite(kind));
            }
        }
        let slots = images.iter().map(Vec::len).sum::<usize>();
        let columns = (slots as f32).sqrt().ceil() as usize;
        // 20 types x 16 frames, with a single bounded GPU upload.
        let tile = images
            .iter()
            .flatten()
            .map(|im| im.width())
            .max()
            .unwrap()
            .min(2048 / columns);
        let size = tile * columns;
        let mut image = ColorImage::filled([size; 2], Color32::TRANSPARENT);
        let mut slot = 0;
        let frames = images
            .into_iter()
            .map(|images| {
                images
                    .into_iter()
                    .map(|im| {
                        let (x, y) = (tile * (slot % columns), tile * (slot / columns));
                        slot += 1;
                        let w = tile.min(im.width());
                        for row in 0..w {
                            for col in 0..w {
                                image[(x + col, y + row)] =
                                    im[(col * im.width() / w, row * im.height() / w)];
                            }
                        }
                        let uv = |x, y| pos2(x as f32 / size as f32, y as f32 / size as f32);
                        Rect::from_min_max(uv(x, y), uv(x + w, y + w))
                    })
                    .collect()
            })
            .collect();
        Self {
            texture: ctx.load_texture("preview.material", image, TextureOptions::NEAREST),
            name,
            frames,
            custom,
        }
    }
}
// Original procedural fallbacks. Files from local packs never enter documents.
pub(super) fn sprite(kind: Kind) -> ColorImage {
    use Kind::*;
    let mut image = ColorImage::filled([32, 32], Color32::TRANSPARENT);
    for (i, c) in image.pixels.iter_mut().enumerate() {
        let x = ((i % 32) as f32 - 15.5) / 16.;
        let y = ((i / 32) as f32 - 15.5) / 16.;
        let r = x * x + y * y;
        let star = ((1. - x.abs().max(y.abs())) * 1.2 - x.abs().min(y.abs()) * 8.)
            .max(0.)
            .powi(2);
        let a = match kind {
            EndRod | Spark | Flash => (-r * 4.).exp() * 0.38 + (-r * 24.).exp() + star,
            Crit | Enchanted => {
                if (x.abs() - y.abs()).abs() < 0.15 && r < 0.79 {
                    1.
                } else {
                    (-r * 5.).exp()
                }
            }
            Snow => {
                let branches = (y.atan2(x) * 3.).sin().abs();
                ((0.16 - branches * r.sqrt()) * 9.).clamp(0., 1.) * (1. - r * r).max(0.)
            }
            Flame | Soul | SmallFlame => {
                let w = (0.55 + 0.36 * y).max(0.08);
                (1. - ((x + 0.14 * (y * 5.).sin()) / w).powi(2) - y * y)
                    .max(0.)
                    .sqrt()
            }
            Sweep => (1. - (r - 0.63).abs() * 7.).max(0.) * (0.5 - 0.64 * y).max(0.),
            Block | Item => {
                if x.abs() < 0.74 && y.abs() < 0.75 {
                    0.88 + x * 0.16
                } else {
                    0.
                }
            }
            Cloud | Smoke | WhiteSmoke | LargeSmoke | Poof => {
                (1. - r).max(0.).powf(1.5) * (0.53 + 0.13 * (7. * x + 5. * y).sin())
            }
            _ => (1. - r).max(0.).powi(3) * 0.52 + (1. - r * 5.).clamp(0., 1.),
        };
        *c = Color32::from_white_alpha((a * 255.) as u8);
    }
    image
}
fn png_image(data: Vec<u8>) -> Result<ColorImage> {
    let mut dec = png::Decoder::new(Cursor::new(data));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    dec.set_limits(png::Limits { bytes: 4 << 20 });
    let mut reader = dec.read_info()?;
    let info = reader.info();
    ensure!(
        info.width <= DIM as u32 && info.height <= DIM as u32 && info.width == info.height,
        "需要 256 × 256 以内的方形 PNG"
    );
    let mut buf = vec![0; reader.output_buffer_size().context("PNG 尺寸超限")?];
    let frame = reader.next_frame(&mut buf)?;
    use png::ColorType::*;
    let mut rgba = Vec::new();
    for px in buf[..frame.buffer_size()].chunks_exact(frame.color_type.samples()) {
        rgba.extend_from_slice(&match frame.color_type {
            Rgba => [px[0], px[1], px[2], px[3]],
            Rgb => [px[0], px[1], px[2], 255],
            Grayscale => [px[0], px[0], px[0], 255],
            GrayscaleAlpha => [px[0], px[0], px[0], px[1]],
            Indexed => bail!("无法解码调色板"),
        });
    }
    Ok(ColorImage::from_rgba_unmultiplied(
        [frame.width as usize, frame.height as usize],
        &rgba,
    ))
}
fn bounded(r: impl Read) -> Result<Vec<u8>> {
    let mut buf = vec![];
    r.take(LIMIT + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() as u64 <= LIMIT, "单个材质文件不能超过 1 MiB");
    Ok(buf)
}
fn entry<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Result<Option<Vec<u8>>> {
    match zip.by_name(name) {
        Ok(file) => {
            ensure!(
                file.size() <= LIMIT && file.compressed_size() <= 2 * LIMIT,
                "资源包条目太大"
            );
            Ok(Some(bounded(file)?))
        }
        Err(ZipError::FileNotFound) => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn stack<R: Read + Seek>(archives: &mut [ZipArchive<R>]) -> Result<Frames> {
    let mut read = |name: &str| -> Result<Option<Vec<u8>>> {
        for zip in archives.iter_mut().rev() {
            if let Some(data) = entry(zip, name)? {
                return Ok(Some(data));
            }
        }
        Ok(None)
    };
    let mut images = vec![vec![]; Kind::ALL.len()];
    let mut pixels = 0;
    for &kind in Kind::ALL {
        let name = &kind.id()[10..];
        let meta = format!("assets/minecraft/particles/{name}.json");
        let names: Vec<String> = match read(&meta)? {
            Some(data) => {
                #[derive(serde::Deserialize)]
                struct Sequence {
                    #[serde(default)]
                    textures: Vec<String>,
                }
                serde_json::from_slice::<Sequence>(&data)?.textures
            }
            None => serde_json::from_value(
                catalog().iter().find(|v| v["id"] == kind.id()).unwrap()["textures"].clone(),
            )?,
        };
        ensure!(names.len() <= FRAMES, "每种粒子最多 16 帧");
        for key in names {
            let (namespace, file) = key.split_once(':').unwrap_or(("minecraft", &key));
            ensure!(
                !namespace.is_empty()
                    && !namespace.contains('/')
                    && !key.contains("..")
                    && !file.contains(':')
                    && key.bytes().all(|b| b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || b"_-./:".contains(&b)),
                "无效的贴图路径"
            );
            let path = format!("assets/{namespace}/textures/particle/{file}.png");
            if let Some(data) = read(&path)? {
                let image = png_image(data).with_context(|| path)?;
                pixels += image.pixels.len();
                ensure!(pixels <= 8 * 1024 * 1024, "解码贴图总量超过 32 MiB");
                images[kind as usize].push(image);
            }
        }
    }
    // These simple preset models have a known flat source texture. Never
    // traverse arbitrary client models or material paths from documents.
    for (group, keys) in [("block", BLOCKS), ("item", ITEMS)] {
        for &id in keys {
            let file = if id == "minecraft:snow_block" {
                "snow"
            } else {
                &id[10..]
            };
            let path = format!("assets/minecraft/textures/{group}/{file}.png");
            let mut set = vec![];
            if let Some(data) = read(&path)? {
                let image = png_image(data).with_context(|| path)?;
                pixels += image.pixels.len();
                ensure!(pixels <= 8 * 1024 * 1024, "解码贴图总量超过 32 MiB");
                set.push(image);
            }
            images.push(set);
        }
    }
    ensure!(
        images.iter().any(|v| !v.is_empty()),
        "没有找到支持的粒子贴图"
    );
    Ok(images)
}
#[cfg(test)]
fn pack(r: impl Read + Seek) -> Result<Frames> {
    stack(&mut [ZipArchive::new(r)?])
}

pub(super) fn load(paths: &[std::path::PathBuf]) -> Result<Source> {
    ensure!(
        (1..=4).contains(&paths.len()),
        "每次可拖入一张 PNG 或 1 到 4 个材质包"
    );
    let mut archives = vec![];
    for path in paths {
        let file = File::open(path)?;
        let meta = file.metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= 128 << 20,
            "需要 128 MiB 以内的普通文件"
        );
        match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "png" if paths.len() == 1 => {
                let image = png_image(bounded(file)?)?;
                return Ok((basename(path), vec![vec![image]; Kind::ALL.len()]));
            }
            "zip" | "jar" => archives.push(ZipArchive::new(std::io::BufReader::new(file))?),
            _ => bail!("请拖入单张 PNG，或同时拖入资源包 ZIP 和本地客户端 JAR"),
        }
    }
    let sets = stack(&mut archives)?;
    let mut n = sets[..Kind::ALL.len()]
        .iter()
        .filter(|s| !s.is_empty())
        .count();
    let part = &sets[Kind::ALL.len()..];
    for (k, group) in [
        (Kind::Block, &part[..BLOCKS.len()]),
        (Kind::Item, &part[BLOCKS.len()..]),
    ] {
        if sets[k as usize].is_empty() && group.iter().any(|s| !s.is_empty()) {
            n += 1;
        }
    }
    Ok((
        format!(
            "{} · {} 类",
            paths
                .iter()
                .map(|p| basename(p))
                .collect::<Vec<_>>()
                .join(" → "),
            n
        ),
        sets,
    ))
}
fn basename(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn png(size: u32) -> Result<Vec<u8>> {
        let mut data = vec![];
        let mut encoder = png::Encoder::new(&mut data, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        {
            let mut output = encoder.write_header()?;
            output.write_image_data(&[37, 144, 216, 255].repeat((size * size) as usize))?;
        }
        Ok(data)
    }
    fn sample(texture: &str) -> Result<Cursor<Vec<u8>>> {
        let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("assets/minecraft/particles/dust.json", opt)?;
        write!(zip, "{}", serde_json::json!({"textures":[texture,texture]}))?;
        zip.start_file("assets/demo/textures/particle/nebula.png", opt)?;
        zip.write_all(&png(2)?)?;
        zip.start_file("../never-read.txt", opt)?;
        zip.write_all(b"ignored")?;
        Ok(zip.finish()?)
    }
    #[test]
    fn read_only_sprite_list_uses_namespace_and_fallback() -> Result<()> {
        let images = pack(sample("demo:nebula")?)?;
        assert_eq!(images[0].len(), 2);
        assert_eq!(images[0][0].pixels[2], Color32::from_rgb(37, 144, 216));
        assert!(images[1].is_empty());
        let c = egui::Context::default();
        let atlas = Atlas::upload(&c, Some(("demo".into(), images)));
        assert_ne!(
            atlas.uv(Kind::Dust as usize, 0, 9),
            atlas.uv(Kind::Dust as usize, 9, 9)
        );
        assert_eq!(
            atlas.uv(Kind::EndRod as usize, 0, 60),
            atlas.uv(Kind::EndRod as usize, 60, 60)
        );
        Ok(())
    }
    #[test]
    fn local_vanilla_and_pack_override() -> Result<()> {
        let Some(jar) = std::env::var_os("MCFX_CLIENT_JAR") else {
            return Ok(());
        };
        let dir = super::super::test_directory("material")?;
        let custom = dir.join("custom.zip");
        std::fs::write(&custom, sample("demo:nebula")?.into_inner())?;
        let (name, frames) = load(&[jar.into(), custom])?;
        assert!(name.ends_with("20 类"), "{name}");
        assert_eq!(frames[0][0].pixels[0], Color32::from_rgb(37, 144, 216));
        assert!(frames[Kind::ALL.len()..].iter().all(|x| !x.is_empty()));
        let atlas = Atlas::upload(&egui::Context::default(), Some((name, frames)));
        for &k in Kind::ALL {
            let p = k
                .resources()
                .first()
                .map_or(Params::Plain, |id| Params::Resource(id));
            assert!(atlas.tile(k, p).1, "{}", k.id());
        }
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn rejects_unsupported_materials_before_upload() -> Result<()> {
        assert!(pack(sample("demo:../secret")?).is_err());
        assert!(pack(sample("demo:nope")?).is_err());
        assert!(pack(Cursor::new(vec![0; 10])).is_err());
        assert!(png_image(png(257)?).is_err());
        assert!(bounded(std::io::repeat(1)).is_err());
        Ok(())
    }
}
