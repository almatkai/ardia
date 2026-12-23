use super::*;

pub(super) fn shoot_the_boost_panel_in_light_and_dark() {
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut shot = Shot::open(|host, _| {
            host.dispatch(Action::UpdateSettings {
                patch: SettingsPatch::new()
                    .set("appearance", mode)
                    .set("spacesFollowAppearance", false),
                from_sync: false,
            });
        });
        let window = shot.window.clone();
        shot.host.dispatch(Action::SetPopover {
            window,
            popover: Some(ardia_state::windows::Popover::Custom(
                "command:editBoost".into(),
            )),
        });
        shot.settle();
        shot.save(&format!("boost-panel-{mode}"), 0, 2000);
        for selector in ["boost-font-8", "boost-dark", "boost-size", "boost-case"] {
            let at = bounds_of(&mut shot, selector).center();
            click(&mut shot, at, 1);
        }
        let wheel = bounds_of(&mut shot, "boost-wheel");
        click(
            &mut shot,
            gpui::point(
                wheel.left() + wheel.size.width * 0.7,
                wheel.top() + wheel.size.height * 0.3,
            ),
            1,
        );
        let adjust = bounds_of(&mut shot, "boost-adjust").center();
        click(&mut shot, adjust, 1);
        shot.settle();
        let contrast = bounds_of(&mut shot, "boost-contrast-row");
        let bright = gpui::point(contrast.right() - gpui::px(85.0), contrast.center().y);
        click(&mut shot, bright, 1);
        shot.settle();
        shot.save(&format!("boost-panel-edited-{mode}"), 0, 2000);
        let off = bounds_of(&mut shot, "boost-off").center();
        click(&mut shot, off, 1);
        shot.settle();
        shot.save(&format!("boost-panel-off-{mode}"), 0, 2000);
    }
}

fn open_panel(mode: &str, edit: impl FnOnce(&mut ardia_state::boosts::Boost)) -> Shot {
    let mut boost = ardia_state::boosts::Boost::default();
    edit(&mut boost);
    let mut shot = Shot::open(|host, _| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("appearance", mode)
                .set("spacesFollowAppearance", false),
            from_sync: false,
        });
    });
    let state = shot.host.store().snapshot();
    let site = state
        .active_tab(shot.window.as_str())
        .and_then(|tab| ardia_state::boosts::site_of(&tab.url))
        .expect("a site");
    ardia_ui::boosts::store(shot.host.as_ref(), &site, Some(boost));
    let window = shot.window.clone();
    shot.host.dispatch(Action::SetPopover {
        window,
        popover: Some(ardia_state::windows::Popover::Custom(
            "command:editBoost".into(),
        )),
    });
    shot.settle();
    shot
}

fn press(shot: &mut Shot, selector: &str) {
    let body = bounds_of(shot, "boost-body");
    let over = bounds_of(shot, selector).center().y - body.center().y;
    scroll(shot, body, over);
    let at = bounds_of(shot, selector).center();
    click(shot, at, 1);
    shot.settle();
}

fn scroll(shot: &mut Shot, body: gpui::Bounds<gpui::Pixels>, by: gpui::Pixels) {
    let event = gpui::ScrollEvent {
        position: gpui::point(body.left() + gpui::px(3.0), body.center().y),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), -by)),
        ..Default::default()
    };
    mouse(shot, gpui::PlatformInput::Scroll(event));
    shot.settle();
}

pub(super) fn shoot_the_boost_panel_parts() {
    for mode in ["light", "dark"] {
        let shade = |hue| ardia_state::boosts::Shade {
            tint: ardia_state::boosts::Tint::new(hue, 0.8),
            ..Default::default()
        };
        let mut shot = open_panel(mode, |boost| {
            boost.background = shade(250.0);
            boost.text = shade(45.0);
            boost.accents.light = 120;
            boost.photos = shade(170.0);
            boost.photos.saturation = 40;
        });
        for part in ["background", "photos"] {
            press(&mut shot, &format!("boost-part-{part}"));
            shot.save(&format!("boost-panel-{part}-{mode}"), 0, 2000);
        }
    }
}

pub(super) fn shoot_the_boost_panel_with_zaps_and_code() {
    for mode in ["light", "dark"] {
        let mut shot = open_panel(mode, |boost| {
            boost.zaps = [
                "#cookie-banner",
                "main > aside.sidebar.sticky",
                "div.newsletter-signup > div.card:nth-of-type(2)",
            ]
            .map(str::to_owned)
            .into();
        });
        shot.save(&format!("boost-panel-zaps-{mode}"), 0, 2000);
        press(&mut shot, "boost-zap");
        shot.save(&format!("boost-panel-zapping-{mode}"), 0, 2000);

        let mut shot = open_panel(mode, |boost| {
            boost.zaps = (1..=12).map(|index| format!("div.promo-{index}")).collect();
            boost.css = "h1 {\n  color: tomato;\n}\n\n.sidebar { opacity: 0.6 }".into();
            boost.js = "document.title = \"Boosted\";".into();
            boost.js_enabled = true;
        });
        press(&mut shot, "boost-code");
        let body = bounds_of(&mut shot, "boost-body");
        scroll(&mut shot, body, gpui::px(4000.0));
        shot.save(&format!("boost-panel-code-{mode}"), 0, 2000);
        press(&mut shot, "boost-script");
        scroll(&mut shot, body, gpui::px(4000.0));
        shot.save(&format!("boost-panel-javascript-{mode}"), 0, 2000);
    }
}
