use super::*;
use ::image::{Rgb, RgbImage};
use ardia_theme::theme_art::{PatternInk, PatternKind, PhotoFilter, ThemePattern, ThemePhoto};

const SIZE: [f32; 2] = [128.0; 2];

fn art() -> ThemeArt {
    let look = ardia_theme::ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch);
    let mut art = ThemeArt::seeded(&look.look, 1.0);
    art.transparency = 0.0;
    art
}

fn checker(path: &Path) -> RgbImage {
    let image = RgbImage::from_fn(128, 128, |x, y| {
        if (x / 2 + y / 2) % 2 == 0 {
            Rgb([245, 210, 205])
        } else {
            Rgb([15, 10, 80])
        }
    });
    image.save(path).unwrap();
    image
}

#[test]
fn every_pattern_draws_and_zero_opacity_preserves_the_mesh() {
    let mut art = art();
    let mesh = raster(&art, SIZE);
    for kind in PatternKind::ALL {
        for ink in [PatternInk::Light, PatternInk::Dark] {
            art.pattern = Some(ThemePattern {
                kind,
                ink,
                ..Default::default()
            });
            let pattern = raster(&art, SIZE);
            assert_ne!(pattern.rgba, mesh.rgba, "{kind:?}");
            art.pattern.as_mut().unwrap().opacity = 0.0;
            assert_eq!(raster(&art, SIZE).rgba, mesh.rgba);
        }
    }
}

#[test]
fn photo_endpoints_match_source_and_mesh_and_bad_files_fall_back() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("checker.png");
    let source = checker(&file);
    let mut art = art();
    let mesh = raster(&art, SIZE);
    art.photo = Some(ThemePhoto {
        file: "checker.png".into(),
        filter: 0.0,
        ..Default::default()
    });
    let photo = layers(&art, SIZE, Some(&file));
    for (pixel, rgb) in photo.rgba.as_chunks::<4>().0.iter().zip(source.pixels()) {
        assert_eq!(pixel[..3], rgb.0);
        assert_eq!(pixel[3], 255);
    }
    for name in ["missing.png", "corrupt.jpg"] {
        let path = dir.path().join(name);
        if name == "corrupt.jpg" {
            std::fs::write(&path, b"not an image").unwrap();
        }
        assert_eq!(layers(&art, SIZE, Some(&path)).rgba, mesh.rgba);
    }
    art.photo.as_mut().unwrap().filter = 100.0;
    assert_eq!(layers(&art, SIZE, Some(&file)).rgba, mesh.rgba);
    for mode in PhotoFilter::ALL {
        art.photo.as_mut().unwrap().filter_mode = mode;
        let mixed = layers(&art, SIZE, Some(&file));
        assert_ne!(mixed.rgba, photo.rgba);
        if mode == PhotoFilter::Color {
            let lum =
                |p: &[u8]| 0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2]);
            for (p, q) in mixed
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(photo.rgba.as_chunks::<4>().0)
            {
                assert!((lum(p) - lum(q)).abs() <= 0.51);
            }
        }
    }
}

#[test]
fn blur_smooths_the_whole_background_and_survives_filter_and_pattern_edits() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("checker.png");
    checker(&file);
    let mut art = art();
    art.photo = Some(ThemePhoto {
        file: "checker.png".into(),
        filter: 0.0,
        ..Default::default()
    });
    let sharp = layers(&art, SIZE, Some(&file));
    art.effects.blur = 40.0;
    let soft = layers(&art, SIZE, Some(&file));
    let variation = |image: &BackdropRaster| {
        image
            .rgba
            .as_chunks::<4>()
            .0
            .windows(2)
            .map(|p| (i64::from(p[0][0]) - i64::from(p[1][0])).pow(2))
            .sum::<i64>()
    };
    assert!(variation(&soft) < variation(&sharp) / 4);
    art.pattern = Some(ThemePattern::default());
    let patterned = layers(&art, SIZE, Some(&file));
    assert_ne!(patterned.rgba, soft.rgba);
    art.photo.as_mut().unwrap().filter = 60.0;
    let tinted = layers(&art, SIZE, Some(&file));
    assert_ne!(tinted.rgba, patterned.rgba);
    assert!(Arc::ptr_eq(&tinted, &layers(&art, SIZE, Some(&file))));
    art.photo = None;
    art.pattern = Some(ThemePattern {
        opacity: 100.0,
        ..Default::default()
    });
    let crisp_dots = {
        let mut plain = art.clone();
        plain.effects.blur = 0.0;
        layers(&plain, SIZE, None)
    };
    assert!(variation(&layers(&art, SIZE, None)) < variation(&crisp_dots) / 2);
}

