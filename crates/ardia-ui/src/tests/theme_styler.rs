use gpui::{AppContext as _, Modifiers, TestAppContext, VisualTestContext, point, px};

use super::support::{Browser, send_and_park};
use crate::msg::Msg;

fn open(browser: &Browser, cx: &mut TestAppContext) {
    send_and_park(
        browser,
        cx,
        Msg::Command(crate::theme_styler::COMMAND.into()),
    );
    browser.redraw(cx);
    assert!(browser.bounds(cx, "theme-styler-panel").is_some());
}

fn stored(browser: &Browser) -> Option<ardia_theme::ProfileTheme> {
    let state = browser.state();
    let profile = &state.window(browser.window.as_str()).unwrap().profile_id;
    state
        .profile(profile.as_str())
        .unwrap()
        .theme
        .as_deref()
        .cloned()
}

#[gpui::test]
fn styler_open_is_read_only_and_cancel_restores_live_edits(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let original = stored(&browser);
    open(&browser, cx);
    assert_eq!(stored(&browser), original);
    browser.click(cx, "styler-preset-0");
    assert_eq!(stored(&browser).unwrap().look.art.unwrap().points.len(), 5);
    browser.click(cx, "styler-cancel");
    assert_eq!(stored(&browser), original);
    assert!(browser.bounds(cx, "theme-styler-panel").is_none());
}

#[gpui::test]
fn styler_points_keyboard_hex_done_and_session_follow_the_real_controls(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    browser.click(cx, "styler-canvas");
    let art = stored(&browser).unwrap().look.art.unwrap();
    assert_eq!(art.points.len(), 5);
    let before = art.points[4];
    browser.keys(cx, "right shift-down");
    let moved = stored(&browser).unwrap().look.art.unwrap().points[4];
    assert!((moved.x - before.x - 0.01).abs() < 1e-6);
    assert!((moved.y - before.y - 0.05).abs() < 1e-6);
    browser.keys(cx, "backspace");
    assert_eq!(stored(&browser).unwrap().look.art.unwrap().points.len(), 4);
    for _ in 0..12 {
        browser.keys(cx, "backspace");
    }
    assert_eq!(stored(&browser).unwrap().look.art.unwrap().points.len(), 1);
    browser.click(cx, "styler-hex");
    browser.keys(cx, "cmd-a");
    browser.typed(cx, "#123456");
    browser.keys(cx, "enter");
    assert_eq!(
        stored(&browser).unwrap().look.art.unwrap().points[0]
            .color
            .to_rgba()
            .to_hex_rgb(),
        "#123456"
    );
    browser.click(cx, "styler-done");
    let kept = stored(&browser).unwrap();
    assert!(browser.bounds(cx, "theme-styler-panel").is_none());
    open(&browser, cx);
    browser.click(cx, "styler-preset-3");
    assert_ne!(stored(&browser), Some(kept.clone()));
    browser.keys(cx, "escape");
    assert!(browser.bounds(cx, "theme-styler-panel").is_none());
    assert_eq!(stored(&browser).as_ref(), Some(&kept));
    #[cfg(target_os = "macos")]
    {
        let reopened = browser.reopened(cx);
        assert_eq!(stored(&reopened), Some(kept));
    }
}

