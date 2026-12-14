use std::time::Duration;

use ardia_state::model::TabPin;
use ardia_state::settings::SettingsPatch;
use ardia_state::{Action, ProfileId, TabId};
use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext};

use super::support::{Browser, SteppedClock, profile_of, row_selector, swipe_event};
use crate::UiHost;
use crate::sidebar::motion_clock;

struct Spaces {
    browser: Browser,
    a: ProfileId,
    b: ProfileId,
    c: ProfileId,
    favorites: Vec<TabId>,
    rows: Vec<TabId>,
}

fn spaces(cx: &mut TestAppContext) -> Spaces {
    let browser = Browser::open(cx);
    browser.act(
        cx,
        Action::UpdateSettings {
            patch: SettingsPatch::new().set("addressBar", "sidebar"),
            from_sync: false,
        },
    );
    let a = profile_of(&browser);
    let person = ardia_state::people::person_of(&browser.state(), &a)
        .unwrap()
        .key;
    browser.act(
        cx,
        Action::UpdatePerson {
            person: person.clone(),
            name: Some("Roky".into()),
            icon: None,
            color: None,
        },
    );
    let mut favorites = Vec::new();
    for name in ["mail", "calendar", "music"] {
        let tab = browser.new_tab(cx, &format!("https://{name}.test/"));
        browser.act(
            cx,
            Action::SetPin {
                tab: tab.clone(),
                pin: Some(TabPin::TILE),
            },
        );
        favorites.push(tab);
    }
    let mut rows = Vec::new();
    rows.push(browser.new_tab(cx, "https://a-pin.test/"));
    browser.act(
        cx,
        Action::SetPin {
            tab: rows[0].clone(),
            pin: Some(TabPin::Row),
        },
    );
    rows.push(browser.new_tab(cx, "https://a-open.test/"));
    browser.act(
        cx,
        Action::ActivateTab {
            tab: rows[0].clone(),
        },
    );
    browser.act(
        cx,
        Action::CreateSpace {
            person,
            name: "B".into(),
        },
    );
    let b = browser
        .state()
        .profile_order
        .iter()
        .find(|id| **id != a)
        .unwrap()
        .clone();
    switch(&browser, cx, &b);
    let pin = browser.new_tab(cx, "https://b-pin.test/");
    browser.act(
        cx,
        Action::SetPin {
            tab: pin.clone(),
            pin: Some(TabPin::Row),
        },
    );
    rows.push(pin);
    rows.push(browser.new_tab(cx, "https://b-open.test/"));
    browser.act(
        cx,
        Action::ActivateTab {
            tab: rows[2].clone(),
        },
    );
    browser.act(cx, Action::CreatePerson { name: "Max".into() });
    let c = browser
        .state()
        .profile_order
        .iter()
        .find(|id| **id != a && **id != b)
        .unwrap()
        .clone();
    switch(&browser, cx, &a);
    browser.redraw(cx);
    browser.settle_rows(cx);
    Spaces {
        browser,
        a,
        b,
        c,
        favorites,
        rows,
    }
}

fn switch(browser: &Browser, cx: &mut TestAppContext, profile: &ProfileId) {
    browser.act(
        cx,
        Action::SwitchProfile {
            window: browser.window.clone(),
            profile: profile.clone(),
        },
    );
    browser.redraw(cx);
    browser.settle_rows(cx);
}

fn swipe(browser: &Browser, cx: &mut TestAppContext, dx: f32, end: bool) {
    let at = browser.bounds(cx, "sidebar").unwrap().center();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(at, None, Modifiers::none());
    visual.simulate_event(swipe_event(at, 0.0, gpui::ScrollPhase::Began));
    for _ in 0..8 {
        visual.simulate_event(swipe_event(at, dx, gpui::ScrollPhase::Changed));
    }
    if end {
        visual.simulate_event(swipe_event(at, 0.0, gpui::ScrollPhase::Ended));
    }
    visual.run_until_parked();
    browser.redraw(cx);
}

#[gpui::test]
fn dots_and_swipe_edges_belong_only_to_the_current_person(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let s = spaces(cx);
    for id in [&s.a, &s.b] {
        assert!(
            s.browser
                .bounds(cx, Box::leak(format!("profile-dot:{id}").into_boxed_str()))
                .is_some()
        );
    }
    assert!(
        s.browser
            .bounds(
                cx,
                Box::leak(format!("profile-dot:{}", s.c).into_boxed_str())
            )
            .is_none()
    );
    swipe(&s.browser, cx, 100.0, true);
    assert_eq!(profile_of(&s.browser), s.a);
    switch(&s.browser, cx, &s.b);
    swipe(&s.browser, cx, -100.0, true);
    assert_eq!(profile_of(&s.browser), s.b);
    switch(&s.browser, cx, &s.c);
    assert!(s.browser.bounds(cx, "profile-switcher").is_none());
}

