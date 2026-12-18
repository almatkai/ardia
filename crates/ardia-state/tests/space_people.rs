mod common;

use std::sync::Arc;

use ardia_state::actions::{Action, NewTab, ProfilePatch};
use ardia_state::ids::{ProfileId, WindowId};
use ardia_state::model::TabPin;
use ardia_state::people::{front_of, members, person_of, space_order, spaces};
use ardia_state::profiles::Profile;
use ardia_state::settings::SettingsPatch;
use ardia_state::tabs::is_new_tab_url;
use common::{World, check_invariants, reloaded};

struct Setup {
    w: World,
    win: WindowId,
    home: ProfileId,
    other: ProfileId,
    other_person: String,
}

fn setup() -> Setup {
    let mut w = World::new();
    let win = w.open();
    let home = w.default_profile();
    let other = w
        .act(Action::CreatePerson { name: "Max".into() })
        .profile
        .unwrap();
    let other_person = person_of(&w.state, &other).unwrap().key;
    Setup {
        w,
        win,
        home,
        other,
        other_person,
    }
}

fn switch_person(w: &mut World, win: &WindowId, space: &ProfileId, person: &str) -> ProfileId {
    w.act(Action::SetSpacePerson {
        window: win.clone(),
        space: space.clone(),
        person: person.to_owned(),
    })
    .profile
    .unwrap()
}

fn urls_of(w: &World, profile: &ProfileId) -> Vec<String> {
    let win = w.state.windows.values().next().unwrap();
    win.tab_ids
        .iter()
        .filter_map(|id| w.state.tabs.get(id))
        .filter(|t| t.profile_id == *profile)
        .map(|t| t.url.clone())
        .collect()
}

fn turn_on(w: &mut World, key: &str) {
    w.act(Action::UpdateSettings {
        patch: SettingsPatch::new().set(key, true),
        from_sync: false,
    });
}

#[test]
fn space_order_lists_the_front_member_of_every_space_across_people() {
    let Setup {
        mut w,
        win,
        home,
        other,
        other_person,
    } = setup();
    assert_eq!(spaces(&w.state), vec![home.clone(), other.clone()]);
    let twin = switch_person(&mut w, &win, &home, &other_person);
    assert_ne!(twin, home);
    assert_eq!(members(&w.state, &home), vec![twin.clone(), home.clone()]);
    assert_eq!(front_of(&w.state, &home), twin);
    assert_eq!(spaces(&w.state), vec![twin.clone(), other.clone()]);
    assert_eq!(
        space_order(&w.state, &twin),
        vec![twin.clone(), other.clone()]
    );
    assert_eq!(space_order(&w.state, &other), vec![twin.clone(), other]);
    assert_eq!(w.state.windows[&win].profile_id, twin);
    assert_eq!(
        person_of(&w.state, &twin).unwrap().key,
        other_person,
        "the space now runs as the other person"
    );
    assert_eq!(w.state.profiles[&twin].name, w.state.profiles[&home].name);
    check_invariants(&w.state);
}

#[test]
fn switching_a_space_person_keeps_both_tab_sets_and_leaves_other_spaces_alone() {
    let Setup {
        mut w,
        win,
        home,
        other,
        other_person,
    } = setup();
    let kept = w.open_tab(&win, "https://home.test/");
    let other_before = w.state.profiles[&other].clone();
    let other_tabs: Vec<_> = w
        .state
        .tabs
        .values()
        .filter(|t| t.profile_id == other)
        .map(|t| t.id.clone())
        .collect();
    let twin = switch_person(&mut w, &win, &home, &other_person);
    assert!(w.state.tabs.contains_key(&kept), "the old page stays open");
    assert_eq!(w.state.tabs[&kept].profile_id, home);
    assert!(!urls_of(&w, &home).is_empty());
    w.open_tab(&win, "https://twin.test/");
    let profiles_before = w.state.profiles.len();
    let back = switch_person(&mut w, &win, &twin, "");
    assert_eq!(back, home);
    assert_eq!(
        w.state.profiles.len(),
        profiles_before,
        "the twin is reused"
    );
    assert_eq!(w.state.windows[&win].profile_id, home);
    assert_eq!(w.state.windows[&win].active_tab_ids.get(&home), Some(&kept));
    assert!(urls_of(&w, &twin).contains(&"https://twin.test/".to_owned()));
    assert!(
        !urls_of(&w, &home).contains(&"https://twin.test/".to_owned()),
        "a person with pages of their own keeps them"
    );
    let mut other_after = (*w.state.profiles[&other]).clone();
    assert!(
        other_after.share_top_apps,
        "a person's spaces share favorites"
    );
    other_after.share_top_apps = other_before.share_top_apps;
    assert_eq!(other_after, *other_before);
    let after: Vec<_> = w
        .state
        .tabs
        .values()
        .filter(|t| t.profile_id == other)
        .map(|t| t.id.clone())
        .collect();
    assert_eq!(after, other_tabs);
    assert_eq!(spaces(&w.state), vec![home, other]);
    check_invariants(&w.state);
}

