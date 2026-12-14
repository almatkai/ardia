use ardia_state::people::{people, person_of};
use ardia_state::windows::BrowserWindow;
use ardia_state::{Action, BrowserState, NewTab, ProfileId, ProfilePatch};
use ardia_theme::ProfileColor;

use crate::icon_picker::Anchor;
use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::primitives::theme_bridge::hsla;
use crate::profiles::layer::{PeopleMsg, ProfilePlace};

pub fn menu(
    state: &BrowserState,
    window: &BrowserWindow,
    space: &ProfileId,
    anchor: Option<Anchor>,
) -> Vec<MenuEntry> {
    let Some(found) = state.profile(space.as_str()) else {
        return Vec::new();
    };
    let current = found.color.preset();
    let colors = ProfileColor::ALL
        .into_iter()
        .map(|color| {
            MenuItem::new(format!("space-color:{}", color.key()), color.spec().name)
                .swatch(Some(hsla(color.spec().swatch)))
                .checked(color == current)
                .msg(Msg::Store(Action::UpdateProfile {
                    profile: space.clone(),
                    patch: ProfilePatch {
                        color: Some(color),
                        ..ProfilePatch::default()
                    },
                }))
                .entry()
        })
        .collect();
    let owner = person_of(state, space).map(|person| person.key);
    let profiles = people(state)
        .into_iter()
        .map(|person| {
            let mine = owner.as_deref() == Some(person.key.as_str());
            let mut item =
                MenuItem::new(format!("space-profile:{}", person.key), person.name).checked(mine);
            if !mine && let Some(with) = person.spaces.first() {
                item = item.msg(Msg::Store(Action::ShareProfileData {
                    profile: space.clone(),
                    with: with.clone(),
                }));
            }
            item.entry()
        })
        .collect();
    let last = person_of(state, space).is_none_or(|person| person.spaces.len() <= 1);
    sections(vec![
        vec![
            MenuItem::new("space-icon", "Change Space Icon…")
                .msg(Msg::People(PeopleMsg::AnchorAt(anchor)))
                .msg(Msg::People(PeopleMsg::OpenIconPicker {
                    profile: space.clone(),
                    place: ProfilePlace::Sidebar,
                }))
                .entry(),
            MenuItem::new("space-rename", "Rename Space…")
                .msg(Msg::People(PeopleMsg::Rename(space.clone())))
                .entry(),
            MenuEntry::submenu("space-color", "Edit Theme Color", None, colors),
            MenuEntry::submenu("space-profile", "Set Profile", None, profiles),
        ],
        vec![
            MenuItem::new("space-new-folder", "New Folder")
                .msg(Msg::Store(Action::NewTab {
                    window: window.id.clone(),
                    tab: NewTab::default(),
                }))
                .msg(Msg::Store(Action::SelectTabs {
                    window: window.id.clone(),
                    tabs: Vec::new(),
                }))
                .msg(Msg::command("newGroupWithTabs"))
                .entry(),
        ],
        vec![
            MenuItem::new("space-manage", "Manage Spaces…")
                .msg(Msg::ProfileSettings(space.clone()))
                .entry(),
        ],
        vec![
            MenuItem::new("space-delete", "Delete Space")
                .enabled(!last)
                .msg(Msg::People(PeopleMsg::DeleteSpace(space.clone())))
                .entry(),
        ],
    ])
}
