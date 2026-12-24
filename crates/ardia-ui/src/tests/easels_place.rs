use ardia_state::easels::{Easel, HOME, board_url};
use ardia_state::model::TabLayout;
use gpui::{Modifiers, TestAppContext, VisualTestContext};

use super::support::{Browser, SteppedClock, swipe_event};
use crate::mock::HostCall;
use crate::sidebar::easels_page::is_open;

const FIRST: &str = "0f3c2d1e-aaaa-4bbb-8ccc-123456789abc";
const SECOND: &str = "0f3c2d1e-aaaa-4bbb-8ccc-123456789abd";

fn easels() -> Vec<Easel> {
    [(FIRST, "Trip"), (SECOND, "Kitchen")]
        .map(|(id, name)| Easel {
            id: id.to_owned(),
            name: name.to_owned(),
        })
        .into()
}

fn with_easels(cx: &mut TestAppContext) -> Browser {
    let browser = Browser::open(cx);
    browser.new_tab(cx, "https://a.test/");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "easels-mark").is_none());
    browser.host.set_easels(easels());
    settle(&browser, cx);
    browser
}

fn settle(browser: &Browser, cx: &mut TestAppContext) {
    cx.run_until_parked();
    browser.redraw(cx);
    browser.settle_rows(cx);
}

fn row(id: &str) -> &'static str {
    Box::leak(format!("easel-row:{id}").into_boxed_str())
}

fn swipe(browser: &Browser, cx: &mut TestAppContext, dx: f32) {
    let at = browser.drawn(cx, "sidebar").center();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(at, None, Modifiers::none());
    visual.simulate_event(swipe_event(at, 0.0, gpui::ScrollPhase::Began));
    for _ in 0..8 {
        visual.simulate_event(swipe_event(at, dx, gpui::ScrollPhase::Changed));
    }
    visual.simulate_event(swipe_event(at, 0.0, gpui::ScrollPhase::Ended));
    settle(browser, cx);
}

#[gpui::test]
fn easels_have_their_own_place_after_the_spaces(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = with_easels(cx);
    let window = browser.window.as_str().to_owned();
    let tabs = browser.tab_count();
    browser.click(cx, "easels-mark");
    settle(&browser, cx);
    assert!(is_open(&window));
    assert!(browser.bounds(cx, "new-tab-row").is_none());
    browser.click(cx, row(SECOND));
    settle(&browser, cx);
    assert_eq!(browser.tab_count(), tabs + 1);
    let active = browser.active();
    assert_eq!(
        browser.state().tab(active.as_str()).unwrap().url,
        board_url(SECOND)
    );
    assert!(is_open(&window), "an easel opens without leaving its list");
    browser.click(cx, row(SECOND));
    settle(&browser, cx);
    assert_eq!(
        browser.tab_count(),
        tabs + 1,
        "an open easel is shown again"
    );
    browser.close_tabs(cx, vec![active]);
    settle(&browser, cx);
    assert!(is_open(&window), "closing an easel keeps its list");
    browser.new_tab(cx, "https://b.test/");
    settle(&browser, cx);
    assert!(!is_open(&window), "another page brings its tabs back");
    assert!(browser.bounds(cx, "new-tab-row").is_some());
}

#[gpui::test]
fn a_swipe_reaches_the_easels_and_comes_back(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = with_easels(cx);
    let window = browser.window.as_str().to_owned();
    let profile = browser.profile();
    swipe(&browser, cx, -100.0);
    assert!(is_open(&window));
    swipe(&browser, cx, 100.0);
    assert!(!is_open(&window));
    assert_eq!(browser.profile(), profile);
}

#[gpui::test]
fn deleting_from_the_list_asks_the_app(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = with_easels(cx);
    browser.click(cx, "easels-mark");
    settle(&browser, cx);
    let at = browser.drawn(cx, row(FIRST));
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(at.center(), None, Modifiers::none());
    visual.run_until_parked();
    browser.redraw(cx);
    let button = gpui::point(at.right() - gpui::px(14.0), at.center().y);
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_click(button, Modifiers::none());
    visual.run_until_parked();
    assert!(browser.host.calls().contains(&HostCall::DeleteEasel {
        window: browser.window.clone(),
        id: FIRST.to_owned(),
    }));
    assert!(
        browser
            .state()
            .tabs
            .values()
            .all(|tab| tab.url != board_url(FIRST) && tab.url != HOME)
    );
}

#[gpui::test]
fn horizontal_tabs_have_no_easels_page_to_swipe_to(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = with_easels(cx);
    browser.click(cx, "easels-mark");
    settle(&browser, cx);
    browser.set_tab_layout(cx, TabLayout::Top);
    settle(&browser, cx);
    assert!(browser.bounds(cx, "easels-mark").is_none());
    assert!(browser.bounds(cx, "tab-strip").is_some());
}
