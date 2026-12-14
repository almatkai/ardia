use ardia_state::people::people;
use ardia_state::windows::WindowKind;
use gpui::TestAppContext;

use super::support::{Browser, send_and_park as send};
use crate::popovers::context_menu::{MenuEntry, MenuItem, find, titles};
use crate::sidebar::create_menu::menu;

fn entries(browser: &Browser) -> Vec<MenuEntry> {
    let state = browser.state();
    menu(&state, state.window(browser.window.as_str()).unwrap())
}

fn item(browser: &Browser, title: &str) -> MenuItem {
    let entries = entries(browser);
    let Some(MenuEntry::Item(item)) = find(&entries, &[title]) else {
        panic!("missing {title}: {:?}", titles(&entries));
    };
    item.clone()
}

#[gpui::test]
fn the_plus_button_shows_with_a_single_space_and_opens_the_create_menu(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    assert!(browser.bounds(cx, "sidebar-create").is_some());
    browser.click(cx, "sidebar-create");
    assert!(browser.bounds(cx, "context-menu").is_some());
}

#[gpui::test]
fn the_create_menu_offers_tabs_spaces_profiles_and_windows(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let entries = entries(&browser);
    for title in [
        "New Tab",
        "New Tab in Split View",
        "New Group",
        "New Space…",
        "New Profile…",
        "New Window",
        "New Incognito Window",
        "New Little Ardia Window",
    ] {
        assert!(
            find(&entries, &[title]).is_some(),
            "missing {title}: {:?}",
            titles(&entries)
        );
    }
}

#[gpui::test]
fn new_space_from_the_create_menu_adds_a_space_to_the_current_profile(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let before = people(&browser.state())[0].spaces.len();
    for msg in item(&browser, "New Space…").msgs {
        send(&browser, cx, msg);
    }
    browser.typed(cx, "Work");
    browser.keys(cx, "enter");
    let state = browser.state();
    assert_eq!(people(&state).len(), 1);
    assert_eq!(people(&state)[0].spaces.len(), before + 1);
}

#[gpui::test]
fn incognito_create_menu_has_no_space_or_profile_entries(cx: &mut TestAppContext) {
    let browser = Browser::open_kind(cx, WindowKind::Incognito, |_| {});
    let entries = entries(&browser);
    assert!(find(&entries, &["New Space…"]).is_none());
    assert!(find(&entries, &["New Profile…"]).is_none());
    assert!(find(&entries, &["New Tab"]).is_some());
}
