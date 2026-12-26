use ardia_state::boosts::{Boost, Look, Shade, TextCase};
use ardia_state::windows::WindowKind;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

use super::support::{Browser, send_and_park as send};
use crate::boost_panel::{FONTS, SAVE_AFTER, pad_point, pad_tint};
use crate::host::{PickAim, UiHost};
use crate::mock::ZapAsk;
use crate::msg::Msg;
use crate::sidebar::create_menu::NEW_BOOST;

const SITE: &str = "example.com";

type Undo = fn(&mut Boost);
type ShadeOf = fn(&mut Boost) -> &mut Shade;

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
    press(&browser, cx, "boost-dark");
    assert!(boost(&browser).dark);
    assert!(browser.host.site_paint(SITE).unwrap().1.dark);
    press(&browser, cx, "boost-font-8");
    assert_eq!(FONTS[8].0, "Georgia");
    assert_eq!(boost(&browser).font.as_deref(), Some("Georgia"));
    assert!(css(&browser).contains("font-family:\"Georgia\""));
    press(&browser, cx, "boost-size");
    assert_eq!(boost(&browser).size, 115);
    assert!(css(&browser).contains("font-size:115%"));
    press(&browser, cx, "boost-case");
    assert_eq!(boost(&browser).case, TextCase::Lowercase);
    assert!(css(&browser).contains("text-transform:lowercase"));
    reveal(&browser, cx, "boost-wheel");
    let wheel = browser.bounds(cx, "boost-wheel").unwrap();
    browser.click_at(
        cx,
        point(wheel.left() + wheel.size.width * 0.75, wheel.center().y),
    );
    let tint = boost(&browser).tint.expect("a tint");
    assert!((tint.strength - 0.5).abs() < 0.02, "{tint:?}");
    let (matches, paint) = browser.host.site_paint(SITE).unwrap();
    assert_eq!(matches, ardia_state::boosts::matches_for(SITE));
    assert_eq!(paint.tint, Some(tint));
    press(&browser, cx, "boost-font-8");
    assert_eq!(boost(&browser).font, None);
    assert!(!css(&browser).contains("font-family"));
    let (matches, _) = browser.host.site_style(SITE).unwrap();
    assert_eq!(matches, ardia_state::boosts::matches_for(SITE));
}

#[gpui::test]
fn a_look_is_picked_swapped_and_taken_off_with_one_press(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    browser.click(cx, "boost-look-soft");
    assert_eq!(boost(&browser).look, Some(Look::Soft));
    let painted = browser.host.site_paint(SITE).unwrap().1;
    assert_eq!((painted.look, painted.dark), (Some(Look::Soft), false));
    browser.click(cx, "boost-look-night");
    let painted = browser.host.site_paint(SITE).unwrap().1;
    assert_eq!((painted.look, painted.dark), (Some(Look::Night), true));
    assert!(
        !boost(&browser).dark,
        "the Dark switch stays the user's own"
    );
    browser.click(cx, "boost-look-night");
    assert!(browser.host.boosts().get(SITE).is_none());
    assert!(browser.host.site_paint(SITE).is_none());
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
    let end = rows.right() - px(70.0);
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
    press(&browser, cx, "boost-size");
    assert!(browser.host.site_style(SITE).is_some());
    press(&browser, cx, "boost-off");
    assert!(browser.host.site_style(SITE).is_none());
    assert_eq!(boost(&browser).size, 115);
    press(&browser, cx, "boost-dark");
    assert!(!boost(&browser).dark);
    press(&browser, cx, "boost-off");
    assert!(css(&browser).contains("font-size:115%"));
    browser.click(cx, "boost-reset");
    assert!(browser.host.boosts().get(SITE).is_none());
    assert!(browser.host.site_style(SITE).is_none());
    assert!(browser.bounds(cx, "boost-panel").is_some());
}

