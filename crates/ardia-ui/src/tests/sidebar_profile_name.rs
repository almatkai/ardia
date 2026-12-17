use ardia_state::Action;
use ardia_state::settings::SettingsPatch;
use ardia_theme::ProfileColor;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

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
    let visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_resize(size(px(1200.0), px(780.0)));
    visual.run_until_parked();
    browser
}

fn resize_sidebar(browser: &Browser, cx: &mut TestAppContext, width: f32) {
    browser.act(
        cx,
        Action::UpdateSettings {
            patch: SettingsPatch::new().set("sidebarWidth", f64::from(width)),
            from_sync: false,
        },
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
    browser
        .handle
        .update(cx, |_, window, _| window.toggle_fullscreen())
        .expect("the window is open");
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
fn a_space_row_names_its_person_once_there_are_two_spaces(cx: &mut TestAppContext) {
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
    resize_sidebar(&browser, cx, WIDTHS[1]);
    assert!(browser.bounds(cx, "sidebar-space-title").is_none());
    assert_no_header_chip(&browser, cx, WIDTHS[1]);
    let person = ardia_state::people::people(&browser.state())[0].key.clone();
    browser.act(
        cx,
        Action::CreateSpace {
            person,
            name: "Work".into(),
        },
    );
    for width in WIDTHS {
        resize_sidebar(&browser, cx, width);
        for selector in [
            "sidebar-space-title",
            "sidebar-space-person-name",
            "sidebar-space-name",
        ] {
            let bounds = browser
                .bounds(cx, selector)
                .unwrap_or_else(|| panic!("{selector} missing at {width} pt"));
            assert!(bounds.size.width > px(0.0));
        }
    }
}
