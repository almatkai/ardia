use crate::common::{check_invariants, data_dir_with};
use ardia_state::people::people;
use ardia_state::persistence::session::{LoadOptions, SESSION, SessionSource};
use ardia_state::state::BrowserState;
use ardia_state::store::load_state;
use serde_json::{Value, json};

const ARDIOS_V11: &str = include_str!("../fixtures/session-v11-ardios.json");
const ARDIOS_V12: &str = include_str!("../fixtures/session-v12-ardios.json");
const UPSTREAM_V12: &str = include_str!("../fixtures/session-v12-upstream.json");
const NOW: i64 = 1_795_660_000_000;
const SPACE: &str = "p-mwur3ykub40s-av";
const SHARED_SPACE: &str = "p-mwur3ykub40s-lp";

fn loaded(doc: &Value, version: u64) -> BrowserState {
    let bytes = serde_json::to_vec(doc).expect("json");
    let (_dir, data) = data_dir_with(&[(SESSION, &bytes)]);
    let (state, report, _) = load_state(&data, LoadOptions::default(), NOW);
    assert_eq!(report.source, SessionSource::Primary);
    assert_eq!(report.from_version, Some(version));
    assert_eq!(report.dropped_rows, 0);
    let rows = |key: &str| match &doc[key] {
        Value::Array(rows) => rows.len(),
        Value::Object(rows) => rows.len(),
        _ => 0,
    };
    assert_eq!(state.tabs.len(), rows("tabs"));
    assert_eq!(state.groups.len(), rows("groups"));
    assert_eq!(state.profiles.len(), rows("profiles"));
    assert_eq!(state.windows.len(), rows("windows"));
    let saved = state.to_session_value();
    assert_eq!(
        saved["closedTabs"].as_array().map(Vec::len),
        Some(rows("closedTabs"))
    );
    check_invariants(&state);
    state
}

fn ardios_choices() -> Value {
    json!({
        "people": {
            "": {"name": "Me", "icon": "🐙", "color": "plum"},
            SPACE: {"name": "Work", "icon": null, "color": null}
        },
        "peopleFavoritesShared": true,
        "spaceTabsFollowProfile": true,
        "spaceLookFollowsProfile": false,
        "passkeySignInBrowser": "chrome",
        "musicVisualizer": "dots",
        "musicVisualizerColors": "cover",
        "playingTabEqualizer": true,
        "playerTrackWave": true,
        "playingNowAcrossProfiles": false,
        "warnBeforeClosingEasel": false,
        "swipeTuner": true,
        "swipeCreateDistance": 0.9,
        "swipeCreateSpeed": 2.0,
        "swipeWallHaptics": false
    })
}

fn chosen_by_an_ardios_user(fixture: &str) -> Value {
    let mut doc: Value = serde_json::from_str(fixture).expect("the fixture is JSON");
    let choices = ardios_choices();
    let mut chosen = doc["settingsMeta"]["chosen"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for (key, value) in choices.as_object().expect("settings") {
        doc["settings"][key] = value.clone();
        chosen.push(json!(key));
    }
    doc["settingsMeta"]["chosen"] = json!(chosen);
    let profile = &mut doc["profiles"][SPACE];
    profile["theme"]["art"] = json!({
        "points": [{"x": 0.25, "y": 0.75, "color": {"r": 0.2, "g": 0.3, "b": 0.4, "a": 1.0}}],
        "hardness": 81.0,
        "transparency": 34.0
    });
    doc["profiles"][SHARED_SPACE]["dataId"] = json!("default");
    doc
}

fn keeps_ardios_choices(state: &BrowserState) {
    let saved = state.to_session_value();
    for (key, value) in ardios_choices().as_object().expect("settings") {
        let kept = &saved["settings"][key];
        match value.as_f64() {
            Some(number) => assert_eq!(kept.as_f64(), Some(number), "{key}"),
            None => assert_eq!(kept, value, "{key}"),
        }
    }
    let art = &saved["profiles"][SPACE]["theme"]["art"];
    assert_eq!(art["hardness"], json!(81.0));
    assert_eq!(art["transparency"], json!(34.0));
    assert_eq!(art["points"].as_array().map(Vec::len), Some(1));
    let listed = people(state);
    let me = listed
        .iter()
        .find(|person| person.key.is_empty())
        .expect("the first person");
    assert_eq!(me.name, "Me");
    let spaces: Vec<&str> = me.spaces.iter().map(|id| id.as_str()).collect();
    assert_eq!(spaces, ["default", SHARED_SPACE]);
    assert!(listed.iter().any(|person| person.name == "Work"));
}

#[test]
fn an_ardios_session_of_either_version_keeps_its_spaces_people_art_and_settings() {
    for (fixture, version) in [(ARDIOS_V11, 11), (ARDIOS_V12, 12)] {
        let state = loaded(&chosen_by_an_ardios_user(fixture), version);
        keeps_ardios_choices(&state);
        assert!(state.settings.command_bar_switch_to_tab);
        assert!(state.settings.little_ardia_stays_on_top);
        let again = loaded(&state.to_session_value(), 11);
        keeps_ardios_choices(&again);
        assert_eq!(
            again.to_session_value()["tabs"],
            state.to_session_value()["tabs"]
        );
    }
}

#[test]
fn an_untouched_ardios_session_loads_with_every_row() {
    for (fixture, version) in [(ARDIOS_V11, 11), (ARDIOS_V12, 12)] {
        let doc: Value = serde_json::from_str(fixture).expect("the fixture is JSON");
        let state = loaded(&doc, version);
        assert!(state.settings.space_look_follows_profile);
        assert!(state.settings.warn_before_closing_easel);
    }
}

#[test]
fn an_upstream_session_loads_whole_and_takes_the_ardios_defaults() {
    let mut doc: Value = serde_json::from_str(UPSTREAM_V12).expect("the fixture is JSON");
    let deleting = json!([{
        "profile": "gone", "data": "gone", "name": "Gone", "containers": ["gone-work"]
    }]);
    doc["profileDataToDelete"] = deleting.clone();
    doc["settings"]["switchToExistingTab"] = json!("off");
    doc["settings"]["commandBarSwitchToTab"] = json!(false);
    doc["settings"]["littleArdiaStaysOnTop"] = json!(false);
    let state = loaded(&doc, 12);
    let saved = state.to_session_value();
    assert_eq!(saved["profileDataToDelete"], deleting);
    assert_eq!(saved["settings"]["switchToExistingTab"], json!("off"));
    assert_eq!(saved["settings"]["commandBarSwitchToTab"], json!(false));
    assert_eq!(saved["settings"]["littleArdiaStaysOnTop"], json!(false));
    assert!(state.settings.people.is_empty());
    assert!(state.settings.swipe_wall_haptics);
    assert_eq!(people(&state).len(), state.profiles.len());
}
