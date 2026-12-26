use std::sync::{Arc, OnceLock};

use ardia_theme::profile_theme::{PAD_LIGHTNESS, pad_color};
use gpui::{Image, ImageFormat};

const SIDE: usize = 344;

fn pixels(side: usize) -> Vec<u8> {
    let mut bgra = vec![0u8; side * side * 4];
    let half = side as f64 / 2.0;
    for row in 0..side {
        for col in 0..side {
            let (dx, dy) = (col as f64 + 0.5, row as f64 + 0.5);
            let alpha = (half - (dx - half).hypot(dy - half) + 0.5).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let color = pad_color(dx / side as f64, dy / side as f64, PAD_LIGHTNESS);
            let channel = |v: f64| (v.clamp(0.0, 1.0) * alpha * 255.0).round() as u8;
            let i = (row * side + col) * 4;
            bgra[i..i + 4].copy_from_slice(&[
                channel(color.b),
                channel(color.g),
                channel(color.r),
                (alpha * 255.0).round() as u8,
            ]);
        }
    }
    bgra
}

pub fn image() -> Arc<Image> {
    static WHEEL: OnceLock<Arc<Image>> = OnceLock::new();
    Arc::clone(WHEEL.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Bmp,
            crate::theme_editor::bmp(SIDE, SIDE, &pixels(SIDE)),
        ))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_shows_the_color_each_point_picks_and_is_round() {
        let side = 40;
        let shown = pixels(side);
        let at = |col: usize, row: usize| {
            let i = (row * side + col) * 4;
            [shown[i], shown[i + 1], shown[i + 2], shown[i + 3]]
        };
        assert_eq!(at(0, 0)[3], 0);
        let colors = [at(4, 20), at(35, 20), at(20, 4), at(20, 35)];
        for (index, color) in colors.iter().enumerate() {
            assert_eq!(color[3], 255);
            assert!(color[..3].iter().max() > color[..3].iter().min());
            assert!(!colors[..index].contains(color));
        }
    }
}
