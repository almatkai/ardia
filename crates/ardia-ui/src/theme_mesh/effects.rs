use ardia_theme::theme_art::ThemeEffects;
use rayon::prelude::*;

pub(super) fn apply(rgba: &mut [u8], [width, height]: [usize; 2], effects: ThemeEffects) {
    if effects.blur > 0.0 {
        let radius = (effects.blur.clamp(0.0, 40.0) * width.max(height) as f64 / 1600.0)
            .round()
            .max(1.0) as usize;
        let mut scratch = vec![0; rgba.len()];
        for _ in 0..3 {
            horizontal(rgba, &mut scratch, width, radius);
            vertical(&scratch, rgba, [width, height], radius);
        }
    }
    if effects.tone_is_plain() {
        return;
    }
    let lift = (effects.brightness.clamp(-50.0, 50.0) / 100.0) as f32;
    let saturation = (effects.saturation.clamp(0.0, 200.0) / 100.0) as f32;
    rgba.par_chunks_mut(4096).for_each(|chunk| {
        for p in chunk.as_chunks_mut::<4>().0 {
            let alpha = f32::from(p[3]);
            if alpha == 0.0 {
                continue;
            }
            let [r, g, b] = [p[0], p[1], p[2]].map(f32::from);
            let gray = 0.3 * r + 0.59 * g + 0.11 * b;
            for (c, v) in [r, g, b].into_iter().enumerate() {
                let toned = gray + (v - gray) * saturation + lift * alpha;
                p[c] = toned.round().clamp(0.0, alpha) as u8;
            }
        }
    });
}

fn horizontal(src: &[u8], dest: &mut [u8], width: usize, radius: usize) {
    box_rows::<4>(src, dest, width, radius);
}

fn box_rows<const N: usize>(src: &[u8], dest: &mut [u8], width: usize, radius: usize) {
    let span = (2 * radius + 1) as u32;
    dest.par_chunks_exact_mut(width * N)
        .zip(src.par_chunks_exact(width * N))
        .for_each(|(out, row)| {
            let pixels = row.as_chunks::<N>().0;
            let mut sum = [span / 2; N];
            for i in 0..2 * radius {
                let pixel = pixels[i.saturating_sub(radius).min(width - 1)];
                for c in 0..N {
                    sum[c] += u32::from(pixel[c]);
                }
            }
            for (x, pixel) in out.as_chunks_mut::<N>().0.iter_mut().enumerate() {
                let add = pixels[(x + radius).min(width - 1)];
                let remove = pixels[x.saturating_sub(radius)];
                for c in 0..N {
                    sum[c] += u32::from(add[c]);
                    pixel[c] = (sum[c] / span) as u8;
                    sum[c] -= u32::from(remove[c]);
                }
            }
        });
}

fn vertical(src: &[u8], dest: &mut [u8], [width, height]: [usize; 2], radius: usize) {
    let stride = width * 4;
    let span = (2 * radius + 1) as u32;
    let row = |y: usize| &src[y * stride..][..stride];
    dest.par_chunks_mut(stride * 64)
        .enumerate()
        .for_each(|(block, rows)| {
            let top = block * 64;
            let mut sum = vec![span / 2; stride];
            for y in top..top + 2 * radius {
                let input = row(y.saturating_sub(radius).min(height - 1));
                for (s, &v) in sum.iter_mut().zip(input) {
                    *s += u32::from(v);
                }
            }
            for (i, output) in rows.chunks_exact_mut(stride).enumerate() {
                let y = top + i;
                let add = row((y + radius).min(height - 1));
                let remove = row(y.saturating_sub(radius));
                for x in 0..stride {
                    sum[x] += u32::from(add[x]);
                    output[x] = (sum[x] / span) as u8;
                    sum[x] -= u32::from(remove[x]);
                }
            }
        });
}
