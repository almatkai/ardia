use std::sync::Arc;

use ardia_state::people::{people, person_of};
use ardia_state::windows::WindowKind;
use ardia_state::{Action, ProfileId};
use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};

use super::support::{bounds, send_settings_command};
use crate::mock::{HostCall, MockUiHost};
use crate::settings::SettingsWindowView;
use crate::{UiHost, bind_global_keybindings, open_settings_window};

fn settings(
    cx: &mut TestAppContext,
    prepare: impl FnOnce(&MockUiHost),
) -> (
    Arc<MockUiHost>,
    WindowHandle<SettingsWindowView>,
    VisualTestContext,
) {
    cx.update(bind_global_keybindings);
    let host = MockUiHost::fresh();
    host.open_window(WindowKind::Main, Some("https://example.com"))
        .unwrap();
    prepare(&host);
    let shared: Arc<dyn UiHost> = host.clone();
    let handle = cx
        .update(|cx| open_settings_window(shared, cx))
        .unwrap()
        .downcast::<SettingsWindowView>()
        .unwrap();
    cx.run_until_parked();
    send_settings_command(cx, handle, "settings:reveal:profiles.people");
    let visual = VisualTestContext::from_window(handle.into(), cx);
    (host, handle, visual)
}

fn fixture(host: &MockUiHost) {
    host.dispatch(Action::UpdatePerson {
        person: String::new(),
        name: Some("Roky".into()),
        icon: Some(Some("🐱".into())),
        color: None,
    });
    host.dispatch(Action::CreatePerson { name: "Max".into() });
    host.dispatch(Action::CreateSpace {
        person: String::new(),
        name: "Work".into(),
    });
}

fn click(visual: &mut VisualTestContext, selector: &str) {
    let center = bounds(visual, selector).center();
    visual.simulate_click(center, Modifiers::none());
    visual.run_until_parked();
}

fn enter_name(
    handle: WindowHandle<SettingsWindowView>,
    visual: &mut VisualTestContext,
    name: &str,
) {
    handle
        .update(visual, |view, _, cx| {
            let input = view.people.read(cx).active_input().unwrap().clone();
            input.update(cx, |input, cx| input.set_text(name, false, cx));
        })
        .unwrap();
}

#[gpui::test]
fn settings_lists_people_and_their_indented_spaces_in_group_order(cx: &mut TestAppContext) {
    let (host, _, mut visual) = settings(cx, fixture);
    let state = host.store().snapshot();
    let people = people(&state);
    assert_eq!(
        people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Roky", "Max"]
    );
    let mut previous = None;
    for person in &people {
        let row = bounds(&mut visual, &format!("settings-person:{}", person.key));
        if let Some(bottom) = previous {
            assert!(row.top() >= bottom);
        }
        let mut bottom = row.bottom();
        for space in &person.spaces {
            let nested = bounds(&mut visual, &format!("settings-space:{space}"));
            assert!(nested.top() >= bottom);
            assert!(nested.left() > row.left());
            bottom = nested.bottom();
        }
        let new = bounds(&mut visual, &format!("person-new-space:{}", person.key));
        assert!(new.top() >= bottom);
        previous = Some(new.bottom());
    }
    assert!(bounds(&mut visual, "people-new-profile").top() >= previous.unwrap());
}

#[gpui::test]
fn a_lone_space_cannot_be_deleted_and_explains_how_to_delete_its_profile(cx: &mut TestAppContext) {
    let (host, _, mut visual) = settings(cx, |_| {});
    click(&mut visual, "space-delete:default");
    assert_eq!(host.store().snapshot().profile_order.len(), 1);
    assert!(
        !host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::Confirm { .. }))
    );
    let center = bounds(&mut visual, "space-delete:default").center();
    visual.simulate_mouse_move(center, None, Modifiers::none());
    visual
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    visual.run_until_parked();
    visual.update(|window, _| window.activate_a11y_for_tests());
    visual.run_until_parked();
    let tree = visual
        .update(|window, _| window.a11y_tree_for_tests())
        .unwrap();
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Delete Space") && node.is_disabled())
    );
}

#[gpui::test]
fn new_space_uses_the_chosen_person_not_the_current_person(cx: &mut TestAppContext) {
    let (host, handle, mut visual) = settings(cx, fixture);
    let max = people(&host.store().snapshot()).remove(1);
    click(&mut visual, &format!("person-new-space:{}", max.key));
    enter_name(handle, &mut visual, "Research");
    click(&mut visual, "create-confirm");
    let state = host.store().snapshot();
    let max_after = person_of(&state, &max.spaces[0]).unwrap();
    assert_eq!(max_after.spaces.len(), 2);
    assert_eq!(state.profiles[&max_after.spaces[1]].name, "Research");
    assert_eq!(
        state.profiles[&max_after.spaces[1]].engine_profile(),
        max.key
    );
    assert_eq!(people(&state).len(), 2);
}

