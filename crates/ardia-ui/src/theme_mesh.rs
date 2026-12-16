use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::prelude::*;

mod effects;
mod pattern;
mod photo;

use ardia_theme::theme_art::ThemeArt;
use gpui::BackdropRaster;

type ShadedEntry = (
    Arc<BackdropRaster>,
    ardia_theme::theme_art::ArtSidebar,
    Arc<BackdropRaster>,
);
type ImageEntry = (Arc<BackdropRaster>, Arc<gpui::Image>);
type RasterEntry = (ThemeArt, [usize; 2], Arc<BackdropRaster>);
type LayerEntry = (ThemeArt, [usize; 2], Option<PathBuf>, Arc<BackdropRaster>);
type CropEntry = (Arc<BackdropRaster>, [u32; 4], Arc<BackdropRaster>);

thread_local! {
    static SHADED: RefCell<Vec<ShadedEntry>> = const { RefCell::new(Vec::new()) };
    static IMAGES: RefCell<Vec<ImageEntry>> = const { RefCell::new(Vec::new()) };
    static CACHE: RefCell<Vec<RasterEntry>> = const { RefCell::new(Vec::new()) };
    static MESHES: RefCell<Vec<RasterEntry>> = const { RefCell::new(Vec::new()) };
    static LAYERS: RefCell<Vec<LayerEntry>> = const { RefCell::new(Vec::new()) };
    static CROPS: RefCell<Vec<CropEntry>> = const { RefCell::new(Vec::new()) };
}

fn remember<T>(cache: &mut Vec<T>, item: T, capacity: usize) {
    if cache.len() >= capacity {
        cache.remove(0);
    }
    cache.push(item);
}

pub fn raster(art: &ThemeArt, size: [f32; 2]) -> Arc<BackdropRaster> {
    layers(art, size, None)
}

pub(super) fn layers(art: &ThemeArt, size: [f32; 2], path: Option<&Path>) -> Arc<BackdropRaster> {
    if art.photo.is_none() && art.pattern.is_none() {
        return plain(art, size);
    }
    let area = f64::from(size[0].max(1.0)) * f64::from(size[1].max(1.0));
    let fit = (gpui::MAX_BACKDROP_RASTER_PIXELS as f64 / area).sqrt() as f32;
    let factor = (1600.0 / size[0].max(size[1])).min(fit).min(1.0);
    let dims = size.map(|v| ((v * factor).floor() as usize).clamp(1, 1600));
    LAYERS.with_borrow_mut(|cache| {
        if let Some((_, _, _, image)) = cache
            .iter()
            .find(|(key, d, file, _)| key == art && *d == dims && file.as_deref() == path)
        {
            return Arc::clone(image);
        }
        let mut mesh = art.clone();
        mesh.photo = None;
        mesh.pattern = None;
        mesh.effects = Default::default();
        let base = enlarged(&mesh, dims);
        let mut image = (*base).clone();
        if let Some(layer) = &art.photo
            && let Some(path) = path
            && let Some(photo) = photo::load(path, dims)
        {
            photo::composite(&mut image.rgba, &photo, layer);
        }
        if let Some(layer) = art.pattern.filter(|p| p.opacity > 0.0) {
            pattern::draw(&mut image.rgba, dims, layer);
        }
        effects::apply(&mut image.rgba, dims, art.effects);
        let image = Arc::new(image);
        remember(
            cache,
            (
                art.clone(),
                dims,
                path.map(Path::to_owned),
                Arc::clone(&image),
            ),
            4,
        );
        image
    })
}

fn enlarged(art: &ThemeArt, dims: [usize; 2]) -> Arc<BackdropRaster> {
    MESHES.with_borrow_mut(|cache| {
        if let Some((_, _, image)) = cache.iter().find(|(key, d, _)| key == art && *d == dims) {
            return Arc::clone(image);
        }
        let [width, height] = dims;
        let mesh = plain(art, [width as f32, height as f32]);
        if [mesh.width, mesh.height] == dims {
            return mesh;
        }
        let mut rgba = vec![0; width * height * 4];
        let axis = |i: usize, target: usize, source: usize| {
            let at = ((i as f32 + 0.5) * source as f32 / target as f32 - 0.5)
                .clamp(0.0, (source - 1) as f32);
            (at as usize, (at as usize + 1).min(source - 1), at.fract())
        };
        let columns: Vec<_> = (0..width).map(|i| axis(i, width, mesh.width)).collect();
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        rgba.par_chunks_exact_mut(width * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let (top, bottom, ty) = axis(y, height, mesh.height);
                let pixels = mesh.rgba.as_chunks::<4>().0;
                let top = &pixels[top * mesh.width..];
                let bottom = &pixels[bottom * mesh.width..];
                for (pixel, &(l, r, tx)) in row.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                    for (c, v) in pixel.iter_mut().enumerate() {
                        let a = mix(f32::from(top[l][c]), f32::from(top[r][c]), tx);
                        let b = mix(f32::from(bottom[l][c]), f32::from(bottom[r][c]), tx);
                        *v = mix(a, b, ty).round() as u8;
                    }
                }
            });
        let image = Arc::new(BackdropRaster {
            width,
            height,
            rgba,
        });
        remember(cache, (art.clone(), dims, Arc::clone(&image)), 2);
        image
    })
}

