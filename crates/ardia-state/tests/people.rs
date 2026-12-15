mod common;

use ardia_state::actions::{Action, ProfilePatch};
use ardia_state::people::{people, person_of, space_order};
use ardia_state::profiles::ColorChoice;
use common::{World, check_invariants, reloaded};

#[test]
fn space_order_lists_every_person_and_preserves_the_saved_order() {
    let mut w = World::new();
    let a = w.default_profile();
    let person = person_of(&w.state, &a).unwrap().key;
    let c = w
        .act(Action::CreatePerson { name: "Max".into() })
        .profile
        .unwrap();
    let b = w
        .act(Action::CreateSpace {
            person,
            name: "B".into(),
        })
        .profile
        .unwrap();
    w.act(Action::ReorderProfiles {
        order: vec![b.clone(), c.clone(), a.clone()],
    });
    let all = vec![b.clone(), c.clone(), a.clone()];
    assert_eq!(space_order(&w.state, &a), all);
    assert_eq!(space_order(&w.state, &b), all);
    assert_eq!(space_order(&w.state, &c), all);
    let unknown = ardia_state::ProfileId::new("missing");
    assert_eq!(space_order(&w.state, &unknown), vec![unknown]);
    check_invariants(&w.state);
}

#[test]
fn external_links_keep_the_last_used_space_and_explicit_air_traffic_targets() {
    let mut w = World::new();
    let win = w.open();
    let a = w.default_profile();
    let person = person_of(&w.state, &a).unwrap().key;
    let b = w
        .act(Action::CreateSpace {
            person,
            name: "B".into(),
        })
        .profile
        .unwrap();
    w.act(Action::SwitchProfile {
        window: win,
        profile: b.clone(),
    });
    let source = ardia_state::air_traffic::LinkSource::default();
    assert_eq!(
        w.state
            .route_link("https://outside.test/", &source)
            .profile_id,
        b
    );
    w.act(Action::SetAirTraffic {
        config: ardia_state::air_traffic::AirTrafficConfig::from_value(&serde_json::json!({
            "version": 2,
            "rules": [{"id": "explicit-space", "enabled": true, "from": null,
                "when": {"kind": "site", "host": "outside.test"},
                "profileId": a.as_str(), "open": "tab"}]
        })),
    });
    assert_eq!(
        w.state
            .route_link("https://outside.test/", &source)
            .profile_id,
        a
    );
    check_invariants(&w.state);
}

#[test]
fn independent_spaces_are_people_in_first_space_order() {
    let mut w = World::new();
    let home = w.default_profile();
    let work = w
        .act(Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        })
        .profile
        .unwrap();
    let list = people(&w.state);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "Personal");
    assert_eq!(list[0].key, "");
    assert_eq!(list[0].spaces, vec![home]);
    assert_eq!(list[1].spaces, vec![work]);
    assert_eq!(list[1].name, "Work");
    check_invariants(&w.state);
}

#[test]
fn a_new_space_joins_its_person_after_their_last_space() {
    let mut w = World::new();
    let home = w.default_profile();
    let key = person_of(&w.state, &home).unwrap().key;
    let other = w
        .act(Action::CreatePerson { name: "Max".into() })
        .profile
        .unwrap();
    check_invariants(&w.state);
    let space = w
        .act(Action::CreateSpace {
            person: key.clone(),
            name: "Work".into(),
        })
        .profile
        .unwrap();
    assert_eq!(
        w.state.profile_order.as_slice(),
        &[home.clone(), space.clone(), other]
    );
    let person = person_of(&w.state, &space).unwrap();
    assert_eq!(person.key, key);
    assert_eq!(person.spaces, vec![home.clone(), space.clone()]);
    assert_eq!(
        w.state.profiles[&space].engine_profile(),
        w.state.profiles[&home].engine_profile()
    );
    assert!(w.state.profiles[&space].share_top_apps);
    assert!(w.state.profiles[&home].share_top_apps);
    check_invariants(&w.state);
}