#[gpui::test]
fn number_keys_and_next_previous_wrap_inside_the_current_person(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let s = spaces(cx);
    let digit = |n| {
        if ardia_state::shortcuts::Platform::current().is_mac() {
            format!("ctrl-{n}")
        } else {
            format!("alt-{n}")
        }
    };
    s.browser.keys(cx, &digit(2));
    assert_eq!(profile_of(&s.browser), s.b);
    switch(&s.browser, cx, &s.a);
    s.browser.keys(cx, &digit(3));
    assert_eq!(profile_of(&s.browser), s.a);
    switch(&s.browser, cx, &s.b);
    for (command, expected) in [("nextProfile", &s.a), ("previousProfile", &s.b)] {
        cx.dispatch_action(
            s.browser.handle.into(),
            crate::keybindings::RunCommand {
                id: command.into(),
                shortcut_modifiers: None,
            },
        );
        cx.run_until_parked();
        assert_eq!(&profile_of(&s.browser), expected);
    }
    switch(&s.browser, cx, &s.c);
    s.browser.keys(cx, &digit(2));
    assert_eq!(profile_of(&s.browser), s.c);
}

#[gpui::test]
fn explicit_profile_commands_and_custom_shortcuts_keep_their_target(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let s = spaces(cx);
    let id = format!("switchProfile:{}", s.c);
    cx.dispatch_action(
        s.browser.handle.into(),
        crate::keybindings::RunCommand {
            id: id.clone().into(),
            shortcut_modifiers: None,
        },
    );
    cx.run_until_parked();
    assert_eq!(profile_of(&s.browser), s.c);
    assert!(!crate::sidebar::pager::paging(s.browser.window.as_str()));
    switch(&s.browser, cx, &s.a);
    s.browser.act(
        cx,
        Action::UpdateSettings {
            patch: SettingsPatch::new().set(
                "shortcuts",
                serde_json::json!({id: ["2", "control", "shift"]}),
            ),
            from_sync: false,
        },
    );
    s.browser.keys(cx, "ctrl-shift-2");
    assert_eq!(profile_of(&s.browser), s.c);
}

fn check_rows(s: &Spaces, cx: &mut TestAppContext) -> usize {
    let mut compared = 0;
    for tab in &s.rows {
        let recorded = crate::sidebar::list_motion::row_top(s.browser.window.as_str(), tab);
        if let (Some(top), Some(drawn)) = (recorded, s.browser.bounds(cx, row_selector(tab))) {
            assert!((top - f32::from(drawn.origin.y)).abs() < 0.5);
            compared += 1;
        }
    }
    compared
}

fn film(s: &Spaces, cx: &mut TestAppContext, frames: &[(TabId, Bounds<Pixels>)]) {
    let mut compared = 0;
    let mut moved = false;
    let rest = s.browser.bounds(cx, row_selector(&s.rows[0])).unwrap();
    swipe(&s.browser, cx, -30.0, false);
    for frame in 0..48 {
        if frame == 12 {
            let at = s.browser.bounds(cx, "sidebar").unwrap().center();
            let mut visual = VisualTestContext::from_window(s.browser.handle.into(), cx);
            visual.simulate_event(swipe_event(at, 0.0, gpui::ScrollPhase::Ended));
            visual.run_until_parked();
            s.browser.redraw(cx);
            assert_eq!(profile_of(&s.browser), s.b);
        }
        for (tab, before) in frames {
            let state = s.browser.state();
            let current = profile_of(&s.browser);
            let replica = state
                .tabs
                .values()
                .find(|candidate| {
                    candidate.profile_id == current
                        && candidate.url == state.tabs[tab].url
                        && candidate.pin == Some(TabPin::TILE)
                })
                .unwrap();
            let drawn = s
                .browser
                .bounds(
                    cx,
                    Box::leak(format!("tile:{}", replica.id).into_boxed_str()),
                )
                .expect("the anchored favorite");
            assert_eq!(drawn, *before, "favorite {tab} moved at frame {frame}");
        }
        compared += check_rows(s, cx);
        moved |= s
            .browser
            .bounds(cx, row_selector(&s.rows[0]))
            .is_some_and(|drawn| drawn.origin.x != rest.origin.x);
        motion_clock::advance(Duration::from_millis(16));
        s.browser.redraw(cx);
    }
    let position = crate::sidebar::pager::with_pager(s.browser.window.as_str(), |pager| {
        pager.position(motion_clock::now())
    });
    assert!(
        compared > 0 && moved,
        "pinned and open rows must actually slide: compared={compared}, moved={moved}, position={position}, rest={rest:?}, drawn={:?}",
        s.browser.bounds(cx, row_selector(&s.rows[0]))
    );
}