fn plain(art: &ThemeArt, size: [f32; 2]) -> Arc<BackdropRaster> {
    let aspect = (size[0] / size[1].max(1.0)).clamp(0.1, 10.0);
    let aspect = (aspect * 64.0).round() / 64.0;
    let width = if aspect >= 1.0 {
        128
    } else {
        (128.0 * aspect).round() as usize
    };
    let height = if aspect >= 1.0 {
        (128.0 / aspect).round() as usize
    } else {
        128
    };
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, _, image)) = cache
            .iter()
            .find(|(key, dimensions, _)| key == art && *dimensions == [width, height])
        {
            return Arc::clone(image);
        }
        let image = Arc::new(BackdropRaster {
            width,
            height,
            rgba: rendered(art, width, height),
        });
        remember(
            &mut cache,
            (art.clone(), [width, height], Arc::clone(&image)),
            32,
        );
        image
    })
}

fn rendered(art: &ThemeArt, width: usize, height: usize) -> Vec<u8> {
    let mut mesh = art.clone();
    mesh.effects = Default::default();
    let mut rgba = mesh.render(width, height);
    effects::apply(&mut rgba, [width, height], art.effects);
    rgba
}

pub fn cropped(source: &Arc<BackdropRaster>, span: [f32; 4]) -> Option<Arc<BackdropRaster>> {
    let [left, top, right, bottom] = span.map(|edge| edge.clamp(0.0, 1.0));
    if !source.valid() || right <= left || bottom <= top {
        return None;
    }
    if [left, top, right, bottom] == [0.0, 0.0, 1.0, 1.0] {
        return Some(Arc::clone(source));
    }
    let key = [left, top, right, bottom].map(f32::to_bits);
    CROPS.with_borrow_mut(|cache| {
        if let Some((_, _, image)) = cache
            .iter()
            .find(|(base, span, _)| Arc::ptr_eq(base, source) && *span == key)
        {
            return Some(Arc::clone(image));
        }
        let width = ((right - left) * source.width as f32).ceil().max(1.0) as usize;
        let height = ((bottom - top) * source.height as f32).ceil().max(1.0) as usize;
        let at = |i: usize, count: usize, from: f32, to: f32, side: usize| {
            let unit = from + (to - from) * (i as f32 + 0.5) / count as f32;
            let at = (unit * side as f32 - 0.5).clamp(0.0, (side - 1) as f32);
            (at as usize, (at as usize + 1).min(side - 1), at.fract())
        };
        let columns: Vec<_> = (0..width)
            .map(|i| at(i, width, left, right, source.width))
            .collect();
        let pixels = source.rgba.as_chunks::<4>().0;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let mut rgba = vec![0; width * height * 4];
        rgba.par_chunks_exact_mut(width * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let (upper, lower, ty) = at(y, height, top, bottom, source.height);
                let upper = &pixels[upper * source.width..];
                let lower = &pixels[lower * source.width..];
                for (pixel, &(l, r, tx)) in row.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                    for (c, v) in pixel.iter_mut().enumerate() {
                        let a = mix(f32::from(upper[l][c]), f32::from(upper[r][c]), tx);
                        let b = mix(f32::from(lower[l][c]), f32::from(lower[r][c]), tx);
                        *v = mix(a, b, ty).round() as u8;
                    }
                }
            });
        let image = Arc::new(BackdropRaster {
            width,
            height,
            rgba,
        });
        remember(cache, (Arc::clone(source), key, Arc::clone(&image)), 6);
        Some(image)
    })
}

