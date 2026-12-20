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

fn palette(colors: &[RgbaColor]) -> PagePalette {
    PagePalette {
        url: "https://example.com/".into(),
        colors: colors.to_vec(),
        colorful: 0.2,
    }
}

fn tuned(tuning: PageColors) -> ProfileTheme {
    let mut base = ProfileTheme::starting(RgbaColor::new(0.5, 0.2, 0.8, 1.0));
    base.page_colors = Some(tuning);
    base
}

const BLUE_AND_RED: [RgbaColor; 2] = [
    RgbaColor::new(0.1, 0.3, 0.9, 1.0),
    RgbaColor::new(0.9, 0.2, 0.1, 1.0),
];

#[test]
fn a_grey_page_gives_no_palette_so_the_space_keeps_its_theme() {
    let grey = page(200, 120, |x, y| {
        let v = ((x + y) % 200) as u8 + 20;
        [v, v, v]
    });
    let (colors, colorful) = extract(&grey, 200, 120);
    assert!(colors.is_empty());
    assert_eq!(colorful, 0.0);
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
    let (colors, _) = extract(&pixels, 300, 200);
    assert_eq!(colors.len(), 2, "{colors:?}");
    assert!((hue(colors[0]) - 225.0).abs() < 10.0, "{colors:?}");
    assert!(
        hue(colors[1]) < 10.0 || hue(colors[1]) > 350.0,
        "{colors:?}"
    );
}

#[test]
fn sensitivity_decides_whether_a_small_accent_on_a_grey_page_recolors() {
    let pixels = page(400, 300, |x, y| {
        if x < 40 && y < 20 {
            [250, 0, 0]
        } else {
            [128, 128, 130]
        }
    });
    let (colors, colorful) = extract(&pixels, 400, 300);
    let found = PagePalette {
        url: String::new(),
        colors,
        colorful,
    };
    let strict = tuned(PageColors {
        sensitivity: 50.0,
        ..PageColors::default()
    });
    let keen = tuned(PageColors {
        sensitivity: 100.0,
        ..PageColors::default()
    });
    assert!(recolored(Some(&strict), &found).is_none(), "{colorful}");
    assert!(recolored(Some(&keen), &found).is_some(), "{colorful}");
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
    assert_eq!(extract(&pixels, 200, 100).0.len(), 1);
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
    assert!((hue(theme.look.stops[0].color.to_rgba()) - 225.0).abs() < 15.0);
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
fn brightness_and_vividness_move_the_page_colors() {
    let plain = recolored(Some(&tuned(PageColors::default())), &palette(&BLUE_AND_RED)).unwrap();
    let tuned_theme = recolored(
        Some(&tuned(PageColors {
            brightness: 20.0,
            vividness: 50.0,
            ..PageColors::default()
        })),
        &palette(&BLUE_AND_RED),
    )
    .unwrap();
    let (_, s0, l0) = hsl(plain.look.stops[0].color);
    let (_, s1, l1) = hsl(tuned_theme.look.stops[0].color);
    assert!((l1 - (l0 + 0.1)).abs() < 0.01, "{l0} {l1}");
    assert!((s1 - s0 / 2.0).abs() < 0.02, "{s0} {s1}");
}

#[test]
fn one_color_paints_both_stops_in_the_strongest_page_color() {
    let theme = recolored(
        Some(&tuned(PageColors {
            colors: 1,
            ..PageColors::default()
        })),
        &palette(&BLUE_AND_RED),
    )
    .unwrap();
    assert_eq!(theme.look.stops[0].color, theme.look.stops[1].color);
}

#[test]
fn no_mix_keeps_the_space_own_colors() {
    let base = tuned(PageColors {
        mix: 0.0,
        ..PageColors::default()
    });
    let theme = recolored(Some(&base), &palette(&BLUE_AND_RED)).unwrap();
    assert_eq!(theme.look.stops[0].color, base.look.stops[0].color);
}

#[test]
fn the_tuning_survives_a_save_and_bad_values_are_clamped() {
    let mut theme = tuned(PageColors {
        vividness: 140.0,
        brightness: -12.0,
        sensitivity: 80.0,
        mix: 60.0,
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
        "colors": 7,
        "fadeMs": "slow"
    }))
    .unwrap();
    assert_eq!(wild.vividness, PageColors::MOST_VIVIDNESS);
    assert_eq!(wild.brightness, -PageColors::MOST_BRIGHTNESS);
    assert_eq!(wild.colors, MOST_COLORS);
    assert_eq!(wild.fade_ms, PageColors::default().fade_ms);
}
