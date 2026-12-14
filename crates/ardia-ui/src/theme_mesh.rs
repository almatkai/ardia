use std::cell::RefCell;
use std::sync::Arc;

use ardia_theme::theme_art::ThemeArt;
use gpui::BackdropRaster;

type ShadedEntry = (
    Arc<BackdropRaster>,
    ardia_theme::theme_art::ArtSidebar,
    Arc<BackdropRaster>,
);
type ImageEntry = (Arc<BackdropRaster>, Arc<gpui::Image>);
type RasterEntry = (ThemeArt, [usize; 2], Arc<BackdropRaster>);

thread_local! {
    static SHADED: RefCell<Vec<ShadedEntry>> = const { RefCell::new(Vec::new()) };
    static IMAGES: RefCell<Vec<ImageEntry>> = const { RefCell::new(Vec::new()) };
    static CACHE: RefCell<Vec<RasterEntry>> = const { RefCell::new(Vec::new()) };
}

pub fn raster(art: &ThemeArt, size: [f32; 2]) -> Arc<BackdropRaster> {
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
            rgba: art.render(width, height),
        });
        if cache.len() >= 32 {
            cache.remove(0);
        }
        cache.push((art.clone(), [width, height], Arc::clone(&image)));
        image
    })
}

pub fn sample(image: &BackdropRaster, x: f32, y: f32) -> gpui::Rgba {
    let x = (x.clamp(0.0, 1.0) * image.width as f32 - 0.5)
        .clamp(0.0, image.width.saturating_sub(1) as f32);
    let y = (y.clamp(0.0, 1.0) * image.height as f32 - 0.5)
        .clamp(0.0, image.height.saturating_sub(1) as f32);
    let col = x.floor() as usize;
    let row = y.floor() as usize;
    let next_col = (col + 1).min(image.width - 1);
    let next_row = (row + 1).min(image.height - 1);
    let pixel = |col, row, c| image.rgba[(row * image.width + col) * 4 + c] as f32 / 255.0;
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let component = |c| {
        mix(
            mix(pixel(col, row, c), pixel(next_col, row, c), x.fract()),
            mix(
                pixel(col, next_row, c),
                pixel(next_col, next_row, c),
                x.fract(),
            ),
            y.fract(),
        )
    };
    let a = component(3);
    let channel = |c| if a > 0.0 { component(c) / a } else { 0.0 };
    gpui::Rgba {
        r: channel(0),
        g: channel(1),
        b: channel(2),
        a,
    }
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
        if images.len() >= 32 {
            images.remove(0);
        }
        images.push((raster, Arc::clone(&image)));
        image
    })
}

pub fn shaded(
    art: &ThemeArt,
    size: [f32; 2],
    sidebar: &ardia_theme::theme_art::ArtSidebar,
) -> Arc<BackdropRaster> {
    let base = raster(art, size);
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
        if cache.len() >= 32 {
            cache.remove(0);
        }
        cache.push((base, sidebar.clone(), Arc::clone(&image)));
        image
    })
}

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
    fn classic_and_art_cross_fades_keep_their_endpoints_and_alpha() {
        let clear = Rgba::default();
        let red = Rgba {
            r: 1.0,
            a: 0.5,
            ..clear
        };
        let spec = BackdropLayerSpec {
            display_p3: false,
            base_tint: clear,
            ..Default::default()
        };
        let classic = BackdropGradients {
            raster: None,
            base: Some(BackdropGradient::even(&[red], [0.0, 0.0], [1.0, 1.0])),
            overlay: None,
            opacity: 1.0,
        };
        let art = BackdropGradients {
            raster: Some(Arc::new(BackdropRaster {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 128, 128],
            })),
            base: Some(BackdropGradient::even(&[clear], [0.0, 0.0], [1.0, 1.0])),
            overlay: None,
            opacity: 1.0,
        };
        for (from, to) in [(&classic, &art), (&art, &classic)] {
            let blend = |t| {
                crate::window::backdrop::blend_looks(
                    (&spec, from),
                    (&spec, to),
                    t,
                    [1200.0, 800.0],
                    true,
                )
                .1
            };
            assert_eq!(blend(0.0), *from);
            assert_eq!(blend(1.0), *to);
            let center = blend(0.5);
            let center = sample(center.raster.as_ref().unwrap(), 0.3, 0.4);
            assert!((center.a - 0.5).abs() < 0.005);
            assert!((center.r - 0.5).abs() < 0.01);
            assert!((center.b - 0.5).abs() < 0.01);
            let near = blend(0.9999);
            let near = sample(near.raster.as_ref().unwrap(), 0.3, 0.4);
            let expected = if to.raster.is_some() {
                [0.0, 1.0]
            } else {
                [1.0, 0.0]
            };
            assert!((near.r - expected[0]).abs() < 0.01 && (near.b - expected[1]).abs() < 0.01);
        }
    }
}
