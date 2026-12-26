use ardia_state::people::{Person, people, person_of};
use ardia_state::{Action, ProfileId};
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*,
};

use crate::msg::Msg;
use crate::primitives::controls::{ButtonKind, PushButton, tooltip};
use crate::profiles::layer::{PeopleMsg, ProfilePlace};
use crate::scale::px;
use crate::settings::SettingsWindowView;
use crate::settings::panes::{ROW_PAD_X, ROW_PAD_Y, revealed_block};
use crate::settings::profiles::extra_row;

const DELETE_PERSON: &str = "settings:deletePerson:";
const DELETE_SPACE: &str = "settings:deleteSpace:";
const LAST_SPACE_TIP: &str = "To remove the only space, delete the profile instead.";

fn button(view: &SettingsWindowView, id: String, label: &'static str, msg: Msg) -> AnyElement {
    let selector = id.clone();
    div()
        .debug_selector(move || selector)
        .child(
            PushButton::new(SharedString::from(id), label, &view.look.p)
                .on_click(view.emit.click(msg)),
        )
        .into_any_element()
}

fn person_row(view: &SettingsWindowView, person: &Person, only: bool) -> AnyElement {
    let p = view.look.p;
    let mut badge = view.state.profiles[&person.spaces[0]].as_ref().clone();
    badge.name = person.name.clone();
    badge.icon = person.icon.clone();
    badge.color = person.color.clone();
    let id = format!("person-delete:{}", person.key);
    let debug = id.clone();
    let controls = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(button(
            view,
            format!("person-rename:{}", person.key),
            "Rename",
            Msg::People(PeopleMsg::RenamePerson(person.key.clone())),
        ))
        .child(button(
            view,
            format!("person-icon:{}", person.key),
            "Icon…",
            Msg::People(PeopleMsg::OpenPersonIconPicker(person.key.clone())),
        ))
        .child(
            div().debug_selector(move || debug).child(
                PushButton::new(SharedString::from(id), "Delete Profile…", &p)
                    .kind(ButtonKind::Destructive)
                    .disabled(only)
                    .on_click(view.emit.click(Msg::Command(
                        format!("{DELETE_PERSON}{}", person.key).into(),
                    ))),
            ),
        );
    extra_row(
        &p,
        format!("settings-person:{}", person.key),
        Some(crate::profiles::profile_badge(&*view.host, &badge, 20.)),
        person.name.clone().into(),
        None,
        Some(controls.into_any_element()),
    )
}

fn space_row(view: &SettingsWindowView, id: &ProfileId, only: bool) -> AnyElement {
    let p = view.look.p;
    let space = &view.state.profiles[id];
    let delete = format!("space-delete:{id}");
    let debug = delete.clone();
    let controls = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(button(
            view,
            format!("space-rename:{id}"),
            "Rename",
            Msg::People(PeopleMsg::Rename(id.clone())),
        ))
        .child(button(
            view,
            format!("space-icon:{id}"),
            "Icon…",
            Msg::People(PeopleMsg::OpenIconPicker {
                profile: id.clone(),
                place: ProfilePlace::Settings,
            }),
        ))
        .child(
            div()
                .id(SharedString::from(format!("space-delete-tip:{id}")))
                .debug_selector(move || debug)
                .when(only, |this| {
                    this.tooltip(tooltip(crate::i18n::t(LAST_SPACE_TIP).into(), &p))
                })
                .child(
                    PushButton::new(SharedString::from(delete), "Delete Space", &p)
                        .kind(ButtonKind::Destructive)
                        .disabled(only)
                        .on_click(
                            view.emit
                                .click(Msg::Command(format!("{DELETE_SPACE}{id}").into())),
                        ),
                ),
        );
    div()
        .id(SharedString::from(format!("settings-space:{id}")))
        .debug_selector({
            let id = id.clone();
            move || format!("settings-space:{id}")
        })
        .child(extra_row(
            &p,
            format!("space-name:{id}"),
            Some(crate::profiles::profile_badge(&*view.host, space, 20.)),
            space.name.clone().into(),
            None,
            Some(controls.into_any_element()),
        ))
        .into_any_element()
}

