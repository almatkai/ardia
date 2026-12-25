use ardia_state::Action;
use ardia_state::settings::SettingsPatch;
use ardia_theme::ProfileColor;
use gpui::{Bounds, Pixels, TestAppContext, px, size};

use super::support::Browser;
use crate::UiHost;

const WIDTHS: [f32; 3] = [240.0, 320.0, 400.0];

fn open_two_profiles(cx: &mut TestAppContext) -> Browser {
    let browser = Browser::open_with(cx, |host| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("sidebarWidth", f64::from(WIDTHS[0]))
                .set("addressBar", "toolbar")
                .set("tabLayout", "sidebar")
                .set("sidebarSide", "left"),
            from_sync: false,
        });
        host.dispatch(Action::CreateProfile {
            name: "Markets".into(),
            color: Some(ProfileColor::Blue),
            icon: None,
        });
    });
    let visual = browser.visual(cx);
    visual.simulate_resize(size(px(1200.0), px(780.0)));
    visual.run_until_parked();
    browser
}

fn resize_sidebar(browser: &Browser, cx: &mut TestAppContext, width: f32) {
    browser.patch(
        cx,
        SettingsPatch::new().set("sidebarWidth", f64::from(width)),
    );
    browser.redraw(cx);
}

fn assert_no_header_chip(browser: &Browser, cx: &mut TestAppContext, width: f32) {
    let sidebar = browser
        .bounds(cx, "sidebar")
        .unwrap_or_else(|| panic!("sidebar missing at {width} pt"));
    assert!(
        (f32::from(sidebar.size.width) - width).abs() <= 1.0,
        "the sidebar drew {} pt wide for a {width} pt setting",
        f32::from(sidebar.size.width)
    );
    assert!(
        browser.bounds(cx, "profile-indicator").is_none()
            && browser.bounds(cx, "profile-indicator-icon").is_none(),
        "the vertical header shows a person chip at {width} pt"
    );
}

fn right_edge(bounds: Bounds<Pixels>) -> f32 {
    f32::from(bounds.origin.x) + f32::from(bounds.size.width)
}

#[gpui::test]
fn in_full_screen_the_vertical_header_has_no_person_chip_while_the_sidebar_resizes(
    cx: &mut TestAppContext,
) {
    let browser = open_two_profiles(cx);
    browser.update(cx, |_, window, _| window.toggle_fullscreen());
    cx.run_until_parked();
    browser.redraw(cx);
    assert!(
        browser
            .state()
            .windows
            .get(&browser.window)
            .is_some_and(|window| window.is_full_screen()),
        "the window didn't enter full screen"
    );
    for width in WIDTHS {
        resize_sidebar(&browser, cx, width);
        assert_no_header_chip(&browser, cx, width);
        assert!(browser.bounds(cx, "sidebar-space-person").is_some());
    }
}

#[gpui::test]
fn outside_full_screen_the_person_sits_at_the_right_of_the_space_row(cx: &mut TestAppContext) {
    let browser = open_two_profiles(cx);
    let mut gaps = Vec::new();
    for width in WIDTHS {
        resize_sidebar(&browser, cx, width);
        assert_no_header_chip(&browser, cx, width);
        let row = browser
            .bounds(cx, "sidebar-space-title")
            .unwrap_or_else(|| panic!("space row missing at {width} pt"));
        let person = browser
            .bounds(cx, "sidebar-space-person")
            .unwrap_or_else(|| panic!("person missing at {width} pt"));
        let name = browser
            .bounds(cx, "sidebar-space-name")
            .unwrap_or_else(|| panic!("space name missing at {width} pt"));
        assert!(right_edge(name) <= f32::from(person.origin.x) + 0.5);
        gaps.push(right_edge(row) - right_edge(person));
    }
    assert!(
        gaps.iter().all(|gap| (gap - gaps[0]).abs() < 0.5),
        "the person moved away from the row's right edge: {gaps:?}"
    );
}

#[gpui::test]
fn a_fresh_browser_shows_the_row_of_its_only_space(cx: &mut TestAppContext) {
    let browser = Browser::open_with(cx, |host| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("sidebarWidth", 320.0)
                .set("addressBar", "sidebar")
                .set("tabLayout", "sidebar"),
            from_sync: false,
        });
    });
    assert_eq!(browser.state().profile_order.len(), 1);
    for width in WIDTHS {
        resize_sidebar(&browser, cx, width);
        assert_no_header_chip(&browser, cx, width);
        for selector in [
            "sidebar-space-title",
            "sidebar-space-person",
            "sidebar-space-name",
        ] {
            let bounds = browser
                .bounds(cx, selector)
                .unwrap_or_else(|| panic!("{selector} missing at {width} pt"));
            assert!(bounds.size.width > px(0.0));
        }
        assert!(
            browser.bounds(cx, "sidebar-space-person-name").is_none(),
            "a single profile shows its badge without repeating its name at {width} pt"
        );
    }
}

#[gpui::test]
fn the_person_stays_inside_the_row_of_a_shared_space_with_long_names(cx: &mut TestAppContext) {
    let browser = open_two_profiles(cx);
    super::support::share_spaces(&browser.host);
    for id in browser.state().profile_order.iter() {
        browser.act(
            cx,
            Action::UpdateProfile {
                profile: id.clone(),
                patch: ardia_state::ProfilePatch {
                    name: Some("Quarterly planning and research".into()),
                    ..Default::default()
                },
            },
        );
    }
    let mut problems = Vec::new();
    for width in [160.0, 200.0, 240.0, 280.0, 320.0, 400.0] {
        resize_sidebar(&browser, cx, width);
        let sidebar = browser.drawn(cx, "sidebar");
        let row = browser.drawn(cx, "sidebar-space-title");
        let person = browser.drawn(cx, "sidebar-space-person");
        let more = browser.drawn(cx, "sidebar-space-more");
        if right_edge(person) > f32::from(more.origin.x) + 0.5
            || right_edge(more) > right_edge(row) + 0.5
            || right_edge(row) > right_edge(sidebar) + 0.5
        {
            problems.push(format!(
                "{width} pt: person {person:?}, more {more:?}, row {row:?}, sidebar {sidebar:?}"
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
