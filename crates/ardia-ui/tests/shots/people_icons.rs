use super::*;

pub(super) fn shoot_the_profile_icon_button_in_settings() {
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut shot = Shot::settings(
            Pane::Profiles,
            SettingsPatch::new().set("appearance", mode),
            |host| {
                host.dispatch(Action::CreatePerson { name: "AFM".into() });
            },
        );
        let first = bounds_of(&mut shot, "setting:profiles.people");
        let lift = (f32::from(first.origin.y) - 60.0).max(0.0);
        let at = gpui::point(first.center().x, gpui::px(300.0));
        for _ in 0..8 {
            mouse(
                &mut shot,
                gpui::PlatformInput::Scroll(gpui::ScrollEvent {
                    position: at,
                    delta: gpui::ScrollDelta::Pixels(gpui::point(
                        gpui::px(0.0),
                        gpui::px(-lift / 8.0),
                    )),
                    ..Default::default()
                }),
            );
        }
        shot.settle();
        let list = bounds_of(&mut shot, "setting:profiles.people");
        let top = f32::from(list.origin.y).max(0.0) as u32;
        let height = f32::from(list.size.height) as u32 + 8;
        shot.save(&format!("people-icons-{mode}"), top, height);
        let person = shot
            .host
            .store()
            .snapshot()
            .settings
            .people
            .keys()
            .next()
            .cloned();
        if let Some(person) = person {
            let button = bounds_of(&mut shot, &format!("person-icon:{person}"));
            click(&mut shot, button.center(), 1);
            shot.settle();
            shot.save(&format!("people-icon-picker-{mode}"), 0, 2000);
            let grid = bounds_of(&mut shot, "icon-grid");
            click(
                &mut shot,
                gpui::point(grid.left() + gpui::px(22.0), grid.top() + gpui::px(40.0)),
                1,
            );
            shot.settle();
            let icon = shot.host.store().snapshot().settings.people[&person]
                .icon
                .clone();
            eprintln!("person icon after pick: {icon:?}");
            shot.save(&format!("people-icon-picked-{mode}"), top, height);
        }
    }
}
