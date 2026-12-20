use serde_json::{Map, Value};

use crate::color::{self, RgbaColor};
use crate::json::js_number;
use crate::profile_theme::{ProfileTheme, ThemeColor, ThemeLook, ThemeStop};

#[derive(Clone, Debug, PartialEq)]
pub struct PagePalette {
    pub url: String,
    pub colors: Vec<RgbaColor>,
    pub colorful: f64,
}

pub const MOST_COLORS: usize = 3;
pub const MOST_SAMPLES: usize = 4096;
pub const LIGHT_LIGHTNESS: f64 = 0.66;
pub const DARK_LIGHTNESS: f64 = 0.30;
pub const LIGHT_MOST_SATURATION: f64 = 0.80;
pub const DARK_MOST_SATURATION: f64 = 0.62;

const HUE_BINS: usize = 36;
const MIN_HUE_GAP_BINS: usize = 3;
const MIN_SATURATION: f64 = 0.22;
const MIN_LIGHTNESS: f64 = 0.10;
const MAX_LIGHTNESS: f64 = 0.94;
const MIDDLE_COLORFUL_SHARE: f64 = 0.015;
const COLORFUL_SHARE_SPREAD: f64 = 4.0;
const MIN_BIN_SHARE: f64 = 0.12;
const BRIGHTNESS_REACH: f64 = 0.5;
const FALLBACK_STOPS: [(f64, f64); MOST_COLORS] = [(0.15, 0.2), (0.85, 0.35), (0.45, 0.9)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageColors {
    pub vividness: f64,
    pub brightness: f64,
    pub sensitivity: f64,
    pub mix: f64,
    pub colors: usize,
    pub fade_ms: f64,
}

impl Default for PageColors {
    fn default() -> Self {
        Self {
            vividness: 100.0,
            brightness: 0.0,
            sensitivity: 50.0,
            mix: 100.0,
            colors: MOST_COLORS,
            fade_ms: crate::motion::PAGE_COLOR_SETTLE_MS as f64,
        }
    }
}

impl PageColors {
    pub const MOST_VIVIDNESS: f64 = 200.0;
    pub const MOST_BRIGHTNESS: f64 = 50.0;
    pub const MOST_FADE_MS: f64 = 2000.0;

    pub fn sanitize(value: &Value) -> Option<Self> {
        let fields = value.as_object()?;
        let base = Self::default();
        let number = |key: &str, fallback: f64, low: f64, high: f64| {
            fields
                .get(key)
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())
                .map_or(fallback, |n| n.clamp(low, high))
        };
        Some(Self {
            vividness: number("vividness", base.vividness, 0.0, Self::MOST_VIVIDNESS),
            brightness: number(
                "brightness",
                base.brightness,
                -Self::MOST_BRIGHTNESS,
                Self::MOST_BRIGHTNESS,
            ),
            sensitivity: number("sensitivity", base.sensitivity, 0.0, 100.0),
            mix: number("mix", base.mix, 0.0, 100.0),
            colors: number("colors", base.colors as f64, 1.0, MOST_COLORS as f64).round() as usize,
            fade_ms: number("fadeMs", base.fade_ms, 0.0, Self::MOST_FADE_MS),
        })
    }

    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("vividness".into(), js_number(self.vividness));
        out.insert("brightness".into(), js_number(self.brightness));
        out.insert("sensitivity".into(), js_number(self.sensitivity));
        out.insert("mix".into(), js_number(self.mix));
        out.insert("colors".into(), Value::from(self.colors));
        out.insert("fadeMs".into(), js_number(self.fade_ms));
        Value::Object(out)
    }

    pub fn least_colorful_share(&self) -> f64 {
        MIDDLE_COLORFUL_SHARE
            * COLORFUL_SHARE_SPREAD.powf((50.0 - self.sensitivity.clamp(0.0, 100.0)) / 50.0)
    }

    pub fn fade(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.fade_ms.clamp(0.0, Self::MOST_FADE_MS) as u64)
    }

    fn toned(&self, color: RgbaColor, lightness: f64, most_saturation: f64) -> ThemeColor {
        let (h, s, _) =
            color::rgb_to_hsl(f64::from(color.r), f64::from(color.g), f64::from(color.b));
        let saturation = (s.min(most_saturation) * self.vividness / 100.0).clamp(0.0, 1.0);
        let lightness = (lightness + self.brightness / 100.0 * BRIGHTNESS_REACH).clamp(0.04, 0.96);
        let (r, g, b) = color::hsl_to_rgb(h, saturation, lightness);
        ThemeColor::new(r, g, b, 1.0)
    }
}

#[derive(Clone, Copy, Default)]
struct Bin {
    weight: f64,
    r: f64,
    g: f64,
    b: f64,
}

