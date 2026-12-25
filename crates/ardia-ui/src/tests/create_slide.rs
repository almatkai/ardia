use std::time::Duration;

use ardia_state::Action;
use ardia_state::people::person_of;
use ardia_state::settings::SettingsPatch;
use gpui::{TestAppContext, VisualTestContext};

use super::support::{Browser, SteppedClock, profile_of, send_and_park};
use crate::msg::Msg;
use crate::profiles::layer::PeopleMsg;
use crate::sidebar::{create_slide, motion_clock};

fn open(browser: &Browser, cx: &mut TestAppContext) {
    let person = person_of(&browser.state(), &profile_of(browser))
        .unwrap()
        .key;
    send_and_park(browser, cx, Msg::People(PeopleMsg::CreateSpace(person)));
}

fn tick(browser: &Browser, cx: &mut TestAppContext, ms: u64) {
    motion_clock::advance(Duration::from_millis(ms));
    browser.redraw(cx);
}

fn progress(browser: &Browser) -> f32 {
    create_slide::frame(browser.window.as_str(), browser.state().sidebar_width(None))
        .unwrap()
        .progress
}

#[gpui::test]
fn create_slide_stays_in_narrow_and_regular_sidebars(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    for width in [160, 272] {
        let browser = Browser::open(cx);
        browser.act(
            cx,
            Action::UpdateSettings {
                patch: SettingsPatch::new().set("sidebarWidth", width),
                from_sync: false,
            },
        );
        let web = browser.view(cx, |view| view.layout.unwrap().page());
        open(&browser, cx);
        tick(&browser, cx, 800);
        let page = browser.bounds(cx, "create-profile").unwrap();
        let sidebar = browser.bounds(cx, "sidebar-pages").unwrap();
        assert!(page.left() >= sidebar.left() && page.right() <= sidebar.right());
        assert!(page.top() >= sidebar.top() && page.bottom() <= sidebar.bottom());
        assert_eq!(browser.view(cx, |view| view.layout.unwrap().page()), web);
        let draft = browser.bounds(cx, "create-dot-mark").unwrap();
        let space = browser.bounds(cx, "profile-dot-mark").unwrap();
        assert_eq!(draft.center().y, space.center().y);
    }
}

#[gpui::test]
fn create_slide_moves_exactly_one_page_and_keeps_chrome_still(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let header = browser.bounds(cx, "sidebar-header");
    let footer = browser.bounds(cx, "sidebar-footer");
    open(&browser, cx);
    tick(&browser, cx, 45);
    let outgoing = browser.bounds(cx, "create-outgoing").unwrap();
    let incoming = browser.bounds(cx, "create-incoming").unwrap();
    assert!(
        (f32::from(incoming.left() - outgoing.left()) - f32::from(outgoing.size.width)).abs()
            < 0.01
    );
    assert_eq!(browser.bounds(cx, "sidebar-header"), header);
    assert_eq!(browser.bounds(cx, "sidebar-footer"), footer);
    assert!(progress(&browser) > 0.0 && progress(&browser) < 1.0);
}

#[gpui::test]
fn create_slide_cancel_reverses_in_place_and_keeps_the_form_until_rest(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let original = profile_of(&browser);
    let tabs = browser
        .state()
        .view_tabs(browser.window.as_str(), None)
        .iter()
        .map(|t| t.id.clone())
        .collect::<Vec<_>>();
    open(&browser, cx);
    tick(&browser, cx, 50);
    let at = progress(&browser);
    browser.keys(cx, "escape");
    assert_eq!(progress(&browser), at);
    tick(&browser, cx, 40);
    assert!(progress(&browser) < at);
    assert!(browser.bounds(cx, "create-profile").is_some());
    tick(&browser, cx, 800);
    assert!(!create_slide::active(browser.window.as_str()));
    assert!(browser.bounds(cx, "create-profile").is_none());
    assert_eq!(profile_of(&browser), original);
    assert!(!crate::sidebar::pager::paging(browser.window.as_str()));
    assert_eq!(
        browser
            .state()
            .view_tabs(browser.window.as_str(), None)
            .iter()
            .map(|t| t.id.clone())
            .collect::<Vec<_>>(),
        tabs
    );
}

