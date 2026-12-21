use super::*;
use crate::profile_theme::ThemeMode;

fn page(width: u32, height: u32, paint: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let [r, g, b] = paint(x, y);
            out.extend_from_slice(&[r, g, b, 255]);
        }
    }
    out
}

fn hue(c: RgbaColor) -> f64 {
    color::rgb_to_hsl(f64::from(c.r), f64::from(c.g), f64::from(c.b)).0 * 360.0
}

fn hsl(c: ThemeColor) -> (f64, f64, f64) {
    color::rgb_to_hsl(c.r, c.g, c.b)
}

fn swatch(color: RgbaColor, share: f64, chroma: f64) -> Swatch {
    Swatch {
        color,
        share,
        chroma,
    }
}

fn palette(colors: &[RgbaColor]) -> PagePalette {
    PagePalette {
        url: "https://example.com/".into(),
        sample: PageSample {
            swatches: colors
                .iter()
                .enumerate()
                .map(|(i, &color)| swatch(color, 0.3 / (i + 1) as f64, 0.6))
                .collect(),
            colorful: 0.2,
            tone: None,
        },
    }
}

fn sampled(sample: PageSample) -> PagePalette {
    PagePalette {
        url: String::new(),
        sample,
    }
}

fn tuned(tuning: PageColors) -> ProfileTheme {
    let mut base = ProfileTheme::starting(RgbaColor::new(0.5, 0.2, 0.8, 1.0));
    base.page_colors = Some(tuning);
    base
}

fn focused(focus: Focus, colors: usize) -> ProfileTheme {
    tuned(PageColors {
        focus,
        colors,
        ..PageColors::default()
    })
}

const BLUE_AND_RED: [RgbaColor; 2] = [
    RgbaColor::new(0.1, 0.3, 0.9, 1.0),
    RgbaColor::new(0.9, 0.2, 0.1, 1.0),
];

fn near(a: f64, b: f64) -> bool {
    let gap = (a - b).abs();
    gap.min(360.0 - gap) < 15.0
}

#[test]
fn a_grey_page_tints_the_space_a_quiet_grey_instead_of_keeping_its_own_colors() {
    let grey = page(200, 120, |x, y| {
        if y < 100 {
            [236, 238, 242]
        } else {
            let v = ((x + y) % 120) as u8 + 20;
            [v, v, v]
        }
    });
    let sample = extract(&grey, 200, 120);
    assert!(sample.swatches.is_empty());
    assert_eq!(sample.colorful, 0.0);
    let tone = sample.tone.expect("a page has a tone");
    assert!(tone.r > 0.85 && tone.b > tone.r, "{tone:?}");
    let base = tuned(PageColors::default());
    let theme = recolored(Some(&base), &sampled(sample)).expect("a grey page recolors");
    for stop in &theme.look.stops {
        assert!(hsl(stop.color).1 <= NEUTRAL_MOST_SATURATION + 0.01);
        assert_ne!(stop.color, base.look.stops[0].color);
    }
    assert!((hsl(theme.dark.unwrap().stops[0].color).2 - DARK_LIGHTNESS).abs() < 0.01);
}

#[test]
fn an_empty_picture_changes_nothing() {
    assert_eq!(extract(&[], 0, 0), PageSample::default());
    assert!(recolored(Some(&tuned(PageColors::default())), &palette(&[])).is_none());
}

#[test]
fn posters_on_a_dark_page_give_their_colors_strongest_first() {
    let pixels = page(300, 200, |x, y| {
        if x < 60 && y < 150 {
            [30, 70, 200]
        } else if (200..240).contains(&x) && y < 100 {
            [210, 40, 40]
        } else if y > 190 {
            [240, 240, 240]
        } else {
            [24, 24, 26]
        }
    });
    let sample = extract(&pixels, 300, 200);
    let colors: Vec<RgbaColor> = sample.swatches.iter().map(|s| s.color).collect();
    assert_eq!(colors.len(), 2, "{colors:?}");
    assert!(near(hue(colors[0]), 225.0), "{colors:?}");
    assert!(near(hue(colors[1]), 0.0), "{colors:?}");
    assert!(sample.swatches[0].share > sample.swatches[1].share);
}

#[test]
fn sensitivity_decides_whether_a_small_accent_on_a_grey_page_colors_or_stays_neutral() {
    let pixels = page(400, 300, |x, y| {
        if x < 40 && y < 20 {
            [250, 0, 0]
        } else {
            [128, 128, 130]
        }
    });
    let found = sampled(extract(&pixels, 400, 300));
    let saturation = |sensitivity: f64| {
        let theme = recolored(
            Some(&tuned(PageColors {
                sensitivity,
                ..PageColors::default()
            })),
            &found,
        )
        .expect("every page recolors");
        hsl(theme.look.stops[0].color).1
    };
    assert!(saturation(50.0) <= NEUTRAL_MOST_SATURATION + 0.01);
    assert!(saturation(100.0) > 0.5);
}

#[test]
fn close_hues_count_as_one_color() {
    let pixels = page(200, 100, |x, _| {
        if x < 100 {
            [200, 60, 30]
        } else {
            [210, 80, 30]
        }
    });
    assert_eq!(extract(&pixels, 200, 100).swatches.len(), 1);
}