pub fn extract(rgba: &[u8], width: u32, height: u32) -> (Vec<RgbaColor>, f64) {
    let pixels = (width as usize).saturating_mul(height as usize);
    if pixels == 0 || rgba.len() < pixels * 4 {
        return (Vec::new(), 0.0);
    }
    let stride = (pixels / MOST_SAMPLES).max(1);
    let mut bins = [Bin::default(); HUE_BINS];
    let mut sampled = 0usize;
    for at in (0..pixels).step_by(stride) {
        let p = &rgba[at * 4..at * 4 + 4];
        sampled += 1;
        if p[3] < 128 {
            continue;
        }
        let (r, g, b) = (
            f64::from(p[0]) / 255.0,
            f64::from(p[1]) / 255.0,
            f64::from(p[2]) / 255.0,
        );
        let (h, s, l) = color::rgb_to_hsl(r, g, b);
        let chroma = s * (1.0 - (2.0 * l - 1.0).abs());
        if s < MIN_SATURATION || !(MIN_LIGHTNESS..=MAX_LIGHTNESS).contains(&l) {
            continue;
        }
        let weight = chroma.max(0.0);
        let bin = &mut bins[((h * HUE_BINS as f64) as usize).min(HUE_BINS - 1)];
        bin.weight += weight;
        bin.r += r * weight;
        bin.g += g * weight;
        bin.b += b * weight;
    }
    let colorful_weight: f64 = bins.iter().map(|bin| bin.weight).sum();
    if sampled == 0 || colorful_weight <= 0.0 {
        return (Vec::new(), 0.0);
    }
    let smoothed: Vec<f64> = (0..HUE_BINS)
        .map(|i| {
            bins[i].weight
                + 0.5 * bins[(i + 1) % HUE_BINS].weight
                + 0.5 * bins[(i + HUE_BINS - 1) % HUE_BINS].weight
        })
        .collect();
    let mut order: Vec<usize> = (0..HUE_BINS).collect();
    order.sort_by(|a, b| smoothed[*b].total_cmp(&smoothed[*a]));
    let strongest = smoothed[order[0]];
    let mut chosen: Vec<usize> = Vec::with_capacity(MOST_COLORS);
    for bin in order {
        if chosen.len() == MOST_COLORS || smoothed[bin] < MIN_BIN_SHARE * strongest {
            break;
        }
        let apart = chosen.iter().all(|&taken| {
            let gap = bin.abs_diff(taken);
            gap.min(HUE_BINS - gap) >= MIN_HUE_GAP_BINS
        });
        if apart {
            chosen.push(bin);
        }
    }
    let colors = chosen
        .into_iter()
        .filter_map(|i| {
            let around = [(i + HUE_BINS - 1) % HUE_BINS, i, (i + 1) % HUE_BINS];
            let weight: f64 = around.iter().map(|&j| bins[j].weight).sum();
            (weight > 0.0).then(|| {
                let sum = |pick: fn(&Bin) -> f64| {
                    around.iter().map(|&j| pick(&bins[j])).sum::<f64>() / weight
                };
                RgbaColor::new(
                    sum(|bin| bin.r) as f32,
                    sum(|bin| bin.g) as f32,
                    sum(|bin| bin.b) as f32,
                    1.0,
                )
            })
        })
        .collect();
    (colors, colorful_weight / sampled as f64)
}

fn mixed(own: ThemeColor, page: ThemeColor, mix: f64) -> ThemeColor {
    let t = (mix / 100.0).clamp(0.0, 1.0);
    let blend = |a: f64, b: f64| a + (b - a) * t;
    ThemeColor::new(
        blend(own.r, page.r),
        blend(own.g, page.g),
        blend(own.b, page.b),
        1.0,
    )
}

fn look_with(
    base: &ThemeLook,
    palette: &[RgbaColor],
    tuning: &PageColors,
    lightness: f64,
    most: f64,
) -> ThemeLook {
    let count = tuning.colors.clamp(1, MOST_COLORS).min(palette.len());
    let stop_count = count.max(2);
    let places: Vec<(f64, f64)> = if base.art.is_none() && base.stops.len() >= stop_count {
        base.stops.iter().map(|stop| (stop.x, stop.y)).collect()
    } else {
        FALLBACK_STOPS.to_vec()
    };
    let stops = places
        .iter()
        .take(stop_count)
        .enumerate()
        .map(|(i, &(x, y))| {
            let page = tuning.toned(palette[i % count], lightness, most);
            let own = base
                .stops
                .get(i % base.stops.len().max(1))
                .map_or(page, |stop| stop.color);
            ThemeStop {
                color: mixed(own, page, tuning.mix),
                x,
                y,
            }
        })
        .collect();
    ThemeLook {
        art: None,
        stops,
        intensity: base.intensity,
        grain: base.grain,
        texture: base.texture,
        translucency: base.translucency,
        angle: base.angle,
    }
}

pub fn recolored(base: Option<&ProfileTheme>, palette: &PagePalette) -> Option<ProfileTheme> {
    let fallback;
    let base = match base {
        Some(base) => base,
        None => {
            fallback = ProfileTheme::starting(*palette.colors.first()?);
            &fallback
        }
    };
    let tuning = base.page_colors.unwrap_or_default();
    if palette.colors.is_empty() || palette.colorful < tuning.least_colorful_share() {
        return None;
    }
    let light = look_with(
        &base.look,
        &palette.colors,
        &tuning,
        LIGHT_LIGHTNESS,
        LIGHT_MOST_SATURATION,
    );
    let dark_base = base.dark.as_ref().unwrap_or(&base.look);
    let dark = look_with(
        dark_base,
        &palette.colors,
        &tuning,
        DARK_LIGHTNESS,
        DARK_MOST_SATURATION,
    );
    Some(ProfileTheme {
        look: light,
        mode: base.mode,
        dark: Some(dark),
        page_colors: None,
    })
}

#[cfg(test)]
#[path = "page_palette_tests.rs"]
mod tests;
