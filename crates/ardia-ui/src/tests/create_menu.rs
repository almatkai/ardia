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
fn on_windows_the_create_menu_also_holds_what_the_mac_keeps_in_its_menu_bar(
    cx: &mut TestAppContext,
) {
    use crate::window::caption_buttons::draw_as;
    use ardia_state::shortcuts::Platform;
    let browser = Browser::open(cx);
    let listed = |platform| {
        draw_as(Some(platform));
        let listed = entries(&browser);
        draw_as(None);
        listed
    };
    let windows = listed(Platform::Windows);
    let mac = listed(Platform::Mac);
    for title in ["Settings…", "Help", "Browser Layout"] {
        assert!(
            find(&windows, &[title]).is_some(),
            "{title}: {:?}",
            titles(&windows)
        );
        assert!(find(&mac, &[title]).is_none(), "{title}");
    }
    assert_eq!(titles(&windows)[..titles(&mac).len()], titles(&mac)[..]);
}

#[gpui::test]
fn the_create_menu_lists_people_then_page_tools_then_windows(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    crate::window::caption_buttons::draw_as(Some(ardia_state::shortcuts::Platform::Mac));
    let entries = entries(&browser);
    crate::window::caption_buttons::draw_as(None);
    assert_eq!(
        titles(&entries),
        [
            "New Space…",
            "New Profile…",
            "New Folder",
            "-",
            "New Boost",
            "New Easel",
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
    assert!(find(&entries, &["New Easel"]).is_none());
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
            "New Space…",
            "Share as File…",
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

#[gpui::test]
fn a_single_profile_still_has_an_explicit_space_owner(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let owner = people(&browser.state())[0].clone();
    for msg in item(&browser, "New Space…").msgs {
        send(&browser, cx, msg);
    }
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(800));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "create-person-selector").is_some());
    browser.click(cx, "create-person-selector");
    let selector = Box::leak(format!("create-person:{}", owner.key).into_boxed_str());
    assert!(browser.bounds(cx, selector).is_some());
    browser.click(cx, selector);
    browser.typed(cx, "Solo");
    browser.click(cx, "create-confirm");
    let state = browser.state();
    let created = state
        .profiles
        .values()
        .find(|space| space.name == "Solo")
        .unwrap();
    assert_eq!(
        ardia_state::people::person_of(&state, &created.id)
            .unwrap()
            .key,
        owner.key
    );
    assert_eq!(
        state.window(browser.window.as_str()).unwrap().profile_id,
        created.id
    );
    assert!(
        owner
            .spaces
            .iter()
            .all(|id| state.profile(id.as_str()).is_some())
    );
}

#[gpui::test]
fn choosing_another_profile_preserves_the_space_draft_and_existing_spaces(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    browser.act(
        cx,
        ardia_state::Action::CreatePerson {
            name: "Other".into(),
        },
    );
    let before = browser.state();
    let owners = people(&before);
    let current = ardia_state::people::person_of(
        &before,
        &before.window(browser.window.as_str()).unwrap().profile_id,
    )
    .unwrap();
    let target = owners
        .iter()
        .find(|person| person.key != current.key)
        .unwrap();
    for msg in item(&browser, "New Space…").msgs {
        send(&browser, cx, msg);
    }
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(800));
    browser.redraw(cx);
    browser.typed(cx, "Chosen owner");
    browser.click(cx, "create-icon:📚");
    browser.click(cx, "create-color:green");
    browser.click(cx, "create-person-selector");
    let selector = Box::leak(format!("create-person:{}", target.key).into_boxed_str());
    browser.click(cx, selector);
    browser.click(cx, "create-confirm");
    let state = browser.state();
    let created = state
        .profiles
        .values()
        .find(|space| space.name == "Chosen owner")
        .unwrap();
    assert_eq!(
        ardia_state::people::person_of(&state, &created.id)
            .unwrap()
            .key,
        target.key
    );
    assert_eq!(
        state.window(browser.window.as_str()).unwrap().profile_id,
        created.id
    );
    assert_eq!(created.icon.as_deref(), Some("📚"));
    assert_eq!(created.color.preset(), ardia_theme::ProfileColor::Green);
    for id in before.profile_order.iter() {
        assert_eq!(state.profiles[id].name, before.profiles[id].name);
    }
    for owner in &owners {
        let after = people(&state)
            .into_iter()
            .find(|person| person.key == owner.key)
            .unwrap();
        assert!(owner.spaces.iter().all(|id| after.spaces.contains(id)));
        assert_eq!(
            after.spaces.len(),
            owner.spaces.len() + usize::from(owner.key == target.key)
        );
    }
}