fn pages_of(w: &World, profile: &ProfileId) -> Vec<String> {
    urls_of(w, profile)
        .into_iter()
        .filter(|url| !is_new_tab_url(url))
        .collect()
}

#[test]
fn a_person_new_to_a_space_starts_from_the_links_already_open_there() {
    let Setup {
        mut w,
        win,
        home,
        other_person,
        ..
    } = setup();
    w.act(Action::NewTab {
        window: win.clone(),
        tab: NewTab {
            url: Some("https://pinned.test/".into()),
            pin: Some(TabPin::Row),
            ..NewTab::default()
        },
    });
    w.open_tab(&win, "https://first.test/");
    let active = w.open_tab(&win, "https://second.test/");
    let home_pages = pages_of(&w, &home);
    let home_tabs: Vec<_> = w
        .state
        .tabs
        .values()
        .filter(|t| t.profile_id == home)
        .map(|t| t.id.clone())
        .collect();
    let twin = switch_person(&mut w, &win, &home, &other_person);
    assert_eq!(pages_of(&w, &twin), home_pages);
    let shown = w.state.windows[&win].active_tab_ids.get(&twin).cloned();
    assert_eq!(
        shown.map(|id| w.state.tabs[&id].url.clone()),
        Some(w.state.tabs[&active].url.clone()),
        "the page that was in front stays in front"
    );
    assert!(
        w.state
            .tabs
            .values()
            .any(|t| t.profile_id == twin && t.pin == Some(TabPin::Row))
    );
    let still_home: Vec<_> = w
        .state
        .tabs
        .values()
        .filter(|t| t.profile_id == home)
        .map(|t| t.id.clone())
        .collect();
    assert_eq!(still_home, home_tabs, "the source tabs stay open");
    check_invariants(&w.state);
}

#[test]
fn a_new_profile_made_from_a_space_row_starts_from_its_links() {
    let Setup {
        mut w, win, home, ..
    } = setup();
    w.open_tab(&win, "https://kept.test/");
    let home_pages = pages_of(&w, &home);
    let made = w
        .act(Action::CreatePersonInSpace {
            window: win.clone(),
            space: home,
            name: "Ann".into(),
        })
        .profile
        .unwrap();
    assert_eq!(pages_of(&w, &made), home_pages);
    check_invariants(&w.state);
}

