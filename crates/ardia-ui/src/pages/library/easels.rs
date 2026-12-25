use std::sync::Arc;

use ardia_state::easels::board_url;
use ardia_state::{Action, BrowserState, ProfileId, WindowId};
use gpui::{
    AnyElement, App, AsyncApp, Entity, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div,
};

use super::{LibraryBar, SectionBody, SectionRow, section_page, section_row, section_search};
use crate::host::EaselRow;
use crate::msg::{Emit, Msg};
use crate::pages::history_model::{day_label, day_start, matches_query, time_label};
use crate::pages::links::{OpenMode, open_mode_for, open_url};
use crate::primitives::controls::PushButton;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::text_input::TextInput;
use crate::primitives::tokens::space;
use crate::scale::px;
use crate::window::chrome::Chrome;

#[derive(Clone, Debug, Default, PartialEq)]
enum Easels {
    #[default]
    Loading,
    Unread,
    Read(Arc<[EaselRow]>),
}

struct EaselsUi {
    search: Entity<TextInput>,
    easels: Easels,
}

pub fn open_board(state: &BrowserState, window: &WindowId, id: &str) -> Option<Action> {
    let shown = state.window(window.as_str())?;
    shown
        .tab_ids
        .iter()
        .filter_map(|tab| state.tab(tab.as_str()))
        .find(|tab| {
            tab.profile_id == shown.profile_id
                && ardia_state::easels::board_of(&tab.url) == Some(id)
        })
        .map(|tab| Action::ActivateTab {
            tab: tab.id.clone(),
        })
}

#[derive(IntoElement)]
pub struct EaselsSection {
    bar: LibraryBar,
    profile: ProfileId,
    emit: Emit,
}

impl EaselsSection {
    pub fn new(c: &Chrome, tab: &ardia_state::tabs::Tab, bar: LibraryBar) -> Self {
        EaselsSection {
            bar,
            profile: tab.profile_id.clone(),
            emit: c.emit.clone(),
        }
    }

    fn command(&self, id: &'static str, label: &'static str, command: &'static str) -> AnyElement {
        let emit = self.emit.clone();
        PushButton::new(id, label, &self.bar.p)
            .selector(id)
            .on_click(move |_, window, cx| emit.send(Msg::command(command), window, cx))
            .into_any_element()
    }

    fn row(&self, easel: &EaselRow, now: i64) -> AnyElement {
        let p = self.bar.p;
        let bar = self.bar.clone();
        let id = easel.id.clone();
        let edited = format!(
            "{} {}",
            day_label(day_start(easel.updated_at), now),
            time_label(easel.updated_at)
        );
        section_row(
            SectionRow {
                id: format!("library-easel:{}", easel.id).into(),
                mark: icon(Icon::Paintbrush, 14., p.icon).into_any_element(),
                title: easel.name.clone().into(),
                detail: edited.into(),
                label: crate::i18n::tf("Open the easel {name}", &[("name", &easel.name)]).into(),
                controls: Vec::new(),
                open: Box::new(move |event, _, _| {
                    let modifiers = event.modifiers();
                    let mode = open_mode_for(
                        crate::keybindings::primary_held(&modifiers),
                        modifiers.shift,
                        modifiers.alt,
                        false,
                    );
                    let state = bar.host.store().snapshot();
                    match open_board(&state, &bar.window, &id).filter(|_| mode == OpenMode::Current)
                    {
                        Some(show) => bar.host.dispatch(show),
                        None => open_url(
                            &bar.host,
                            &bar.window,
                            &bar.tab,
                            &board_url(&id),
                            if mode == OpenMode::Current {
                                OpenMode::Foreground
                            } else {
                                mode
                            },
                        ),
                    }
                }),
            },
            &p,
        )
    }
}

impl RenderOnce for EaselsSection {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.bar.p;
        let key = SharedString::from(format!("library-easels:{}", self.bar.tab));
        let (host, profile) = (Arc::clone(&self.bar.host), self.profile.clone());
        let ui = window.use_keyed_state(key, cx, move |_, cx| {
            let listed = host.easels(&profile);
            cx.spawn(async move |this, cx: &mut AsyncApp| {
                let easels = match listed.await {
                    Ok(Some(easels)) => Easels::Read(easels.into()),
                    _ => Easels::Unread,
                };
                let _ = this.update(cx, |this: &mut EaselsUi, cx| {
                    this.easels = easels;
                    cx.notify();
                });
            })
            .detach();
            EaselsUi {
                search: section_search("Search easels", &p, cx),
                easels: Easels::Loading,
            }
        });
        let search = ui.read(cx).search.clone();
        let query = search.read(cx).text().to_owned();
        let easels = ui.read(cx).easels.clone();
        let now = ardia_state::store::now_ms();
        let rows = match &easels {
            Easels::Read(easels) => easels
                .iter()
                .filter(|easel| matches_query(&query, &[&easel.name]))
                .map(|easel| self.row(easel, now))
                .collect(),
            _ => Vec::new(),
        };
        let empty = match easels {
            Easels::Loading => ("Loading your easels…", None),
            Easels::Unread => (
                "Your easels couldn’t be read here",
                Some("Choose Manage Easels to see them."),
            ),
            Easels::Read(_) => (
                "Easels you make appear here",
                Some(
                    "An easel is an endless whiteboard for sketches, notes, pictures and live web pages.",
                ),
            ),
        };
        let searching = !query.is_empty() && matches!(easels, Easels::Read(_));
        let actions = div()
            .flex()
            .gap(px(space::M))
            .child(self.command("library-easels-manage", "Manage Easels", "showEasels"))
            .child(self.command("library-easels-new", "New Easel", "newEasel"))
            .into_any_element();
        section_page(
            &self.bar,
            &search,
            Some(actions),
            SectionBody {
                id: "library-easels",
                empty: (Icon::Paintbrush, empty.0, empty.1),
                searching,
                rows,
            },
        )
    }
}