pub fn list(view: &SettingsWindowView, row: &'static crate::settings::rows::Row) -> AnyElement {
    let people = people(&view.state);
    let only = people.len() == 1;
    let mut rows = Vec::new();
    for person in &people {
        rows.push(person_row(view, person, only));
        rows.push(
            div()
                .pl(px(ROW_PAD_X))
                .children(
                    person
                        .spaces
                        .iter()
                        .map(|id| space_row(view, id, person.spaces.len() == 1)),
                )
                .child(div().px(px(ROW_PAD_X)).py(px(ROW_PAD_Y)).child(button(
                    view,
                    format!("person-new-space:{}", person.key),
                    "New Space",
                    Msg::People(PeopleMsg::CreateSpace(person.key.clone())),
                )))
                .into_any_element(),
        );
    }
    rows.push(
        div()
            .px(px(ROW_PAD_X))
            .py(px(ROW_PAD_Y))
            .child(button(
                view,
                "people-new-profile".into(),
                "New Profile…",
                Msg::People(PeopleMsg::CreatePerson),
            ))
            .into_any_element(),
    );
    revealed_block(
        view,
        row,
        div().child(crate::primitives::list::group(&view.look.p, rows)),
    )
}

pub fn delete_question(
    state: &ardia_state::BrowserState,
    person: &Person,
) -> crate::host::Confirmation {
    let spaces_count = person.spaces.len().to_string();
    let tabs_count = state
        .tabs
        .values()
        .filter(|tab| {
            person.spaces.contains(&tab.profile_id)
                || (tab.profile_id.is_incognito()
                    && person.spaces.contains(&tab.profile_id.incognito_original()))
        })
        .count();
    let spaces = crate::i18n::tf(
        if person.spaces.len() == 1 {
            "{count} space"
        } else {
            "{count} spaces"
        },
        &[("count", &spaces_count)],
    );
    let tabs = crate::i18n::tf(
        if tabs_count == 1 {
            "{count} open tab"
        } else {
            "{count} open tabs"
        },
        &[("count", &tabs_count.to_string())],
    );
    crate::host::Confirmation {
        title: crate::i18n::tf("Delete “{name}”?", &[("name", &person.name)]),
        message: crate::i18n::tf(
            if person.key.is_empty() {
                "This deletes {spaces} and {tabs}. This profile's history, bookmarks and site data stay on this computer. This cannot be undone."
            } else {
                "This deletes {spaces} and {tabs}, together with this profile's history, bookmarks and site data. This cannot be undone."
            },
            &[("spaces", &spaces), ("tabs", &tabs)],
        ),
        confirm: crate::i18n::t("Delete Profile").to_owned(),
        destructive: true,
    }
}

pub fn confirm_delete_person(
    view: &SettingsWindowView,
    key: &str,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) {
    let state = view.host.store().snapshot();
    let people = people(&state);
    if people.len() <= 1 {
        return;
    }
    let Some(person) = people.into_iter().find(|person| person.key == key) else {
        return;
    };
    let answer = view
        .host
        .confirm_attached(window, cx, delete_question(&state, &person));
    let host = view.host.clone();
    cx.spawn(async move |_, _| {
        if answer.await.unwrap_or(false) {
            host.dispatch(Action::DeletePerson { person: person.key });
        }
    })
    .detach();
}

pub fn command(
    view: &SettingsWindowView,
    id: &str,
    window: &mut Window,
    cx: &mut Context<SettingsWindowView>,
) -> bool {
    if let Some(key) = id.strip_prefix(DELETE_PERSON) {
        confirm_delete_person(view, key, window, cx);
        return true;
    }
    let Some(id) = id.strip_prefix(DELETE_SPACE) else {
        return false;
    };
    let profile = ProfileId::new(id);
    let state = view.host.store().snapshot();
    if person_of(&state, &profile).is_none_or(|person| person.spaces.len() <= 1) {
        return true;
    }
    let Some(space) = state.profile(id) else {
        return true;
    };
    let answer = view.host.confirm_attached(
        window,
        cx,
        crate::host::Confirmation {
            title: crate::i18n::tf("Delete “{name}”?", &[("name", &space.name)]),
            message: crate::i18n::t(
                "This deletes this space and its tabs. The profile's logins and Favorites stay.",
            )
            .to_owned(),
            confirm: crate::i18n::t("Delete Space").to_owned(),
            destructive: true,
        },
    );
    let host = view.host.clone();
    cx.spawn(async move |_, _| {
        if answer.await.unwrap_or(false) {
            let state = host.store().snapshot();
            if person_of(&state, &profile).is_some_and(|person| person.spaces.len() > 1) {
                host.dispatch(Action::DeleteProfile { profile });
            }
        }
    })
    .detach();
    true
}