#[gpui::test]
fn each_control_goes_back_to_its_default_alone(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let full = Boost {
        tint: pad_tint(1.0, 0.5),
        dark: true,
        brightness: 80,
        contrast: 120,
        saturation: 140,
        font: Some("Georgia".into()),
        size: 130,
        case: TextCase::Uppercase,
        zaps: vec!["#ad".into(), "div.promo".into()],
        css: "h1{color:red}".into(),
        js: "document.title = 'x'".into(),
        js_enabled: true,
        ..Boost::default()
    };
    let mut left = full.clone();
    seed(&browser, cx, full);
    open(&browser, cx);
    browser.click(cx, "boost-adjust");
    open_code(&browser, cx);
    browser.host.set_menu_pick(Some(Some("0".into())));
    let mut width = |selector| browser.bounds(cx, selector).expect(selector).size.width;
    assert_eq!(width("boost-fonts"), width("boost-pad"));
    let steps: [(&'static str, Undo); 8] = [
        ("boost-tint-reset", |boost| boost.tint = None),
        ("boost-contrast-reset", |boost| boost.contrast = 100),
        ("boost-adjust-reset", |boost| {
            boost.brightness = 100;
            boost.saturation = 100;
        }),
        ("boost-font-reset", |boost| boost.font = None),
        ("boost-size-reset", |boost| boost.size = 100),
        ("boost-case-reset", |boost| boost.case = TextCase::None),
        ("boost-zaps-reset", |boost| boost.zaps.clear()),
        ("boost-code-reset", |boost| boost.css.clear()),
    ];
    for (reset, change) in steps {
        press(&browser, cx, reset);
        change(&mut left);
        assert_eq!(boost(&browser), left, "{reset}");
        if reset != "boost-code-reset" {
            assert!(browser.bounds(cx, reset).is_none(), "{reset} is done");
        }
    }
    browser.host.set_menu_pick(Some(Some("1".into())));
    press(&browser, cx, "boost-code-reset");
    left.js.clear();
    left.js_enabled = false;
    assert_eq!(boost(&browser), left);
    assert!(browser.bounds(cx, "boost-code-reset").is_none());
    press(&browser, cx, "boost-dark");
    assert!(boost(&browser).is_plain());
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_none());
}

