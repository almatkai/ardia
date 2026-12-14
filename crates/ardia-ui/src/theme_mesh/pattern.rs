use ardia_theme::theme_art::{PatternInk, PatternKind, ThemePattern};
use rayon::prelude::*;

fn coverage(kind: PatternKind, x: f32, y: f32, side: f32) -> f32 {
    let u = x / side;
    let v = y / side;
    let dx = (u - 0.5).abs();
    let dy = (v - 0.5).abs();
    let wrap = |z: f32| (z - z.round()).abs();
    let stroke = 0.028;
    let distance = match kind {
        PatternKind::Dots => dx.hypot(dy) - 0.102,
        PatternKind::Grid => dx.min(dy) - stroke,
        PatternKind::Lines => dy - stroke,
        PatternKind::Diagonal => wrap(u + v) * std::f32::consts::FRAC_1_SQRT_2 - stroke,
        PatternKind::Crosshatch => {
            wrap(u + v).min(wrap(u - v)) * std::f32::consts::FRAC_1_SQRT_2 - stroke
        }
        PatternKind::Checks => {
            let edge = wrap(2.0 * u).min(wrap(2.0 * v)) * 0.5;
            if (u < 0.5) == (v < 0.5) { -edge } else { edge }
        }
        PatternKind::Waves => (v - 0.5 - 0.16 * (u * std::f32::consts::TAU).sin()).abs() - stroke,
        PatternKind::Triangles => {
            (wrap(u + v).min(wrap(u - v)) * std::f32::consts::FRAC_1_SQRT_2)
                .min(wrap(2.0 * v) * 0.5)
                - stroke
        }
        PatternKind::Hexagons => {
            let hex = |x: f32, y: f32| x.max(x * 0.5 + y * 1.5);
            (hex(dx, dy).min(hex(0.5 - dx, 0.5 - dy)) - 0.5).abs() - stroke
        }
        PatternKind::Plus => (dx.min(dy) - stroke).max(dx.max(dy) - 0.19),
    };
    (0.5 - distance * side).clamp(0.0, 1.0)
}

pub(super) fn draw(rgba: &mut [u8], [width, height]: [usize; 2], layer: ThemePattern) {
    let side = (width.max(height) as f64 * layer.scale.clamp(50.0, 200.0) / 5000.0)
        .round()
        .max(6.0) as usize;
    let opacity = (layer.opacity as f32 / 100.0).clamp(0.0, 1.0);
    let tile: Vec<u16> = (0..side * side)
        .map(|i| {
            let x = (i % side) as f32 + 0.5;
            let y = (i / side) as f32 + 0.5;
            (coverage(layer.kind, x, y, side as f32) * opacity * 256.0).round() as u16
        })
        .collect();
    rgba.par_chunks_exact_mut(width * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let mask = &tile[(y % side) * side..][..side];
            for pixels in row.as_chunks_mut::<4>().0.chunks_mut(side) {
                for (p, &a) in pixels.iter_mut().zip(mask) {
                    if a != 0 {
                        let ink = if layer.ink == PatternInk::Light {
                            u16::from(p[3])
                        } else {
                            0
                        };
                        for c in &mut p[..3] {
                            *c = ((u16::from(*c) * (256 - a) + ink * a + 128) >> 8) as u8;
                        }
                    }
                }
            }
        });
}
