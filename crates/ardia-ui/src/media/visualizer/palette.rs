use ardia_theme::RgbaColor;
use ardia_theme::page_palette::{PageColors, extract};
use gpui::Hsla;

const HUES: usize = 24;
const LEAST_COLOR: f32 = 0.04;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconAccent {
    Color(RgbaColor),
    Grey,
}

impl IconAccent {
    pub fn of(rgba: &[u8]) -> Self {
        let mut hues = [[0.0_f32; 4]; HUES];
        let mut inked = 0.0;
        for pixel in rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] >= 128)
        {
            let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(|c| f32::from(c) / 255.0);
            let vivid = r.max(g).max(b) - r.min(g).min(b);
            inked += 1.0;
            if vivid < 0.15 {
                continue;
            }
            let (hue, _, _) =
                ardia_theme::color::rgb_to_hsl(f64::from(r), f64::from(g), f64::from(b));
            let slot = &mut hues[((hue * HUES as f64) as usize).min(HUES - 1)];
            for (sum, value) in slot.iter_mut().zip([r, g, b, 1.0]) {
                *sum += value * vivid;
            }
        }
        match hues.into_iter().max_by(|a, b| a[3].total_cmp(&b[3])) {
            Some([r, g, b, weight]) if weight > inked * LEAST_COLOR => {
                Self::Color(RgbaColor::new(r / weight, g / weight, b / weight, 1.0))
            }
            _ => Self::Grey,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisualizerPalette(pub [Hsla; 5]);

impl VisualizerPalette {
    pub fn space(color: RgbaColor) -> Self {
        let (hue, saturation, _) = ardia_theme::color::rgb_to_hsl(
            f64::from(color.r),
            f64::from(color.g),
            f64::from(color.b),
        );
        Self(std::array::from_fn(|i| {
            let saturation = if saturation < 0.12 {
                saturation.min(0.08)
            } else {
                [0.78, 0.82, 0.86, 0.90, 0.95][i]
            };
            gpui::hsla(
                (hue + i as f64 / 60.0).rem_euclid(1.0) as f32,
                saturation as f32,
                [0.46, 0.56, 0.65, 0.76, 0.89][i],
                1.0,
            )
        }))
    }

    pub fn icon(accent: IconAccent, ink: Hsla, dark: bool) -> Self {
        let IconAccent::Color(color) = accent else {
            return Self([ink; 5]);
        };
        let (hue, saturation, lightness) = ardia_theme::color::rgb_to_hsl(
            f64::from(color.r),
            f64::from(color.g),
            f64::from(color.b),
        );
        let seen = if dark {
            lightness.clamp(0.52, 0.68)
        } else {
            lightness.clamp(0.36, 0.5)
        };
        Self(std::array::from_fn(|i| {
            gpui::hsla(
                hue as f32,
                saturation as f32,
                seen as f32 + (i as f32 - 2.0) * 0.03,
                1.0,
            )
        }))
    }

    pub fn between(from: RgbaColor, to: RgbaColor) -> Self {
        let hsl = |color: RgbaColor| {
            let (h, s, l) = ardia_theme::color::rgb_to_hsl(
                f64::from(color.r),
                f64::from(color.g),
                f64::from(color.b),
            );
            gpui::hsla(h as f32, s as f32, l as f32, 1.0)
        };
        let (from, to) = (hsl(from), hsl(to));
        Self(std::array::from_fn(|i| mix(from, to, i as f32 / 4.0)))
    }

    pub fn cover(rgba: &[u8], width: u32, height: u32) -> Option<Self> {
        let sample = extract(rgba, width, height);
        PageColors::default()
            .picked(&sample.swatches)
            .first()
            .copied()
            .map(Self::space)
    }

    pub fn at(self, position: f32) -> Hsla {
        let index = position.clamp(0.0, 1.0) * 4.0;
        let i = (index.floor() as usize).min(3);
        let t = index - i as f32;
        mix(self.0[i], self.0[i + 1], t)
    }
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let hue = (b.h - a.h + 0.5).rem_euclid(1.0) - 0.5;
    gpui::hsla(
        (a.h + hue * t).rem_euclid(1.0),
        a.s + (b.s - a.s) * t,
        a.l + (b.l - a.l) * t,
        1.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(colors: &[([u8; 4], usize)]) -> Vec<u8> {
        colors
            .iter()
            .flat_map(|(color, count)| std::iter::repeat_n(*color, *count).flatten())
            .collect()
    }

    #[test]
    fn an_icon_gives_its_vivid_colour_and_not_its_backdrop() {
        let star = pixels(&[
            ([0, 0, 0, 255], 700),
            ([255, 230, 0, 255], 200),
            ([255, 255, 255, 0], 100),
        ]);
        let accent = IconAccent::of(&star);
        for dark in [true, false] {
            let palette = VisualizerPalette::icon(accent, gpui::white(), dark);
            assert!((palette.0[2].h - 54.0 / 360.0).abs() < 0.02);
            assert!(palette.0[2].s > 0.9);
        }
        let play = pixels(&[([255, 0, 0, 255], 600), ([255, 255, 255, 255], 200)]);
        let red = VisualizerPalette::icon(IconAccent::of(&play), gpui::white(), true);
        assert!(red.0[2].h < 0.02 || red.0[2].h > 0.98);
    }

    #[test]
    fn a_black_and_white_icon_draws_in_the_text_colour() {
        let mark = pixels(&[([20, 20, 20, 255], 500), ([250, 250, 250, 255], 500)]);
        assert_eq!(IconAccent::of(&mark), IconAccent::Grey);
        assert_eq!(IconAccent::of(&[]), IconAccent::Grey);
        let ink = gpui::hsla(0.0, 0.0, 0.9, 1.0);
        assert_eq!(
            VisualizerPalette::icon(IconAccent::Grey, ink, true).0,
            [ink; 5]
        );
    }

    #[test]
    fn space_ladder_keeps_greys_quiet_and_wraps_hue() {
        let blue = VisualizerPalette::space(RgbaColor::new(0.0, 0.0, 1.0, 1.0));
        assert!((blue.0[0].h - 240.0 / 360.0).abs() < 0.001);
        assert_eq!(blue.0[0].s, 0.78);
        assert_eq!(blue.0[4].s, 0.95);
        assert_eq!(blue.0[4].l, 0.89);
        assert!(
            VisualizerPalette::space(RgbaColor::new(0.4, 0.4, 0.4, 1.0))
                .0
                .iter()
                .all(|color| color.s < 0.1)
        );
    }

    #[test]
    fn chosen_colours_sit_at_both_ends_and_blend_the_short_way_round() {
        let red = RgbaColor::new(1.0, 0.0, 0.1, 1.0);
        let orange = RgbaColor::new(1.0, 0.4, 0.0, 1.0);
        let palette = VisualizerPalette::between(red, orange);
        let hue = |at: f32| palette.at(at).h;
        assert!(hue(0.0) > 0.97 && (hue(1.0) - 0.0667).abs() < 0.001);
        assert!(hue(0.5) < 0.05 || hue(0.5) > 0.97);
    }

    #[test]
    fn cover_uses_colourful_art_and_neutral_art_falls_back() {
        let red = [220, 30, 45, 255].repeat(400);
        assert!(VisualizerPalette::cover(&red, 20, 20).is_some());
        let grey = [80, 80, 80, 255].repeat(400);
        assert!(VisualizerPalette::cover(&grey, 20, 20).is_none());
        assert!(VisualizerPalette::cover(&[], 0, 0).is_none());
    }
}
