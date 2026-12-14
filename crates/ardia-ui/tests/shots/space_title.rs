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
