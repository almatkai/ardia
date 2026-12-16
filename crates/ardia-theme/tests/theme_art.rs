use ardia_theme::theme_art::{
    PatternInk, PatternKind, PhotoFilter, ThemeArt, ThemeEffects, ThemePattern, ThemePhoto,
};
use ardia_theme::{ProfileTheme, ThemeColor, ThemeStop};
use serde_json::json;

fn art() -> ThemeArt {
    ThemeArt {
        points: vec![
            ThemeStop {
                x: 0.0,
                y: 0.5,
                color: ThemeColor::new(1.0, 0.0, 0.0, 1.0),
            },
            ThemeStop {
                x: 1.0,
                y: 0.5,
                color: ThemeColor::new(0.0, 0.0, 1.0, 1.0),
            },
        ],
        hardness: 10.0,
        transparency: 0.0,
        edges: None,
        photo: None,
        pattern: None,
        effects: ThemeEffects::default(),
    }
}

#[test]
fn sanitation_limits_points_and_keeps_the_rest_of_a_theme() {
    let point = json!({"x": -2, "y": 4, "color": {"r": 2, "g": -1, "b": 0.5}});
    for count in [0, 1, 10, 11] {
        let raw = json!({"points": vec![point.clone(); count], "hardness": 900, "transparency": -1, "edges": 22});
        let sanitized = ThemeArt::sanitize(&raw);
        if count == 0 {
            assert!(sanitized.is_none());
            continue;
        }
        let sanitized = sanitized.unwrap();
        assert_eq!(sanitized.points.len(), count.min(10));
        assert_eq!((sanitized.points[0].x, sanitized.points[0].y), (0.0, 1.0));
        assert_eq!(
            (sanitized.hardness, sanitized.transparency, sanitized.edges),
            (100.0, 0.0, Some(20.0))
        );
    }
    let mut theme = ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch);
    let original = theme.to_value();
    for invalid in [
        json!(null),
        json!("garbage"),
        json!({"points": [false, {"x": "no"}]}),
        json!({"points": []}),
    ] {
        let mut raw = original.clone();
        raw["art"] = invalid;
        assert_eq!(ProfileTheme::sanitize(&raw).unwrap().to_value(), original);
    }
    theme.look.art = Some(art());
    theme.look.stops = art().classic_stops();
    assert_eq!(ProfileTheme::sanitize(&theme.to_value()).unwrap(), theme);
    assert!(original.get("art").is_none());
}

#[test]
fn layers_are_optional_bounded_and_independently_validated() {
    let mut raw = json!(art());
    assert!(raw.get("photo").is_none() && raw.get("pattern").is_none());
    raw["pattern"] = json!({"kind":"grid", "scale":500, "opacity":-1, "ink":"dark"});
    for file in [
        "../x.jpg",
        "/abs.jpg",
        "a.gif",
        "a\\b.png",
        "a b.jpg",
        &format!("{}.jpg", "a".repeat(93)),
    ] {
        raw["photo"] = json!({"file": file});
        let result = ThemeArt::sanitize(&raw).unwrap();
        assert_eq!(result.photo, None);
        assert_eq!(
            result.pattern,
            Some(ThemePattern {
                kind: PatternKind::Grid,
                opacity: 0.0,
                scale: 200.0,
                ink: PatternInk::Dark
            })
        );
    }
    raw["pattern"] = json!({"kind":"unknown"});
    raw["photo"] = json!({"file":"A_2-3.jpeg", "filterMode":"unknown", "blur":80, "filter":-2});
    let result = ThemeArt::sanitize(&raw).unwrap();
    assert_eq!(result.pattern, None);
    assert_eq!(
        serde_json::from_value::<ThemeArt>(raw.clone()).unwrap(),
        result
    );
    assert_eq!(
        result.photo,
        Some(ThemePhoto {
            file: "A_2-3.jpeg".into(),
            opacity: 100.0,
            filter: 0.0,
            filter_mode: PhotoFilter::Tint
        })
    );
    assert_eq!(result.effects.blur, 40.0);
    let mut fresh = raw.clone();
    fresh["effects"] = json!({"blur": 12, "brightness": 90, "saturation": -4});
    fresh["photo"] = json!({"file":"x.png", "blur": 30, "opacity": 140});
    let fresh = ThemeArt::sanitize(&fresh).unwrap();
    assert_eq!(
        fresh.effects,
        ThemeEffects {
            blur: 12.0,
            brightness: 50.0,
            saturation: 0.0
        }
    );
    assert_eq!(fresh.photo.unwrap().opacity, 100.0);
    raw["photo"] = json!({"file":"x.png"});
    raw["pattern"] = json!({"kind":"dots"});
    let result = ThemeArt::sanitize(&raw).unwrap();
    assert_eq!(
        result.photo,
        Some(ThemePhoto {
            file: "x.png".into(),
            ..Default::default()
        })
    );
    assert_eq!(result.pattern, Some(ThemePattern::default()));
}

#[test]
fn layers_round_trip_through_json_and_profile_looks() {
    let mut theme = ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch);
    for kind in PatternKind::ALL {
        assert_eq!(PatternKind::from_key(kind.key()), Some(kind));
        for filter_mode in PhotoFilter::ALL {
            assert_eq!(PhotoFilter::from_key(filter_mode.key()), Some(filter_mode));
            let mut art = art();
            art.photo = Some(ThemePhoto {
                file: "test.jpg".into(),
                filter_mode,
                ..Default::default()
            });
            art.pattern = Some(ThemePattern {
                kind,
                ..Default::default()
            });
            assert_eq!(serde_json::from_value::<ThemeArt>(json!(art)).unwrap(), art);
            theme.look.stops = art.classic_stops();
            theme.look.art = Some(art);
            assert_eq!(ProfileTheme::sanitize(&theme.to_value()).unwrap(), theme);
        }
    }
}

