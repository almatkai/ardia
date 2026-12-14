use ardia_sync::links::{
    ThemeChoice, angles_of, theme_from_record, theme_value_from_record, without_angles,
};
use ardia_theme::ProfileTheme;
use serde_json::json;

#[test]
fn art_survives_the_split_angle_sync_wire_format() {
    let raw = json!({
        "stops": [{"x": 0.5, "y": 0.5, "color": {"r": 0.2, "g": 0.3, "b": 0.4, "a": 1}}],
        "angle": 212,
        "art": {"points": [{"x": 0.25, "y": 0.75, "color": {"r": 0.2, "g": 0.3, "b": 0.4, "a": 1}}], "hardness": 81, "transparency": 34, "edges": 20}
    });
    let mut theme = ProfileTheme::sanitize(&raw).unwrap();
    theme.look.art.as_mut().unwrap().pattern =
        Some(ardia_theme::theme_art::ThemePattern::default());
    theme.dark = Some(theme.look.clone());
    let mut value = theme.to_value();
    for path in ["/art", "/dark/art"] {
        value.pointer_mut(path).unwrap()["photo"] = json!({"file":"local.jpg"});
    }
    let untrusted = json!({"t": value});
    assert_eq!(
        theme_value_from_record(Some(&untrusted), None).unwrap(),
        theme.to_value()
    );
    let record = json!({"t": without_angles(&value)});
    assert_eq!(record["t"], without_angles(&theme.to_value()));
    assert!(record["t"]["art"].get("photo").is_none());
    assert!(record["t"]["dark"]["art"].get("photo").is_none());
    let angles = angles_of(&value);
    let restored = theme_from_record(Some(&record), Some(&angles));
    let Some(ThemeChoice::Custom(restored)) = restored else {
        panic!("custom art survives");
    };
    assert_eq!(*restored, theme);
    let value = theme_value_from_record(Some(&record), Some(&angles)).unwrap();
    assert_eq!(ProfileTheme::sanitize(&value).unwrap(), theme);
}
