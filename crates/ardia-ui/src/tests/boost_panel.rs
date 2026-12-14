use ardia_state::boosts::{Boost, TextCase};
use ardia_state::windows::WindowKind;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

use super::support::{Browser, send_and_park as send};
use crate::boost_panel::{FONTS, pad_point, pad_tint};
use crate::host::UiHost;
use crate::msg::Msg;
use crate::sidebar::create_menu::NEW_BOOST;

const SITE: &str = "example.com";

fn open(browser: &Browser, cx: &mut TestAppContext) {
    send(browser, cx, Msg::command(NEW_BOOST));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_some());
}

fn boost(browser: &Browser) -> Boost {
    browser.host.boosts().get(SITE).cloned().unwrap_or_default()
}

fn css(browser: &Browser) -> String {
    browser
        .host
        .site_style(SITE)
        .map(|(_, css)| css)
        .unwrap_or_default()
}

fn site(browser: &Browser, cx: &mut TestAppContext) -> Option<String> {
    browser
        .handle
        .read_with(cx, |view, cx| {
            view.boost_panel
                .as_ref()
                .map(|panel| panel.read(cx).site().to_owned())
        })
        .expect("the window is open")
}

#[gpui::test]
fn new_boost_opens_the_panel_for_the_active_site(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    assert!(browser.bounds(cx, "boost-panel").is_none());
    open(&browser, cx);
    assert_eq!(site(&browser, cx).as_deref(), Some(SITE));
    assert!(browser.host.boosts().get(SITE).is_none());
    browser.click(cx, "boost-close");
    assert!(browser.bounds(cx, "boost-panel").is_none());
}

#[gpui::test]
fn the_shortcut_opens_the_panel_and_escape_closes_it(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    browser.keys(cx, "cmd-alt-shift-b");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_some());
    browser.click(cx, "boost-dark");
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_none());
    assert!(boost(&browser).dark);
}

#[gpui::test]
fn the_site_controls_boost_button_opens_the_panel(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    send(
        &browser,
        cx,
        Msg::TogglePopover(ardia_state::windows::Popover::SiteControls),
    );
    browser.redraw(cx);
    browser.click(cx, "site-boost");
    browser.redraw(cx);
    assert!(super::support::popover(&browser).is_none());
    assert_eq!(site(&browser, cx).as_deref(), Some(SITE));
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_none());
}

#[gpui::test]
fn every_control_updates_the_stored_boost_and_the_injected_css(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    browser.click(cx, "boost-dark");
    assert!(boost(&browser).dark);
    assert!(css(&browser).contains("invert(1)"));
    browser.click(cx, "boost-font-8");
    assert_eq!(FONTS[8].0, "Georgia");
    assert_eq!(boost(&browser).font.as_deref(), Some("Georgia"));
    assert!(css(&browser).contains("font-family:\"Georgia\""));
    browser.click(cx, "boost-size");
    assert_eq!(boost(&browser).size, 115);
    assert!(css(&browser).contains("font-size:115%"));
    browser.click(cx, "boost-case");
    assert_eq!(boost(&browser).case, TextCase::Lowercase);
    assert!(css(&browser).contains("text-transform:lowercase"));
    let wheel = browser.bounds(cx, "boost-wheel").unwrap();
    browser.click_at(
        cx,
        point(wheel.left() + wheel.size.width * 0.75, wheel.center().y),
    );
    let tint = boost(&browser).tint.expect("a tint");
    assert!((tint.strength - 0.5).abs() < 0.02, "{tint:?}");
    assert!(css(&browser).contains("mix-blend-mode:color"));
    browser.click(cx, "boost-font-8");
    assert_eq!(boost(&browser).font, None);
    assert!(!css(&browser).contains("font-family"));
    let (matches, _) = browser.host.site_style(SITE).unwrap();
    assert_eq!(matches, ardia_state::boosts::matches_for(SITE));
}

