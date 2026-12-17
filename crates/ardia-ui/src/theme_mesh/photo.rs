use std::cell::RefCell;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ardia_fs::opened_file::{Links, read_regular};
use ardia_theme::theme_art::{PhotoFilter, ThemePhoto};
use image::{ImageReader, Limits, RgbImage, imageops};
use rayon::prelude::*;

use super::remember;

type Resized = (PathBuf, [usize; 2], Arc<RgbImage>);

thread_local! {
    static RESIZED: RefCell<Vec<Resized>> = const { RefCell::new(Vec::new()) };
}

fn cover(path: &Path, [width, height]: [usize; 2]) -> Option<RgbImage> {
    let bytes = read_regular(path, 30 << 20, Links::Refuse)?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(2560);
    limits.max_image_height = Some(2560);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgb8();
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let (width, height) = (width as u32, height as u32);
    let crop_w = (h * width / height).clamp(1, w);
    let crop_h = (w * height / width).clamp(1, h);
    let crop = imageops::crop_imm(&image, (w - crop_w) / 2, (h - crop_h) / 2, crop_w, crop_h);
    Some(imageops::resize(
        &*crop,
        width,
        height,
        imageops::FilterType::Triangle,
    ))
}

pub(super) fn load(path: &Path, size: [usize; 2]) -> Option<Arc<RgbImage>> {
    RESIZED.with_borrow_mut(|cache| {
        if let Some((_, _, image)) = cache
            .iter()
            .find(|(key, dims, _)| key == path && *dims == size)
        {
            return Some(Arc::clone(image));
        }
        let image = Arc::new(cover(path, size)?);
        remember(cache, (path.to_owned(), size, Arc::clone(&image)), 3);
        Some(image)
    })
}

fn color(base: [f32; 3], tint: [f32; 3]) -> [f32; 3] {
    let luminance = |[r, g, b]: [f32; 3]| 0.3 * r + 0.59 * g + 0.11 * b;
    let l = luminance(base);
    let gray = luminance(tint);
    let delta = tint.map(|c| c - gray);
    let mut scale = 1.0_f32;
    for d in delta {
        if l + d < 0.0 {
            scale = scale.min(-l / d);
        } else if l + d > 1.0 {
            scale = scale.min((1.0 - l) / d);
        }
    }
    delta.map(|c| l + c * scale)
}

pub(super) fn composite(rgba: &mut [u8], photo: &RgbImage, layer: &ThemePhoto) {
    let strength = (layer.filter as f32 / 100.0).clamp(0.0, 1.0);
    let opacity = (layer.opacity as f32 / 100.0).clamp(0.0, 1.0);
    if opacity == 0.0 || (strength == 1.0 && layer.filter_mode == PhotoFilter::Tint) {
        return;
    }
    rgba.par_chunks_mut(4096)
        .zip(photo.par_chunks(3072))
        .for_each(|(out, rgb)| {
            for (p, src) in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(rgb.as_chunks::<3>().0)
            {
                let alpha = f32::from(p[3]);
                if alpha == 0.0 {
                    continue;
                }
                let base = src.map(|v| f32::from(v) / 255.0);
                let tint = [p[0], p[1], p[2]].map(|v| f32::from(v) / alpha);
                let mixed = if layer.filter_mode == PhotoFilter::Color {
                    color(base, tint)
                } else {
                    std::array::from_fn(|i| {
                        let b = base[i];
                        let t = tint[i];
                        match layer.filter_mode {
                            PhotoFilter::Tint | PhotoFilter::Color => t,
                            PhotoFilter::Multiply => b * t,
                            PhotoFilter::Screen => b + t - b * t,
                            PhotoFilter::Overlay if b < 0.5 => 2.0 * b * t,
                            PhotoFilter::Overlay => 1.0 - 2.0 * (1.0 - b) * (1.0 - t),
                        }
                    })
                };
                for c in 0..3 {
                    let photo = base[c] + (mixed[c] - base[c]) * strength;
                    let shown = tint[c] + (photo - tint[c]) * opacity;
                    p[c] = (shown * alpha).round().clamp(0.0, alpha) as u8;
                }
            }
        });
}