#[gpui::test]
fn favorites_keep_their_drawn_frames_while_only_space_rows_slide(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let s = spaces(cx);
    let frames: Vec<_> = s
        .favorites
        .iter()
        .map(|tab| {
            (
                tab.clone(),
                s.browser
                    .bounds(cx, Box::leak(format!("tile:{tab}").into_boxed_str()))
                    .unwrap(),
            )
        })
        .collect();
    film(&s, cx, &frames);
}

#[gpui::test]
fn an_incognito_window_from_b_does_not_page(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let s = spaces(cx);
    switch(&s.browser, cx, &s.b);
    let private = s
        .browser
        .host
        .store()
        .dispatch(Action::OpenWindow {
            kind: ardia_state::windows::WindowKind::Incognito,
            profile: Some(s.b.clone()),
            url: None,
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    let browser = Browser::show(cx, s.browser.host.clone(), private);
    let before = profile_of(&browser);
    assert!(before.is_incognito());
    assert_eq!(
        browser.state().profiles[&before.incognito_original()].name,
        "B"
    );
    swipe(&browser, cx, -100.0, true);
    assert_eq!(profile_of(&browser), before);
    assert!(!crate::sidebar::pager::paging(browser.window.as_str()));
    assert!(browser.bounds(cx, "profile-switcher").is_none());
}

fn pull(
    browser: &Browser,
    cx: &mut TestAppContext,
    fraction: f32,
) -> Vec<crate::primitives::haptics::Wall> {
    crate::primitives::haptics::take_walls();
    let sidebar = browser.bounds(cx, "sidebar").unwrap();
    let at = sidebar.center();
    let width = f32::from(sidebar.size.width);
    let steps = 24;
    let step = -fraction * width / steps as f32;
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(at, None, Modifiers::none());
    visual.simulate_event(swipe_event(at, 0.0, gpui::ScrollPhase::Began));
    for _ in 0..steps {
        motion_clock::advance(Duration::from_millis(40));
        visual.simulate_event(swipe_event(at, step, gpui::ScrollPhase::Changed));
    }
    motion_clock::advance(Duration::from_millis(200));
    visual.simulate_event(swipe_event(at, 0.0, gpui::ScrollPhase::Ended));
    visual.run_until_parked();
    motion_clock::advance(Duration::from_millis(800));
    browser.redraw(cx);
    crate::primitives::haptics::take_walls()
}

#[gpui::test]
fn pulling_past_the_last_space_taps_then_breaks_into_create_space(cx: &mut TestAppContext) {
    use crate::primitives::haptics::Wall;
    let _clock = SteppedClock::start();
    let s = spaces(cx);
    switch(&s.browser, cx, &s.b);
    assert!(pull(&s.browser, cx, 0.08).is_empty());
    assert!(s.browser.bounds(cx, "create-confirm").is_none());
    assert_eq!(profile_of(&s.browser), s.b);
    assert_eq!(pull(&s.browser, cx, 0.3), vec![Wall::Tap]);
    assert!(s.browser.bounds(cx, "create-confirm").is_none());
    assert_eq!(profile_of(&s.browser), s.b);
    assert_eq!(pull(&s.browser, cx, 0.6), vec![Wall::Tap, Wall::Break]);
    assert!(s.browser.bounds(cx, "create-confirm").is_some());
    assert!(s.browser.bounds(cx, "create-person-selector").is_some());
}

#[gpui::test]
fn pulling_toward_an_existing_space_switches_without_wall_haptics(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let s = spaces(cx);
    assert_eq!(profile_of(&s.browser), s.a);
    assert!(pull(&s.browser, cx, 0.6).is_empty());
    assert_eq!(profile_of(&s.browser), s.b);
    assert!(s.browser.bounds(cx, "create-confirm").is_none());
}