#[gpui::test]
fn each_part_of_the_page_has_its_own_color_and_brightness(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    assert!(browser.bounds(cx, "boost-shade").is_none());
    let wheel = browser.bounds(cx, "boost-wheel").unwrap();
    let mut colored = Boost::default();
    let steps: [(&'static str, f32, ShadeOf); 4] = [
        ("boost-part-background", 60.0, |boost| &mut boost.background),
        ("boost-part-text", 70.0, |boost| &mut boost.text),
        ("boost-part-links", 80.0, |boost| &mut boost.accents),
        ("boost-part-photos", 90.0, |boost| &mut boost.photos),
    ];
    for (tab, away, shade) in steps {
        browser.click(cx, tab);
        browser.redraw(cx);
        let at = point(wheel.center().x + px(away), wheel.center().y);
        browser.click_at(cx, at);
        let row = browser.bounds(cx, "boost-shade-light-row").unwrap();
        browser.click_at(cx, point(row.right() - px(71.0), row.center().y));
        let mut now = boost(&browser);
        let changed = *shade(&mut now);
        assert!(
            changed.tint.is_some() && changed.light > 140,
            "{tab}: {changed:?}"
        );
        *shade(&mut colored) = changed;
        assert_eq!(now, colored, "{tab} changes nothing else");
    }
    let row = browser.bounds(cx, "boost-shade-saturation-row").unwrap();
    browser.click_at(cx, point(row.left() + px(77.0), row.center().y));
    assert!(boost(&browser).photos.saturation < 10);
    let paint = browser.host.site_paint(SITE).unwrap().1;
    assert_eq!(paint.tint, None);
    assert!(paint.background.is_some() && paint.photos.is_some());
    for reset in [
        "boost-tint-reset",
        "boost-shade-light-reset",
        "boost-shade-saturation-reset",
    ] {
        press(&browser, cx, reset);
    }
    assert!(boost(&browser).photos.is_plain());
    assert_eq!(boost(&browser).accents, colored.accents);
}

#[gpui::test]
fn opacity_is_offered_for_the_whole_page_and_goes_back_to_solid(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    for (tab, shown) in [
        ("boost-part-background", true),
        ("boost-part-text", false),
        ("boost-part-links", false),
        ("boost-part-photos", false),
        ("boost-part-all", true),
    ] {
        browser.click(cx, tab);
        browser.redraw(cx);
        let row = browser.bounds(cx, "boost-opacity-row");
        assert_eq!(row.is_some(), shown, "{tab}");
    }
    let row = browser.bounds(cx, "boost-opacity-row").unwrap();
    browser.click_at(cx, point(row.left() + px(77.0), row.center().y));
    let opacity = boost(&browser).opacity;
    assert!((0..10).contains(&opacity), "{opacity}");
    let paint = browser.host.site_paint(SITE).unwrap().1;
    assert_eq!(paint.opacity, Some(opacity));
    press(&browser, cx, "boost-opacity-reset");
    assert_eq!(boost(&browser), Boost::default());
}

#[gpui::test]
fn the_middle_of_the_wheel_catches_a_near_miss(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    let wheel = browser.bounds(cx, "boost-wheel").unwrap();
    let middle = wheel.center();
    browser.click_at(cx, point(middle.x + px(40.0), middle.y));
    assert!(boost(&browser).tint.is_some());
    browser.click_at(cx, point(middle.x + px(4.0), middle.y - px(3.0)));
    assert_eq!(boost(&browser).tint, None);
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
fn without_a_native_menu_the_panel_shows_its_own(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let full = Boost {
        dark: true,
        css: "h1{color:red}".into(),
        js: "document.title = 'x'".into(),
        js_enabled: true,
        ..Boost::default()
    };
    seed(&browser, cx, full);
    open(&browser, cx);
    press(&browser, cx, "boost-code-reset");
    let menu = browser.bounds(cx, "boost-menu").expect("the Code menu");
    let row = browser.bounds(cx, "boost-code").expect("the Code row");
    assert!(menu.right() <= row.right() + px(1.0), "{menu:?} {row:?}");
    press(&browser, cx, "boost-menu-0");
    assert!(browser.bounds(cx, "boost-menu").is_none());
    assert_eq!(boost(&browser).css, "");
    assert!(!boost(&browser).js.is_empty());
    press(&browser, cx, "boost-code-reset");
    press(&browser, cx, "boost-menu-0");
    assert!(
        browser.bounds(cx, "boost-menu").is_some(),
        "Clear CSS is off once the CSS is gone"
    );
    press(&browser, cx, "boost-menu-1");
    assert!(boost(&browser).js.is_empty() && !boost(&browser).js_enabled);

    press(&browser, cx, "boost-site");
    assert!(browser.bounds(cx, "boost-menu").is_some());
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-menu").is_none());
    assert!(browser.bounds(cx, "boost-panel").is_some());
    press(&browser, cx, "boost-site");
    browser.keys(cx, "down enter");
    browser.redraw(cx);
    assert!(!boost(&browser).enabled);
    press(&browser, cx, "boost-site");
    let menu = browser.bounds(cx, "boost-menu").unwrap();
    browser.click_at(cx, point(menu.left() - px(20.0), menu.bottom() + px(60.0)));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-menu").is_none());
    press(&browser, cx, "boost-site");
    press(&browser, cx, "boost-menu-1");
    assert!(browser.host.boosts().get(SITE).is_none());
    assert!(browser.bounds(cx, "boost-panel").is_none());
}

#[gpui::test]
fn the_panel_follows_the_active_tab_and_closes_off_the_web(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    open(&browser, cx);
    press(&browser, cx, "boost-dark");
    browser.new_tab(cx, "https://www.github.com/ardia");
    browser.redraw(cx);
    assert_eq!(site(&browser, cx).as_deref(), Some("github.com"));
    press(&browser, cx, "boost-size");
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

fn zapping(browser: &Browser, cx: &mut TestAppContext) -> bool {
    browser
        .handle
        .read_with(cx, |view, cx| {
            view.boost_panel
                .as_ref()
                .is_some_and(|panel| panel.read(cx).zapping())
        })
        .expect("the window is open")
}

fn stopped(ask: &mut ZapAsk) -> bool {
    ask.stopped.try_recv().is_err()
}

fn start_zapping(browser: &Browser, cx: &mut TestAppContext) -> ZapAsk {
    press(browser, cx, "boost-zap");
    assert!(zapping(browser, cx));
    let mut asks = browser.host.take_zaps();
    assert_eq!(asks.len(), 1);
    asks.remove(0)
}

fn pick(browser: &Browser, cx: &mut TestAppContext, ask: &ZapAsk, selector: &str) {
    ask.picks.unbounded_send(selector.into()).expect("zap mode");
    cx.run_until_parked();
    browser.redraw(cx);
}

fn seed(browser: &Browser, cx: &mut TestAppContext, boost: Boost) {
    crate::boosts::store(browser.host.as_ref(), SITE, Some(boost));
    browser.redraw(cx);
}

fn zapped(count: usize) -> Boost {
    Boost {
        zaps: (0..count)
            .map(|index| format!("div.card-{index}"))
            .collect(),
        ..Boost::default()
    }
}

fn wait(cx: &mut TestAppContext) {
    cx.executor()
        .advance_clock(SAVE_AFTER + std::time::Duration::from_millis(10));
    cx.run_until_parked();
}

fn open_code(browser: &Browser, cx: &mut TestAppContext) {
    press(browser, cx, "boost-code");
}

fn press(browser: &Browser, cx: &mut TestAppContext, selector: &'static str) {
    reveal(browser, cx, selector);
    browser.click(cx, selector);
    browser.redraw(cx);
}

fn reveal(browser: &Browser, cx: &mut TestAppContext, selector: &'static str) {
    browser.redraw(cx);
    let body = browser.bounds(cx, "boost-body").expect("the panel body");
    let item = browser.bounds(cx, selector).expect(selector);
    let over = item.center().y - body.center().y;
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_event(gpui::ScrollEvent {
        position: point(body.left() + px(3.0), body.center().y),
        delta: gpui::ScrollDelta::Pixels(point(px(0.0), -over)),
        ..Default::default()
    });
    browser.redraw(cx);
}

#[gpui::test]
fn zap_mode_stays_on_for_more_picks_and_saves_each_one(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    assert!(browser.bounds(cx, "boost-zaps").is_none());
    let mut ask = start_zapping(&browser, cx);
    assert_eq!(
        (ask.tab.clone(), ask.site.as_str()),
        (browser.active(), SITE)
    );
    pick(&browser, cx, &ask, "#ad");
    pick(&browser, cx, &ask, "#ad");
    pick(&browser, cx, &ask, "div.promo");
    assert_eq!(boost(&browser).zaps, ["#ad", "div.promo"]);
    assert_eq!(css(&browser), "#ad,div.promo{display:none !important}");
    assert!(zapping(&browser, cx) && !stopped(&mut ask));
    press(&browser, cx, "boost-restore-0");
    assert_eq!(boost(&browser).zaps, ["div.promo"]);
    assert_eq!(css(&browser), "div.promo{display:none !important}");
    press(&browser, cx, "boost-restore-0");
    assert!(browser.host.site_style(SITE).is_none());
    assert!(browser.bounds(cx, "boost-zaps").is_none());
}

#[gpui::test]
fn a_selector_that_would_break_the_rule_is_never_kept(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    let ask = start_zapping(&browser, cx);
    let long = "a".repeat(2000);
    for hostile in ["a{}body", "a[href", "a;b", "", long.as_str()] {
        pick(&browser, cx, &ask, hostile);
    }
    assert!(boost(&browser).zaps.is_empty());
    assert!(browser.host.site_style(SITE).is_none());
}

#[gpui::test]
fn zap_mode_ends_at_the_limit(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    seed(&browser, cx, zapped(ardia_state::boosts::MAX_ZAPS - 1));
    open(&browser, cx);
    press(&browser, cx, "boost-zap");
    let ask = browser.host.take_zaps().remove(0);
    pick(&browser, cx, &ask, "#last");
    assert_eq!(boost(&browser).zaps.len(), ardia_state::boosts::MAX_ZAPS);
    assert!(!zapping(&browser, cx));
    press(&browser, cx, "boost-zap");
    assert!(browser.host.take_zaps().is_empty());
}

#[gpui::test]
fn every_way_out_of_zap_mode_stops_the_page(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    open(&browser, cx);

    let mut ask = start_zapping(&browser, cx);
    browser.click(cx, "boost-zap");
    assert!(!zapping(&browser, cx) && stopped(&mut ask));
    assert!(ask.picks.unbounded_send("#late".into()).is_err());

    let mut ask = start_zapping(&browser, cx);
    browser.keys(cx, "escape");
    assert!(!zapping(&browser, cx) && stopped(&mut ask));
    assert!(browser.bounds(cx, "boost-panel").is_some());

    let mut ask = start_zapping(&browser, cx);
    drop(std::mem::replace(
        &mut ask.picks,
        futures::channel::mpsc::unbounded().0,
    ));
    cx.run_until_parked();
    assert!(!zapping(&browser, cx), "the page left on its own");

    let mut ask = start_zapping(&browser, cx);
    browser.act(
        cx,
        ardia_state::Action::UpdatePage {
            tab: first,
            update: ardia_state::PageUpdate {
                url: Some("https://example.com/next".into()),
                ..Default::default()
            },
        },
    );
    browser.redraw(cx);
    assert!(!zapping(&browser, cx) && stopped(&mut ask), "navigating");

    let mut ask = start_zapping(&browser, cx);
    browser.new_tab(cx, "https://example.com/other");
    browser.redraw(cx);
    assert!(!zapping(&browser, cx) && stopped(&mut ask), "another tab");
    assert_eq!(site(&browser, cx).as_deref(), Some(SITE));

    let mut ask = start_zapping(&browser, cx);
    browser.click(cx, "boost-off");
    assert!(!zapping(&browser, cx) && stopped(&mut ask), "turned off");
    browser.click(cx, "boost-zap");
    assert!(browser.host.take_zaps().is_empty());
    browser.click(cx, "boost-off");

    let mut ask = start_zapping(&browser, cx);
    browser.click(cx, "boost-close");
    browser.redraw(cx);
    assert!(stopped(&mut ask), "the panel closed");
    assert!(boost(&browser).zaps.is_empty());
}

#[gpui::test]
fn a_long_zap_list_scrolls_inside_a_panel_that_stays_in_the_window(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    seed(&browser, cx, zapped(40));
    open(&browser, cx);
    browser.click(cx, "boost-adjust");
    open_code(&browser, cx);
    press(&browser, cx, "boost-script");
    let list = browser.bounds(cx, "boost-zaps").unwrap();
    assert!(f32::from(list.size.height) <= 136.0, "{list:?}");
    for height in [900.0, 420.0, 260.0] {
        let visual = VisualTestContext::from_window(browser.handle.into(), cx);
        visual.simulate_resize(gpui::size(px(1000.0), px(height)));
        browser.redraw(cx);
        let page = browser.view(cx, |view| view.chrome_layout().unwrap().page());
        let panel = browser.bounds(cx, "boost-panel").unwrap();
        assert!(
            f32::from(panel.bottom()) <= page.bottom() - 11.4,
            "{height}: {panel:?} in {page:?}"
        );
        reveal(&browser, cx, "boost-js");
        let body = browser.bounds(cx, "boost-body").unwrap();
        let last = browser.bounds(cx, "boost-js").unwrap();
        assert!(
            last.bottom() <= body.bottom() || last.center().y - body.center().y < px(2.0),
            "{height}: the last editor can be scrolled to: {last:?} in {body:?}"
        );
    }
}

#[gpui::test]
fn scrolling_the_zap_list_leaves_the_panel_where_it_is(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    seed(&browser, cx, zapped(40));
    open(&browser, cx);
    reveal(&browser, cx, "boost-zaps");
    let before = browser.bounds(cx, "boost-zaps").unwrap();
    let row = browser.bounds(cx, "boost-restore-0").unwrap();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_event(gpui::ScrollEvent {
        position: before.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-56.0))),
        ..Default::default()
    });
    browser.redraw(cx);
    assert_eq!(browser.bounds(cx, "boost-zaps").unwrap(), before);
    let moved = browser.bounds(cx, "boost-restore-0").unwrap();
    assert!((row.top() - moved.top() - px(56.0)).abs() < px(1.0));
}