#[gpui::test]
fn a_preset_chosen_on_the_page_becomes_the_new_space_theme(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let owner = people(&browser.state())[0].clone();
    for msg in item(&browser, "New Space…").msgs {
        send(&browser, cx, msg);
    }
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(800));
    browser.redraw(cx);
    for index in 0..crate::theme_styler::PRESETS {
        let selector = Box::leak(format!("create-preset:{index}").into_boxed_str());
        assert!(browser.bounds(cx, selector).is_some(), "{selector}");
    }
    browser.click(cx, "create-preset:3");
    browser.click(cx, "create-color:green");
    browser.click(cx, "create-preset:2");
    browser.click(cx, "create-person-selector");
    let selector = Box::leak(format!("create-person:{}", owner.key).into_boxed_str());
    browser.click(cx, selector);
    browser.typed(cx, "Drone");
    browser.click(cx, "create-confirm");
    let state = browser.state();
    let created = state
        .profiles
        .values()
        .find(|space| space.name == "Drone")
        .unwrap();
    let theme = created.theme.as_deref().unwrap();
    assert_eq!(
        theme.look.art.as_ref().unwrap().points,
        crate::theme_styler::preset(2).points
    );
    assert_eq!(
        created.color,
        ardia_state::profiles::ColorChoice::Preset(ardia_theme::ProfileColor::Green)
    );
}

#[gpui::test]
fn a_colour_dot_clears_the_preset_and_creates_a_plain_space(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let owner = people(&browser.state())[0].clone();
    for msg in item(&browser, "New Space…").msgs {
        send(&browser, cx, msg);
    }
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(800));
    browser.redraw(cx);
    browser.click(cx, "create-preset:5");
    browser.click(cx, "create-color:green");
    browser.click(cx, "create-person-selector");
    let selector = Box::leak(format!("create-person:{}", owner.key).into_boxed_str());
    browser.click(cx, selector);
    browser.typed(cx, "Plain");
    browser.click(cx, "create-confirm");
    let state = browser.state();
    let created = state
        .profiles
        .values()
        .find(|space| space.name == "Plain")
        .unwrap();
    assert!(created.theme.is_none());
}

#[gpui::test]
fn customize_theme_edits_a_draft_that_the_new_space_keeps(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let before = browser.state();
    let current = before
        .window(browser.window.as_str())
        .unwrap()
        .profile_id
        .clone();
    let current_theme = before.profile(current.as_str()).unwrap().theme.clone();
    let owner = people(&before)[0].clone();
    for msg in item(&browser, "New Space…").msgs {
        send(&browser, cx, msg);
    }
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(800));
    browser.redraw(cx);
    browser.click(cx, "create-customize-theme");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "theme-styler-panel").is_some());
    browser.click(cx, "styler-preset-0");
    browser.click(cx, "styler-done");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "theme-styler-panel").is_none());
    assert_eq!(
        browser.state().profile(current.as_str()).unwrap().theme,
        current_theme
    );
    assert!(browser.bounds(cx, "create-confirm").is_some());
    browser.click(cx, "create-person-selector");
    let selector = Box::leak(format!("create-person:{}", owner.key).into_boxed_str());
    browser.click(cx, selector);
    browser.typed(cx, "Custom");
    browser.click(cx, "create-confirm");
    let state = browser.state();
    let created = state
        .profiles
        .values()
        .find(|space| space.name == "Custom")
        .unwrap();
    assert_eq!(
        created
            .theme
            .as_deref()
            .unwrap()
            .look
            .art
            .as_ref()
            .unwrap()
            .points,
        crate::theme_styler::preset(0).points
    );
}