#[test]
fn editing_a_legacy_source_space_preserves_person_identity_across_reload() {
    for patch in [
        ProfilePatch {
            name: Some("1".into()),
            ..ProfilePatch::default()
        },
        ProfilePatch {
            icon: Some(Some("symbol:star".into())),
            ..ProfilePatch::default()
        },
        ProfilePatch {
            color: Some(ardia_theme::ProfileColor::Green),
            ..ProfilePatch::default()
        },
    ] {
        let mut w = World::new();
        let space = w.default_profile();
        let before = person_of(&w.state, &space).unwrap();
        assert!(!w.state.settings.people.contains_key(&before.key));
        w.act(Action::UpdateProfile {
            profile: space.clone(),
            patch: patch.clone(),
        });
        let updated = &w.state.profiles[&space];
        if let Some(name) = patch.name {
            assert_eq!(updated.name, name);
        }
        if let Some(icon) = patch.icon {
            assert_eq!(updated.icon, icon);
        }
        if let Some(color) = patch.color {
            assert_eq!(updated.color, ColorChoice::Preset(color));
        }
        assert_eq!(person_of(&w.state, &space).unwrap(), before);
        let back = reloaded(&w.state, w.now);
        assert_eq!(person_of(&back, &space).unwrap(), before);
        check_invariants(&w.state);
        check_invariants(&back);
    }
}

#[test]
fn unrelated_space_updates_do_not_materialize_legacy_person_metadata() {
    let mut w = World::new();
    let first = w.default_profile();
    let before = person_of(&w.state, &first).unwrap();
    w.act(Action::UpdateProfile {
        profile: first.clone(),
        patch: ProfilePatch {
            name: Some(before.name.clone()),
            icon: Some(before.icon.clone()),
            share_top_apps: Some(true),
            ..ProfilePatch::default()
        },
    });
    let second = w
        .act(Action::CreateSpace {
            person: before.key.clone(),
            name: "Work".into(),
        })
        .profile
        .unwrap();
    w.act(Action::UpdateProfile {
        profile: second,
        patch: ProfilePatch {
            name: Some("Other".into()),
            icon: Some(Some("symbol:star".into())),
            color: Some(ardia_theme::ProfileColor::Green),
            ..ProfilePatch::default()
        },
    });
    assert!(!w.state.settings.people.contains_key(&before.key));
    let back = reloaded(&w.state, w.now);
    assert!(!back.settings.people.contains_key(&before.key));
    assert_eq!(person_of(&back, &first).unwrap().name, before.name);
    check_invariants(&w.state);
    check_invariants(&back);
}

#[test]
fn replacing_a_legacy_first_space_preserves_person_identity_across_reload() {
    for delete in [false, true] {
        let mut w = World::new();
        let first = w.default_profile();
        let mut before = person_of(&w.state, &first).unwrap();
        let second = w
            .act(Action::CreateSpace {
                person: before.key.clone(),
                name: "Work".into(),
            })
            .profile
            .unwrap();
        assert!(!w.state.settings.people.contains_key(&before.key));
        let action = if delete {
            before.spaces = vec![second.clone()];
            Action::DeleteProfile { profile: first }
        } else {
            before.spaces = vec![second.clone(), first];
            Action::ReorderProfiles {
                order: before.spaces.clone(),
            }
        };
        w.act(action);
        assert_eq!(person_of(&w.state, &second).unwrap(), before);
        let back = reloaded(&w.state, w.now);
        assert_eq!(person_of(&back, &second).unwrap(), before);
        check_invariants(&w.state);
        check_invariants(&back);
    }
}

