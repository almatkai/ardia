mod common;

use std::sync::Arc;

use ardia_state::actions::Action;
use ardia_state::model::TabPin;
use ardia_state::persistence::session::{LoadOptions, session_from_doc};
use ardia_state::{BrowserState, ProfileId, TabId, WindowId};
use common::{World, check_invariants, reloaded};

fn create_profile(w: &mut World, name: &str) -> ProfileId {
    w.act(Action::CreateProfile {
        name: name.into(),
        color: None,
        icon: None,
    })
    .profile
    .unwrap()
}

fn pin(w: &mut World, window: &WindowId, url: &str, kind: TabPin) -> TabId {
    let tab = w.open_tab(window, url);
    w.act(Action::SetPin {
        tab: tab.clone(),
        pin: Some(kind),
    });
    tab
}

fn favorites(state: &BrowserState, window: &WindowId, space: &ProfileId) -> Vec<String> {
    state
        .view_tabs(window.as_str(), Some(space))
        .iter()
        .filter(|t| t.pin.as_ref().is_some_and(TabPin::is_tile))
        .map(|t| t.pinned_url.clone().unwrap_or_else(|| t.url.clone()))
        .collect()
}

fn legacy_group() -> (World, WindowId, ProfileId, ProfileId) {
    let mut w = World::new();
    let first = w.default_profile();
    let second = create_profile(&mut w, "Work");
    let window = w.open();
    for url in ["https://a.test/", "https://b.test/"] {
        pin(&mut w, &window, url, TabPin::TILE);
    }
    pin(&mut w, &window, "https://first-pin.test/", TabPin::Row);
    w.open_tab(&window, "https://first-open.test/");
    w.act(Action::SwitchProfile {
        window: window.clone(),
        profile: second.clone(),
    });
    for url in ["https://b.test/", "https://c.test/"] {
        pin(&mut w, &window, url, TabPin::TILE);
    }
    pin(&mut w, &window, "https://second-pin.test/", TabPin::Row);
    w.open_tab(&window, "https://second-open.test/");
    Arc::make_mut(
        Arc::make_mut(&mut w.state.profiles)
            .get_mut(&second)
            .unwrap(),
    )
    .data_id = Some(first.to_string());
    (w, window, first, second)
}

fn load_legacy(w: &World) -> BrowserState {
    let mut doc = w.state.to_session_value().as_object().unwrap().clone();
    doc["settings"]
        .as_object_mut()
        .unwrap()
        .remove("peopleFavoritesShared");
    let (data, dropped) = session_from_doc(doc, LoadOptions::default());
    assert_eq!(dropped, 0);
    BrowserState::from_session(data, w.now)
}

#[test]
fn loading_shared_spaces_merges_favorites_without_losing_tabs_or_space_pins() {
    let (w, window, first, second) = legacy_group();
    let original_tabs: Vec<_> = w.state.tabs.keys().cloned().collect();
    let loaded = load_legacy(&w);
    for space in [&first, &second] {
        assert!(loaded.profiles[space].share_top_apps);
        assert_eq!(
            favorites(&loaded, &window, space),
            ["https://a.test/", "https://b.test/", "https://c.test/"]
        );
    }
    for id in original_tabs {
        assert_eq!(loaded.tabs[&id].url, w.state.tabs[&id].url);
        assert_eq!(loaded.tabs[&id].profile_id, w.state.tabs[&id].profile_id);
        if w.state.tabs[&id].pin == Some(TabPin::Row) {
            assert_eq!(loaded.tabs[&id].pin, Some(TabPin::Row));
        }
    }
    assert_eq!(
        loaded.settings.get("peopleFavoritesShared"),
        Some(true.into())
    );
    check_invariants(&loaded);
}

#[test]
fn loading_nine_independent_spaces_leaves_their_data_unchanged() {
    let mut w = World::new();
    let mut spaces = vec![w.default_profile()];
    for index in 1..9 {
        spaces.push(create_profile(&mut w, &format!("Space {index}")));
    }
    let window = w.open();
    for (index, space) in spaces.iter().enumerate() {
        w.act(Action::SwitchProfile {
            window: window.clone(),
            profile: space.clone(),
        });
        pin(
            &mut w,
            &window,
            &format!("https://{index}.test/"),
            TabPin::TILE,
        );
        w.open_tab(&window, &format!("https://open-{index}.test/"));
    }
    let baseline = reloaded(&w.state, w.now);
    let loaded = load_legacy(&w);
    assert_eq!(loaded.to_session_value(), baseline.to_session_value());
    for (index, space) in spaces.iter().enumerate() {
        assert!(!loaded.profiles[space].share_top_apps);
        assert_eq!(
            favorites(&loaded, &window, space),
            [format!("https://{index}.test/")]
        );
    }
    check_invariants(&loaded);
}

#[test]
fn loading_an_upgraded_session_twice_does_not_change_it_again() {
    let (w, _, _, _) = legacy_group();
    let once = load_legacy(&w);
    let twice = reloaded(&once, w.now);
    assert_eq!(twice.to_session_value(), once.to_session_value());
    check_invariants(&once);
    check_invariants(&twice);
}

#[test]
fn new_spaces_share_favorites_but_keep_row_pins_separate() {
    let mut w = World::new();
    let first = w.default_profile();
    let window = w.open();
    let second = w
        .act(Action::CreateSpace {
            person: w.state.profiles[&first].engine_profile(),
            name: "Work".into(),
        })
        .profile
        .unwrap();
    pin(&mut w, &window, "https://first-pin.test/", TabPin::Row);
    pin(&mut w, &window, "https://a.test/", TabPin::TILE);
    w.act(Action::SwitchProfile {
        window: window.clone(),
        profile: second.clone(),
    });
    pin(&mut w, &window, "https://second-pin.test/", TabPin::Row);
    pin(&mut w, &window, "https://b.test/", TabPin::TILE);
    for space in [&first, &second] {
        assert!(w.state.profiles[space].share_top_apps);
        assert_eq!(
            favorites(&w.state, &window, space),
            ["https://a.test/", "https://b.test/"]
        );
        let rows: Vec<_> = w
            .state
            .view_tabs(window.as_str(), Some(space))
            .iter()
            .filter(|t| t.pin == Some(TabPin::Row))
            .map(|t| t.url.clone())
            .collect();
        assert_eq!(
            rows,
            [if space == &first {
                "https://first-pin.test/"
            } else {
                "https://second-pin.test/"
            }]
        );
    }
    check_invariants(&w.state);
}

#[test]
fn sharing_data_between_lone_spaces_also_shares_their_favorites() {
    let mut w = World::new();
    let first = w.default_profile();
    let second = create_profile(&mut w, "Work");
    let window = w.open();
    pin(&mut w, &window, "https://a.test/", TabPin::TILE);
    w.act(Action::SwitchProfile {
        window: window.clone(),
        profile: second.clone(),
    });
    pin(&mut w, &window, "https://b.test/", TabPin::TILE);
    w.act(Action::ShareProfileData {
        profile: second.clone(),
        with: first.clone(),
    });
    for space in [&first, &second] {
        assert!(w.state.profiles[space].share_top_apps);
        assert_eq!(
            favorites(&w.state, &window, space),
            ["https://a.test/", "https://b.test/"]
        );
    }
    check_invariants(&w.state);
}
