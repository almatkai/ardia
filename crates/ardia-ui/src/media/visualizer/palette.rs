use ardia_theme::RgbaColor;
use ardia_theme::page_palette::{PageColors, extract};
use gpui::Hsla;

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