#[gpui::test]
fn styler_canvas_adds_to_the_limit_and_drag_tracks_the_pointer(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let original = stored(&browser);
    open(&browser, cx);
    let bounds = browser.bounds(cx, "styler-canvas").unwrap();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    for i in 0..12 {
        visual.simulate_click(
            point(
                bounds.left() + px(20.0 + i as f32 * 12.0),
                bounds.top() + px(45.0),
            ),
            Modifiers::none(),
        );
        visual.run_until_parked();
    }
    assert_eq!(stored(&browser).unwrap().look.art.unwrap().points.len(), 10);
    let art = stored(&browser).unwrap().look.art.unwrap();
    let selected = art.points.last().unwrap();
    let origin = point(
        bounds.left() + bounds.size.width * selected.x as f32,
        bounds.top() + bounds.size.height * selected.y as f32,
    );
    visual.simulate_event(gpui::MouseDownEvent {
        position: origin,
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
    let destination = point(
        bounds.left() + bounds.size.width * 0.82,
        bounds.top() + bounds.size.height * 0.72,
    );
    visual.simulate_event(gpui::MouseMoveEvent {
        position: destination,
        pressed_button: Some(gpui::MouseButton::Left),
        ..Default::default()
    });
    visual.simulate_event(gpui::MouseUpEvent {
        position: destination,
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
    visual.run_until_parked();
    let dragged = stored(&browser).unwrap().look.art.unwrap().points[9];
    assert!((dragged.x - 0.82).abs() < 0.001 && (dragged.y - 0.72).abs() < 0.001);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(browser.bounds(cx, "theme-styler-panel").is_none());
    assert_eq!(stored(&browser), original);
}

#[gpui::test]
fn the_space_menu_opens_the_styler_for_that_space(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let state = browser.state();
    let window = state.window(browser.window.as_str()).unwrap();
    let menu = crate::sidebar::space_menu::menu(&state, window, &window.profile_id, None);
    let opens = format!(
        "{}:{}",
        crate::theme_styler::COMMAND,
        window.profile_id.as_str()
    );
    let found = menu.iter().any(|entry| match entry {
        crate::popovers::context_menu::MenuEntry::Item(item) => item
            .msgs
            .iter()
            .any(|msg| matches!(msg, Msg::Command(id) if id.as_ref() == opens)),
        _ => false,
    });
    assert!(found);
    send_and_park(&browser, cx, Msg::Command(opens.into()));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "theme-styler-panel").is_some());
}

fn pick_tab(browser: &Browser, cx: &mut TestAppContext, index: usize) {
    let tabs = browser.bounds(cx, "styler-tabs").unwrap();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_click(
        point(
            tabs.left() + tabs.size.width * ((index as f32 + 0.5) / 5.0),
            tabs.center().y,
        ),
        Modifiers::none(),
    );
    visual.run_until_parked();
    browser.redraw(cx);
}

#[gpui::test]
fn pattern_and_grain_tabs_store_their_layers_and_cancel_drops_them(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let original = stored(&browser);
    open(&browser, cx);
    assert!(browser.bounds(cx, "styler-pattern-3").is_none());
    pick_tab(&browser, cx, 2);
    browser.click(cx, "styler-pattern-3");
    let pattern = stored(&browser).unwrap().look.art.unwrap().pattern.unwrap();
    assert_eq!(pattern.kind, ardia_theme::theme_art::PatternKind::Lines);
    assert_eq!(pattern.opacity, 30.0);
    browser.click(cx, "styler-pattern-0");
    assert!(
        stored(&browser)
            .unwrap()
            .look
            .art
            .unwrap()
            .pattern
            .is_none()
    );
    browser.click(cx, "styler-pattern-10");
    pick_tab(&browser, cx, 3);
    let row = browser.bounds(cx, "styler-texture-row").unwrap();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_click(
        point(row.left() + row.size.width * 0.875, row.center().y),
        Modifiers::none(),
    );
    visual.run_until_parked();
    let look = stored(&browser).unwrap().look;
    assert_eq!(look.texture, ardia_theme::ThemeTexture::Tweed);
    assert!(look.grain > 0.0);
    assert_eq!(
        look.art.unwrap().pattern.unwrap().kind,
        ardia_theme::theme_art::PatternKind::Plus
    );
    pick_tab(&browser, cx, 1);
    assert!(browser.bounds(cx, "styler-photo-choose").is_some());
    browser.click(cx, "styler-cancel");
    assert_eq!(stored(&browser), original);
}

#[gpui::test]
fn the_colour_wheel_sets_hue_and_saturation_and_keeps_lightness(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let original = stored(&browser);
    open(&browser, cx);
    browser.click(cx, "styler-hex");
    browser.keys(cx, "cmd-a");
    browser.typed(cx, "#336699");
    browser.keys(cx, "enter");
    let hsl = |browser: &Browser| {
        let c = stored(browser).unwrap().look.art.unwrap().points[0].color;
        ardia_theme::color::rgb_to_hsl(c.r, c.g, c.b)
    };
    let (_, _, lightness) = hsl(&browser);
    let wheel = browser.bounds(cx, "styler-wheel").unwrap();
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    let at = |x: f32, y: f32| {
        point(
            wheel.left() + wheel.size.width * x,
            wheel.top() + wheel.size.height * y,
        )
    };
    visual.simulate_event(gpui::MouseDownEvent {
        position: at(0.95, 0.5),
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
    visual.run_until_parked();
    let (h, s, l) = hsl(&browser);
    assert!(h.min(1.0 - h) < 0.01, "{h}");
    assert!((s - 0.9).abs() < 0.03, "{s}");
    assert!((l - lightness).abs() < 0.01);
    visual.simulate_event(gpui::MouseMoveEvent {
        position: at(0.5, 0.8),
        pressed_button: Some(gpui::MouseButton::Left),
        ..Default::default()
    });
    visual.simulate_event(gpui::MouseUpEvent {
        position: at(0.5, 0.8),
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
    visual.run_until_parked();
    let (h, s, l) = hsl(&browser);
    assert!((h - 0.25).abs() < 0.01, "{h}");
    assert!((s - 0.6).abs() < 0.03, "{s}");
    assert!((l - lightness).abs() < 0.01);
    assert!(browser.bounds(cx, "styler-wheel-point-1").is_some());
    browser.click(cx, "styler-wheel-point-1");
    assert!(browser.bounds(cx, "styler-wheel-point-0").is_some());
    browser.click(cx, "styler-cancel");
    assert_eq!(stored(&browser), original);
}

fn canvas_preview_painted(browser: &Browser, cx: &mut TestAppContext) -> bool {
    let canvas = cx
        .update_window(browser.handle.into(), |_, window, _| {
            window.debug_bounds("styler-canvas")
        })
        .expect("window open")
        .unwrap();
    cx.update_window(browser.handle.into(), |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .polychrome_sprites
            .iter()
            .any(|sprite| {
                (sprite.bounds.size.width.0 / scale - f32::from(canvas.size.width)).abs() < 2.0
                    && (sprite.bounds.size.height.0 / scale - f32::from(canvas.size.height)).abs()
                        < 2.0
            })
    })
    .expect("window open")
}

#[gpui::test]
fn the_canvas_keeps_its_picture_on_every_frame_of_a_wheel_drag(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    open(&browser, cx);
    assert!(canvas_preview_painted(&browser, cx));
    let wheel = browser.bounds(cx, "styler-wheel").unwrap();
    let at = |x: f32, y: f32| {
        point(
            wheel.left() + wheel.size.width * x,
            wheel.top() + wheel.size.height * y,
        )
    };
    let unparked = |cx: &mut TestAppContext, input: gpui::PlatformInput| {
        cx.update_window(browser.handle.into(), |_, window, cx| {
            window.dispatch_event(input, cx);
        })
        .expect("window open");
    };
    unparked(
        cx,
        gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
            position: at(0.9, 0.5),
            button: gpui::MouseButton::Left,
            click_count: 1,
            ..Default::default()
        }),
    );
    assert!(canvas_preview_painted(&browser, cx));
    let waits = |cx: &mut TestAppContext| {
        cx.update_window(browser.handle.into(), |_, window, _| {
            window.pending_asset_loads()
        })
        .expect("window open")
    };
    let before = waits(cx);
    for step in 0..6 {
        unparked(
            cx,
            gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                position: at(0.5 + 0.05 * step as f32, 0.2 + 0.1 * step as f32),
                pressed_button: Some(gpui::MouseButton::Left),
                ..Default::default()
            }),
        );
        assert!(canvas_preview_painted(&browser, cx), "frame {step}");
        assert_eq!(waits(cx), before, "frame {step} waited on a decode");
    }
    unparked(
        cx,
        gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
            position: at(0.8, 0.8),
            button: gpui::MouseButton::Left,
            click_count: 1,
            ..Default::default()
        }),
    );
    browser.click(cx, "styler-cancel");
}

