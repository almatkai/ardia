mod boosts;
mod easels;
mod spaces;

use std::sync::Arc;

use ardia_state::{TabId, WindowId};
use gpui::{
    AnyElement, App, AsyncApp, ClickEvent, ElementId, Entity, IntoElement, ParentElement,
    SharedString, Styled, Window, div, prelude::*,
};

pub use boosts::{BoostsSection, site_address, summary, what_it_changes};
pub use easels::EaselsSection;
pub use spaces::{SpacesSection, tabs_in};

use super::history::{LIST_END_PAD, ROW_INSET_X, ROW_PAD_X};
use super::history_model::ROW_HEIGHT;
use super::links::{OpenMode, open_url, private_window};
use super::shell::{PAGE_WIDTH, page_frame_with, page_header};
use crate::host::{Confirmation, UiHost};
use crate::look::Palette;
use crate::msg::Msg;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{IconButton, PushButton, Segmented, search_field_box};
use crate::primitives::icons::Icon;
use crate::primitives::list::{self, ListRow};
use crate::primitives::text_input::{InputEvent, InputStyle, TextInput};
use crate::primitives::tokens::{space, type_size};
use crate::scale::px;
use crate::window::chrome::Chrome;

const MARK: f32 = 18.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LibrarySection {
    #[default]
    Downloads,
    Easels,
    Archive,
    Boosts,
    Spaces,
}

impl LibrarySection {
    pub const ALL: [LibrarySection; 5] = [
        LibrarySection::Downloads,
        LibrarySection::Easels,
        LibrarySection::Archive,
        LibrarySection::Boosts,
        LibrarySection::Spaces,
    ];

    pub fn key(self) -> &'static str {
        match self {
            LibrarySection::Downloads => "downloads",
            LibrarySection::Easels => "easels",
            LibrarySection::Archive => "archive",
            LibrarySection::Boosts => "boosts",
            LibrarySection::Spaces => "spaces",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            LibrarySection::Downloads => "Downloads",
            LibrarySection::Easels => "Easels",
            LibrarySection::Archive => "Archive",
            LibrarySection::Boosts => "Boosts",
            LibrarySection::Spaces => "Spaces",
        }
    }

    pub fn of(path: &str) -> LibrarySection {
        let key = path
            .strip_prefix('/')
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .unwrap_or_default();
        LibrarySection::ALL
            .into_iter()
            .find(|section| key.eq_ignore_ascii_case(section.key()))
            .unwrap_or_default()
    }

    pub fn url(self) -> String {
        match self {
            LibrarySection::Downloads => "ardia://library".into(),
            section => format!("ardia://library/{}", section.key()),
        }
    }
}

#[derive(Clone)]
pub struct LibraryBar {
    emit: crate::msg::Emit,
    section: LibrarySection,
    tab: TabId,
    window: WindowId,
    host: Arc<dyn UiHost>,
    p: Palette,
}

impl LibraryBar {
    pub fn new(c: &Chrome, tab: &ardia_state::tabs::Tab, section: LibrarySection) -> Self {
        LibraryBar {
            emit: c.emit.clone(),
            section,
            tab: tab.id.clone(),
            window: tab.window_id.clone(),
            host: Arc::clone(c.host),
            p: *c.p,
        }
    }

    pub fn header(&self, search: gpui::Div, actions: Option<AnyElement>) -> AnyElement {
        let bar = self.clone();
        let emit = self.emit.clone();
        let selected = LibrarySection::ALL
            .iter()
            .position(|section| *section == self.section)
            .unwrap_or_default();
        let sections = LibrarySection::ALL.iter().fold(
            Segmented::new("library-sections", selected, &self.p),
            |control, section| control.option(section.title(), None),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(page_header("Library", Some(search), actions, &self.p))
            .child(
                div()
                    .debug_selector(|| "library-sections".into())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(px(space::M))
                    .px(px(space::XL))
                    .pb(px(space::M))
                    .child(
                        sections
                            .horizontal_keys()
                            .label(crate::i18n::t("Library sections"))
                            .on_select(move |index, _, _| {
                                if let Some(section) = LibrarySection::ALL.get(index) {
                                    open_url(
                                        &bar.host,
                                        &bar.window,
                                        &bar.tab,
                                        &section.url(),
                                        OpenMode::Current,
                                    );
                                }
                            }),
                    )
                    .child(
                        PushButton::new("library-open-shared", "Open Shared File…", &self.p)
                            .selector("library-open-shared")
                            .on_click(move |_, window, cx| {
                                emit.send(Msg::command("openSharedFile"), window, cx);
                            }),
                    ),
            )
            .into_any_element()
    }
}

pub fn head(
    library: Option<&LibraryBar>,
    title: &'static str,
    search: gpui::Div,
    actions: Option<AnyElement>,
    p: &Palette,
) -> AnyElement {
    match library {
        Some(bar) => bar.header(search, actions),
        None => page_header(title, Some(search), actions, p),
    }
}

pub fn page(c: &Chrome, tab: &ardia_state::tabs::Tab, section: LibrarySection) -> AnyElement {
    if private_window(c.state, &tab.window_id) {
        return super::downloads::DownloadsPage::new(c, tab).into_any_element();
    }
    let bar = LibraryBar::new(c, tab, section);
    match section {
        LibrarySection::Downloads => super::downloads::DownloadsPage::new(c, tab)
            .in_library(bar)
            .into_any_element(),
        LibrarySection::Archive => super::archive::ArchivePage::new(c, tab)
            .in_library(bar)
            .into_any_element(),
        LibrarySection::Easels => EaselsSection::new(c, tab, bar).into_any_element(),
        LibrarySection::Boosts => BoostsSection::new(c, bar).into_any_element(),
        LibrarySection::Spaces => SpacesSection::new(c, bar).into_any_element(),
    }
}

fn section_search<T: 'static>(
    placeholder: &'static str,
    p: &Palette,
    cx: &mut gpui::Context<T>,
) -> Entity<TextInput> {
    let style = InputStyle::palette(p);
    let search = cx.new(|cx| {
        let mut input = TextInput::new(placeholder, cx);
        input.set_style(style, cx);
        input
    });
    cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
        if matches!(event, InputEvent::Changed { .. }) {
            cx.notify();
        }
    })
    .detach();
    search
}