#[test]
fn photo_opacity_fades_the_photo_into_the_colours() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("checker.png");
    checker(&file);
    let mut art = art();
    let mesh = layers(&art, SIZE, None);
    art.photo = Some(ThemePhoto {
        file: "checker.png".into(),
        filter: 0.0,
        ..Default::default()
    });
    let full = layers(&art, SIZE, Some(&file));
    art.photo.as_mut().unwrap().opacity = 0.0;
    assert_eq!(layers(&art, SIZE, Some(&file)).rgba, mesh.rgba);
    art.photo.as_mut().unwrap().opacity = 50.0;
    let half = layers(&art, SIZE, Some(&file));
    for ((h, f), m) in half
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(full.rgba.as_chunks::<4>().0)
        .zip(mesh.rgba.as_chunks::<4>().0)
    {
        for c in 0..3 {
            let expected = (f32::from(f[c]) + f32::from(m[c])) / 2.0;
            assert!((f32::from(h[c]) - expected).abs() <= 1.0);
        }
    }
}

#[test]
fn brightness_and_saturation_tone_every_layer_and_keep_alpha() {
    let mut art = art();
    art.transparency = 40.0;
    let mesh = raster(&art, SIZE);
    let mean = |image: &BackdropRaster| {
        image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
            .sum::<u64>()
    };
    art.effects.brightness = 30.0;
    let bright = raster(&art, SIZE);
    assert!(mean(&bright) > mean(&mesh));
    art.effects.brightness = 0.0;
    art.effects.saturation = 0.0;
    let gray = raster(&art, SIZE);
    for (g, m) in gray
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(mesh.rgba.as_chunks::<4>().0)
    {
        assert_eq!(g[3], m[3]);
        assert!(g[0].abs_diff(g[1]) <= 1 && g[1].abs_diff(g[2]) <= 1);
        assert!(g[..3].iter().all(|&v| v <= g[3]));
    }
}

#[test]
fn layered_rasters_use_device_pixels_up_to_the_cap_and_stay_premultiplied() {
    let mut art = art();
    art.transparency = 75.0;
    art.pattern = Some(ThemePattern::default());
    for (size, expected) in [
        ([410.0, 720.0], [410, 720]),
        ([3200.0, 2000.0], [1600, 1000]),
        ([3024.0, 1898.0], [1600, 1004]),
        ([5000.0, 5000.0], [1600, 1600]),
    ] {
        let out = raster(&art, size);
        assert_eq!([out.width, out.height], expected);
        assert!(out.valid(), "{size:?}");
        let gradients = gpui::BackdropGradients {
            raster: Some(Arc::clone(&out)),
            ..Default::default()
        };
        assert!(gradients.sanitized().raster.is_some(), "{size:?}");
        assert!(
            out.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[3] == 64 && p[..3].iter().all(|&v| v <= p[3]))
        );
    }
}

#[test]
#[ignore = "@almatkai until 2027-06-30: opt-in layered raster timing, cargo test --release -p ardia-ui layered_raster_timing -- --ignored --nocapture"]
fn layered_raster_timing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("checker.png");
    checker(&path);
    let mut art = art();
    art.photo = Some(ThemePhoto {
        file: "checker.png".into(),
        ..Default::default()
    });
    art.effects.blur = 24.0;
    art.pattern = Some(ThemePattern::default());
    let mut times = Vec::new();
    for i in 0..31 {
        art.photo.as_mut().unwrap().filter = f64::from(i + 1);
        let start = std::time::Instant::now();
        std::hint::black_box(layers(&art, [1600.0, 1000.0], Some(&path)));
        times.push(start.elapsed());
    }
    let cold = times.remove(0);
    times.sort();
    println!(
        "1600x1000 cold={cold:?} slider p50={:?} p95={:?}",
        times[15], times[28]
    );
}