#[gpui::test]
fn create_slide_submits_into_the_existing_page_without_a_second_slide(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 800);
    browser.typed(cx, "Study");
    browser.click(cx, "create-icon:📚");
    browser.click(cx, "create-color:green");
    browser.keys(cx, "enter");
    let state = browser.state();
    let created = state.profile(profile_of(&browser).as_str()).unwrap();
    assert_eq!(created.name, "Study");
    assert_eq!(created.icon.as_deref(), Some("📚"));
    assert_eq!(created.color.preset(), ardia_theme::ProfileColor::Green);
    assert!(browser.bounds(cx, "create-profile").is_none());
    assert_eq!(progress(&browser), 1.0);
    tick(&browser, cx, 800);
    assert!(!create_slide::active(browser.window.as_str()));
    assert!(!crate::sidebar::pager::paging(browser.window.as_str()));
}

#[gpui::test]
fn create_slide_from_the_first_of_three_spaces_still_travels_one_page(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let original = profile_of(&browser);
    let person = person_of(&browser.state(), &original).unwrap().key;
    for name in ["Second", "Third"] {
        browser.act(
            cx,
            Action::CreateSpace {
                person: person.clone(),
                name: name.into(),
            },
        );
    }
    open(&browser, cx);
    tick(&browser, cx, 40);
    let page = browser.bounds(cx, "create-outgoing").unwrap();
    let incoming = browser.bounds(cx, "create-incoming").unwrap();
    assert!((f32::from(incoming.left() - page.left()) - f32::from(page.size.width)).abs() < 0.01);
    assert_eq!(profile_of(&browser), original);
}

#[gpui::test]
fn create_slide_reduced_motion_switches_and_cancels_immediately(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    cx.update(|cx| cx.set_reduce_motion(true));
    let browser = Browser::open(cx);
    open(&browser, cx);
    assert_eq!(progress(&browser), 1.0);
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(!create_slide::active(browser.window.as_str()));
}

