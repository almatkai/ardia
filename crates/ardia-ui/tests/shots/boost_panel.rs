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
            window: window.clone(),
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
        shot.save(&format!("boost-panel-edited-{mode}"), 0, 2000);
        let off = bounds_of(&mut shot, "boost-off").center();
        click(&mut shot, off, 1);
        shot.settle();
        shot.save(&format!("boost-panel-off-{mode}"), 0, 2000);
    }
}
