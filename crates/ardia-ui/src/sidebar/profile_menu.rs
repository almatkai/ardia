use ardia_state::omnibox::suggest::CommandAction;
use ardia_state::people::{Person, people, person_of};
use ardia_state::windows::{BrowserWindow, WindowKind};
use ardia_state::{Action, BrowserState, ProfileId};
use gpui::SharedString;

use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::primitives::icons::Icon;
use crate::profiles::layer::PeopleMsg;

const SWITCH: &str = "switchPerson:";
pub const NEW_SPACE: &str = "newSpace";

fn last_space(state: &BrowserState, person: &Person) -> Option<ProfileId> {
    state
        .focus_order
        .iter()
        .filter_map(|id| state.windows.get(id))
        .filter(|window| window.kind == WindowKind::Main)
        .map(|window| &window.profile_id)
        .find(|id| person.spaces.contains(id))
        .or_else(|| {
            state
                .last_profile_id
                .as_ref()
                .filter(|id| person.spaces.contains(id))
        })
        .cloned()
        .or_else(|| {
            state
                .windows
                .values()
                .filter(|window| window.kind == WindowKind::Main)
                .flat_map(|window| window.active_tab_ids.iter())
                .filter(|(space, _)| person.spaces.contains(space))
                .filter_map(|(space, tab)| {
                    state.tabs.get(tab).map(|tab| (space, tab.last_active_at))
                })
                .max_by_key(|(_, at)| *at)
                .map(|(space, _)| space.clone())
        })
        .or_else(|| person.spaces.first().cloned())
}

pub fn person_badge(c: &crate::window::chrome::Chrome, size: f32) -> Option<gpui::AnyElement> {
    let person = person_of(c.state, &c.window.profile_id)?;
    let mut badge = c
        .state
        .profiles
        .get(person.spaces.first()?)?
        .as_ref()
        .clone();
    badge.name = person.name;
    badge.icon = person.icon;
    badge.color = person.color;
    Some(crate::profiles::profile_badge(
        c.host.as_ref(),
        &badge,
        size,
    ))
}

fn person_item(
    window: &BrowserWindow,
    space: &ProfileId,
    person: Person,
    selected: bool,
) -> MenuItem {
    let mut item = MenuItem::new(
        SharedString::from(format!("person:{}", person.key)),
        person.name.clone(),
    )
    .verbatim()
    .checked(selected)
    .icon(Icon::Person)
    .msg(Msg::Store(Action::SetSpacePerson {
        window: window.id.clone(),
        space: space.clone(),
        person: person.key.clone(),
    }));
    if let Some(symbol) = crate::icon_picker::symbols::icon_symbol(person.icon.as_deref()) {
        item.symbol = Some(SharedString::from(symbol.to_owned()));
        item.icon = Icon::from_symbol(symbol);
    } else if let Some(emoji) = person.icon {
        item.emoji = Some(SharedString::from(emoji));
        item.icon = None;
    }
    item
}

pub fn space_person_menu(
    state: &BrowserState,
    window: &BrowserWindow,
    space: &ProfileId,
) -> Vec<MenuEntry> {
    if window.kind == WindowKind::Incognito {
        return Vec::new();
    }
    let Some(current) = person_of(state, space) else {
        return Vec::new();
    };
    let profiles = people(state)
        .into_iter()
        .map(|person| {
            let selected = person.key == current.key;
            person_item(window, space, person, selected).entry()
        })
        .collect();
    sections(vec![
        profiles,
        vec![
            MenuItem::new("new", "New Profile…")
                .icon(Icon::Plus)
                .msg(Msg::People(PeopleMsg::CreatePersonIn(space.clone())))
                .entry(),
        ],
    ])
}

pub fn menu(state: &BrowserState, window: &BrowserWindow) -> Vec<MenuEntry> {
    if window.kind == WindowKind::Incognito {
        return Vec::new();
    }
    let Some(current) = person_of(state, &window.profile_id) else {
        return Vec::new();
    };
    let profiles = people(state)
        .into_iter()
        .filter_map(|person| {
            let selected = current.key == person.key;
            let space = if selected {
                Some(window.profile_id.clone())
            } else {
                last_space(state, &person)
            }?;
            let name = person.name.clone();
            let mut item = person_item(window, &window.profile_id, person, selected);
            if let Some(keys) = crate::keybindings::profile_window_hint(state, space.as_str()) {
                item = item.alternate(
                    MenuItem::new(
                        SharedString::from(format!("profile-window:{space}")),
                        format!("{name} \u{2197}"),
                    )
                    .verbatim()
                    .shortcut(keys)
                    .msg(Msg::Count("profile_menu_new_windows"))
                    .msg(Msg::Command(SharedString::from(format!(
                        "newWindow:{space}"
                    )))),
                );
            }
            Some(item.entry())
        })
        .collect();
    sections(vec![
        profiles,
        vec![
            MenuItem::new("new-space", "New Space…")
                .icon(Icon::Plus)
                .msg(Msg::People(PeopleMsg::CreateSpace(current.key)))
                .entry(),
            MenuItem::new("new", "New Profile…")
                .icon(Icon::Plus)
                .msg(Msg::People(PeopleMsg::CreatePerson))
                .entry(),
            MenuItem::new("edit", "Profile Settings…")
                .icon(Icon::Gear)
                .msg(Msg::SettingsTo(
                    crate::settings::SettingsDestination::profile(window.profile_id.clone()),
                ))
                .entry(),
        ],
    ])
}

pub fn commands(state: &BrowserState, window: &BrowserWindow) -> Vec<CommandAction> {
    if window.kind == WindowKind::Incognito {
        return Vec::new();
    }
    let Some(current) = person_of(state, &window.profile_id) else {
        return Vec::new();
    };
    let mut commands: Vec<_> = people(state)
        .into_iter()
        .filter(|person| person.key != current.key)
        .map(|person| CommandAction {
            id: format!("{SWITCH}{}", person.key),
            title: crate::i18n::tf("Switch to Profile {name}", &[("name", &person.name)]),
            keywords: vec!["switch profile".into(), person.name.to_lowercase()],
            hint: None,
            icon: Some("person".into()),
        })
        .collect();
    commands.push(CommandAction {
        id: NEW_SPACE.into(),
        title: crate::i18n::t("New Space").into(),
        keywords: vec!["new space".into()],
        hint: None,
        icon: Some("plus".into()),
    });
    commands
}

pub fn run(state: &BrowserState, window: &BrowserWindow, id: &str) -> Option<Msg> {
    if window.kind == WindowKind::Incognito {
        return None;
    }
    if id == NEW_SPACE {
        return Some(Msg::People(PeopleMsg::CreateSpace(
            person_of(state, &window.profile_id)?.key,
        )));
    }
    let key = id.strip_prefix(SWITCH)?;
    let person = people(state).into_iter().find(|person| person.key == key)?;
    Some(Msg::Store(Action::SetSpacePerson {
        window: window.id.clone(),
        space: window.profile_id.clone(),
        person: person.key,
    }))
}
