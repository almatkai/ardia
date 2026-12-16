use crate::UiHost;
use ardia_state::people::{people, person_of};
use ardia_state::windows::WindowKind;
use ardia_state::{Action, ProfileId};
use gpui::accesskit::Role;
use gpui::{TestAppContext, VisualTestContext};

use super::support::{Browser, active_profile, send_and_park as send};
use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, MenuItem, find, titles};
use crate::popovers::menu_items::profile_menu;

fn press(browser: &Browser, cx: &mut TestAppContext, key: &'static str) {
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    visual.simulate_event(gpui::KeyUpEvent { keystroke });
    visual.run_until_parked();
}

fn setup(cx: &mut TestAppContext) -> Browser {
    Browser::open_with(cx, |host| {
        let store = host.store();
        store
            .dispatch(Action::UpdatePerson {
                person: String::new(),
                name: Some("Roky".into()),
                icon: Some(Some("symbol:house".into())),
                color: None,
            })
            .unwrap();
        store
            .dispatch(Action::CreateSpace {
                person: String::new(),
                name: "Work".into(),
            })
            .unwrap();
        store
            .dispatch(Action::CreatePerson { name: "Max".into() })
            .unwrap();
    })
}

fn menu(browser: &Browser) -> Vec<MenuEntry> {
    let state = browser.state();
    profile_menu(&state, state.window(browser.window.as_str()).unwrap())
}

fn item(browser: &Browser, title: &str) -> MenuItem {
    let entries = menu(browser);
    let Some(MenuEntry::Item(item)) = find(&entries, &[title]) else {
        panic!("missing {title}: {:?}", titles(&entries));
    };
    item.clone()
}

fn new_space(browser: &Browser, cx: &mut TestAppContext) {
    let state = browser.state();
    let window = state.window(browser.window.as_str()).unwrap();
    let entries = crate::sidebar::space_menu::menu(&state, window, &window.profile_id, None);
    let Some(MenuEntry::Item(item)) = find(&entries, &["New Space…"]) else {
        panic!("missing New Space");
    };
    for msg in item.msgs.clone() {
        send(browser, cx, msg);
    }
}

fn pick(browser: &Browser, cx: &mut TestAppContext, title: &str) {
    for msg in item(browser, title).msgs {
        send(browser, cx, msg);
    }
}

#[gpui::test]
fn the_space_row_names_its_person_and_the_header_has_no_person_chip(cx: &mut TestAppContext) {
    let browser = setup(cx);
    assert!(browser.bounds(cx, "profile-indicator").is_none());
    assert!(browser.bounds(cx, "profile-indicator-icon").is_none());
    browser
        .handle
        .update(cx, |_, window, _| window.activate_a11y_for_tests())
        .unwrap();
    browser.redraw(cx);
    let tree = browser
        .handle
        .update(cx, |_, window, _| window.a11y_tree_for_tests())
        .unwrap()
        .unwrap();
    let (header, node) = tree
        .nodes
        .iter()
        .find(|(_, node)| {
            node.role() == Role::Button && node.label() == Some("Profile for Personal")
        })
        .expect("the space row names the person");
    assert!(node.supports_action(gpui::accesskit::Action::Click));
    assert!(
        node.supports_action(gpui::accesskit::Action::Focus),
        "{node:?}"
    );
    browser
        .handle
        .update(cx, |_, window, cx| {
            window.perform_a11y_action_for_tests(*header, gpui::accesskit::Action::Focus, cx);
        })
        .unwrap();
    browser.redraw(cx);
    press(&browser, cx, "enter");
    assert!(browser.bounds(cx, "context-menu").is_some());
    browser.keys(cx, "escape");
    press(&browser, cx, "space");
    assert!(browser.bounds(cx, "context-menu").is_some());
    browser.keys(cx, "escape");
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.role() == Role::Heading
                && node.label() == Some("Space Personal · Profile Roky"))
    );
}

#[gpui::test]
fn the_menu_lists_people_with_icons_and_the_current_check(cx: &mut TestAppContext) {
    let browser = setup(cx);
    assert_eq!(
        titles(&menu(&browser)),
        [
            "Roky",
            "Max",
            "-",
            "New Space…",
            "New Profile…",
            "Profile Settings…"
        ]
    );
    let roky = item(&browser, "Roky");
    assert!(roky.checked);
    assert_eq!(roky.symbol_name().as_deref(), Some("house"));
    assert!(!item(&browser, "Max").checked);
    assert!(item(&browser, "Max").icon.is_none());
}