#[gpui::test]
fn create_slide_settings_keeps_the_fallback_presentation(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let shared: std::sync::Arc<dyn crate::UiHost> = browser.host;
    let handle = cx
        .update(|cx| crate::open_settings_window(shared, cx))
        .unwrap()
        .downcast::<crate::settings::SettingsWindowView>()
        .unwrap();
    handle
        .update(cx, |view, window, cx| {
            view.people.update(cx, |layer, cx| {
                layer.handle(PeopleMsg::CreatePerson, window, cx)
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("create-profile").is_some());
    assert!(!create_slide::active(
        crate::settings::SETTINGS_PEOPLE_WINDOW
    ));
}

#[gpui::test]
fn create_slide_holds_favorites_in_place_and_new_profiles_move_them(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let tab = browser.new_tab(cx, "https://favorite.test/");
    browser.act(
        cx,
        Action::SetPin {
            tab: tab.clone(),
            pin: Some(ardia_state::model::TabPin::TILE),
        },
    );
    let selector = Box::leak(format!("tile:{tab}").into_boxed_str());
    browser.settle_rows(cx);
    let before = browser.bounds(cx, selector).unwrap();
    open(&browser, cx);
    tick(&browser, cx, 50);
    assert_eq!(browser.bounds(cx, selector), Some(before));
    tick(&browser, cx, 800);
    assert_eq!(browser.bounds(cx, selector), Some(before));
    browser.click(cx, "create-cancel");
    tick(&browser, cx, 800);
    assert_eq!(browser.bounds(cx, selector), Some(before));
    send_and_park(&browser, cx, Msg::People(PeopleMsg::CreatePerson));
    tick(&browser, cx, 50);
    assert!(browser.bounds(cx, selector).unwrap().left() < before.left());
}

#[gpui::test]
fn create_slide_theme_retargets_smoothly_and_cancel_restores_the_backdrop(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let backdrop = |cx: &mut TestAppContext| {
        browser
            .handle
            .update(cx, |view, window, _| {
                view.backdrop().fallback_backdrop(window).unwrap()
            })
            .unwrap()
    };
    let original = backdrop(cx);
    open(&browser, cx);
    tick(&browser, cx, 800);
    let first = backdrop(cx);
    browser.click(cx, "create-color:green");
    assert_eq!(backdrop(cx), first);
    tick(&browser, cx, 800);
    let green = backdrop(cx);
    assert_ne!(green, original);
    let draft_state = create_slide::draft_state(
        &browser.state(),
        browser.window.as_str(),
        ardia_theme::ProfileColor::Green,
    );
    let host = browser.host.clone();
    browser
        .handle
        .update(cx, |_, window, _| {
            let look =
                crate::look::Look::new(&draft_state, browser.window.as_str(), window.appearance());
            let expected = look.backdrop_gradients(window, &*host);
            assert_eq!(green.gradients, expected);
        })
        .unwrap();
    browser.keys(cx, "escape");
    tick(&browser, cx, 800);
    assert_eq!(backdrop(cx), original);
}

#[gpui::test]
fn create_slide_swiping_back_cancels_and_forward_input_does_nothing(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 800);
    let at = browser.bounds(cx, "sidebar-header").unwrap().center();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_event(super::support::swipe_event(
        at,
        -30.0,
        gpui::ScrollPhase::Began,
    ));
    visual.simulate_event(super::support::swipe_event(
        at,
        -30.0,
        gpui::ScrollPhase::Changed,
    ));
    visual.simulate_event(super::support::swipe_event(
        at,
        0.0,
        gpui::ScrollPhase::Ended,
    ));
    visual.run_until_parked();
    assert_eq!(progress(&browser), 1.0);
    visual.simulate_event(super::support::swipe_event(
        at,
        0.0,
        gpui::ScrollPhase::Began,
    ));
    visual.simulate_event(super::support::swipe_event(
        at,
        300.0,
        gpui::ScrollPhase::Changed,
    ));
    visual.simulate_event(super::support::swipe_event(
        at,
        0.0,
        gpui::ScrollPhase::Ended,
    ));
    visual.run_until_parked();
    tick(&browser, cx, 800);
    assert!(!create_slide::active(browser.window.as_str()));
}

#[gpui::test]
fn create_slide_submit_mid_open_keeps_the_current_position(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 45);
    let at = progress(&browser);
    browser.typed(cx, "Fast");
    browser.keys(cx, "enter");
    assert_eq!(progress(&browser), at);
    assert_eq!(
        browser
            .state()
            .profile(profile_of(&browser).as_str())
            .unwrap()
            .name,
        "Fast"
    );
    tick(&browser, cx, 40);
    assert!(progress(&browser) > at);
    tick(&browser, cx, 800);
    assert!(!create_slide::active(browser.window.as_str()));
    assert!(!crate::sidebar::pager::paging(browser.window.as_str()));
}

#[gpui::test]
fn create_slide_a_dot_cancels_back_to_the_clicked_space_without_an_extra_slide(
    cx: &mut TestAppContext,
) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let original = profile_of(&browser);
    let person = person_of(&browser.state(), &original).unwrap().key;
    browser.act(
        cx,
        Action::CreateSpace {
            person,
            name: "Other".into(),
        },
    );
    let other = browser
        .state()
        .profile_order
        .iter()
        .find(|id| **id != original)
        .unwrap()
        .clone();
    open(&browser, cx);
    tick(&browser, cx, 800);
    browser.click(
        cx,
        Box::leak(format!("profile-dot:{other}").into_boxed_str()),
    );
    assert_eq!(profile_of(&browser), original);
    tick(&browser, cx, 40);
    assert!(browser.bounds(cx, "create-profile").is_some());
    tick(&browser, cx, 800);
    assert_eq!(profile_of(&browser), other);
    assert!(!crate::sidebar::pager::paging(browser.window.as_str()));
}

