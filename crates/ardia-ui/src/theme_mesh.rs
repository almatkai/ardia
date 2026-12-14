use std::cell::RefCell;
use std::sync::Arc;

use ardia_theme::theme_art::ThemeArt;
use gpui::BackdropRaster;

thread_local! {
    static CACHE: RefCell<Vec<(ThemeArt, [usize; 2], Arc<BackdropRaster>)>> = const { RefCell::new(Vec::new()) };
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
    let col = (x.clamp(0.0, 1.0) * image.width.saturating_sub(1) as f32) as usize;
    let row = (y.clamp(0.0, 1.0) * image.height.saturating_sub(1) as f32) as usize;
    let i = (row * image.width + col) * 4;
    let a = image.rgba[i + 3] as f32 / 255.0;
    let channel = |c| {
        if a > 0.0 {
            image.rgba[i + c] as f32 / 255.0 / a
        } else {
            0.0
        }
    };
    gpui::Rgba {
        r: channel(0),
        g: channel(1),
        b: channel(2),
        a,
    }
}
