//! Geometry only. No renderer, scripts, fonts, external resources or file references.
use anyhow::{Context, Result, bail, ensure};
use roxmltree::{Document, Node, ParsingOptions};
use serde_json::{Value, json};
use svgtypes::{SimplePathSegment as Segment, SimplifyingPathParser, Transform as T, ViewBox};

type P = [f64; 2];
const MAX_SEGMENTS: usize = 100_000;
fn point(t: T, [x, y]: P) -> P {
    [t.a * x + t.c * y + t.e, t.b * x + t.d * y + t.f]
}
fn compose(a: T, b: T) -> T {
    let [x, y] = point(a, [b.e, b.f]);
    T::new(
        a.a * b.a + a.c * b.b,
        a.b * b.a + a.d * b.b,
        a.a * b.c + a.c * b.d,
        a.b * b.c + a.d * b.d,
        x,
        y,
    )
}
fn distance(a: P, b: P) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
fn mid(a: P, b: P) -> P {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}
fn measure(node: Node, key: &str) -> Result<f64> {
    let raw = node.attribute(key).unwrap_or("0").trim();
    let v: f64 = raw
        .strip_suffix("px")
        .unwrap_or(raw)
        .parse()
        .with_context(|| format!("请将 {key} 转为数值或 px"))?;
    ensure!(v.is_finite() && v.abs() <= 1e9, "SVG 数值超限");
    Ok(v)
}
fn commands(node: Node) -> Result<String> {
    let num = |key| measure(node, key);
    Ok(match node.tag_name().name() {
        "path" => node.attribute("d").context("SVG path 缺少 d")?.to_owned(),
        "circle" | "ellipse" => {
            let (cx, cy) = (num("cx")?, num("cy")?);
            let (rx, ry) = if node.has_tag_name("circle") {
                (num("r")?, num("r")?)
            } else {
                (num("rx")?, num("ry")?)
            };
            ensure!(rx > 0. && ry > 0., "SVG 半径需为正");
            format!(
                "M {} {cy} A {rx} {ry} 0 1 1 {} {cy} A {rx} {ry} 0 1 1 {} {cy} Z",
                cx - rx,
                cx + rx,
                cx - rx
            )
        }
        "rect" => {
            let (x, y, w, h) = (num("x")?, num("y")?, num("width")?, num("height")?);
            ensure!(
                w > 0. && h > 0. && num("rx")? == 0. && num("ry")? == 0.,
                "圆角或空矩形请先转换为路径"
            );
            format!("M {x} {y} h {w} v {h} h -{w} Z")
        }
        "line" => format!(
            "M {} {} L {} {}",
            num("x1")?,
            num("y1")?,
            num("x2")?,
            num("y2")?
        ),
        "polygon" | "polyline" => {
            let coords =
                svgtypes::NumberListParser::from(node.attribute("points").context("缺少 points")?)
                    .collect::<Result<Vec<_>, _>>()?;
            ensure!(
                coords.len() >= 4 && coords.len().is_multiple_of(2),
                "SVG 顶点需成对"
            );
            let mut s = String::from("M");
            for v in coords {
                s.push_str(&format!(" {v}"));
            }
            if node.has_tag_name("polygon") {
                s.push('Z');
            }
            s
        }
        other => bail!("暂不支持 SVG 元素 <{other}>，请先转换为普通路径"),
    })
}

#[derive(Default)]
struct Contour {
    points: Vec<P>,
    lengths: Vec<f64>,
    closed: bool,
}
impl Contour {
    fn length(&self) -> f64 {
        self.lengths.last().copied().unwrap_or_default()
    }
    fn add(&mut self, p: P, budget: &mut usize) -> Result<()> {
        ensure!(
            p.iter().all(|v| v.is_finite() && v.abs() < 1e6),
            "SVG 路径坐标异常"
        );
        let d = self.points.last().map_or(0., |&a| distance(a, p));
        if d == 0. && !self.points.is_empty() {
            return Ok(());
        }
        ensure!(*budget > 0, "SVG 超过 {MAX_SEGMENTS} 个细分点，请先简化");
        *budget -= 1;
        self.lengths.push(self.length() + d);
        self.points.push(p);
        Ok(())
    }
    fn curve(&mut self, p: [P; 4], depth: u8, budget: &mut usize) -> Result<()> {
        let [a, b, c, d] = p;
        let err = distance(a, b) + distance(b, c) + distance(c, d) - distance(a, d);
        ensure!(err.is_finite(), "SVG 曲线坐标无效");
        if depth >= 14 || err < 0.000002 {
            return self.add(d, budget);
        }
        let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
        let (abc, bcd) = (mid(ab, bc), mid(bc, cd));
        let center = mid(abc, bcd);
        self.curve([a, ab, abc, center], depth + 1, budget)?;
        self.curve([center, bcd, cd, d], depth + 1, budget)
    }
    fn count(&self, density: f64) -> usize {
        let segments = (self.length() * density).ceil().clamp(1., 16385.) as usize;
        if self.closed {
            segments.max(3)
        } else {
            segments + 1
        }
    }
    fn sample(&self, d: f64) -> P {
        let i = self
            .lengths
            .partition_point(|&v| v < d)
            .clamp(1, self.points.len() - 1);
        let t = (d - self.lengths[i - 1]) / (self.lengths[i] - self.lengths[i - 1]);
        std::array::from_fn(|k| self.points[i - 1][k] * (1. - t) + self.points[i][k] * t)
    }
}

