use crate::profile_theme::{ThemeColor, ThemeLook, ThemeStop};
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod layers;
pub use layers::{PatternInk, PatternKind, PhotoFilter, ThemeEffects, ThemePattern, ThemePhoto};

pub const MAX_POINTS: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ThemeArt {
    pub points: Vec<ThemeStop>,
    pub hardness: f64,
    pub transparency: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edges: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<ThemePhoto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<ThemePattern>,
    #[serde(default, skip_serializing_if = "ThemeEffects::is_plain")]
    pub effects: ThemeEffects,
}

impl<'de> Deserialize<'de> for ThemeArt {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::sanitize(&Value::deserialize(deserializer)?)
            .ok_or_else(|| serde::de::Error::custom("theme art needs at least one color point"))
    }
}

fn unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl ThemeArt {
    pub fn sanitize(value: &Value) -> Option<Self> {
        let fields = value.as_object()?;
        let points = fields
            .get("points")?
            .as_array()?
            .iter()
            .filter_map(|point| {
                let number = |key| point.get(key)?.as_f64().filter(|v| v.is_finite());
                let color = point.get("color")?;
                let channel = |key| color.get(key)?.as_f64().filter(|v| v.is_finite()).map(unit);
                Some(ThemeStop {
                    x: unit(number("x")?),
                    y: unit(number("y")?),
                    color: ThemeColor::new(
                        channel("r")?,
                        channel("g")?,
                        channel("b")?,
                        channel("a").unwrap_or(1.0),
                    ),
                })
            })
            .take(MAX_POINTS)
            .collect::<Vec<_>>();
        if points.is_empty() {
            return None;
        }
        let percent = |key, fallback| {
            fields
                .get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .unwrap_or(fallback)
                .clamp(0.0, 100.0)
        };
        Some(Self {
            points,
            photo: fields.get("photo").and_then(ThemePhoto::sanitize),
            pattern: fields.get("pattern").and_then(ThemePattern::sanitize),
            effects: ThemeEffects::sanitize(
                fields.get("effects"),
                fields
                    .get("photo")
                    .and_then(|photo| photo.get("blur"))
                    .and_then(Value::as_f64),
            ),
            hardness: percent("hardness", 10.0),
            transparency: percent("transparency", 0.0),
            edges: fields
                .get("edges")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 20.0)),
        })
    }

    pub fn seeded(look: &ThemeLook, aspect: f64) -> Self {
        Self {
            points: [(0.12, 0.1), (0.88, 0.12), (0.12, 0.9), (0.9, 0.9)]
                .map(|(x, y)| {
                    let [r, g, b] = look.area(x * aspect, y, aspect, 1.0);
                    ThemeStop {
                        x,
                        y,
                        color: ThemeColor::new(r, g, b, 1.0),
                    }
                })
                .to_vec(),
            hardness: 10.0,
            transparency: (1.0 - look.layer_alpha()) * 100.0,
            edges: None,
            photo: None,
            pattern: None,
            effects: ThemeEffects::default(),
        }
    }

    pub fn classic_stops(&self) -> Vec<ThemeStop> {
        let n = self.points.len();
        if n <= 3 {
            return self.points.clone();
        }
        [0, (n - 1) / 2, n - 1].map(|i| self.points[i]).to_vec()
    }

    pub fn sample(&self, x: f64, y: f64, aspect: f64) -> [f64; 4] {
        Prepared::new(self).sample(x, y, aspect)
    }

    pub fn render(&self, width: usize, height: usize) -> Vec<u8> {
        if width == 0
            || height == 0
            || width
                .checked_mul(height)
                .is_none_or(|pixels| pixels > 1_048_576)
        {
            return Vec::new();
        }
        let prepared = Prepared::new(self);
        let aspect = width as f64 / height as f64;
        let mut rgba = vec![0; width * height * 4];
        for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = i % width;
            let y = i / width;
            let color = prepared.sample(
                (x as f64 + 0.5) / width as f64,
                (y as f64 + 0.5) / height as f64,
                aspect,
            );
            let noise = (((x.wrapping_mul(1973) ^ y.wrapping_mul(9277)).wrapping_mul(26699) & 255)
                as f64
                / 255.0
                - 0.5)
                * 0.8;
            for c in 0..3 {
                pixel[c] = (color[c] * color[3] * 255.0 + noise * color[3])
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            pixel[3] = (color[3] * 255.0).round() as u8;
        }
        rgba
    }
}

struct Prepared<'a> {
    art: &'a ThemeArt,
    labs: Vec<[f64; 3]>,
    power: f64,
}

impl<'a> Prepared<'a> {
    fn new(art: &'a ThemeArt) -> Self {
        let h = unit(art.hardness / 100.0);
        Self {
            art,
            labs: art
                .points
                .iter()
                .take(MAX_POINTS)
                .map(|p| lab(p.color.rgb()))
                .collect(),
            power: 0.95 + h * h * 24.0 + h * 2.0,
        }
    }

