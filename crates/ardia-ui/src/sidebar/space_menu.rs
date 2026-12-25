use ardia_state::people::{people, person_of};
use ardia_state::windows::BrowserWindow;
use ardia_state::{Action, BrowserState, NewTab, ProfileId};

use crate::icon_picker::Anchor;
use crate::msg::Msg;
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::profiles::layer::{PeopleMsg, ProfilePlace};

pub fn menu(
    state: &BrowserState,
    window: &BrowserWindow,
    space: &ProfileId,
    anchor: Option<Anchor>,
) -> Vec<MenuEntry> {
    if state.profile(space.as_str()).is_none() {
        return Vec::new();
    }
    let Some(owner) = person_of(state, space) else {
        return Vec::new();
    };
    let profiles = people(state)
        .into_iter()
        .map(|person| {
            let mine = owner.key == person.key;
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
    let last = owner.spaces.len() <= 1;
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
            MenuItem::new("space-theme", "Edit Theme Color")
                .msg(Msg::Command(
                    format!("{}:{}", crate::theme_styler::COMMAND, space.as_str()).into(),
                ))
                .entry(),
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
            MenuItem::new("new-space", "New Space…")
                .msg(Msg::People(PeopleMsg::CreateSpace(owner.key)))
                .entry(),
            MenuItem::new("space-share", "Share as File…")
                .msg(Msg::Command(
                    crate::share_sheet::ShareMsg::Space(space.clone()).command(),
                ))
                .entry(),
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
