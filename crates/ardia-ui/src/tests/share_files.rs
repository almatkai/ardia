use ardia_state::boosts::Boost;
use ardia_state::model::TabPin;
use ardia_state::share::Shared;
use ardia_state::windows::WindowKind;
use ardia_state::{Action, GroupId};
use gpui::TestAppContext;

use super::support::{Browser, active_profile};
use crate::host::UiHost;
use crate::share_sheet::{ShareMsg, lines, title};

const SITE: &str = "news.example";

fn send(browser: &Browser, cx: &mut TestAppContext, msg: &ShareMsg) {
    let command = msg.command();
    browser.update(cx, |view, window, cx| {
        view.run_command(&command, window, cx)
    });
    cx.run_until_parked();
    browser.redraw(cx);
}

fn offer(browser: &Browser, cx: &mut TestAppContext, text: &str) {
    browser.host.offer_shared_file(text);
    browser.update(cx, |view, window, cx| {
        view.run_command("openSharedFile", window, cx)
    });
    cx.run_until_parked();
    browser.redraw(cx);
}

fn scripted() -> Boost {
    Boost {
        dark: true,
        css: "body { font-size: 18px }".into(),
        js: "document.title = 'x'".into(),
        js_enabled: true,
        ..Boost::default()
    }
}

fn pinned_folder(browser: &Browser, cx: &mut TestAppContext) -> GroupId {
    let tabs = vec![
        browser.new_tab(cx, "https://a.example/"),
        browser.new_tab(cx, "https://b.example/"),
    ];
    browser.act(
        cx,
        Action::GroupTabs {
            tabs,
            name: "Reading".into(),
            pinned: true,
        },
    );
    let state = browser.state();
    state
        .groups
        .iter()
        .find(|(_, group)| group.name == "Reading")
        .map(|(id, _)| id.clone())
        .unwrap()
}

fn folders_named(browser: &Browser, name: &str) -> usize {
    browser
        .state()
        .groups
        .values()
        .filter(|group| group.name == name)
        .count()
}

#[gpui::test]
fn a_shared_boost_is_shown_first_and_arrives_with_its_script_off(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    crate::boosts::store(&*browser.host, SITE, Some(scripted()));
    send(&browser, cx, &ShareMsg::Boost(SITE.into()));
    let files = browser.host.shared_files();
    let [(name, text)] = files.as_slice() else {
        panic!("one file: {files:?}");
    };
    assert_eq!(name, "news.example Boost.json");

    offer(&browser, cx, text);
    assert!(browser.bounds(cx, "share-sheet").is_some());
    assert!(
        browser.bounds(cx, "share-add").is_none(),
        "a site's own Boost is never overwritten"
    );
    browser.click(cx, "share-cancel");
    assert!(browser.bounds(cx, "share-sheet").is_none());
    assert_eq!(browser.host.boosts().get(SITE), Some(&scripted()));

    crate::boosts::store(&*browser.host, SITE, None);
    offer(&browser, cx, text);
    browser.click(cx, "share-cancel");
    assert!(
        browser.host.boosts().get(SITE).is_none(),
        "Cancel adds nothing"
    );
    offer(&browser, cx, text);
    assert!(browser.host.boosts().get(SITE).is_none(), "it asks first");
    browser.click(cx, "share-add");
    assert_eq!(
        browser.host.boosts().get(SITE),
        Some(&Boost {
            js_enabled: false,
            ..scripted()
        })
    );
    assert!(browser.bounds(cx, "share-sheet").is_none());
}