#[test]
fn following_tabs_copies_the_tab_list_and_keeps_matching_live_pages() {
    let Setup {
        mut w,
        win,
        home,
        other_person,
        ..
    } = setup();
    w.open_tab(&win, "https://home-start.test/");
    let twin = switch_person(&mut w, &win, &home, &other_person);
    let shared = w.open_tab(&win, "https://shared.test/");
    w.open_tab(&win, "https://twin-only.test/");
    switch_person(&mut w, &win, &twin, "");
    turn_on(&mut w, "spaceTabsFollowProfile");
    w.act(Action::NewTab {
        window: win.clone(),
        tab: NewTab {
            url: Some("https://pinned.test/".into()),
            pin: Some(TabPin::Row),
            ..NewTab::default()
        },
    });
    w.open_tab(&win, "https://shared.test/");
    w.open_tab(&win, "https://home-only.test/");
    let home_urls = pages_of(&w, &home);
    let home_tabs = w
        .state
        .tabs
        .values()
        .filter(|t| t.profile_id == home)
        .count();
    switch_person(&mut w, &win, &home, &other_person);
    assert_eq!(w.state.windows[&win].profile_id, twin);
    let twin_urls = urls_of(&w, &twin);
    for url in &home_urls {
        assert!(twin_urls.contains(url), "{url} follows into {twin_urls:?}");
    }
    assert!(!twin_urls.contains(&"https://twin-only.test/".to_owned()));
    assert!(
        w.state.tabs.contains_key(&shared),
        "the matching page is kept"
    );
    assert!(
        w.state
            .tabs
            .values()
            .any(|t| t.profile_id == twin && t.pin == Some(TabPin::Row))
    );
    assert_eq!(
        w.state
            .tabs
            .values()
            .filter(|t| t.profile_id == home)
            .count(),
        home_tabs,
        "the source tabs stay open"
    );
    check_invariants(&w.state);
}

#[test]
fn following_the_look_shares_name_and_theme_edits_with_every_person() {
    let Setup {
        mut w,
        win,
        home,
        other_person,
        ..
    } = setup();
    let twin = switch_person(&mut w, &win, &home, &other_person);
    w.act(Action::UpdateSettings {
        patch: SettingsPatch::new().set("spaceLookFollowsProfile", false),
        from_sync: false,
    });
    w.act(Action::UpdateProfile {
        profile: twin.clone(),
        patch: ProfilePatch {
            name: Some("Separate".into()),
            ..ProfilePatch::default()
        },
    });
    assert_ne!(w.state.profiles[&home].name, "Separate");
    w.act(Action::UpdateSettings {
        patch: SettingsPatch::new().set("spaceLookFollowsProfile", true),
        from_sync: false,
    });
    w.act(Action::UpdateProfile {
        profile: twin.clone(),
        patch: ProfilePatch {
            name: Some("Work".into()),
            color: Some(ardia_theme::ProfileColor::Green),
            icon: Some(Some("💼".into())),
            ..ProfilePatch::default()
        },
    });
    let (a, b) = (&w.state.profiles[&home], &w.state.profiles[&twin]);
    assert_eq!(
        (&a.name, &a.color, &a.icon, &a.theme),
        (&b.name, &b.color, &b.icon, &b.theme)
    );
    assert_eq!(a.name, "Work");
    check_invariants(&w.state);
}

#[test]
fn deleting_a_space_removes_every_person_in_it() {
    let Setup {
        mut w,
        win,
        home,
        other,
        other_person,
    } = setup();
    w.act(Action::SwitchProfile {
        window: win.clone(),
        profile: other.clone(),
    });
    w.open_tab(&win, "https://other.test/");
    let twin = switch_person(&mut w, &win, &other, "");
    w.open_tab(&win, "https://twin.test/");
    assert_eq!(members(&w.state, &other).len(), 2);
    w.act(Action::DeleteProfile {
        profile: twin.clone(),
    });
    assert!(!w.state.profiles.contains_key(&twin));
    assert!(!w.state.profiles.contains_key(&other));
    assert!(
        w.state
            .tabs
            .values()
            .all(|t| t.profile_id != twin && t.profile_id != other)
    );
    assert_eq!(spaces(&w.state), vec![home.clone()]);
    assert_eq!(w.state.windows[&win].profile_id, home);
    assert!(!w.state.settings.people.contains_key(&other_person));
    check_invariants(&w.state);
}

#[test]
fn deleting_a_person_hands_their_spaces_to_the_remaining_person() {
    let Setup {
        mut w,
        win,
        home,
        other,
        other_person,
    } = setup();
    let twin = switch_person(&mut w, &win, &home, &other_person);
    w.act(Action::DeletePerson {
        person: other_person,
    });
    assert!(!w.state.profiles.contains_key(&twin));
    assert!(!w.state.profiles.contains_key(&other));
    assert_eq!(spaces(&w.state), vec![home.clone()]);
    assert_eq!(w.state.windows[&win].profile_id, home);
    check_invariants(&w.state);
}