pub fn sample(image: &BackdropRaster, x: f32, y: f32) -> gpui::Rgba {
    let [r, g, b, a] = sample_premultiplied(image, x, y);
    let straight = |channel: f32| if a > 0.0 { channel / a } else { 0.0 };
    gpui::Rgba {
        r: straight(r),
        g: straight(g),
        b: straight(b),
        a,
    }
}

pub(crate) fn sample_premultiplied(image: &BackdropRaster, x: f32, y: f32) -> [f32; 4] {
    let x = (x.clamp(0.0, 1.0) * image.width as f32 - 0.5)
        .clamp(0.0, image.width.saturating_sub(1) as f32);
    let y = (y.clamp(0.0, 1.0) * image.height as f32 - 0.5)
        .clamp(0.0, image.height.saturating_sub(1) as f32);
    let col = x.floor() as usize;
    let row = y.floor() as usize;
    let next_col = (col + 1).min(image.width - 1);
    let next_row = (row + 1).min(image.height - 1);
    let (tx, ty) = (x.fract(), y.fract());
    let pixels = image.rgba.as_chunks::<4>().0;
    let pixel = |col: usize, row: usize| pixels[row * image.width + col].map(f32::from);
    let [tl, tr, bl, br] = [
        pixel(col, row),
        pixel(next_col, row),
        pixel(col, next_row),
        pixel(next_col, next_row),
    ];
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    std::array::from_fn(|c| mix(mix(tl[c], tr[c], tx), mix(bl[c], br[c], tx), ty) / 255.0)
}

pub fn render_image(raster: &BackdropRaster) -> Option<Arc<gpui::RenderImage>> {
    let bgra = image::RgbaImage::from_raw(
        raster.width as u32,
        raster.height as u32,
        raster.rgba.clone(),
    )?;
    Some(Arc::new(gpui::RenderImage::new([image::Frame::new(
        crate::content::drag_card::bgra_from_rgba(bgra),
    )])))
}

pub fn image(raster: Arc<BackdropRaster>) -> Arc<gpui::Image> {
    IMAGES.with(|images| {
        let mut images = images.borrow_mut();
        if let Some((_, image)) = images.iter().find(|(key, _)| Arc::ptr_eq(key, &raster)) {
            return Arc::clone(image);
        }
        let mut bgra = raster.rgba.clone();
        for pixel in bgra.as_chunks_mut::<4>().0.iter_mut() {
            pixel.swap(0, 2);
        }
        let image = Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Bmp,
            crate::theme_editor::bmp(raster.width, raster.height, &bgra),
        ));
        remember(&mut images, (raster, Arc::clone(&image)), 4);
        image
    })
}

pub fn shaded(
    art: &ThemeArt,
    size: [f32; 2],
    sidebar: &ardia_theme::theme_art::ArtSidebar,
    path: Option<&Path>,
) -> Arc<BackdropRaster> {
    shade(layers(art, size, path), sidebar)
}

pub fn shaded_across(
    base: &Arc<BackdropRaster>,
    sidebar: &ardia_theme::theme_art::ArtSidebar,
) -> Arc<BackdropRaster> {
    shade(
        Arc::clone(base),
        &ardia_theme::theme_art::ArtSidebar {
            fraction: 1.0,
            ..sidebar.clone()
        },
    )
}

fn shade(
    base: Arc<BackdropRaster>,
    sidebar: &ardia_theme::theme_art::ArtSidebar,
) -> Arc<BackdropRaster> {
    if sidebar.shade.a == 0.0 {
        return base;
    }
    SHADED.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, _, image)) = cache
            .iter()
            .find(|(key, shade, _)| Arc::ptr_eq(key, &base) && shade == sidebar)
        {
            return Arc::clone(image);
        }
        let mut image = (*base).clone();
        let shade = sidebar.shade;
        for row in 0..image.height {
            for col in 0..image.width {
                if (col as f64 + 0.5) / image.width as f64 > sidebar.fraction {
                    continue;
                }
                let i = (row * image.width + col) * 4;
                for (channel, value) in [shade.r, shade.g, shade.b, 1.0].into_iter().enumerate() {
                    image.rgba[i + channel] = (f32::from(image.rgba[i + channel]) * (1.0 - shade.a)
                        + value * shade.a * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
        }
        let image = Arc::new(image);
        remember(&mut cache, (base, sidebar.clone(), Arc::clone(&image)), 6);
        image
    })
}

