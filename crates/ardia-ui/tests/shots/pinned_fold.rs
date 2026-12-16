use super::*;

pub(super) fn shoot_the_hovered_divider_under_a_space_row() {
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut shot = Shot::open(|host, window| {
            host.dispatch(Action::UpdateSettings {
                patch: SettingsPatch::new()
                    .set("sidebarWidth", 260.0)
                    .set("addressBar", "sidebar")
                    .set("tabLayout", "sidebar")
                    .set("appearance", mode),
                from_sync: false,
            });
            host.dispatch(Action::CreatePerson { name: "Max".into() });
            let tab = host
                .store()
                .dispatch(Action::NewTab {
                    window: window.clone(),
                    tab: NewTab {
                        url: Some("https://example.com/films".into()),
                        ..NewTab::default()
                    },
                })
                .expect("a new tab")
                .tab
                .expect("its id");
            host.dispatch(Action::PinTabs {
                tabs: vec![tab],
                pin: Some(ardia_state::model::TabPin::Row),
            });
        });
        let divider = bounds_of(&mut shot, "clear-divider");
        shot.pointer(divider.center());
        shot.film_frame(&format!("pinned-fold-hover-{mode}"), 0, 260, 260);
    }
}