#[gpui::test]
fn deleting_a_person_asks_with_space_and_tab_counts_and_requires_confirmation(
    cx: &mut TestAppContext,
) {
    let (host, handle, mut visual) = settings(cx, fixture);
    click(&mut visual, "person-delete:");
    assert_eq!(people(&host.store().snapshot()).len(), 2);
    let calls = host.take_calls();
    let question = calls
        .iter()
        .find_map(|call| match call {
            HostCall::Confirm { question, .. } => Some(question),
            _ => None,
        })
        .unwrap();
    assert_eq!(question.title, "Delete “Roky”?");
    assert!(
        question.message.contains("2 spaces"),
        "{}",
        question.message
    );
    assert!(
        question.message.contains("1 open tab"),
        "{}",
        question.message
    );
    assert!(question.destructive);
    host.set_confirm_answer(true);
    click(&mut visual, "person-delete:");
    let state = host.store().snapshot();
    assert_eq!(
        people(&state)
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["Max"]
    );
    assert!(!state.settings.people.contains_key(""));
    send_settings_command(cx, handle, "settings:reveal:profiles.people");
}

#[gpui::test]
fn the_last_person_cannot_be_deleted_even_with_multiple_spaces(cx: &mut TestAppContext) {
    let (host, _, mut visual) = settings(cx, |host| {
        host.dispatch(Action::CreateSpace {
            person: String::new(),
            name: "Work".into(),
        });
        host.set_confirm_answer(true);
    });
    click(&mut visual, "person-delete:");
    assert_eq!(host.store().snapshot().profile_order.len(), 2);
    assert!(
        !host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::Confirm { .. }))
    );
    visual.update(|window, _| window.activate_a11y_for_tests());
    visual.run_until_parked();
    let tree = visual
        .update(|window, _| window.a11y_tree_for_tests())
        .unwrap();
    assert!(
        tree.nodes
            .iter()
            .any(|(_, node)| node.label() == Some("Delete Profile…") && node.is_disabled())
    );
}

#[gpui::test]
fn profile_and_space_renames_update_different_records(cx: &mut TestAppContext) {
    let (host, handle, mut visual) = settings(cx, fixture);
    click(&mut visual, "person-rename:");
    enter_name(handle, &mut visual, "Alex");
    click(&mut visual, "rename-confirm");
    assert_eq!(people(&host.store().snapshot())[0].name, "Alex");
    assert_eq!(
        host.store().snapshot().profiles[&ProfileId::default_profile()].name,
        "Personal"
    );
    click(&mut visual, "space-rename:default");
    enter_name(handle, &mut visual, "Home");
    click(&mut visual, "rename-confirm");
    assert_eq!(
        host.store().snapshot().profiles[&ProfileId::default_profile()].name,
        "Home"
    );
    assert_eq!(people(&host.store().snapshot())[0].name, "Alex");
}

#[gpui::test]
fn settings_new_profile_has_no_share_choice_and_creates_a_person(cx: &mut TestAppContext) {
    let (host, handle, mut visual) = settings(cx, |_| {});
    click(&mut visual, "people-new-profile");
    assert!(visual.debug_bounds("create-share").is_none());
    enter_name(handle, &mut visual, "Alex");
    click(&mut visual, "create-confirm");
    let state = host.store().snapshot();
    let people = people(&state);
    assert_eq!(people.len(), 2);
    assert_eq!(people[1].name, "Alex");
    assert_eq!(state.profiles[&people[1].spaces[0]].name, "Space");
}

#[gpui::test]
fn deleting_one_space_keeps_the_person_and_other_spaces(cx: &mut TestAppContext) {
    let (host, _, mut visual) = settings(cx, fixture);
    let work = people(&host.store().snapshot())[0].spaces[1].clone();
    click(&mut visual, &format!("space-delete:{work}"));
    assert!(host.store().snapshot().profiles.contains_key(&work));
    host.set_confirm_answer(true);
    click(&mut visual, &format!("space-delete:{work}"));
    let state = host.store().snapshot();
    assert!(!state.profiles.contains_key(&work));
    assert_eq!(people(&state)[0].name, "Roky");
    assert_eq!(people(&state)[0].spaces, [ProfileId::default_profile()]);
    assert_eq!(people(&state).len(), 2);
}

#[gpui::test]
fn space_controls_target_their_row_even_when_another_space_is_selected(cx: &mut TestAppContext) {
    let (host, handle, mut visual) = settings(cx, fixture);
    let state = host.store().snapshot();
    let max = people(&state).remove(1).spaces[0].clone();
    click(&mut visual, &format!("space-icon:{max}"));
    let picking = handle
        .read_with(&visual, |view, cx| {
            view.people.read(cx).picking_for().cloned()
        })
        .unwrap();
    assert_eq!(picking, Some(max.clone()));
    cx.simulate_input(handle.into(), "rocket");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        host.store().snapshot().profiles[&max].icon.as_deref(),
        Some("🚀")
    );
}

#[gpui::test]
fn direct_delete_commands_also_refuse_the_last_person_and_last_space(cx: &mut TestAppContext) {
    let (host, handle, _) = settings(cx, |host| host.set_confirm_answer(true));
    send_settings_command(cx, handle, "settings:deletePerson:");
    send_settings_command(cx, handle, "settings:deleteSpace:default");
    send_settings_command(cx, handle, "settings:deleteProfile");
    assert_eq!(
        host.store().snapshot().profile_order,
        vec![ProfileId::default_profile()].into()
    );
    assert!(
        !host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::Confirm { .. }))
    );
}

#[test]
fn profiles_and_spaces_keywords_find_the_management_list() {
    for query in [
        "new space",
        "delete space",
        "rename profile",
        "profile spaces",
        "favorites logins",
    ] {
        let rows = crate::settings::rows::search(query, &Default::default());
        assert!(
            rows.iter().any(|row| row.id == "profiles.people"),
            "{query}"
        );
    }
}