#[cfg(test)]
mod layer_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{BackdropGradient, BackdropGradients, BackdropLayerSpec, Rgba};

    #[test]
    fn unchanged_art_reuses_the_same_raster_across_nearby_window_sizes() {
        let look =
            ardia_theme::ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch);
        let art = ThemeArt::seeded(&look.look, 1.5);
        let first = raster(&art, [1200.0, 800.0]);
        assert!(Arc::ptr_eq(&first, &raster(&art, [1201.0, 800.0])));
        assert!(first.rgba.len() <= 128 * 128 * 4);
    }

    #[test]
    fn classic_and_art_cross_fades_keep_the_full_resolution_art_and_reuse_the_gradient() {
        let clear = Rgba::default();
        let spec = BackdropLayerSpec {
            display_p3: false,
            base_tint: clear,
            ..Default::default()
        };
        let classic = BackdropGradients {
            base: Some(BackdropGradient::even(
                &[gpui::rgba(0xff000080)],
                [0.0, 0.0],
                [1.0, 1.0],
            )),
            ..Default::default()
        };
        let art_spec = BackdropLayerSpec {
            gradient_angle: 135.0,
            ..spec
        };
        let source = Arc::new(BackdropRaster {
            width: 1600,
            height: 1000,
            rgba: [0, 0, 128, 128].repeat(1600 * 1000),
        });
        let art = BackdropGradients {
            raster: Some(Arc::clone(&source)),
            base: Some(BackdropGradient::even(&[clear], [0.0, 0.0], [1.0, 1.0])),
            ..Default::default()
        };
        let classic = (&spec, &classic);
        let art = (&art_spec, &art);
        for (from, to) in [(classic, art), (art, classic)] {
            let blend =
                |t| crate::window::backdrop::blend_looks(from, to, t, [1600.0, 1000.0], true);
            assert_eq!(blend(0.0), (*from.0, from.1.clone()));
            assert_eq!(blend(1.0), (*to.0, to.1.clone()));
            let center = blend(0.5).1;
            assert!(center.raster.is_none());
            let center = center.cross_fade.expect("two composited raster layers");
            let later = blend(0.75).1.cross_fade.unwrap();
            let (art, gradient, later_gradient) = if from.1.raster.is_some() {
                (&center.under, &center.over, &later.over)
            } else {
                (&center.over, &center.under, &later.under)
            };
            assert!(Arc::ptr_eq(art, &source));
            assert!(Arc::ptr_eq(gradient, later_gradient));
            assert_eq!([gradient.width, gradient.height], [128, 80]);
            assert_eq!(&gradient.rgba[..4], &[128, 0, 0, 128]);
        }
    }

    #[test]
    fn cross_fade_opacities_preserve_the_premultiplied_mix_for_uniform_alpha() {
        let spec = BackdropLayerSpec::default();
        let look = |rgba: [u8; 4]| BackdropGradients {
            raster: Some(Arc::new(BackdropRaster {
                width: 2,
                height: 1,
                rgba: rgba.repeat(2),
            })),
            ..Default::default()
        };
        for under_alpha in [0, 51, 128, 255] {
            for over_alpha in [0, 51, 128, 255] {
                let under = look([under_alpha, 0, under_alpha / 2, under_alpha]);
                let over = look([0, over_alpha, over_alpha / 3, over_alpha]);
                for t in [0.01, 0.25, 0.5, 0.75, 1.0 - f32::EPSILON / 2.0] {
                    let fade = crate::window::backdrop::blend_looks(
                        (&spec, &under),
                        (&spec, &over),
                        t,
                        [2.0, 1.0],
                        true,
                    )
                    .1
                    .cross_fade
                    .unwrap();
                    let bottom = sample_premultiplied(&fade.under, 0.5, 0.5);
                    let top = sample_premultiplied(&fade.over, 0.5, 0.5);
                    for (bottom, channel) in bottom.into_iter().zip(top) {
                        let composed = channel * fade.over_opacity
                            + bottom * fade.under_opacity * (1.0 - top[3] * fade.over_opacity);
                        let expected = channel * t + bottom * (1.0 - t);
                        assert!(
                            (composed - expected).abs() <= 1.0 / 255.0,
                            "under alpha {under_alpha}, over alpha {over_alpha}, t {t}: {composed} != {expected}"
                        );
                    }
                    if over_alpha == 255 {
                        assert_eq!(fade.under_opacity, 1.0);
                    }
                }
            }
        }
    }
}