fn slide_to(browser: &Browser, cx: &mut TestAppContext, label: &str, fraction: f32) {
    let row = browser
        .bounds(
            cx,
            Box::leak(format!("styler-{label}-row").into_boxed_str()),
        )
        .unwrap();
    let start = row.left() + px(92.0);
    let end = row.right() - px(48.0);
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_click(
        point(start + (end - start) * fraction, row.center().y),
        Modifiers::none(),
    );
    visual.run_until_parked();
    browser.redraw(cx);
}

#[gpui::test]
fn the_effects_tab_tunes_the_whole_background(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let original = stored(&browser);
    open(&browser, cx);
    assert!(browser.bounds(cx, "styler-Hardness-row").is_some());
    assert!(browser.bounds(cx, "styler-Transparency-row").is_none());
    pick_tab(&browser, cx, 3);
    for label in ["Blur", "Transparency", "Brightness", "Saturation", "Amount"] {
        assert!(
            browser
                .bounds(
                    cx,
                    Box::leak(format!("styler-{label}-row").into_boxed_str())
                )
                .is_some(),
            "{label}"
        );
    }
    slide_to(&browser, cx, "Blur", 0.95);
    slide_to(&browser, cx, "Brightness", 0.0);
    slide_to(&browser, cx, "Saturation", 0.95);
    slide_to(&browser, cx, "Transparency", 0.5);
    let art = stored(&browser).unwrap().look.art.unwrap();
    assert!(art.effects.blur > 34.0, "{:?}", art.effects);
    assert!(art.effects.brightness < -48.0, "{:?}", art.effects);
    assert!(art.effects.saturation > 175.0, "{:?}", art.effects);
    assert!(
        (art.transparency - 50.0).abs() < 3.0,
        "{}",
        art.transparency
    );
    browser.click(cx, "styler-cancel");
    assert_eq!(stored(&browser), original);
}

