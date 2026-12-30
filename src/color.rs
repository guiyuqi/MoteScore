//! RGB components are normalized sRGB. The perceptual coordinates used for
//! comparisons and paint interpolation are OKLab (D65), never serialized to MC.
use serde::{Deserialize, Serialize};

pub type Rgb = [f64; 3];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    #[default]
    Ink,
    Paper,
    Grove,
}
impl Backdrop {
    pub const ALL: [Self; 3] = [Self::Ink, Self::Paper, Self::Grove];
    pub fn rgb(self) -> Rgb {
        match self {
            Self::Ink => [0.055, 0.065, 0.085],
            Self::Paper => [0.92, 0.90, 0.84],
            Self::Grove => [0.29, 0.40, 0.23],
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Ink => "暗场",
            Self::Paper => "浅色",
            Self::Grove => "林地",
        }
    }
}

pub fn oklab(rgb: Rgb) -> Rgb {
    let [r, g, b] = rgb.map(|x| {
        let v = x.clamp(0., 1.);
        if v <= 0.04045 {
            v / 12.92
        } else {
            libm::pow((v + 0.055) / 1.055, 2.4)
        }
    });
    let l = libm::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    let m = libm::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    let s = libm::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}

pub fn srgb([l, a, b]: Rgb) -> Rgb {
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z,
    ]
    .map(|v| {
        if v <= 0.0031308 {
            (12.92 * v).max(0.)
        } else {
            (1.055 * libm::pow(v, 1. / 2.4) - 0.055).min(1.)
        }
    })
}
pub fn difference(a: Rgb, b: Rgb) -> f64 {
    libm::sqrt((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalized_d65_primaries_and_greys() {
        let red = oklab([1., 0., 0.]);
        assert!(difference(red, [0.62795536, 0.22486306, 0.12584630]) < 1e-7);
        for c in [
            [1., 0., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [0.; 3],
            [1.; 3],
            [0.17, 0.4, 0.82],
            [0.04045; 3],
        ] {
            assert!(difference(srgb(oklab(c)), c) < 2e-6, "{c:?}");
        }
    }
}