#[gpui::test]
fn choosing_a_person_switches_only_this_space_to_them(cx: &mut TestAppContext) {
    let browser = setup(cx);
    let max = people(&browser.state())
        .into_iter()
        .find(|p| p.name == "Max")
        .unwrap();
    let home = ProfileId::default_profile();
    let chosen = item(&browser, "Max");
    assert!(chosen.msgs.iter().any(|msg| matches!(
        msg,
        Msg::Store(Action::SetSpacePerson { space, person, .. }) if *space == home && *person == max.key
    )));
    let before = browser.state().profiles[&max.spaces[0]].clone();
    pick(&browser, cx, "Max");
    let state = browser.state();
    let twin = active_profile(&browser);
    assert_ne!(twin, max.spaces[0]);
    assert_eq!(person_of(&state, &twin).unwrap().key, max.key);
    assert_eq!(ardia_state::people::space_key(&state, &twin), home);
    let mut kept = (*state.profiles[&max.spaces[0]]).clone();
    assert!(kept.share_top_apps, "a person's spaces share favorites");
    assert!(state.profiles[&twin].share_top_apps);
    kept.share_top_apps = before.share_top_apps;
    assert_eq!(kept, *before);
    assert_eq!(
        browser.view(cx, |v| v.pager.offset(crate::sidebar::motion_clock::now())),
        0.0
    );
}

#[gpui::test]
fn choosing_the_first_person_again_returns_to_the_same_space(cx: &mut TestAppContext) {
    let browser = setup(cx);
    pick(&browser, cx, "Max");
    pick(&browser, cx, "Roky");
    assert_eq!(active_profile(&browser), ProfileId::default_profile());
}

#[gpui::test]
fn new_space_asks_for_a_name_and_creates_inside_this_person(cx: &mut TestAppContext) {
    let browser = setup(cx);
    new_space(&browser, cx);
    assert_eq!(browser.state().profile_order.len(), 3);
    browser.typed(cx, "  Research  ");
    browser.keys(cx, "enter");
    let state = browser.state();
    let person = person_of(&state, &active_profile(&browser)).unwrap();
    assert_eq!(person.key, "");
    assert_eq!(person.spaces.len(), 3);
    assert_eq!(people(&state).len(), 2);
    assert_eq!(state.profiles[&active_profile(&browser)].name, "Research");
    assert!(state.profiles[&active_profile(&browser)].share_top_apps);
}

#[gpui::test]
fn new_profile_uses_create_person_and_keeps_its_first_space_separate(cx: &mut TestAppContext) {
    let browser = setup(cx);
    pick(&browser, cx, "New Profile…");
    browser.typed(cx, "  Alex  ");
    browser.keys(cx, "enter");
    let state = browser.state();
    let person = person_of(&state, &active_profile(&browser)).unwrap();
    assert_eq!(person.name, "Alex");
    assert_eq!(state.settings.people[&person.key].name, "Alex");
    assert_eq!(state.profiles[&person.spaces[0]].name, "Space");
    assert_eq!(people(&state).len(), 3);
}

#[gpui::test]
fn new_space_targets_the_selected_person_instead_of_the_default(cx: &mut TestAppContext) {
    let browser = setup(cx);
    pick(&browser, cx, "Max");
    let key = person_of(&browser.state(), &active_profile(&browser))
        .unwrap()
        .key;
    new_space(&browser, cx);
    browser.typed(cx, "Studio");
    browser.keys(cx, "enter");
    let person = person_of(&browser.state(), &active_profile(&browser)).unwrap();
    assert_eq!(person.key, key);
    assert_eq!(person.spaces.len(), 3);
    assert_eq!(person.name, "Max");
}

#[gpui::test]
fn profile_settings_targets_the_existing_profiles_pane(cx: &mut TestAppContext) {
    let browser = setup(cx);
    let settings = item(&browser, "Profile Settings…");
    assert_eq!(
        settings.msgs,
        vec![Msg::SettingsTo(
            crate::settings::SettingsDestination::profile(active_profile(&browser))
        )]
    );
}

#[gpui::test]
fn emoji_profiles_keep_their_name_icon_and_check_separate(cx: &mut TestAppContext) {
    let browser = setup(cx);
    browser.act(
        cx,
        Action::UpdatePerson {
            person: String::new(),
            name: None,
            icon: Some(Some("🏠".into())),
            color: None,
        },
    );
    let roky = item(&browser, "Roky");
    assert_eq!(roky.emoji.as_deref(), Some("🏠"));
    assert!(roky.checked);
    let native = crate::popovers::context_menu::native_menu(&menu(&browser));
    assert_eq!(native.items[0].title, "🏠 Roky");
    assert!(native.items[0].checked);
    assert!(browser.bounds(cx, "sidebar-space-person-emoji").is_some());
    browser.click(cx, "sidebar-space-person");
    assert!(browser.bounds(cx, "context-menu").is_some());
}

#[gpui::test]
fn escape_cancels_new_space_without_creating_it(cx: &mut TestAppContext) {
    let browser = setup(cx);
    new_space(&browser, cx);
    browser.typed(cx, "Discard");
    browser.keys(cx, "escape");
    assert_eq!(browser.state().profile_order.len(), 3);
}

#[gpui::test]
fn incognito_keeps_its_header_and_has_no_profile_menu(cx: &mut TestAppContext) {
    let browser = Browser::open_kind(cx, WindowKind::Incognito, |_| {});
    assert!(menu(&browser).is_empty());
    browser.click(cx, "profile-indicator");
    assert!(browser.bounds(cx, "context-menu").is_none());
}