pub(super) struct Drawing {
    pub name: String,
    pub width: f64,
    pub spacing: f64,
    pub vertical: bool,
    paths: Vec<Contour>,
}
impl Drawing {
    fn path(&mut self, data: &str, t: T, budget: &mut usize) -> Result<()> {
        let mut path = Contour::default();
        let xy = |x, y| point(t, [x, y]);
        for segment in SimplifyingPathParser::from(data) {
            let last = path.points.last().copied();
            match segment? {
                Segment::MoveTo { x, y } => {
                    if path.length() > 0. {
                        self.paths.push(std::mem::take(&mut path));
                    } else {
                        path = Contour::default();
                    }
                    path.add(xy(x, y), budget)?;
                }
                Segment::LineTo { x, y } => path.add(xy(x, y), budget)?,
                Segment::CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    path.curve(
                        [
                            last.context("曲线缺少起点")?,
                            xy(x1, y1),
                            xy(x2, y2),
                            xy(x, y),
                        ],
                        0,
                        budget,
                    )?;
                }
                Segment::Quadratic { x1, y1, x, y } => {
                    let a = last.context("曲线缺少起点")?;
                    let b = xy(x1, y1);
                    let c = xy(x, y);
                    let handle = |p: P| std::array::from_fn(|i| (p[i] + 2. * b[i]) / 3.);
                    path.curve([a, handle(a), handle(c), c], 0, budget)?;
                }
                Segment::ClosePath => {
                    let p = *path.points.first().context("闭合路径缺少起点")?;
                    path.add(p, budget)?;
                    path.closed = true;
                }
            }
        }
        if path.length() > 0. {
            self.paths.push(path);
        }
        Ok(())
    }
    pub fn parse(data: &[u8], name: String) -> Result<Self> {
        ensure!(data.len() <= 2_000_000, "SVG 超过 2 MB");
        let text = std::str::from_utf8(data)?;
        let doc = Document::parse_with_options(
            text,
            ParsingOptions {
                nodes_limit: 20_000,
                allow_dtd: false,
                ..Default::default()
            },
        )?;
        let root = doc.root_element();
        ensure!(root.has_tag_name("svg"), "需要 SVG 根元素");
        let area = if let Some(view) = root.attribute("viewBox") {
            view.parse::<ViewBox>()?
        } else {
            ViewBox::new(0., 0., measure(root, "width")?, measure(root, "height")?)
        };
        let edge = area.w.max(area.h);
        ensure!(
            edge.is_finite() && area.w > 0. && area.h > 0.,
            "请提供有效的 viewBox 或宽高"
        );
        let base = T::new(
            1. / edge,
            0.,
            0.,
            1. / edge,
            -(area.x + area.w / 2.) / edge,
            -(area.y + area.h / 2.) / edge,
        );
        let mut drawing = Self {
            name,
            width: 5.,
            spacing: 0.09,
            vertical: false,
            paths: vec![],
        };
        let mut budget = MAX_SEGMENTS;
        let mut stack = vec![(root, base)];
        while let Some((node, mut t)) = stack.pop() {
            for a in node.attributes() {
                let k = a.name();
                let value = a.value().to_lowercase();
                ensure!(
                    !k.starts_with("on")
                        && !matches!(
                            k,
                            "href"
                                | "filter"
                                | "clip-path"
                                | "mask"
                                | "display"
                                | "visibility"
                                | "transform-origin"
                        )
                        && !value.contains("url("),
                    "SVG 含不支持的属性 {k}，请转为静态路径"
                );
                if k == "style" {
                    ensure!(
                        value.split(';').all(|prop| {
                            let k = prop.split(':').next().unwrap_or_default().trim();
                            k.is_empty()
                                || k.starts_with("stroke")
                                || k.starts_with("fill")
                                || k == "opacity"
                        }),
                        "SVG 样式包含非轮廓信息，请先转为路径"
                    );
                }
            }
            if let Some(raw) = node.attribute("transform") {
                t = compose(t, raw.parse::<T>()?);
            }
            if node == root || node.has_tag_name("g") {
                stack.extend(
                    node.children()
                        .rev()
                        .filter(|n| n.is_element())
                        .map(|n| (n, t)),
                );
            } else if !matches!(node.tag_name().name(), "title" | "desc") {
                drawing.path(&commands(node)?, t, &mut budget)?;
            }
        }
        ensure!(!drawing.paths.is_empty(), "SVG 中没有可用轮廓");
        Ok(drawing)
    }
    pub fn count(&self) -> usize {
        self.paths
            .iter()
            .map(|p| p.count(self.width / self.spacing))
            .sum()
    }
    pub fn source(&self) -> Result<Value> {
        ensure!(self.count() <= 16384, "点数超过 16384，请增大点距");
        let mut points = Vec::with_capacity(self.count());
        for path in &self.paths {
            let n = path.count(self.width / self.spacing);
            for i in 0..n {
                let d = path.length() * i as f64 / (if path.closed { n } else { n - 1 }) as f64;
                let [x, y] = path.sample(d).map(|v| v * self.width);
                let position = if self.vertical {
                    [x, -y, 0.]
                } else {
                    [x, 0., y]
                };
                points.push(json!({"position":position}));
            }
        }
        Ok(json!({"type":"points","points":points,
            "provenance":{"name":self.name,"format":"svg","settings":{"mode":"outline","span":self.width,"spacing":self.spacing,"plane":if self.vertical{"xy"}else{"xz"}}}}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(text: &str) -> Result<Drawing> {
        Drawing::parse(text.as_bytes(), "test.svg".into())
    }
    #[test]
    fn transformed_paths_and_disjoint_subpaths() -> Result<()> {
        let mut d = read(
            r#"<svg viewBox="0 0 100 50"><g transform="translate(10 0)"><path transform="scale(2)" d="M0 0h20 M20 20h20"/></g></svg>"#,
        )?;
        d.spacing = 1.;
        assert_eq!(d.paths.len(), 2);
        assert_eq!(d.count(), 6);
        let source = d.source()?;
        assert_eq!(source["points"][0]["position"], json!([-2., 0., -1.25]));
        assert_eq!(source["points"][2]["position"], json!([0., 0., -1.25]));
        d.vertical = true;
        assert_eq!(d.source()?["points"][0]["position"], json!([-2., 1.25, 0.]));
        Ok(())
    }
    #[test]
    fn shipped_svg_is_self_contained_after_compile() -> Result<()> {
        let d = Drawing::parse(
            include_bytes!("../../../examples/rune.svg"),
            "rune.svg".into(),
        )?;
        let mut doc: Value = serde_json::from_slice(&super::super::new_project())?;
        doc["emitters"][0]["source"] = d.source()?;
        let encoded = serde_json::to_vec(&doc)?;
        let compiled = mcfx::pack::compile(&encoded, "rune")?;
        assert_eq!(compiled.stats["peak_sites"], d.count());
        assert!(d.count() > 200);
        Ok(())
    }
    #[test]
    fn svg_curves_and_limits() -> Result<()> {
        let mut d = read(
            r#"<svg width="10" height="10"><circle cx="5" cy="5" r="4"/><path d="M 0 0 C 5 5 5 10 5 5 Q 9 9 10 10"/></svg>"#,
        )?;
        assert!((d.paths[0].length() - std::f64::consts::TAU * 0.4).abs() < 0.002);
        let p = d.source()?;
        assert_ne!(
            p["points"][0],
            p["points"][d.paths[0].count(d.width / d.spacing) - 1]
        );
        d.spacing = 0.0001;
        assert!(d.source().is_err());
        for bad in [
            r#"<script/>"#,
            r#"<image href="file.jpg"/>"#,
            r#"<path onclick="x" d="M0 0L1 1"/>"#,
            r#"<text>glyph</text>"#,
        ] {
            assert!(read(&format!(r#"<svg viewBox="0 0 10 10">{bad}</svg>"#)).is_err());
        }
        Ok(())
    }
}