#[test]
fn person_metadata_is_separate_from_spaces_and_survives_reload() {
    let mut w = World::new();
    let space = w
        .act(Action::CreatePerson {
            name: "Roky".into(),
        })
        .profile
        .unwrap();
    let person = person_of(&w.state, &space).unwrap();
    assert_eq!(person.name, "Roky");
    assert_eq!(w.state.profiles[&space].name, "Space");
    assert_eq!(person.key, w.state.profiles[&space].engine_profile());
    check_invariants(&w.state);
    w.act(Action::UpdatePerson {
        person: person.key.clone(),
        name: Some("Roky renamed".into()),
        icon: Some(Some("symbol:person".into())),
        color: Some(ColorChoice::Other("custom".into())),
    });
    let metadata = w.state.settings.people.clone();
    w.act(Action::UpdateProfile {
        profile: space.clone(),
        patch: ProfilePatch {
            name: Some("1".into()),
            icon: Some(Some("symbol:star".into())),
            color: Some(ardia_theme::ProfileColor::Green),
            ..ProfilePatch::default()
        },
    });
    assert_eq!(w.state.settings.people, metadata);
    let back = reloaded(&w.state, w.now);
    let renamed = person_of(&back, &space).unwrap();
    assert_eq!(renamed.name, "Roky renamed");
    assert_eq!(renamed.icon.as_deref(), Some("symbol:person"));
    assert_eq!(renamed.color, ColorChoice::Other("custom".into()));
    assert_eq!(back.profiles[&space].name, "1");
    check_invariants(&w.state);
    check_invariants(&back);
    w.act(Action::UpdatePerson {
        person: person.key,
        name: None,
        icon: Some(None),
        color: None,
    });
    assert!(person_of(&w.state, &space).unwrap().icon.is_none());
    check_invariants(&w.state);
}

#[test]
fn deleting_a_person_removes_only_their_spaces_tabs_and_metadata() {
    let mut w = World::new();
    let win = w.open();
    let home = w.default_profile();
    let space = w
        .act(Action::CreatePerson {
            name: "Roky".into(),
        })
        .profile
        .unwrap();
    let key = person_of(&w.state, &space).unwrap().key;
    let second = w
        .act(Action::CreateSpace {
            person: key.clone(),
            name: "Work".into(),
        })
        .profile
        .unwrap();
    for id in [&space, &second] {
        w.act(Action::SwitchProfile {
            window: win.clone(),
            profile: id.clone(),
        });
        w.open_tab(&win, "https://person.test/");
        check_invariants(&w.state);
    }
    w.act(Action::DeletePerson {
        person: key.clone(),
    });
    assert_eq!(w.state.profile_order.as_slice(), &[home]);
    assert!(!w.state.settings.people.contains_key(&key));
    assert!(
        w.state
            .tabs
            .values()
            .all(|t| t.profile_id != space && t.profile_id != second)
    );
    check_invariants(&w.state);
}

#[test]
fn deleting_a_space_prunes_only_unused_metadata() {
    let mut w = World::new();
    let first = w
        .act(Action::CreatePerson {
            name: "Roky".into(),
        })
        .profile
        .unwrap();
    let key = person_of(&w.state, &first).unwrap().key;
    let second = w
        .act(Action::CreateSpace {
            person: key.clone(),
            name: "Work".into(),
        })
        .profile
        .unwrap();
    w.act(Action::DeleteProfile { profile: first });
    assert!(w.state.settings.people.contains_key(&key));
    assert_eq!(person_of(&w.state, &second).unwrap().name, "Roky");
    check_invariants(&w.state);
    w.act(Action::DeleteProfile { profile: second });
    assert!(!w.state.settings.people.contains_key(&key));
    check_invariants(&w.state);
}

#[test]
fn invalid_person_actions_leave_state_unchanged() {
    let mut w = World::new();
    let before = w.state.to_session_value();
    for action in [
        Action::CreatePerson { name: "  ".into() },
        Action::CreateSpace {
            person: "missing".into(),
            name: "Work".into(),
        },
        Action::UpdatePerson {
            person: "missing".into(),
            name: Some("Work".into()),
            icon: None,
            color: None,
        },
        Action::DeletePerson {
            person: "missing".into(),
        },
        Action::DeletePerson { person: "".into() },
    ] {
        assert!(w.try_act(action).is_err());
        assert_eq!(w.state.to_session_value(), before);
        check_invariants(&w.state);
    }
    w.act(Action::UpdateProfile {
        profile: w.default_profile(),
        patch: ProfilePatch {
            name: Some("Home".into()),
            ..ProfilePatch::default()
        },
    });
    assert_eq!(people(&w.state)[0].name, "Personal");
    assert_eq!(w.state.profiles[&w.default_profile()].name, "Home");
    check_invariants(&w.state);
}
