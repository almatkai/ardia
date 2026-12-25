use ardia_state::boosts::Boost;
use ardia_state::{Action, ProfileId};
use gpui::TestAppContext;

use super::support::{Browser, active_profile};
use crate::host::{EaselRow, UiHost};
use crate::mock::HostCall;

const BOARD: &str = "0f3c2d1e-aaaa-4bbb-8ccc-123456789abc";

fn url(browser: &Browser) -> String {
    let state = browser.state();
    state.tab(browser.active().as_str()).unwrap().url.clone()
}

fn open(browser: &Browser, cx: &mut TestAppContext, section: &str) {
    browser.new_tab(cx, &format!("ardia://library/{section}"));
    cx.run_until_parked();
    browser.redraw(cx);
}

fn command(browser: &Browser, cx: &mut TestAppContext, id: &str) {
    browser.update(cx, |view, window, cx| view.run_command(id, window, cx));
    cx.run_until_parked();
    browser.redraw(cx);
}

fn dark(hides: &str) -> Boost {
    let mut boost = Boost {
        dark: true,
        ..Boost::default()
    };
    boost.zap(hides);
    boost
}

#[gpui::test]
fn the_library_command_opens_one_page_and_comes_back_to_it(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    command(&browser, cx, "showLibrary");
    browser.redraw(cx);
    let library = browser.active();
    assert_eq!(url(&browser), "ardia://library");
    assert!(browser.bounds(cx, "library-sections").is_some());
    assert!(browser.bounds(cx, "downloads-page").is_some());
    browser.new_tab(cx, "https://elsewhere.example/");
    command(&browser, cx, "showLibrary");
    assert_eq!(browser.active(), library, "one Library a window");
    for (section, list) in [
        ("archive", "archive-page"),
        ("boosts", "library-page"),
        ("spaces", "library-spaces"),
    ] {
        open(&browser, cx, section);
        assert!(
            browser.bounds(cx, "library-sections").is_some(),
            "{section}"
        );
        assert!(browser.bounds(cx, list).is_some(), "{section}");
    }
}

#[gpui::test]
fn boosts_are_listed_switched_edited_and_removed(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    for site in ["news.example", "shop.example"] {
        crate::boosts::store(&*browser.host, site, Some(dark("#promo")));
    }
    open(&browser, cx, "boosts");
    assert!(browser.bounds(cx, "library-boosts").is_some());
    let kept = |site: &str| browser.host.boosts().get(site).cloned();

    browser.click(cx, "library-boost-on:news.example");
    assert!(!kept("news.example").unwrap().enabled);
    assert!(browser.host.site_paint("news.example").is_none());
    browser.redraw(cx);
    browser.click(cx, "library-boost-on:news.example");
    assert!(kept("news.example").unwrap().enabled);
    assert!(browser.host.site_paint("news.example").is_some());

    browser.host.set_confirm_answer(false);
    browser.click(cx, "library-boost-remove:shop.example");
    assert!(kept("shop.example").is_some(), "Cancel keeps it");
    browser.host.set_confirm_answer(true);
    browser.click(cx, "library-boost-remove:shop.example");
    browser.redraw(cx);
    assert!(kept("shop.example").is_none());
    assert!(
        browser.host.site_paint("shop.example").is_none(),
        "its page is plain again"
    );
    assert!(browser.bounds(cx, "library-boost:shop.example").is_none());
    assert_eq!(
        browser
            .host
            .calls()
            .iter()
            .filter(|call| matches!(call, HostCall::Confirm { question, .. }
                if question.confirm == "Remove Boost" && question.destructive))
            .count(),
        2
    );

    browser.click(cx, "library-boost-edit:news.example");
    browser.redraw(cx);
    assert_eq!(url(&browser), "https://news.example/");
    assert!(browser.bounds(cx, "boost-panel").is_some());
    let shown = browser.active();
    open(&browser, cx, "boosts");
    browser.click(cx, "library-boost:news.example");
    assert_eq!(browser.active(), shown, "an open tab of the site is used");
}

#[gpui::test]
fn spaces_show_their_tabs_open_and_are_renamed(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = active_profile(&browser);
    browser.act(
        cx,
        Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        },
    );
    let work: ProfileId = browser
        .state()
        .profile_order
        .iter()
        .find(|id| **id != first)
        .unwrap()
        .clone();
    open(&browser, cx, "spaces");
    let state = browser.state();
    assert_eq!(
        crate::pages::library::tabs_in(&state, &browser.window, &first),
        2
    );
    assert_eq!(
        crate::pages::library::tabs_in(&state, &browser.window, &work),
        0
    );
    let row = |id: &ProfileId| -> &'static str {
        Box::leak(format!("library-space:{id}").into_boxed_str())
    };
    let rename: &'static str = Box::leak(format!("library-space-rename:{work}").into_boxed_str());
    browser.click(cx, rename);
    browser.redraw(cx);
    browser.typed(cx, "Studio");
    browser.keys(cx, "enter");
    assert_eq!(
        browser.state().profile(work.as_str()).unwrap().name,
        "Studio"
    );
    assert_eq!(active_profile(&browser), first, "renaming stays here");
    browser.redraw(cx);
    browser.click(cx, row(&work));
    assert_eq!(active_profile(&browser), work);
}

#[gpui::test]
fn easels_are_listed_by_name_and_open_once(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx, "easels");
    assert!(
        browser.bounds(cx, "library-easels").is_none(),
        "unread easels say so"
    );
    assert!(browser.bounds(cx, "library-easels-manage").is_some());
    browser.host.set_easels(vec![EaselRow {
        id: BOARD.into(),
        name: "Roadmap".into(),
        updated_at: ardia_state::store::now_ms(),
    }]);
    open(&browser, cx, "easels");
    let easel: &'static str = Box::leak(format!("library-easel:{BOARD}").into_boxed_str());
    browser.click(cx, easel);
    let board = browser.active();
    assert_eq!(url(&browser), ardia_state::easels::board_url(BOARD));
    open(&browser, cx, "easels");
    browser.click(cx, easel);
    assert_eq!(
        browser.active(),
        board,
        "an open easel is shown, not opened twice"
    );
}
