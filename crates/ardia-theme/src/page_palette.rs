use crate::color::{self, RgbaColor};
use crate::profile_theme::{ProfileTheme, ThemeColor, ThemeLook, ThemeStop};

#[derive(Clone, Debug, PartialEq)]
pub struct PagePalette {
    pub url: String,
    pub colors: Vec<RgbaColor>,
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
const MIN_COLORFUL_SHARE: f64 = 0.015;
const MIN_BIN_SHARE: f64 = 0.12;
const FALLBACK_STOPS: [(f64, f64); MOST_COLORS] = [(0.15, 0.2), (0.85, 0.35), (0.45, 0.9)];

#[derive(Clone, Copy, Default)]
struct Bin {
    weight: f64,
    r: f64,
    g: f64,
    b: f64,
}

pub fn extract(rgba: &[u8], width: u32, height: u32) -> Vec<RgbaColor> {
    let pixels = (width as usize).saturating_mul(height as usize);
    if pixels == 0 || rgba.len() < pixels * 4 {
        return Vec::new();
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
    let colorful: f64 = bins.iter().map(|bin| bin.weight).sum();
    if sampled == 0 || colorful < MIN_COLORFUL_SHARE * sampled as f64 {
        return Vec::new();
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
    chosen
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
        .collect()
}

fn toned(color: RgbaColor, lightness: f64, most_saturation: f64) -> ThemeColor {
    let (h, s, _) = color::rgb_to_hsl(f64::from(color.r), f64::from(color.g), f64::from(color.b));
    let (r, g, b) = color::hsl_to_rgb(h, s.min(most_saturation), lightness);
    ThemeColor::new(r, g, b, 1.0)
}

fn look_with(base: &ThemeLook, palette: &[RgbaColor], lightness: f64, most: f64) -> ThemeLook {
    let places: Vec<(f64, f64)> = if base.art.is_none() && base.stops.len() >= palette.len() {
        base.stops.iter().map(|stop| (stop.x, stop.y)).collect()
    } else {
        FALLBACK_STOPS.to_vec()
    };
    let stops = places
        .iter()
        .take(palette.len().clamp(2, MOST_COLORS))
        .enumerate()
        .map(|(i, &(x, y))| ThemeStop {
            color: toned(palette[i % palette.len()], lightness, most),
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

pub fn recolored(base: Option<&ProfileTheme>, palette: &[RgbaColor]) -> Option<ProfileTheme> {
    if palette.is_empty() {
        return None;
    }
    let fallback;
    let base = match base {
        Some(base) => base,
        None => {
            fallback = ProfileTheme::starting(palette[0]);
            &fallback
        }
    };
    let light = look_with(&base.look, palette, LIGHT_LIGHTNESS, LIGHT_MOST_SATURATION);
    let dark_base = base.dark.as_ref().unwrap_or(&base.look);
    let dark = look_with(dark_base, palette, DARK_LIGHTNESS, DARK_MOST_SATURATION);
    Some(ProfileTheme {
        look: light,
        mode: base.mode,
        dark: Some(dark),
    })
}

#[cfg(test)]
#[path = "page_palette_tests.rs"]
mod tests;