    fn sample(&self, x: f64, y: f64, aspect: f64) -> [f64; 4] {
        let mut distances = [0.0; MAX_POINTS];
        let mut minimum = f64::INFINITY;
        let aspect = if aspect.is_finite() {
            aspect.max(0.01)
        } else {
            1.0
        };
        for (i, point) in self.art.points.iter().take(MAX_POINTS).enumerate() {
            let dx = (unit(x) - unit(point.x)) * aspect;
            let dy = unit(y) - unit(point.y);
            distances[i] = dx * dx + dy * dy + 0.02;
            minimum = minimum.min(distances[i]);
        }
        let mut sum = [0.0; 4];
        let mut total = 0.0;
        for (i, lab) in self.labs.iter().enumerate() {
            let weight = (minimum / distances[i]).powf(self.power);
            total += weight;
            for c in 0..3 {
                sum[c] += lab[c] * weight;
            }
            sum[3] += unit(self.art.points[i].color.a) * weight;
        }
        if total == 0.0 {
            return [0.0; 4];
        }
        let rgb = rgb([sum[0] / total, sum[1] / total, sum[2] / total]);
        [
            unit(rgb[0]),
            unit(rgb[1]),
            unit(rgb[2]),
            unit(sum[3] / total) * (1.0 - unit(self.art.transparency / 100.0)),
        ]
    }
}

fn lab(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(|v| crate::color::decode(unit(v)));
    let l = (0.4122 * r + 0.5363 * g + 0.0515 * b).cbrt();
    let m = (0.2119 * r + 0.6807 * g + 0.1074 * b).cbrt();
    let s = (0.0883 * r + 0.2817 * g + 0.63 * b).cbrt();
    [
        0.2105 * l + 0.7936 * m - 0.0041 * s,
        1.978 * l - 2.4286 * m + 0.4506 * s,
        0.0259 * l + 0.7828 * m - 0.8087 * s,
    ]
}

fn rgb([a, b, c]: [f64; 3]) -> [f64; 3] {
    let l = (a + 0.3963 * b + 0.2158 * c).powi(3);
    let m = (a - 0.1056 * b - 0.0639 * c).powi(3);
    let s = (a - 0.0895 * b - 1.2915 * c).powi(3);
    [
        4.0767 * l - 3.3077 * m + 0.231 * s,
        -1.2684 * l + 2.6098 * m - 0.3413 * s,
        -0.0042 * l - 0.7034 * m + 1.7076 * s,
    ]
    .map(|v| crate::color::encode(v.clamp(0.0, 1.0)))
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArtSidebar {
    pub fraction: f64,
    pub shade: crate::RgbaColor,
    pub tint: [crate::RgbaColor; 2],
    pub dark_ink: bool,
}

impl ThemeArt {
    pub fn sidebar(
        &self,
        aspect: f64,
        fraction: f64,
        under: f64,
        previous_dark_ink: Option<bool>,
    ) -> ArtSidebar {
        let prepared = Prepared::new(self);
        let fraction = fraction.clamp(0.0, 1.0);
        let mut samples = Vec::with_capacity(85);
        for col in 0..5 {
            for row in 0..17 {
                let c = prepared.sample(col as f64 / 4.0 * fraction, row as f64 / 16.0, aspect);
                samples.push([
                    c[0] * c[3] + under * (1.0 - c[3]),
                    c[1] * c[3] + under * (1.0 - c[3]),
                    c[2] * c[3] + under * (1.0 - c[3]),
                ]);
            }
        }
        let shade_for = |dark_ink: bool| {
            let shade = if dark_ink { 1.0 } else { 0.0 };
            let passes = |alpha: f64| {
                samples.iter().all(|c| {
                    let l = crate::color::unit_relative_luminance(
                        c.map(|v| v * (1.0 - alpha) + shade * alpha),
                    );
                    if dark_ink {
                        (l + 0.05) / 0.05 >= 4.5
                    } else {
                        1.05 / (l + 0.05) >= 4.5
                    }
                })
            };
            if passes(0.0) {
                return 0.0;
            }
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..16 {
                let mid = (lo + hi) / 2.0;
                if passes(mid) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            hi
        };
        let light_shade = shade_for(true);
        let dark_shade = shade_for(false);
        let dark_ink = match previous_dark_ink {
            Some(true) => light_shade <= dark_shade + 0.04,
            Some(false) => light_shade + 0.04 < dark_shade,
            None => light_shade < dark_shade,
        };
        let alpha = if dark_ink { light_shade } else { dark_shade };
        let shade = if dark_ink { 1.0 } else { 0.0 };
        let mut tint = [crate::RgbaColor::WHITE, crate::RgbaColor::BLACK];
        for c in samples {
            let c = c.map(|v| v * (1.0 - alpha) + shade * alpha);
            let c = crate::RgbaColor::new(c[0] as f32, c[1] as f32, c[2] as f32, 1.0);
            if c.luminance() < tint[0].luminance() {
                tint[0] = c;
            }
            if c.luminance() > tint[1].luminance() {
                tint[1] = c;
            }
        }
        ArtSidebar {
            fraction,
            shade: crate::RgbaColor::new(shade as f32, shade as f32, shade as f32, alpha as f32),
            tint,
            dark_ink,
        }
    }
}