#[test]
fn the_question_says_what_is_inside() {
    let shared = Shared::boost(SITE, &scripted());
    assert_eq!(title(&shared), "Add a Boost for news.example?");
    let said = lines(&shared).join(" ");
    assert!(said.contains("JavaScript"), "{said}");
    assert!(said.contains("stays off until you turn it on"), "{said}");
    assert!(said.contains("CSS, which can load"), "{said}");
    let tabs: Vec<String> = (0..10)
        .map(|n| format!(r#"{{"url":"https://s{n}.example/","folder":0}}"#))
        .collect();
    let text = format!(
        r#"{{"ardiaShare":1,"kind":"folder","name":"Trip","folders":[{{"name":"Trip"}}],"tabs":[{}]}}"#,
        tabs.join(",")
    );
    let shared = Shared::from_text(&text).unwrap();
    assert_eq!(title(&shared), "Add the folder “Trip”?");
    let said = lines(&shared);
    assert_eq!(said[0], "10 tabs");
    assert!(said[1].starts_with("Sites: s0.example, "), "{said:?}");
    assert!(said[1].ends_with("s7.example and 2 more"), "{said:?}");
}

#[gpui::test]
fn a_shared_folder_comes_back_as_a_second_one(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let folder = pinned_folder(&browser, cx);
    send(&browser, cx, &ShareMsg::Folder(folder.clone()));
    let (name, text) = browser.host.shared_files().remove(0);
    assert_eq!(name, "Reading Folder.json");
    let tabs = browser.tab_count();
    let shown = browser.active();
    offer(&browser, cx, &text);
    assert_eq!(browser.tab_count(), tabs, "nothing is added before the yes");
    browser.click(cx, "share-add");
    assert_eq!(folders_named(&browser, "Reading"), 2);
    assert_eq!(browser.tab_count(), tabs + 2);
    assert_eq!(browser.state().groups[&folder].tab_ids.len(), 2);
    assert_eq!(browser.active(), shown, "the page in front stays");
}

#[gpui::test]
fn a_shared_space_becomes_a_new_space(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    super::support::share_spaces(&browser.host);
    let first = active_profile(&browser);
    let row = browser.new_tab(cx, "https://row.example/");
    browser.pin_tabs(cx, vec![row], Some(TabPin::Row));
    pinned_folder(&browser, cx);
    browser.new_tab(cx, "https://loose.example/");
    let before = browser.state().profile_order.clone();
    let kept = browser.state().tabs.clone();
    send(&browser, cx, &ShareMsg::Space(first));
    let (_, text) = browser.host.shared_files().remove(0);
    assert!(!text.contains("loose.example"));
    offer(&browser, cx, &text);
    assert_eq!(browser.state().profile_order, before);
    browser.click(cx, "share-add");
    let state = browser.state();
    let added: Vec<_> = state
        .profile_order
        .iter()
        .filter(|id| !before.contains(id))
        .collect();
    let [space] = added.as_slice() else {
        panic!("one new space: {added:?}");
    };
    assert_eq!(active_profile(&browser), **space, "it opens");
    assert_eq!(
        crate::pages::library::tabs_in(&state, &browser.window, space),
        3
    );
    assert!(
        kept.keys().all(|id| state.tabs.contains_key(id)),
        "every tab that was open stays open"
    );
}

#[gpui::test]
fn a_file_that_cannot_be_added_says_why(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let before = browser.state();
    for text in [
        "",
        "{}",
        r#"{"ardiaShare":2,"kind":"space"}"#,
        r#"{"ardiaShare":1,"kind":"space","name":"x","folders":[],"tabs":[{"url":"javascript:alert(1)"}]}"#,
    ] {
        offer(&browser, cx, text);
        assert!(browser.bounds(cx, "share-sheet").is_some(), "{text}");
        assert!(browser.bounds(cx, "share-add").is_none(), "{text}");
        browser.keys(cx, "escape");
        assert!(browser.bounds(cx, "share-sheet").is_none(), "{text}");
    }
    assert_eq!(browser.state().tabs, before.tabs);
    assert_eq!(browser.state().profile_order, before.profile_order);
}

#[gpui::test]
fn a_private_window_shares_and_opens_nothing(cx: &mut TestAppContext) {
    let browser = Browser::open_kind(cx, WindowKind::Incognito, |_| {});
    crate::boosts::store(&*browser.host, SITE, Some(scripted()));
    browser.new_tab(cx, "https://a.example/");
    let space = active_profile(&browser);
    for msg in [
        ShareMsg::Folder(GroupId::new("any")),
        ShareMsg::Space(space),
        ShareMsg::Boost(SITE.into()),
    ] {
        send(&browser, cx, &msg);
    }
    assert!(browser.host.shared_files().is_empty());
    offer(&browser, cx, &Shared::boost(SITE, &scripted()).to_text());
    assert!(browser.bounds(cx, "share-sheet").is_none());
}