#[gpui::test]
fn typing_css_reaches_the_page_after_a_pause(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    open_code(&browser, cx);
    press(&browser, cx, "boost-css");
    browser.typed(cx, "h1{color:red}");
    assert!(browser.host.site_style(SITE).is_none(), "still typing");
    wait(cx);
    assert_eq!(css(&browser), "h1{color:red}");
    browser.typed(cx, "\np{margin:0}");
    wait(cx);
    assert_eq!(css(&browser), "h1{color:red}\np{margin:0}");
    browser.typed(cx, "/* end */");
    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-panel").is_none());
    assert!(
        css(&browser).ends_with("/* end */"),
        "closing keeps the last words"
    );
}

#[gpui::test]
fn reset_empties_the_editors_and_drops_unsaved_typing(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    open_code(&browser, cx);
    press(&browser, cx, "boost-css");
    browser.typed(cx, "h1{color:red}");
    wait(cx);
    browser.typed(cx, "p{}");
    browser.click(cx, "boost-reset");
    wait(cx);
    assert!(browser.host.boosts().get(SITE).is_none());
    press(&browser, cx, "boost-css");
    browser.typed(cx, "a{}");
    wait(cx);
    assert_eq!(css(&browser), "a{}");
}

#[gpui::test]
fn javascript_runs_only_once_turned_on_and_never_while_off(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    open_code(&browser, cx);
    assert!(browser.bounds(cx, "boost-js").is_none());
    press(&browser, cx, "boost-script");
    press(&browser, cx, "boost-js");
    browser.typed(cx, "document.title = 'x'");
    wait(cx);
    assert_eq!(boost(&browser).js, "document.title = 'x'");
    assert!(!boost(&browser).js_enabled);
    assert!(browser.host.site_script(SITE).is_none(), "off by default");
    press(&browser, cx, "boost-js-switch");
    let (matches, code) = browser.host.site_script(SITE).expect("the script");
    assert_eq!(code, "document.title = 'x'");
    assert_eq!(matches, ardia_state::boosts::matches_for(SITE));
    assert!(browser.host.site_script("github.com").is_none());
    press(&browser, cx, "boost-off");
    assert!(browser.host.site_script(SITE).is_none(), "Off stops it");
    press(&browser, cx, "boost-off");
    assert!(browser.host.site_script(SITE).is_some());
    press(&browser, cx, "boost-js-switch");
    assert!(browser.host.site_script(SITE).is_none());
}