fn logo_page() -> PagePalette {
    let pixels = page(400, 300, |x, y| {
        if y < 150 {
            [40, 90, 220]
        } else if x < 200 {
            [120, 170, 110]
        } else if (200..232).contains(&x) && y > 280 {
            [255, 200, 0]
        } else {
            [250, 250, 250]
        }
    });
    sampled(extract(&pixels, 400, 300))
}

fn first_hue(focus: Focus, colors: usize) -> f64 {
    let theme = recolored(Some(&focused(focus, colors)), &logo_page()).expect("colors");
    hue(theme.look.stops[0].color.to_rgba())
}

#[test]
fn the_focus_picks_the_main_the_rare_or_the_most_vivid_color() {
    assert_eq!(logo_page().sample.swatches.len(), 3);
    assert!(near(first_hue(Focus::Main, 1), 222.0));
    assert!(near(first_hue(Focus::Accent, 1), 47.0));
    assert!(near(first_hue(Focus::Vivid, 1), 47.0) || near(first_hue(Focus::Vivid, 1), 222.0));
    let theme = recolored(Some(&focused(Focus::Mix, 2)), &logo_page()).unwrap();
    let hues: Vec<f64> = theme
        .look
        .stops
        .iter()
        .map(|stop| hue(stop.color.to_rgba()))
        .collect();
    assert!(near(hues[0], 222.0) && near(hues[1], 47.0), "{hues:?}");
}

#[test]
fn the_most_vivid_color_wins_over_a_bigger_dull_one() {
    let swatches = [
        swatch(RgbaColor::new(0.5, 0.6, 0.45, 1.0), 0.5, 0.15),
        swatch(RgbaColor::new(0.9, 0.1, 0.5, 1.0), 0.05, 0.8),
    ];
    let picked = PageColors {
        focus: Focus::Vivid,
        colors: 1,
        ..PageColors::default()
    }
    .picked(&swatches);
    assert_eq!(picked, vec![swatches[1].color]);
}

#[test]
fn the_recolored_theme_keeps_the_space_texture_and_mode_and_reads_in_both_modes() {
    let mut base = tuned(PageColors::default());
    base.mode = ThemeMode::Dark;
    base.look.grain = 0.3;
    let theme = recolored(Some(&base), &palette(&BLUE_AND_RED)).expect("a palette recolors");
    assert_eq!(theme.mode, ThemeMode::Dark);
    assert_eq!(theme.look.grain, 0.3);
    assert!(theme.look.art.is_none());
    assert!(theme.page_colors.is_none());
    assert!((hsl(theme.look.stops[0].color).2 - LIGHT_LIGHTNESS).abs() < 0.01);
    assert!((hsl(theme.dark.as_ref().unwrap().stops[0].color).2 - DARK_LIGHTNESS).abs() < 0.01);
    assert!(near(hue(theme.look.stops[0].color.to_rgba()), 225.0));
}

#[test]
fn one_color_still_paints_a_two_stop_gradient() {
    let theme = recolored(
        Some(&tuned(PageColors::default())),
        &palette(&[RgbaColor::new(0.2, 0.7, 0.4, 1.0)]),
    )
    .unwrap();
    assert_eq!(theme.look.stops.len(), 2);
}

#[test]
fn one_color_paints_both_stops_in_the_strongest_page_color() {
    let theme = recolored(Some(&focused(Focus::Main, 1)), &palette(&BLUE_AND_RED)).unwrap();
    assert_eq!(theme.look.stops[0].color, theme.look.stops[1].color);
}

#[test]
fn the_tuning_survives_a_save_and_old_or_bad_values_fall_back() {
    let mut theme = tuned(PageColors {
        focus: Focus::Accent,
        sensitivity: 80.0,
        colors: 2,
        fade_ms: 900.0,
    });
    let saved = theme.to_value();
    assert_eq!(ProfileTheme::sanitize(&saved), Some(theme.clone()));
    theme.page_colors = None;
    assert!(theme.to_value().get("pageColors").is_none());
    let wild = PageColors::sanitize(&serde_json::json!({
        "vividness": 9000,
        "brightness": -90,
        "mix": 10,
        "focus": "loud",
        "colors": 7,
        "fadeMs": "slow"
    }))
    .unwrap();
    assert_eq!(wild.focus, Focus::Main);
    assert_eq!(wild.colors, MOST_COLORS);
    assert_eq!(wild.fade_ms, PageColors::default().fade_ms);
    assert!(wild.to_value().get("vividness").is_none());
}

#[test]
fn a_sample_a_few_pixels_off_looks_the_same_but_a_new_color_does_not() {
    let pixels = |shift: u8, poster: [u8; 3]| {
        page(300, 200, move |x, y| {
            if x < 80 && y < 120 {
                poster
            } else {
                [20 + shift, 20 + shift, 24]
            }
        })
    };
    let first = extract(&pixels(0, [30, 70, 200]), 300, 200);
    let nudged = extract(&pixels(2, [32, 72, 198]), 300, 200);
    let changed = extract(&pixels(0, [220, 60, 40]), 300, 200);
    assert!(first.looks_like(&nudged));
    assert!(!first.looks_like(&changed));
    assert!(!first.looks_like(&PageSample::default()));
    assert!(PageSample::default().looks_like(&PageSample::default()));
}