#[test]
fn renderer_matches_symmetry_hardness_and_premultiplication() {
    let mut art = art();
    let center = art.sample(0.5, 0.5, 1.16);
    let expected = ardia_theme::color::mix_oklab([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.5);
    for i in 0..3 {
        assert!((center[i] - expected[i]).abs() < 0.002);
    }
    art.hardness = 0.0;
    let soft = art.sample(0.0, 0.5, 1.16);
    art.hardness = 100.0;
    let hard = art.sample(0.0, 0.5, 1.16);
    assert!(hard[0] > soft[0] && hard[2] < soft[2]);
    assert!(hard[0] > 0.99 && hard[2] < 0.002);
    art.transparency = 50.0;
    for pixel in art.render(31, 27).as_chunks::<4>().0.iter() {
        assert_eq!(pixel[3], 128);
        assert!(pixel[..3].iter().all(|&v| v <= pixel[3]));
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            art.sample(value, value, value)
                .iter()
                .all(|v| v.is_finite())
        );
    }
    assert!(art.render(0, 1).is_empty());
}

#[test]
fn classic_stops_are_taken_from_the_art() {
    let mut art = art();
    art.points = (0..10)
        .map(|i| ThemeStop {
            x: i as f64 / 10.0,
            ..art.points[0]
        })
        .collect();
    assert_eq!(
        art.classic_stops(),
        vec![art.points[0], art.points[4], art.points[9]]
    );
}

#[test]
fn edges_override_only_the_amount_and_keep_frame_rules() {
    use ardia_theme::layout::{FrameRules, themed_page_frame_inset};
    assert_eq!(
        themed_page_frame_inset(9.0, None, FrameRules::default()),
        9.0
    );
    assert_eq!(
        themed_page_frame_inset(9.0, Some(20.0), FrameRules::default()),
        20.0
    );
    assert_eq!(
        themed_page_frame_inset(9.0, Some(0.0), FrameRules::default()),
        0.0
    );
    assert_eq!(
        themed_page_frame_inset(
            9.0,
            Some(20.0),
            FrameRules {
                borderless_mode: true,
                ..Default::default()
            }
        ),
        0.0
    );
    assert_eq!(
        themed_page_frame_inset(
            9.0,
            Some(20.0),
            FrameRules {
                full_screen: true,
                zero_in_full_screen: true,
                ..Default::default()
            }
        ),
        0.0
    );
}

#[test]
#[ignore]
fn renderer_timing() {
    let mut art = art();
    art.points = (0..10)
        .map(|i| ThemeStop {
            x: (i % 5) as f64 / 4.0,
            y: (i / 5) as f64,
            color: art.points[i % 2].color,
        })
        .collect();
    let mut times = Vec::new();
    for i in 0..100 {
        art.points[0].x = i as f64 / 100.0;
        let start = std::time::Instant::now();
        std::hint::black_box(art.render(128, 96));
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "128x96, 10 points: p50={:.3}ms p95={:.3}ms max={:.3}ms",
        times[50], times[95], times[99]
    );
}

#[test]
fn art_ink_uses_sidebar_luminance_and_meets_contrast_on_uniform_looks() {
    for (value, expected_dark) in [(0.02, true), (0.98, false)] {
        let mut look = ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch).look;
        let mut art = art();
        art.points.truncate(1);
        art.points[0].color = ThemeColor::new(value, value, value, 1.0);
        look.art = Some(art);
        assert_eq!(look.readable_dark(true), expected_dark);
        let tint = look.opaque_tint(true);
        let ink = ardia_theme::ink_on(&tint, expected_dark);
        assert!(
            tint.into_iter()
                .all(|surface| ink.contrast_ratio(surface) >= 4.5)
        );
    }
}

#[test]
fn art_keeps_its_colors_when_the_app_appearance_changes() {
    let mut theme = ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch);
    let mut art = art();
    for point in &mut art.points {
        point.color = ThemeColor::new(0.95, 0.95, 0.95, 1.0);
    }
    theme.look.art = Some(art.clone());
    assert_eq!(
        theme
            .shown(true, ardia_theme::LookSource::App)
            .look
            .look
            .art,
        Some(art)
    );
}

#[test]
fn the_sidebar_ink_reads_over_the_unshaded_art_and_keeps_ink_near_a_tie() {
    let art = art();
    let treatment = art.sidebar(1.5, 0.3, 0.16, None);
    let [darkest, lightest] = treatment.tint;
    assert!(darkest.luminance() <= lightest.luminance());
    let worst = |ink: ardia_theme::RgbaColor| {
        ink.contrast_ratio(darkest)
            .min(ink.contrast_ratio(lightest))
    };
    let (chosen, other) = if treatment.dark_ink {
        (ardia_theme::RgbaColor::BLACK, ardia_theme::RgbaColor::WHITE)
    } else {
        (ardia_theme::RgbaColor::WHITE, ardia_theme::RgbaColor::BLACK)
    };
    assert!(worst(chosen) >= worst(other));
    let mut neutral = art;
    neutral.points.truncate(1);
    neutral.points[0].color = ThemeColor::new(0.46, 0.46, 0.46, 1.0);
    assert!(neutral.sidebar(1.5, 0.3, 0.16, Some(true)).dark_ink);
    assert!(!neutral.sidebar(1.5, 0.3, 0.16, Some(false)).dark_ink);
}
