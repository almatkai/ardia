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

#[test]
fn a_grey_page_gives_no_palette_so_the_space_keeps_its_theme() {
    let grey = page(200, 120, |x, y| {
        let v = ((x + y) % 200) as u8 + 20;
        [v, v, v]
    });
    assert!(extract(&grey, 200, 120).is_empty());
    assert!(recolored(None, &[]).is_none());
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
    let palette = extract(&pixels, 300, 200);
    assert_eq!(palette.len(), 2, "{palette:?}");
    assert!((hue(palette[0]) - 225.0).abs() < 10.0, "{palette:?}");
    assert!(
        hue(palette[1]) < 10.0 || hue(palette[1]) > 350.0,
        "{palette:?}"
    );
}

#[test]
fn a_tiny_accent_on_a_grey_page_is_not_enough_to_recolor() {
    let pixels = page(400, 300, |x, y| {
        if x < 4 && y < 4 {
            [250, 0, 0]
        } else {
            [128, 128, 130]
        }
    });
    assert!(extract(&pixels, 400, 300).is_empty());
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
    assert_eq!(extract(&pixels, 200, 100).len(), 1);
}

#[test]
fn the_recolored_theme_keeps_the_space_texture_and_mode_and_reads_in_both_modes() {
    let mut base = ProfileTheme::starting(RgbaColor::new(0.5, 0.2, 0.8, 1.0));
    base.mode = ThemeMode::Dark;
    base.look.grain = 0.3;
    let palette = [
        RgbaColor::new(0.1, 0.3, 0.9, 1.0),
        RgbaColor::new(0.9, 0.2, 0.1, 1.0),
    ];
    let theme = recolored(Some(&base), &palette).expect("a palette recolors");
    assert_eq!(theme.mode, ThemeMode::Dark);
    assert_eq!(theme.look.grain, 0.3);
    assert!(theme.look.art.is_none());
    let lightness = |look: &ThemeLook| {
        let c = look.stops[0].color;
        color::rgb_to_hsl(c.r, c.g, c.b).2
    };
    assert!((lightness(&theme.look) - LIGHT_LIGHTNESS).abs() < 0.01);
    assert!((lightness(theme.dark.as_ref().unwrap()) - DARK_LIGHTNESS).abs() < 0.01);
    assert!((hue(theme.look.stops[0].color.to_rgba()) - 225.0).abs() < 15.0);
}

#[test]
fn one_color_still_paints_a_two_stop_gradient() {
    let theme = recolored(None, &[RgbaColor::new(0.2, 0.7, 0.4, 1.0)]).unwrap();
    assert_eq!(theme.look.stops.len(), 2);
}