#[gpui::test]
fn create_slide_top_tab_strip_keeps_the_overlay_fallback(cx: &mut TestAppContext) {
    let browser = super::support::top_strip(cx);
    open(&browser, cx);
    assert!(!create_slide::active(browser.window.as_str()));
    assert!(browser.bounds(cx, "create-profile").is_some());
}

#[gpui::test]
fn create_slide_cancel_does_not_wait_for_an_unfinished_swatch_transition(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 50);
    browser
        .handle
        .update(cx, |view, _, cx| {
            view.people.update(cx, |layer, cx| {
                layer.edit_form(|form| form.color = ardia_theme::ProfileColor::Green, cx)
            });
        })
        .unwrap();
    browser.keys(cx, "escape");
    tick(&browser, cx, 380);
    assert!(!create_slide::active(browser.window.as_str()));
    assert!(browser.bounds(cx, "create-dot").is_none());
}

fn swipe(browser: &Browser, cx: &mut TestAppContext, steps: &[f32], end: bool) {
    let at = browser.bounds(cx, "sidebar-header").unwrap().center();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_event(super::support::swipe_event(
        at,
        0.0,
        gpui::ScrollPhase::Began,
    ));
    for step in steps {
        visual.simulate_event(super::support::swipe_event(
            at,
            *step,
            gpui::ScrollPhase::Changed,
        ));
    }
    if end {
        visual.simulate_event(super::support::swipe_event(
            at,
            0.0,
            gpui::ScrollPhase::Ended,
        ));
    }
    visual.run_until_parked();
}

#[gpui::test]
fn create_slide_follows_a_slow_swipe_back_and_closes_past_half(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 800);
    swipe(&browser, cx, &[3.0; 20], false);
    let held = progress(&browser);
    assert!(held < 1.0 && held > 0.5, "{held}");
    tick(&browser, cx, 800);
    assert_eq!(progress(&browser), held);
    swipe(&browser, cx, &[3.0; 100], true);
    tick(&browser, cx, 800);
    assert!(!create_slide::active(browser.window.as_str()));
}

#[gpui::test]
fn create_slide_springs_back_open_after_a_short_swipe(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 800);
    browser.typed(cx, "Kept");
    swipe(&browser, cx, &[3.0; 10], true);
    tick(&browser, cx, 800);
    assert_eq!(progress(&browser), 1.0);
    browser.keys(cx, "enter");
    let made = profile_of(&browser);
    assert_eq!(browser.state().profile(made.as_str()).unwrap().name, "Kept");
}

#[gpui::test]
fn create_slide_closes_onto_a_space_switched_to_from_the_keyboard(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let original = profile_of(&browser);
    let person = person_of(&browser.state(), &original).unwrap().key;
    browser.act(
        cx,
        Action::CreateSpace {
            person,
            name: "Other".into(),
        },
    );
    open(&browser, cx);
    tick(&browser, cx, 800);
    send_and_park(&browser, cx, Msg::command("switchProfile:space-2"));
    browser.redraw(cx);
    let other = profile_of(&browser);
    assert_ne!(other, original);
    assert!(progress(&browser) > 0.9);
    tick(&browser, cx, 800);
    browser.redraw(cx);
    assert!(!create_slide::active(browser.window.as_str()));
    assert_eq!(profile_of(&browser), other);
    assert!(!crate::sidebar::pager::paging(browser.window.as_str()));
}

#[gpui::test]
fn create_slide_asking_again_keeps_the_typed_name(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 800);
    browser.typed(cx, "Half");
    open(&browser, cx);
    assert_eq!(progress(&browser), 1.0);
    browser.keys(cx, "enter");
    let made = profile_of(&browser);
    assert_eq!(browser.state().profile(made.as_str()).unwrap().name, "Half");
}

fn open_first_space(browser: &Browser, cx: &mut TestAppContext) {
    send_and_park(
        browser,
        cx,
        Msg::People(PeopleMsg::CreateFirstSpace { then_tour: None }),
    );
}