fn tap_enter(browser: &Browser, cx: &mut TestAppContext) {
    let keystroke = gpui::Keystroke::parse("enter").expect("a key");
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    visual.simulate_event(gpui::KeyUpEvent { keystroke });
    visual.run_until_parked();
}

#[gpui::test]
fn the_keyboard_reaches_the_new_controls(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    open_code(&browser, cx);
    press(&browser, cx, "boost-script");
    press(&browser, cx, "boost-js");
    browser.keys(cx, "shift-tab");
    browser.redraw(cx);
    browser.keys(cx, "space");
    assert!(
        boost(&browser).js_enabled,
        "the switch is before its editor"
    );
    browser.keys(cx, "shift-tab");
    browser.redraw(cx);
    tap_enter(&browser, cx);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-js").is_none());
    for _ in 0..3 {
        browser.keys(cx, "shift-tab");
        browser.redraw(cx);
    }
    tap_enter(&browser, cx);
    assert!(zapping(&browser, cx));
    let body = browser.bounds(cx, "boost-body").unwrap();
    let zap = browser.bounds(cx, "boost-zap").unwrap();
    assert!(zap.top() >= body.top() && zap.bottom() <= body.bottom());
}

fn start_styling(browser: &Browser, cx: &mut TestAppContext) -> ZapAsk {
    press(browser, cx, "boost-element");
    assert!(zapping(browser, cx));
    let mut asks = browser.host.take_zaps();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].aim, PickAim::Style);
    asks.remove(0)
}

