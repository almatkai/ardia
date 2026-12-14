use ardia_theme::theme_art::ThemeArt;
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
    for pixel in art.render(31, 27).chunks_exact(4) {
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
