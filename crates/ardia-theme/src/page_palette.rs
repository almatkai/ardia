use serde_json::{Map, Value};

use crate::color::{self, RgbaColor};
use crate::json::js_number;
use crate::profile_theme::{ProfileTheme, ThemeColor, ThemeLook, ThemeStop};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swatch {
    pub color: RgbaColor,
    pub share: f64,
    pub chroma: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageSample {
    pub swatches: Vec<Swatch>,
    pub colorful: f64,
    pub tone: Option<RgbaColor>,
}

impl PageSample {
    pub fn looks_like(&self, other: &PageSample) -> bool {
        let close = |a: &RgbaColor, b: &RgbaColor| {
            (a.r - b.r)
                .abs()
                .max((a.g - b.g).abs())
                .max((a.b - b.b).abs())
                <= SAME_LOOK_REACH
        };
        let tones = match (&self.tone, &other.tone) {
            (Some(a), Some(b)) => close(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let shown = |sample: &PageSample| sample.swatches.len().min(MOST_COLORS);
        tones
            && shown(self) == shown(other)
            && (self.colorful - other.colorful).abs() <= SAME_LOOK_COLORFUL
            && self
                .swatches
                .iter()
                .zip(&other.swatches)
                .take(MOST_COLORS)
                .all(|(a, b)| close(&a.color, &b.color))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PagePalette {
    pub url: String,
    pub sample: PageSample,
}

pub const MOST_COLORS: usize = 3;
pub const MOST_SWATCHES: usize = 6;
pub const MOST_SAMPLES: usize = 4096;
pub const LIGHT_LIGHTNESS: f64 = 0.66;
pub const DARK_LIGHTNESS: f64 = 0.30;
pub const LIGHT_MOST_SATURATION: f64 = 0.80;
pub const DARK_MOST_SATURATION: f64 = 0.62;
pub const NEUTRAL_MOST_SATURATION: f64 = 0.10;

const HUE_BINS: usize = 36;
const MIN_HUE_GAP_BINS: usize = 3;
const MIN_SATURATION: f64 = 0.22;
const MIN_LIGHTNESS: f64 = 0.10;
const MAX_LIGHTNESS: f64 = 0.94;
const MIDDLE_COLORFUL_SHARE: f64 = 0.015;
const COLORFUL_SHARE_SPREAD: f64 = 4.0;
const MAIN_BIN_SHARE: f64 = 0.12;
const LEAST_SWATCH_SHARE: f64 = 0.002;
const ACCENT_LEAST_SHARE: f64 = 0.004;
const TONE_BANDS: usize = 12;
const SAME_LOOK_REACH: f32 = 0.04;
const SAME_LOOK_COLORFUL: f64 = 0.005;
const FALLBACK_STOPS: [(f64, f64); MOST_COLORS] = [(0.15, 0.2), (0.85, 0.35), (0.45, 0.9)];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Main,
    Accent,
    Vivid,
    Mix,
}

impl Focus {
    pub const ALL: [Focus; 4] = [Focus::Main, Focus::Accent, Focus::Vivid, Focus::Mix];

    pub fn key(self) -> &'static str {
        match self {
            Focus::Main => "main",
            Focus::Accent => "accent",
            Focus::Vivid => "vivid",
            Focus::Mix => "mix",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|focus| focus.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageColors {
    pub focus: Focus,
    pub sensitivity: f64,
    pub colors: usize,
    pub fade_ms: f64,
}

impl Default for PageColors {
    fn default() -> Self {
        Self {
            focus: Focus::Main,
            sensitivity: 50.0,
            colors: MOST_COLORS,
            fade_ms: crate::motion::PAGE_COLOR_SETTLE_MS as f64,
        }
    }
}

impl PageColors {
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
            focus: fields
                .get("focus")
                .and_then(Value::as_str)
                .and_then(Focus::from_key)
                .unwrap_or(base.focus),
            sensitivity: number("sensitivity", base.sensitivity, 0.0, 100.0),
            colors: number("colors", base.colors as f64, 1.0, MOST_COLORS as f64).round() as usize,
            fade_ms: number("fadeMs", base.fade_ms, 0.0, Self::MOST_FADE_MS),
        })
    }

    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("focus".into(), Value::from(self.focus.key()));
        out.insert("sensitivity".into(), js_number(self.sensitivity));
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

    pub fn picked(&self, swatches: &[Swatch]) -> Vec<RgbaColor> {
        let strongest = swatches.iter().map(|s| s.share).fold(0.0, f64::max);
        let main: Vec<&Swatch> = swatches
            .iter()
            .filter(|s| s.share >= MAIN_BIN_SHARE * strongest)
            .collect();
        let mut accents: Vec<&Swatch> = swatches
            .iter()
            .skip(1)
            .filter(|s| s.share >= ACCENT_LEAST_SHARE)
            .collect();
        accents.sort_by(|a, b| a.share.total_cmp(&b.share));
        if accents.is_empty() {
            accents = swatches.iter().collect();
        }
        let mut vivid: Vec<&Swatch> = swatches.iter().collect();
        vivid.sort_by(|a, b| b.chroma.total_cmp(&a.chroma));
        let order: Vec<&Swatch> = match self.focus {
            Focus::Main => main,
            Focus::Accent => accents,
            Focus::Vivid => vivid,
            Focus::Mix => {
                let mut mixed = Vec::new();
                for i in 0..swatches.len() {
                    mixed.extend(main.get(i));
                    mixed.extend(accents.get(i));
                }
                mixed
            }
        };
        let mut out: Vec<RgbaColor> = Vec::new();
        for swatch in order {
            if out.len() == self.colors.clamp(1, MOST_COLORS) {
                break;
            }
            if !out.contains(&swatch.color) {
                out.push(swatch.color);
            }
        }
        out
    }
}

fn toned(color: RgbaColor, lightness: f64, most_saturation: f64) -> ThemeColor {
    let (h, s, _) = color::rgb_to_hsl(f64::from(color.r), f64::from(color.g), f64::from(color.b));
    let (r, g, b) = color::hsl_to_rgb(h, s.min(most_saturation), lightness);
    ThemeColor::new(r, g, b, 1.0)
}

#[derive(Clone, Copy, Default)]
struct Bin {
    weight: f64,
    count: f64,
    r: f64,
    g: f64,
    b: f64,
}

impl Bin {
    fn add(&mut self, weight: f64, r: f64, g: f64, b: f64) {
        self.weight += weight;
        self.count += 1.0;
        self.r += r * weight;
        self.g += g * weight;
        self.b += b * weight;
    }

    fn color(bins: &[&Bin]) -> Option<RgbaColor> {
        let weight: f64 = bins.iter().map(|bin| bin.weight).sum();
        (weight > 0.0).then(|| {
            let sum =
                |pick: fn(&Bin) -> f64| bins.iter().map(|bin| pick(bin)).sum::<f64>() / weight;
            RgbaColor::new(
                sum(|bin| bin.r) as f32,
                sum(|bin| bin.g) as f32,
                sum(|bin| bin.b) as f32,
                1.0,
            )
        })
    }
}

pub fn extract(rgba: &[u8], width: u32, height: u32) -> PageSample {
    let pixels = (width as usize).saturating_mul(height as usize);
    if pixels == 0 || rgba.len() < pixels * 4 {
        return PageSample::default();
    }
    let stride = (pixels / MOST_SAMPLES).max(1);
    let mut bins = [Bin::default(); HUE_BINS];
    let mut bands = [Bin::default(); TONE_BANDS];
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
        bands[((l * TONE_BANDS as f64) as usize).min(TONE_BANDS - 1)].add(1.0, r, g, b);
        let chroma = s * (1.0 - (2.0 * l - 1.0).abs());
        if s < MIN_SATURATION || !(MIN_LIGHTNESS..=MAX_LIGHTNESS).contains(&l) {
            continue;
        }
        bins[((h * HUE_BINS as f64) as usize).min(HUE_BINS - 1)].add(chroma.max(0.0), r, g, b);
    }
    let tone = bands
        .iter()
        .max_by(|a, b| a.count.total_cmp(&b.count))
        .and_then(|band| Bin::color(&[band]));
    let colorful_weight: f64 = bins.iter().map(|bin| bin.weight).sum();
    if sampled == 0 || colorful_weight <= 0.0 {
        return PageSample {
            tone,
            ..PageSample::default()
        };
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
    let mut chosen: Vec<usize> = Vec::with_capacity(MOST_SWATCHES);
    for bin in order {
        if chosen.len() == MOST_SWATCHES || smoothed[bin] < LEAST_SWATCH_SHARE * sampled as f64 {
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
    let swatches = chosen
        .into_iter()
        .filter_map(|i| {
            let around = [
                &bins[(i + HUE_BINS - 1) % HUE_BINS],
                &bins[i],
                &bins[(i + 1) % HUE_BINS],
            ];
            let count: f64 = around.iter().map(|bin| bin.count).sum();
            let weight: f64 = around.iter().map(|bin| bin.weight).sum();
            Bin::color(&around).map(|color| Swatch {
                color,
                share: count / sampled as f64,
                chroma: weight / count.max(1.0),
            })
        })
        .collect();
    PageSample {
        swatches,
        colorful: colorful_weight / sampled as f64,
        tone,
    }
}

fn look_with(base: &ThemeLook, page: &[ThemeColor]) -> ThemeLook {
    let stop_count = page.len().max(2);
    let places: Vec<(f64, f64)> = if base.art.is_none() && base.stops.len() >= stop_count {
        base.stops.iter().map(|stop| (stop.x, stop.y)).collect()
    } else {
        FALLBACK_STOPS.to_vec()
    };
    let stops = places
        .iter()
        .take(stop_count)
        .enumerate()
        .map(|(i, &(x, y))| ThemeStop {
            color: page[i % page.len()],
            x,
            y,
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
    let sample = &palette.sample;
    let fallback;
    let base = match base {
        Some(base) => base,
        None => {
            fallback = ProfileTheme::starting(
                sample
                    .swatches
                    .first()
                    .map(|swatch| swatch.color)
                    .or(sample.tone)?,
            );
            &fallback
        }
    };
    let tuning = base.page_colors.unwrap_or_default();
    let colorful = !sample.swatches.is_empty() && sample.colorful >= tuning.least_colorful_share();
    let (picked, light_most, dark_most) = if colorful {
        (
            tuning.picked(&sample.swatches),
            LIGHT_MOST_SATURATION,
            DARK_MOST_SATURATION,
        )
    } else {
        (
            vec![sample.tone?],
            NEUTRAL_MOST_SATURATION,
            NEUTRAL_MOST_SATURATION,
        )
    };
    if picked.is_empty() {
        return None;
    }
    let paint = |lightness: f64, most: f64| -> Vec<ThemeColor> {
        picked
            .iter()
            .map(|&color| toned(color, lightness, most))
            .collect()
    };
    let light = look_with(&base.look, &paint(LIGHT_LIGHTNESS, light_most));
    let dark_base = base.dark.as_ref().unwrap_or(&base.look);
    let dark = look_with(dark_base, &paint(DARK_LIGHTNESS, dark_most));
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