type Raster = std::sync::Arc<gpui::BackdropRaster>;

fn still_backdrop(browser: &Browser, cx: &mut TestAppContext) -> (Option<Raster>, Raster) {
    browser
        .handle
        .update(cx, |view, window, _| {
            let sent = view.backdrop().fallback_backdrop(window).unwrap().gradients;
            let viewport = window.viewport_size();
            let size = [viewport.width, viewport.height]
                .map(|side| f32::from(side) * window.scale_factor());
            let without_photo =
                crate::primitives::theme_bridge::backdrop_gradients(&view.look.treatment, size);
            (sent.sanitized().raster, without_photo.raster.unwrap())
        })
        .unwrap()
}

#[gpui::test]
fn a_still_window_shows_the_photo_and_every_later_edit_without_a_swipe(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.png");
    image::RgbImage::from_fn(64, 48, |x, _| image::Rgb([x as u8 * 4, 20, 200]))
        .save(&source)
        .unwrap();
    let browser = Browser::open_with(cx, |host| host.keep_theme_photos_in(dir.path()));
    open(&browser, cx);
    pick_tab(&browser, cx, 1);
    browser.click(cx, "styler-photo-choose");
    cx.simulate_path_prompt_response(|_| Some(vec![source]));
    cx.run_until_parked();
    let art = stored(&browser).unwrap().look.art.unwrap();
    assert!(art.photo.is_some());

    let (photo, without_photo) = still_backdrop(&browser, cx);
    let photo = photo.expect("the window keeps the photo raster");
    assert!(photo.width * photo.height > 1_048_576);
    assert_eq!(
        [photo.width, photo.height],
        [without_photo.width, without_photo.height]
    );
    assert_ne!(photo.rgba, without_photo.rgba);

    slide_to(&browser, cx, "Opacity", 0.5);
    let (faded, _) = still_backdrop(&browser, cx);
    let faded = faded.unwrap();
    assert_ne!(faded.rgba, photo.rgba);
    assert_ne!(faded.rgba, without_photo.rgba);

    pick_tab(&browser, cx, 2);
    browser.click(cx, "styler-pattern-3");
    let (patterned, _) = still_backdrop(&browser, cx);
    assert_ne!(patterned.unwrap().rgba, faded.rgba);
}

#[gpui::test]
fn the_page_tab_turns_page_colours_on_for_this_space_and_cancel_takes_it_back(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let original = stored(&browser);
    open(&browser, cx);
    pick_tab(&browser, cx, 4);
    assert!(browser.bounds(cx, "styler-page-focus").is_none());
    browser.click(cx, "styler-page-colors");
    let on = stored(&browser).expect("the space keeps a theme");
    assert_eq!(
        on.page_colors,
        Some(ardia_theme::page_palette::PageColors::default())
    );
    assert_eq!(
        on.look.art,
        original.as_ref().and_then(|theme| theme.look.art.clone())
    );
    assert!(
        browser
            .state()
            .page_colors(browser.window.as_str())
            .is_some()
    );
    browser.redraw(cx);
    for gone in [
        "styler-page-Strength-row",
        "styler-page-Vividness-row",
        "styler-page-Brightness-row",
    ] {
        assert!(browser.bounds(cx, gone).is_none(), "{gone}");
    }
    let focus = browser
        .bounds(cx, "styler-page-focus")
        .expect("the focus choice");
    let mut visual = VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_click(
        point(
            focus.left() + focus.size.width * (1.5 / 4.0),
            focus.center().y,
        ),
        Modifiers::none(),
    );
    visual.run_until_parked();
    browser.redraw(cx);
    assert_eq!(
        stored(&browser).unwrap().page_colors.unwrap().focus,
        ardia_theme::page_palette::Focus::Accent
    );
    browser.click(cx, "styler-page-defaults");
    assert_eq!(
        stored(&browser).unwrap().page_colors,
        Some(ardia_theme::page_palette::PageColors::default())
    );
    browser.click(cx, "styler-cancel");
    assert_eq!(stored(&browser), original);
}
