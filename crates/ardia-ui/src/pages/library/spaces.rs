use ardia_state::people::spaces;
use ardia_state::{Action, BrowserState, ProfileId, WindowId};
use gpui::{AnyElement, App, Entity, IntoElement, RenderOnce, SharedString, Window};

use super::{
    LibraryBar, MARK, SectionBody, SectionRow, row_button, section_page, section_row,
    section_search, tabs_text,
};
use crate::msg::{Emit, Msg};
use crate::pages::history_model::matches_query;
use crate::primitives::icons::Icon;
use crate::primitives::text_input::TextInput;
use crate::profiles::layer::PeopleMsg;
use crate::profiles::space_mark;
use crate::share_sheet::ShareMsg;
use crate::window::chrome::Chrome;

pub fn tabs_in(state: &BrowserState, window: &WindowId, space: &ProfileId) -> usize {
    state.window(window.as_str()).map_or(0, |shown| {
        shown
            .tab_ids
            .iter()
            .filter_map(|id| state.tab(id.as_str()))
            .filter(|tab| tab.profile_id == *space)
            .count()
    })
}

struct Listed {
    id: ProfileId,
    name: SharedString,
    tabs: usize,
    here: bool,
    mark: AnyElement,
}

#[derive(IntoElement)]
pub struct SpacesSection {
    bar: LibraryBar,
    emit: Emit,
    listed: Vec<Listed>,
}

struct SpacesUi {
    search: Entity<TextInput>,
}

impl SpacesSection {
    pub fn new(c: &Chrome, bar: LibraryBar) -> Self {
        let listed = spaces(c.state)
            .into_iter()
            .filter(|id| !id.is_incognito())
            .filter_map(|id| {
                let profile = c.state.profile(id.as_str())?;
                Some(Listed {
                    name: profile.name.clone().into(),
                    tabs: tabs_in(c.state, &bar.window, &id),
                    here: c.window.profile_id == id,
                    mark: space_mark(c.host.as_ref(), profile, MARK - 2.0),
                    id,
                })
            })
            .collect();
        SpacesSection {
            emit: c.emit.clone(),
            listed,
            bar,
        }
    }
}

fn space_row(bar: &LibraryBar, emit: &Emit, space: Listed) -> AnyElement {
    let p = bar.p;
    let named = [("name", space.name.as_ref())];
    let tabs = tabs_text(space.tabs);
    let detail = if space.here {
        format!("{tabs} · {}", crate::i18n::t("Open now"))
    } else {
        tabs
    };
    let label = crate::i18n::tf("Open the space {name}", &named);
    let switch = Action::SwitchProfile {
        window: bar.window.clone(),
        profile: space.id.clone(),
    };
    let (opens, renames, shares) = (emit.clone(), emit.clone(), emit.clone());
    let share = ShareMsg::Space(space.id.clone()).command();
    let rename = space.id.clone();
    section_row(
        SectionRow {
            id: format!("library-space:{}", space.id).into(),
            mark: space.mark,
            title: space.name.clone(),
            detail: detail.clone().into(),
            label: format!("{label}, {detail}").into(),
            controls: vec![
                row_button(
                    format!("library-space-rename:{}", space.id),
                    Icon::Pencil,
                    "Rename Space…",
                    &p,
                    move |window, cx| {
                        renames.send(Msg::People(PeopleMsg::Rename(rename.clone())), window, cx);
                    },
                ),
                row_button(
                    format!("library-space-share:{}", space.id),
                    Icon::Share,
                    "Share as File…",
                    &p,
                    move |window, cx| shares.send(Msg::Command(share.clone()), window, cx),
                ),
            ],
            open: Box::new(move |_, window, cx| {
                opens.send(Msg::Store(switch.clone()), window, cx);
            }),
        },
        &p,
    )
}

impl RenderOnce for SpacesSection {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.bar.p;
        let key = SharedString::from(format!("library-spaces:{}", self.bar.tab));
        let ui = window.use_keyed_state(key, cx, move |_, cx| SpacesUi {
            search: section_search("Search spaces", &p, cx),
        });
        let search = ui.read(cx).search.clone();
        let query = search.read(cx).text().to_owned();
        let rows = self
            .listed
            .into_iter()
            .filter(|space| matches_query(&query, &[&space.name]))
            .map(|space| space_row(&self.bar, &self.emit, space))
            .collect();
        section_page(
            &self.bar,
            &search,
            None,
            SectionBody {
                id: "library-spaces",
                empty: (Icon::SquareStack, "Your spaces appear here", None),
                searching: !query.is_empty(),
                rows,
            },
        )
    }
}
