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
    }
}
