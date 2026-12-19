//! Preview-only, bounded local reads. No resource extraction, search paths or
//! serialization. Only the active session owns the decoded texture.
use anyhow::{Context, Result, bail, ensure};
use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, pos2};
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
type Frames = [Vec<ColorImage>; 2];

pub(super) struct Atlas {
    pub texture: TextureHandle,
    pub local: bool,
    pub name: String,
    frames: [Vec<Rect>; 2],
}
impl Atlas {
    pub fn uv(&self, rod: bool, age: usize, life: usize) -> Rect {
        let rects = &self.frames[usize::from(rod)];
        rects[age * (rects.len() - 1) / life.max(1)]
    }
    pub fn upload(ctx: &egui::Context, source: Option<Source>) -> Self {
        let local = source.is_some();
        let (name, images) = source
            .unwrap_or_else(|| ("程序材质".into(), [vec![sprite(false)], vec![sprite(true)]]));
        let tile = images
            .iter()
            .flatten()
            .flat_map(|im| im.size)
            .max()
            .unwrap();
        let size = tile * 6;
        let mut image = ColorImage::filled([size; 2], Color32::TRANSPARENT);
        let mut slot = 0;
        let frames = images.map(|frames| {
            frames
                .into_iter()
                .map(|im| {
                    let (x, y) = (tile * (slot % 6), tile * (slot / 6));
                    slot += 1;
                    let [w, h] = im.size;
                    for row in 0..h {
                        let start = (row + y) * size + x;
                        image.pixels[start..start + w]
                            .copy_from_slice(&im.pixels[row * w..(row + 1) * w]);
                    }
                    let uv = |x, y| pos2(x as f32 / size as f32, y as f32 / size as f32);
                    Rect::from_min_max(uv(x, y), uv(x + w, y + h))
                })
                .collect()
        });
        Self {
            texture: ctx.load_texture("preview.material", image, TextureOptions::NEAREST),
            name,
            local,
            frames,
        }
    }
}
fn sprite(rod: bool) -> ColorImage {
    // Analytic soft discs and four-point stars. No game artwork is included.
    let mut image = ColorImage::filled([32, 32], Color32::TRANSPARENT);
    for (i, c) in image.pixels.iter_mut().enumerate() {
        let x = ((i % 32) as f32 - 15.5).abs() / 16.;
        let y = ((i / 32) as f32 - 15.5).abs() / 16.;
        let r2 = x * x + y * y;
        let a = if rod {
            (-r2 * 4.).exp() * 0.38
                + (-r2 * 24.).exp()
                + ((1. - x.max(y)) * 1.2 - x.min(y) * 8.).max(0.).powi(2)
        } else {
            (1. - r2).max(0.).powi(3) * 0.52 + (1. - r2 * 5.).clamp(0., 1.)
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
fn pack(r: impl Read + Seek) -> Result<Frames> {
    let mut zip = ZipArchive::new(r)?;
    let mut images: Frames = Default::default();
    for (i, (name, prefix)) in [("dust", "generic"), ("end_rod", "glitter")]
        .into_iter()
        .enumerate()
    {
        let meta = format!("assets/minecraft/particles/{name}.json");
        let names: Vec<String> = match entry(&mut zip, &meta)? {
            Some(data) => {
                #[derive(serde::Deserialize)]
                struct Sequence {
                    textures: Vec<String>,
                }
                serde_json::from_slice::<Sequence>(&data)?.textures
            }
            // Resource packs can override sprites without replacing the sequence.
            None => (0..8)
                .rev()
                .map(|i| format!("minecraft:{prefix}_{i}"))
                .collect(),
        };
        ensure!(
            (1..=FRAMES).contains(&names.len()),
            "每种粒子需要 1 到 16 帧"
        );
        for key in names {
            let (namespace, file) = key.split_once(':').unwrap_or(("minecraft", &key));
            ensure!(
                !namespace.is_empty()
                    && !namespace.contains('/')
                    && !key.contains("..")
                    && key.bytes().all(|b| b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || b"_-./:".contains(&b)),
                "无效的贴图路径"
            );
            let path = format!("assets/{namespace}/textures/particle/{file}.png");
            if let Some(bytes) = entry(&mut zip, &path)? {
                images[i].push(png_image(bytes).with_context(|| path)?);
            }
        }
    }
    ensure!(
        images.iter().any(|f| !f.is_empty()),
        "未找到 dust 或 end_rod 的粒子贴图"
    );
    for (i, set) in images.iter_mut().enumerate() {
        if set.is_empty() {
            set.push(sprite(i == 1));
        }
    }
    Ok(images)
}
pub(super) fn load(path: &Path) -> Result<Source> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= 128 << 20,
        "需要 128 MiB 以内的普通文件"
    );
    let frames = match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => {
            let image = png_image(bounded(file)?)?;
            [vec![image.clone()], vec![image]]
        }
        "zip" | "jar" => pack(std::io::BufReader::new(file))?,
        _ => bail!("请拖入 PNG、资源包 ZIP 或本地客户端 JAR"),
    };
    Ok((
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        frames,
    ))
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
        assert_eq!(images[1], vec![sprite(true)]);
        let c = egui::Context::default();
        let atlas = Atlas::upload(&c, Some(("demo".into(), images)));
        assert_ne!(atlas.uv(false, 0, 9), atlas.uv(false, 9, 9));
        assert_eq!(atlas.uv(true, 0, 60), atlas.uv(true, 60, 60));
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