#[gpui::test]
fn a_picked_element_gets_its_own_color_and_can_be_fully_clear(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    let mut ask = start_styling(&browser, cx);
    pick(&browser, cx, &ask, "#top");
    assert!(
        !zapping(&browser, cx) && stopped(&mut ask),
        "one pick is enough"
    );
    assert!(browser.bounds(cx, "boost-target").is_some());
    assert!(
        browser.bounds(cx, "boost-fonts").is_none(),
        "only what applies to it"
    );
    assert!(boost(&browser).is_plain(), "picking alone changes nothing");

    let row = browser.bounds(cx, "boost-element-opacity-row").unwrap();
    browser.click_at(cx, point(row.left() + px(76.0), row.center().y));
    assert_eq!(boost(&browser).element("#top").unwrap().opacity, Some(0));
    let wheel = browser.bounds(cx, "boost-wheel").unwrap();
    let away = point(wheel.center().x + px(60.0), wheel.center().y);
    browser.click_at(cx, away);
    press(&browser, cx, "boost-layer-text");
    assert!(browser.bounds(cx, "boost-element-opacity-row").is_none());
    let wheel = browser.bounds(cx, "boost-wheel").unwrap();
    browser.click_at(cx, point(wheel.center().x + px(60.0), wheel.center().y));
    let now = boost(&browser);
    let top = now.element("#top").unwrap();
    assert!(top.background.tint.is_some() && top.text.tint.is_some());
    assert!(
        now.tint.is_none() && now.opacity == 100,
        "the page keeps its own"
    );
    let paint = browser.host.site_paint(SITE).unwrap().1;
    assert_eq!(paint.elements, now.elements);

    browser.keys(cx, "escape");
    browser.redraw(cx);
    assert!(browser.bounds(cx, "boost-target").is_none());
    assert!(browser.bounds(cx, "boost-fonts").is_some());
    press(&browser, cx, "boost-element-0");
    assert!(browser.bounds(cx, "boost-target").is_some());
    press(&browser, cx, "boost-element-opacity-reset");
    assert_eq!(boost(&browser).element("#top").unwrap().opacity, None);
    press(&browser, cx, "boost-element-reset");
    assert!(browser.host.boosts().get(SITE).is_none());
    assert!(browser.bounds(cx, "boost-elements").is_none());
}

#[gpui::test]
fn only_one_picker_runs_and_a_styled_element_can_be_removed(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let mut styled = Boost::default();
    for selector in ["#top", ".nav"] {
        styled.style_element(selector, |element| element.opacity = Some(0));
    }
    seed(&browser, cx, styled);
    open(&browser, cx);
    let mut ask = start_styling(&browser, cx);
    press(&browser, cx, "boost-zap");
    assert!(stopped(&mut ask), "zapping takes over");
    assert_eq!(browser.host.take_zaps().remove(0).aim, PickAim::Hide);
    press(&browser, cx, "boost-forget-0");
    let left = boost(&browser);
    assert_eq!(left.elements.len(), 1);
    assert_eq!(left.elements[0].selector, ".nav");
    press(&browser, cx, "boost-reset");
    assert!(browser.host.boosts().get(SITE).is_none());
}
