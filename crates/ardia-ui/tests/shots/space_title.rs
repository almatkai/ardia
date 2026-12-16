use super::*;

pub(super) fn shoot_the_space_title_icons() {
    for (name, mark) in [("emoji", "🐥"), ("symbol", "symbol:house"), ("letter", "")] {
        for dark in [false, true] {
            let mode = if dark { "dark" } else { "light" };
            let mut shot = Shot::open(|host, _| {
                host.dispatch(Action::UpdateSettings {
                    patch: SettingsPatch::new()
                        .set("appearance", mode)
                        .set("spacesFollowAppearance", false),
                    from_sync: false,
                });
                host.dispatch(Action::CreateProfile {
                    name: "Work".into(),
                    color: None,
                    icon: None,
                });
                let order = host.store().snapshot().profile_order.to_vec();
                host.dispatch(Action::ShareProfileData {
                    profile: order[1].clone(),
                    with: order[0].clone(),
                });
                let profiles: Vec<_> = host.store().snapshot().profile_order.to_vec();
                for profile in profiles {
                    host.dispatch(Action::UpdateProfile {
                        profile,
                        patch: ardia_state::ProfilePatch {
                            icon: Some((!mark.is_empty()).then(|| mark.to_owned())),
                            ..Default::default()
                        },
                    });
                }
            });
            shot.film_frame(&format!("space-title-{name}-{mode}"), 0, 260, 160);
        }
    }
}

pub(super) fn shoot_the_space_owner() {
    let mut shot = Shot::open(|host, _| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new()
                .set("sidebarWidth", 320.0)
                .set("addressBar", "sidebar")
                .set("tabLayout", "sidebar")
                .set("appearance", "dark"),
            from_sync: false,
        });
        host.dispatch(Action::UpdatePerson {
            person: String::new(),
            name: Some("Almat".into()),
            icon: None,
            color: None,
        });
    });
    shot.film_frame("one-space", 0, 320, 210);
    shot.host
        .dispatch(Action::CreatePerson { name: "AFM".into() });
    let plus = bounds_of(&mut shot, "sidebar-create");
    click(&mut shot, plus.center(), 1);
    key(&mut shot, "down");
    key(&mut shot, "enter");
    let selector = bounds_of(&mut shot, "create-person-selector");
    shot.film_frame("space-owner", 0, 320, 520);
    click(&mut shot, selector.center(), 1);
    shot.settle();
    shot.film_frame("choose-owner", 0, 320, 590);
    click(&mut shot, selector.center(), 1);
    shot.settle();
    let preset = bounds_of(&mut shot, "create-preset:2");
    click(&mut shot, preset.center(), 1);
    shot.settle();
    shot.film_frame("space-preset", 0, 320, 760);
}

pub(super) fn shoot_the_space_person() {
    for (name, width, person, icon) in [
        ("plain", 300.0, "AFM", None),
        ("emoji", 300.0, "Roky", Some("🏠")),
        ("long", 240.0, "Alexandra Konstantinopolskaya", None),
    ] {
        for dark in [false, true] {
            let mode = if dark { "dark" } else { "light" };
            let mut shot = Shot::open(|host, _| {
                host.dispatch(Action::UpdateSettings {
                    patch: SettingsPatch::new()
                        .set("sidebarWidth", width)
                        .set("addressBar", "sidebar")
                        .set("tabLayout", "sidebar")
                        .set("appearance", mode),
                    from_sync: false,
                });
                host.dispatch(Action::UpdatePerson {
                    person: String::new(),
                    name: Some(person.into()),
                    icon: Some(icon.map(str::to_owned)),
                    color: None,
                });
                host.dispatch(Action::CreatePerson { name: "Max".into() });
            });
            shot.film_frame(&format!("space-person-{name}-{mode}"), 0, width as u32, 160);
            if name == "plain" {
                let label = bounds_of(&mut shot, "sidebar-space-person");
                click(&mut shot, label.center(), 1);
                shot.settle();
                shot.film_frame(&format!("space-person-menu-{mode}"), 0, 480, 320);
            }
        }
    }
}

pub(super) fn shoot_the_space_row_above_a_pinned_tab() {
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
            let mut opened = Vec::new();
            for url in [
                "https://example.com/films",
                "https://apps.example/one",
                "https://apps.example/two",
            ] {
                let tab = host
                    .store()
                    .dispatch(Action::NewTab {
                        window: window.clone(),
                        tab: NewTab {
                            url: Some(url.into()),
                            ..NewTab::default()
                        },
                    })
                    .expect("a new tab")
                    .tab
                    .expect("its id");
                opened.push(tab);
            }
            host.dispatch(Action::PinTabs {
                tabs: opened[1..].to_vec(),
                pin: Some(ardia_state::model::TabPin::TILE),
            });
            host.dispatch(Action::PinTabs {
                tabs: vec![opened[0].clone()],
                pin: Some(ardia_state::model::TabPin::Row),
            });
            host.dispatch(Action::ActivateTab {
                tab: opened[0].clone(),
            });
        });
        shot.film_frame(&format!("space-row-pinned-{mode}"), 0, 260, 300);
    }
}