#[gpui::test]
fn first_space_names_the_starter_instead_of_adding_a_space(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let starter = profile_of(&browser);
    assert_eq!(
        crate::profiles::layer::first_space_starter(&browser.state()),
        Some(starter.clone())
    );
    open_first_space(&browser, cx);
    tick(&browser, cx, 800);
    assert!(browser.bounds(cx, "create-profile").is_some());
    assert!(browser.bounds(cx, "create-cancel").is_none());
    browser.typed(cx, "Home");
    browser.click(cx, "create-icon:🏠");
    browser.keys(cx, "enter");
    tick(&browser, cx, 800);
    let state = browser.state();
    assert_eq!(state.profile_order.len(), 1);
    assert_eq!(profile_of(&browser), starter);
    let named = state.profile(starter.as_str()).unwrap();
    assert_eq!(named.name, "Home");
    assert_eq!(named.icon.as_deref(), Some("🏠"));
    assert!(!create_slide::active(browser.window.as_str()));
    assert!(crate::profiles::layer::first_space_starter(&state).is_none());
    assert!(browser.bounds(cx, "sidebar-space-name").is_some());
}

#[gpui::test]
fn first_space_cannot_be_dismissed_without_a_name(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open_first_space(&browser, cx);
    tick(&browser, cx, 800);
    browser.keys(cx, "escape");
    tick(&browser, cx, 800);
    assert!(create_slide::active(browser.window.as_str()));
    swipe(&browser, cx, &[3.0; 100], true);
    tick(&browser, cx, 800);
    assert!(create_slide::active(browser.window.as_str()));
    browser.keys(cx, "enter");
    tick(&browser, cx, 800);
    assert!(browser.bounds(cx, "create-profile").is_some());
    assert_eq!(
        browser
            .state()
            .profile(profile_of(&browser).as_str())
            .unwrap()
            .name,
        "Personal"
    );
}

#[gpui::test]
fn first_space_is_asked_for_again_after_quitting_before_naming_it(cx: &mut TestAppContext) {
    use crate::UiHost;
    let _clock = SteppedClock::start();
    let browser = Browser::open_with(cx, |host| host.save_first_space_pending(true));
    tick(&browser, cx, 800);
    assert!(browser.bounds(cx, "create-profile").is_some());
    assert!(browser.bounds(cx, "create-cancel").is_none());
    browser.typed(cx, "Home");
    browser.keys(cx, "enter");
    tick(&browser, cx, 800);
    assert!(browser.bounds(cx, "create-profile").is_none());
    assert_eq!(browser.state().profile_order.len(), 1);
    assert!(!browser.host.first_space_pending());
}

#[gpui::test]
fn first_space_is_not_asked_for_on_its_own_when_nothing_waits(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    tick(&browser, cx, 800);
    assert!(browser.bounds(cx, "create-profile").is_none());
}

#[gpui::test]
fn first_space_is_not_offered_once_the_starter_is_named(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    let starter = profile_of(&browser);
    browser.act(
        cx,
        Action::UpdateProfile {
            profile: starter,
            patch: ardia_state::ProfilePatch {
                name: Some("Work".into()),
                ..Default::default()
            },
        },
    );
    open_first_space(&browser, cx);
    tick(&browser, cx, 800);
    assert!(!create_slide::active(browser.window.as_str()));
    assert!(browser.bounds(cx, "create-profile").is_none());
}

#[gpui::test]
fn create_slide_reopening_mid_cancel_continues_from_where_it_is(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let browser = Browser::open(cx);
    open(&browser, cx);
    tick(&browser, cx, 800);
    browser.keys(cx, "escape");
    tick(&browser, cx, 60);
    let at = progress(&browser);
    assert!(at > 0.0 && at < 1.0);
    open(&browser, cx);
    assert_eq!(progress(&browser), at);
    tick(&browser, cx, 800);
    assert_eq!(progress(&browser), 1.0);
}