#[test]
fn a_new_profile_can_be_made_from_a_space_row() {
    let Setup {
        mut w, win, home, ..
    } = setup();
    let made = w
        .act(Action::CreatePersonInSpace {
            window: win.clone(),
            space: home.clone(),
            name: "Ann".into(),
        })
        .profile
        .unwrap();
    assert_eq!(person_of(&w.state, &made).unwrap().name, "Ann");
    assert_eq!(front_of(&w.state, &home), made);
    assert_eq!(w.state.windows[&win].profile_id, made);
    assert_eq!(spaces(&w.state).len(), 2);
    check_invariants(&w.state);
}

#[test]
fn existing_spaces_load_unchanged_and_groups_survive_a_reload() {
    let row: Profile =
        serde_json::from_value(serde_json::json!({"id": "p", "name": "x", "color": "blue"}))
            .unwrap();
    assert_eq!((row.space.as_ref(), row.space_hidden), (None, false));
    let out = serde_json::to_value(&row).unwrap();
    assert!(out.get("space").is_none() && out.get("spaceHidden").is_none());
    let Setup {
        mut w,
        win,
        home,
        other,
        other_person,
    } = setup();
    let twin = switch_person(&mut w, &win, &home, &other_person);
    let back = reloaded(&w.state, w.now);
    assert_eq!(spaces(&back), vec![twin.clone(), other]);
    assert_eq!(members(&back, &home), vec![twin, home]);
    check_invariants(&back);
}

#[test]
fn a_person_keeps_their_name_when_another_space_comes_first() {
    let Setup {
        mut w,
        win,
        home,
        other_person,
        ..
    } = setup();
    w.act(Action::CreateSpace {
        person: String::new(),
        name: "Drone".into(),
    });
    let drone = spaces(&w.state)
        .into_iter()
        .find(|id| w.state.profiles[id].name == "Drone")
        .unwrap();
    w.act(Action::UpdateProfile {
        profile: drone.clone(),
        patch: ProfilePatch {
            icon: Some(Some("🎮".into())),
            ..ProfilePatch::default()
        },
    });
    let named = |w: &World| {
        let person = person_of(&w.state, &drone).unwrap();
        (person.name, person.icon)
    };
    assert_eq!(named(&w), ("Personal".to_owned(), None));
    switch_person(&mut w, &win, &home, &other_person);
    assert_eq!(named(&w), ("Personal".to_owned(), None));
    let back = reloaded(&w.state, w.now);
    assert_eq!(person_of(&back, &drone).unwrap().name, "Personal");
    check_invariants(&w.state);
}

#[test]
fn a_space_moved_to_a_person_shows_that_persons_favorites() {
    let Setup {
        mut w,
        win,
        home,
        other,
        ..
    } = setup();
    w.act(Action::NewTab {
        window: win.clone(),
        tab: NewTab {
            url: Some("https://favorite.test/".into()),
            pin: Some(TabPin::TILE),
            ..NewTab::default()
        },
    });
    let favorites = |w: &World, profile: &ProfileId| -> Vec<String> {
        w.state
            .tabs
            .values()
            .filter(|t| t.profile_id == *profile && t.pin.as_ref().is_some_and(TabPin::is_tile))
            .map(|t| t.url.clone())
            .collect()
    };
    let home_favorites = favorites(&w, &home);
    assert_eq!(home_favorites, vec!["https://favorite.test/".to_owned()]);
    let moved = switch_person(&mut w, &win, &other, "");
    assert_ne!(moved, other);
    w.act(Action::SwitchProfile {
        window: win.clone(),
        profile: moved.clone(),
    });
    assert_eq!(favorites(&w, &moved), home_favorites);
    assert_eq!(favorites(&w, &home), home_favorites);
    assert!(favorites(&w, &other).is_empty());
    check_invariants(&w.state);
}