#[gpui::test]
fn dragging_the_pad_follows_the_pointer_and_arrows_move_the_knob(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    let wheel = browser.bounds(cx, "boost-wheel").unwrap();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_down(wheel.center(), MouseButton::Left, Modifiers::default());
    for step in [20.0, 60.0, 400.0] {
        visual.simulate_mouse_move(
            point(wheel.center().x, wheel.center().y - px(step)),
            MouseButton::Left,
            Modifiers::default(),
        );
    }
    visual.simulate_mouse_up(
        point(wheel.center().x, wheel.center().y - px(400.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    let before = boost(&browser).tint.expect("a tint");
    assert!((before.hue - 270.0).abs() < 1.0, "{before:?}");
    assert_eq!(before.strength, 1.0);
    browser.keys(cx, "down");
    let after = boost(&browser).tint.expect("a tint");
    assert!(
        (before.strength - after.strength - 0.02).abs() < 1e-3,
        "{before:?} {after:?}"
    );
}

#[gpui::test]
fn adjust_expands_three_sliders_that_fold_into_the_filter(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    assert!(browser.bounds(cx, "boost-adjust-section").is_none());
    browser.click(cx, "boost-adjust");
    browser.redraw(cx);
    let rows = browser.bounds(cx, "boost-contrast-row").unwrap();
    let start = rows.left() + px(76.0);
    let end = rows.right() - px(44.0);
    browser.click_at(cx, point(end - px(1.0), rows.center().y));
    assert!(boost(&browser).contrast > 140);
    browser.click_at(cx, point(start + (end - start) / 2.0, rows.center().y));
    assert_eq!(boost(&browser).contrast, 100);
    let rows = browser.bounds(cx, "boost-brightness-row").unwrap();
    browser.click_at(cx, point(start + px(1.0), rows.center().y));
    assert!(boost(&browser).brightness < 60);
    assert!(css(&browser).contains("filter:brightness("));
}

#[gpui::test]
fn off_stops_injection_keeps_the_settings_and_reset_clears_them(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    browser.click(cx, "boost-size");
    assert!(browser.host.site_style(SITE).is_some());
    browser.click(cx, "boost-off");
    assert!(browser.host.site_style(SITE).is_none());
    assert_eq!(boost(&browser).size, 115);
    browser.click(cx, "boost-dark");
    assert!(!boost(&browser).dark);
    browser.click(cx, "boost-off");
    assert!(css(&browser).contains("font-size:115%"));
    browser.click(cx, "boost-reset");
    assert!(browser.host.boosts().get(SITE).is_none());
    assert!(browser.host.site_style(SITE).is_none());
    assert!(browser.bounds(cx, "boost-panel").is_some());
}

#[gpui::test]
fn the_title_menu_turns_the_boost_off_and_deletes_it(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    browser.click(cx, "boost-dark");
    browser.host.set_menu_pick(Some(Some("0".into())));
    browser.click(cx, "boost-site");
    assert!(!boost(&browser).enabled);
    browser.host.set_menu_pick(Some(Some("1".into())));
    browser.click(cx, "boost-site");
    browser.redraw(cx);
    assert!(browser.host.boosts().get(SITE).is_none());
    assert!(browser.bounds(cx, "boost-panel").is_none());
}

#[gpui::test]
fn the_panel_follows_the_active_tab_and_closes_off_the_web(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    open(&browser, cx);
    browser.click(cx, "boost-dark");
    browser.new_tab(cx, "https://www.github.com/ardia");
    browser.redraw(cx);
    assert_eq!(site(&browser, cx).as_deref(), Some("github.com"));
    browser.click(cx, "boost-size");
    assert_eq!(browser.host.boosts().get("github.com").unwrap().size, 115);
    assert_eq!(boost(&browser).size, 100);
    browser.act(cx, ardia_state::Action::ActivateTab { tab: first });
    browser.redraw(cx);
    assert_eq!(site(&browser, cx).as_deref(), Some(SITE));
    browser.new_tab(cx, "ardia://settings");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_none());
}

#[gpui::test]
fn the_panel_sits_in_the_top_corner_of_the_page_away_from_the_sidebar(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    let page = browser.view(cx, |view| view.chrome_layout().unwrap().page());
    let panel = browser.bounds(cx, "boost-panel").unwrap();
    assert!((f32::from(panel.right()) - (page.right() - 12.0)).abs() < 0.6);
    assert!((f32::from(panel.top()) - (page.y + 12.0)).abs() < 0.6);
    assert_eq!(f32::from(panel.size.width), 264.0);
    assert!(f32::from(panel.bottom()) <= page.bottom() - 11.4);
}

#[gpui::test]
fn incognito_windows_offer_no_boost(cx: &mut TestAppContext) {
    let browser = Browser::open_kind(cx, WindowKind::Incognito, |_| {});
    send(&browser, cx, Msg::command(NEW_BOOST));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_none());
}

#[test]
fn the_pad_maps_angle_to_hue_and_radius_to_strength() {
    assert_eq!(pad_tint(0.5, 0.5), None);
    let red = pad_tint(1.0, 0.5).unwrap();
    assert!((red.hue, red.strength) == (0.0, 1.0));
    let corner = pad_tint(1.0, 1.0).unwrap();
    assert!((corner.hue - 45.0).abs() < 1e-6);
    assert_eq!(corner.strength, 1.0);
    let half = pad_tint(0.5, 0.25).unwrap();
    let (x, y) = pad_point(Some(half));
    assert!((x - 0.5).abs() < 1e-9 && (y - 0.25).abs() < 1e-9);
    assert_eq!(pad_point(None), (0.5, 0.5));
}