struct SectionBody {
    id: &'static str,
    empty: (Icon, &'static str, Option<&'static str>),
    searching: bool,
    rows: Vec<AnyElement>,
}

fn section_page(
    bar: &LibraryBar,
    search: &Entity<TextInput>,
    actions: Option<AnyElement>,
    body: SectionBody,
) -> AnyElement {
    let p = bar.p;
    let SectionBody {
        id,
        empty: (glyph, title, hint),
        searching,
        rows,
    } = body;
    let shown = if rows.is_empty() {
        let (title, hint) = if searching {
            ("No search results found", None)
        } else {
            (title, hint)
        };
        list::empty_state(
            glyph,
            crate::i18n::t(title),
            hint.map(|hint| SharedString::new_static(crate::i18n::t(hint))),
            &p,
        )
        .size_full()
        .into_any_element()
    } else {
        div()
            .id(id)
            .debug_selector(move || id.into())
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .pb(px(LIST_END_PAD))
                    .flex()
                    .flex_col()
                    .items_center()
                    .children(rows),
            )
            .into_any_element()
    };
    page_frame_with(
        "library-page",
        bar.header(search_field_box(search, &p), actions),
        shown,
        None,
    )
}

type Pressed = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

struct SectionRow {
    id: SharedString,
    mark: AnyElement,
    title: SharedString,
    detail: SharedString,
    label: SharedString,
    controls: Vec<AnyElement>,
    open: Pressed,
}

fn section_row(row: SectionRow, p: &Palette) -> AnyElement {
    let selector = row.id.clone();
    let open = row.open;
    div()
        .w(px(PAGE_WIDTH))
        .max_w_full()
        .px(px(ROW_INSET_X))
        .child(
            ListRow::new(ElementId::Name(row.id), p)
                .height(ROW_HEIGHT)
                .padding(ROW_PAD_X, 0.)
                .corner(ardia_theme::tokens::radius::card())
                .a11y(Role::Link, row.label)
                .debug_selector(move || selector.to_string())
                .cursor_pointer()
                .gap(px(space::ML))
                .on_click(move |event: &ClickEvent, window, cx| open(event, window, cx))
                .child(
                    div()
                        .flex_none()
                        .size(px(MARK))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(row.mark),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_shrink(1.)
                        .truncate()
                        .text_size(px(type_size::body()))
                        .text_color(p.text)
                        .child(row.title),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(type_size::small()))
                        .text_color(p.text_tertiary)
                        .child(row.detail),
                )
                .child(
                    div()
                        .flex_none()
                        .ml_auto()
                        .flex()
                        .items_center()
                        .gap(px(space::S))
                        .children(row.controls),
                ),
        )
        .into_any_element()
}

fn row_button(
    id: String,
    glyph: Icon,
    tip: &'static str,
    p: &Palette,
    press: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let selector = id.clone();
    div()
        .debug_selector(move || selector)
        .child(
            IconButton::new(SharedString::from(id), glyph, p)
                .size(ardia_theme::tokens::icon_button::L)
                .glyph(ardia_theme::tokens::icon_button::M.glyph)
                .tooltip(tip, p)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    press(window, cx);
                }),
        )
        .into_any_element()
}

fn after_yes(
    host: &Arc<dyn UiHost>,
    window: &WindowId,
    question: Confirmation,
    cx: &mut App,
    then: impl FnOnce(&mut App) + 'static,
) {
    let answer = host.confirm_in_window(window.clone(), question);
    cx.spawn(async move |cx: &mut AsyncApp| {
        if answer.await == Ok(true) {
            cx.update(then);
        }
    })
    .detach();
}

fn counted(count: usize, one: &'static str, many: &'static str) -> String {
    if count == 1 {
        crate::i18n::t(one).to_owned()
    } else {
        crate::i18n::tf(many, &[("count", &count.to_string())])
    }
}

pub fn tabs_text(count: usize) -> String {
    counted(count, "1 tab", "{count} tabs")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_has_its_own_address_and_others_open_the_first() {
        for section in LibrarySection::ALL {
            let url = section.url();
            let path = url.strip_prefix("ardia://library").unwrap();
            assert_eq!(LibrarySection::of(path), section, "{url}");
        }
        for path in ["", "/", "/nothing", "/../boosts", "?q=boosts"] {
            assert_eq!(LibrarySection::of(path), LibrarySection::Downloads);
        }
        assert_eq!(LibrarySection::of("/Boosts/x?y#z"), LibrarySection::Boosts);
    }
}