#[test]
fn a_space_copy_saved_without_favorites_joins_them_on_load() {
    let Setup {
        mut w,
        win,
        home,
        other,
        ..
    } = setup();
    w.act(Action::CreateSpace {
        person: String::new(),
        name: "Work".into(),
    });
    let moved = switch_person(&mut w, &win, &other, "");
    let mut saved = (*w.state.profiles[&moved]).clone();
    saved.share_top_apps = false;
    Arc::make_mut(&mut w.state.profiles).insert(moved.clone(), Arc::new(saved));
    assert!(!w.state.profiles[&moved].share_top_apps);
    let mut original = (*w.state.profiles[&home]).clone();
    original.share_top_apps = false;
    Arc::make_mut(&mut w.state.profiles).insert(home.clone(), Arc::new(original));
    let back = reloaded(&w.state, w.now);
    assert!(back.profiles[&home].share_top_apps);
    assert!(back.profiles[&moved].share_top_apps);
    assert!(!back.profiles[&other].share_top_apps);
    check_invariants(&back);
}

fn tiles_of(w: &World, profile: &ProfileId) -> Vec<String> {
    let mut urls: Vec<String> = w
        .state
        .tabs
        .values()
        .filter(|t| t.profile_id == *profile && t.pin.as_ref().is_some_and(TabPin::is_tile))
        .map(|t| t.url.clone())
        .collect();
    urls.sort();
    urls
}

fn pin_new(w: &mut World, win: &WindowId, url: &str, pin: TabPin) {
    w.act(Action::NewTab {
        window: win.clone(),
        tab: NewTab {
            url: Some(url.into()),
            pin: Some(pin),
            ..NewTab::default()
        },
    });
}

#[test]
fn following_tabs_brings_pins_and_tabs_but_keeps_each_persons_favourites() {
    let Setup {
        mut w,
        win,
        home,
        other,
        other_person,
    } = setup();
    turn_on(&mut w, "spaceTabsFollowProfile");
    w.act(Action::SwitchProfile {
        window: win.clone(),
        profile: other.clone(),
    });
    pin_new(&mut w, &win, "https://popcorn.test/", TabPin::TILE);
    w.act(Action::SwitchProfile {
        window: win.clone(),
        profile: home.clone(),
    });
    pin_new(&mut w, &win, "https://video.test/", TabPin::TILE);
    pin_new(&mut w, &win, "https://chat.test/", TabPin::TILE);
    pin_new(&mut w, &win, "https://pinned.test/", TabPin::Row);
    w.open_tab(&win, "https://reading.test/");
    let home_favourites = tiles_of(&w, &home);
    let max_favourites = tiles_of(&w, &other);
    assert_eq!(max_favourites, vec!["https://popcorn.test/".to_owned()]);

    let twin = switch_person(&mut w, &win, &home, &other_person);
    assert_eq!(w.state.windows[&win].profile_id, twin);
    assert_eq!(
        tiles_of(&w, &twin),
        max_favourites,
        "the space shows its new person's favourites"
    );
    let twin_urls = urls_of(&w, &twin);
    for url in ["https://pinned.test/", "https://reading.test/"] {
        assert!(
            twin_urls.contains(&url.to_owned()),
            "{url} follows into {twin_urls:?}"
        );
    }
    assert!(
        w.state
            .tabs
            .values()
            .any(|t| t.profile_id == twin && t.pin == Some(TabPin::Row)),
        "the pinned row stays pinned"
    );
    assert_eq!(
        tiles_of(&w, &other),
        max_favourites,
        "the person's other space keeps its favourites"
    );
    assert_eq!(
        tiles_of(&w, &home),
        home_favourites,
        "the first person keeps theirs"
    );

    switch_person(&mut w, &win, &twin, "");
    assert_eq!(w.state.windows[&win].profile_id, home);
    assert_eq!(tiles_of(&w, &home), home_favourites);
    assert_eq!(tiles_of(&w, &other), max_favourites);
    check_invariants(&w.state);
}
