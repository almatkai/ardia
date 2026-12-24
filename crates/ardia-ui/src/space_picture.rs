use std::path::Path;

use ardia_theme::WindowTreatment;
use image::RgbaImage;

use crate::primitives::theme_bridge::{backdrop_gradients_with_photo, backdrop_spec_sized};
use crate::window::backdrop_fallback::FallbackBackdrop;

pub fn draw(treatment: &WindowTreatment, photo: Option<&Path>, size: [f32; 2]) -> RgbaImage {
    let center = size.map(|side| side / 2.0);
    FallbackBackdrop {
        spec: backdrop_spec_sized(treatment, true, size, center),
        gradients: backdrop_gradients_with_photo(treatment, size, photo),
        active: true,
    }
    .raster(size)
}

#[cfg(test)]
mod tests {
    use ardia_state::BrowserState;
    use ardia_theme::profile_theme::{CustomBackdrop, ThemeMode};
    use ardia_theme::theme_art::{ThemeArt, ThemePhoto};

    use super::*;

    #[test]
    fn a_space_with_a_photo_is_drawn_opaque_with_that_photo() {
        let dir = tempfile::tempdir().unwrap();
        let photo = dir.path().join("wall.png");
        image::RgbImage::from_pixel(64, 40, image::Rgb([10, 200, 30]))
            .save(&photo)
            .unwrap();
        let state = BrowserState::default();
        let mut treatment = state.theme("missing", false, false).treatment();
        let theme =
            ardia_theme::ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch);
        let mut art = ThemeArt::seeded(&theme.look, 1.6);
        art.transparency = 0.0;
        art.photo = Some(ThemePhoto {
            file: "wall.png".into(),
            opacity: 100.0,
            filter: 0.0,
            ..ThemePhoto::default()
        });
        let mut custom = CustomBackdrop::of(&theme.look, false, ThemeMode::Light);
        custom.art = Some(art);
        treatment.custom = Some(custom);
        let drawn = draw(&treatment, Some(&photo), [320.0, 200.0]);
        let middle = drawn.get_pixel(drawn.width() / 2, drawn.height() / 2).0;
        assert_eq!(middle[3], 255);
        assert!(
            middle[1] > 180 && middle[0] < 40 && middle[2] < 60,
            "{middle:?}"
        );
    }
}
