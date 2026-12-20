use super::*;

pub(super) fn shoot_the_theme_styler_in_light_and_dark() {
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
        let profile = shot
            .host
            .store()
            .snapshot()
            .window(window.as_str())
            .expect("the window")
            .profile_id
            .clone();
        shot.cx
            .update(|cx| ardia_ui::theme_styler::open(&window, &profile, cx));
        shot.settle();
        shot.save(&format!("theme-styler-{mode}"), 0, 2000);
        for (index, tab) in ["photo", "pattern", "effects", "page"]
            .into_iter()
            .enumerate()
        {
            let tabs = bounds_of(&mut shot, "styler-tabs");
            let at = gpui::point(
                tabs.left() + tabs.size.width * ((index as f32 + 1.5) / 5.0),
                tabs.center().y,
            );
            click(&mut shot, at, 1);
            shot.settle();
            if tab == "pattern" {
                let tile = bounds_of(&mut shot, "styler-pattern-4");
                click(&mut shot, tile.center(), 1);
                shot.settle();
            }
            if tab == "effects" {
                let texture = bounds_of(&mut shot, "styler-texture-row");
                click(
                    &mut shot,
                    gpui::point(
                        texture.left() + texture.size.width * 0.375,
                        texture.bottom() - gpui::px(12.0),
                    ),
                    1,
                );
                shot.settle();
            }
            if tab == "page" {
                shot.save(&format!("theme-styler-page-off-{mode}"), 0, 2000);
                let switch = bounds_of(&mut shot, "styler-page-colors");
                click(&mut shot, switch.center(), 1);
                shot.settle();
            }
            shot.save(&format!("theme-styler-{tab}-{mode}"), 0, 2000);
        }
    }
}
