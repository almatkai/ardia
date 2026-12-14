use ardia_state::people::people;
use ardia_state::windows::WindowKind;
use gpui::TestAppContext;

use super::support::{Browser, SteppedClock, send_and_park as send};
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
fn the_create_menu_lists_people_then_page_tools_then_windows(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let entries = entries(&browser);
    assert_eq!(
        titles(&entries),
        [
            "New Space…",
            "New Profile…",
            "New Folder",
            "-",
            "New Boost",
            "New Split",
            "New Tab",
            "-",
            "New Window",
            "New Incognito Window",
        ]
    );
    assert!(matches!(
        item(&browser, "New Boost").msgs.as_slice(),
        [crate::msg::Msg::Command(id)] if id.as_ref() == crate::sidebar::create_menu::NEW_BOOST
    ));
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
    assert!(find(&entries, &["New Boost"]).is_none());
    assert!(find(&entries, &["New Tab"]).is_some());
    assert!(find(&entries, &["New Folder"]).is_some());
}

#[gpui::test]
fn the_create_space_page_applies_the_chosen_icon_and_theme(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    for msg in item(&browser, "New Space…").msgs {
        send(&browser, cx, msg);
    }
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(800));
    browser.redraw(cx);
    browser.typed(cx, "Study");
    browser.click(cx, "create-icon:📚");
    browser.click(cx, "create-color:green");
    browser.click(cx, "create-confirm");
    let state = browser.state();
    let space = state
        .profiles
        .values()
        .find(|space| space.name == "Study")
        .expect("the space exists");
    assert_eq!(space.icon.as_deref(), Some("📚"));
    assert_eq!(space.color.preset(), ardia_theme::ProfileColor::Green);
    assert_eq!(people(&state).len(), 1);
}

#[gpui::test]
fn the_create_profile_page_gives_the_person_their_icon(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    for msg in item(&browser, "New Profile…").msgs {
        send(&browser, cx, msg);
    }
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(800));
    browser.redraw(cx);
    browser.typed(cx, "Roky");
    browser.click(cx, "create-icon:🦊");
    browser.click(cx, "create-confirm");
    let state = browser.state();
    let person = people(&state)
        .into_iter()
        .find(|person| person.name == "Roky")
        .expect("the profile exists");
    assert_eq!(person.icon.as_deref(), Some("🦊"));
}

#[gpui::test]
fn the_space_menu_follows_arcs_order(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let state = browser.state();
    let window = state.window(browser.window.as_str()).unwrap();
    let menu = crate::sidebar::space_menu::menu(&state, window, &window.profile_id, None);
    assert_eq!(
        titles(&menu),
        [
            "Change Space Icon…",
            "Rename Space…",
            "Edit Theme Color",
            "Set Profile",
            "-",
            "New Folder",
            "-",
            "Manage Spaces…",
            "-",
            "Delete Space",
        ]
    );
    let Some(MenuEntry::Item(delete)) = find(&menu, &["Delete Space"]) else {
        panic!("no delete");
    };
    assert!(
        !delete.enabled,
        "the only space of a profile cannot be deleted"
    );
}