#[gpui::test]
fn command_bar_offers_profile_switch_new_space_and_new_profile(cx: &mut TestAppContext) {
    let browser = setup(cx);
    for title in ["Switch to Profile Max", "New Space", "New Profile"] {
        send(&browser, cx, Msg::command("focusCommandBar"));
        browser.typed(cx, title);
        let found = browser.view(cx, |v| v.panel.result.items.iter().any(|row| matches!(row, ardia_state::omnibox::suggest::Suggestion::Action { title: label, .. } if label == title)));
        assert!(found, "command bar offers {title}");
        browser.keys(cx, "escape");
    }
}

#[gpui::test]
fn the_space_person_menu_uses_existing_keyboard_navigation_and_escape(cx: &mut TestAppContext) {
    let browser = setup(cx);
    browser.click(cx, "sidebar-space-person");
    assert!(browser.bounds(cx, "context-menu").is_some());
    browser.keys(cx, "escape");
    assert!(browser.bounds(cx, "context-menu").is_none());
    browser.click(cx, "sidebar-space-person");
    browser.keys(cx, "down");
    browser.keys(cx, "down");
    browser.keys(cx, "enter");
    assert_eq!(
        person_of(&browser.state(), &active_profile(&browser))
            .unwrap()
            .name,
        "Max"
    );
}

fn row_menu(browser: &Browser, space: &ProfileId) -> Vec<MenuEntry> {
    let state = browser.state();
    crate::sidebar::profile_menu::space_person_menu(
        &state,
        state.window(browser.window.as_str()).unwrap(),
        space,
    )
}

fn pick_in_row(browser: &Browser, cx: &mut TestAppContext, space: &ProfileId, title: &str) {
    let entries = row_menu(browser, space);
    let Some(MenuEntry::Item(item)) = find(&entries, &[title]) else {
        panic!("missing {title}: {:?}", titles(&entries));
    };
    for msg in item.msgs.clone() {
        send(browser, cx, msg);
    }
    browser.redraw(cx);
    browser.settle_rows(cx);
}

#[gpui::test]
fn the_space_row_menu_lists_every_person_with_a_check_and_new_profile(cx: &mut TestAppContext) {
    let browser = setup(cx);
    let home = ProfileId::default_profile();
    let entries = row_menu(&browser, &home);
    assert_eq!(titles(&entries), ["Roky", "Max", "-", "New Profile…"]);
    let Some(MenuEntry::Item(roky)) = find(&entries, &["Roky"]) else {
        panic!("missing Roky");
    };
    assert!(roky.checked);
    let Some(MenuEntry::Item(max)) = find(&entries, &["Max"]) else {
        panic!("missing Max");
    };
    assert!(!max.checked);
    browser.click(cx, "sidebar-space-person");
    assert!(browser.view(cx, |v| matches!(
        &v.ui.menu,
        Some((crate::msg::MenuTarget::SpacePerson(id), _)) if *id == home
    )));
}

#[gpui::test]
fn the_row_menu_switches_only_this_space_and_keeps_the_old_tabs(cx: &mut TestAppContext) {
    let browser = setup(cx);
    let home = ProfileId::default_profile();
    let roky_tab = browser.new_tab(cx, "https://roky.test/");
    let work = browser
        .state()
        .profile_order
        .iter()
        .find(|id| browser.state().profiles[*id].name == "Work")
        .unwrap()
        .clone();
    let work_before = browser.state().profiles[&work].clone();
    let max = people(&browser.state())
        .into_iter()
        .find(|p| p.name == "Max")
        .unwrap();
    pick_in_row(&browser, cx, &home, "Max");
    let state = browser.state();
    let twin = active_profile(&browser);
    assert_ne!(twin, home);
    assert_eq!(person_of(&state, &twin).unwrap().key, max.key);
    assert_eq!(ardia_state::people::space_key(&state, &twin), home);
    assert_eq!(state.tabs[&roky_tab].profile_id, home);
    assert_eq!(state.profiles[&work], work_before);
    assert_eq!(ardia_state::people::front_of(&state, &work), work);
    assert!(
        browser
            .bounds(cx, super::support::row_selector(&roky_tab))
            .is_none()
    );
    pick_in_row(&browser, cx, &twin, "Roky");
    assert_eq!(active_profile(&browser), home);
    assert!(browser.state().tabs.contains_key(&roky_tab));
    assert!(
        browser
            .bounds(cx, super::support::row_selector(&roky_tab))
            .is_some()
    );
}

#[gpui::test]
fn new_profile_from_the_space_row_makes_a_person_for_this_space(cx: &mut TestAppContext) {
    let browser = setup(cx);
    let home = ProfileId::default_profile();
    pick_in_row(&browser, cx, &home, "New Profile…");
    browser.typed(cx, "  Alex  ");
    browser.keys(cx, "enter");
    let state = browser.state();
    let shown = active_profile(&browser);
    assert_ne!(shown, home);
    assert_eq!(person_of(&state, &shown).unwrap().name, "Alex");
    assert_eq!(ardia_state::people::space_key(&state, &shown), home);
    assert_eq!(people(&state).len(), 3);
}
