use std::rc::Rc;
use std::sync::Arc;

use ardia_state::tab_archive::{ArchivedTab, TabArchive};
use ardia_state::{ProfileId, TabId, WindowId};
use ardia_theme::tokens::icon_button;
use gpui::{
    AnyElement, App, AsyncApp, ClickEvent, ElementId, Entity, IntoElement, MouseButton,
    ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*,
};

use super::history::{
    HOST_MAX_WIDTH, LIST_END_PAD, ROW_INSET_X, ROW_PAD_X, TIME_WIDTH, day_header,
};
use super::history_model::{
    DAY_HEADER, ROW_HEIGHT, day_label, day_start, host_label, matches_query, time_label,
};
use super::library::{LibraryBar, head};
use super::links::{OpenMode, open_mode_for, open_url};
use super::shell::{PAGE_WIDTH, page_frame_with};
use crate::host::{Confirmation, UiHost};
use crate::look::Palette;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{ButtonKind, IconButton, PushButton, search_field_box};
use crate::primitives::favicon::{Favicon, favicon_of, render_favicon, resolve_favicon};
use crate::primitives::icons::Icon;
use crate::primitives::list::{self, ListRow};
use crate::primitives::text_input::{InputEvent, InputStyle, TextInput};
use crate::primitives::tokens::space;
use crate::primitives::virtual_list::{self, VirtualItem, virtual_list};
use crate::scale::px;
use crate::window::chrome::Chrome;

#[derive(Clone, Debug, PartialEq)]
pub enum ArchiveItem {
    Day(String),
    Tab(ArchivedTab),
}

pub fn listed(
    archive: &TabArchive,
    profile: &ProfileId,
    query: &str,
    now: i64,
) -> Vec<ArchiveItem> {
    let mut items = Vec::new();
    let mut day = None;
    for tab in archive
        .newest_first(profile)
        .filter(|tab| matches_query(query, &[&tab.title, &tab.url]))
    {
        let start = day_start(tab.archived_at);
        if day != Some(start) {
            day = Some(start);
            items.push(ArchiveItem::Day(day_label(start, now)));
        }
        items.push(ArchiveItem::Tab(tab.clone()));
    }
    items
}

struct Listed {
    archive: Arc<TabArchive>,
    query: String,
    today: i64,
    revision: u64,
    items: Rc<[ArchiveItem]>,
}

pub struct ArchiveUi {
    search: Entity<TextInput>,
    listed: Option<Listed>,
}

impl ArchiveUi {
    fn items(
        &mut self,
        archive: Arc<TabArchive>,
        profile: &ProfileId,
        query: &str,
    ) -> (u64, Rc<[ArchiveItem]>) {
        let now = ardia_state::store::now_ms();
        let today = day_start(now);
        if let Some(known) = &self.listed
            && Arc::ptr_eq(&known.archive, &archive)
            && known.query == query
            && known.today == today
        {
            return (known.revision, Rc::clone(&known.items));
        }
        let items: Rc<[ArchiveItem]> = listed(&archive, profile, query, now).into();
        let revision = virtual_list::next_revision();
        self.listed = Some(Listed {
            archive,
            query: query.to_owned(),
            today,
            revision,
            items: Rc::clone(&items),
        });
        (revision, items)
    }
}

#[derive(Clone)]
struct Ctx {
    tab: TabId,
    window: WindowId,
    profile: ProfileId,
    host: Arc<dyn UiHost>,
    ui: Entity<ArchiveUi>,
    p: Palette,
}

impl Ctx {
    fn open(&self, url: &str, mode: OpenMode) {
        let mode = match mode {
            OpenMode::Current => OpenMode::Foreground,
            other => other,
        };
        open_url(&self.host, &self.window, &self.tab, url, mode);
    }

    fn forget(&self, tabs: Vec<ArchivedTab>, cx: &mut App) {
        self.host.forget_archived(tabs);
        self.ui.update(cx, |_, cx| cx.notify());
    }

    fn clear(&self, cx: &mut App) {
        let answer = self.host.confirm_in_window(
            self.window.clone(),
            Confirmation {
                title: "Clear the archive?".to_owned(),
                message: "The tabs you closed in this profile will no longer be listed here. This can’t be undone."
                    .to_owned(),
                confirm: "Clear Archive".to_owned(),
                destructive: true,
            },
        );
        let me = self.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            if answer.await == Ok(true) {
                cx.update(|cx| {
                    let all = me
                        .host
                        .tab_archive()
                        .newest_first(&me.profile)
                        .cloned()
                        .collect();
                    me.forget(all, cx);
                });
            }
        })
        .detach();
    }
}

#[derive(IntoElement)]
pub struct ArchivePage {
    library: Option<LibraryBar>,
    tab: TabId,
    window: WindowId,
    profile: ProfileId,
    host: Arc<dyn UiHost>,
    p: Palette,
}

impl ArchivePage {
    pub fn new(c: &Chrome, tab: &ardia_state::tabs::Tab) -> Self {
        ArchivePage {
            library: None,
            tab: tab.id.clone(),
            window: tab.window_id.clone(),
            profile: tab.profile_id.clone(),
            host: Arc::clone(c.host),
            p: *c.p,
        }
    }

    pub fn in_library(mut self, bar: LibraryBar) -> Self {
        self.library = Some(bar);
        self
    }
}

impl RenderOnce for ArchivePage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let key = SharedString::from(format!("archive-page:{}:{}", self.window, self.tab));
        let forget_key = key.clone();
        let ui = window.use_keyed_state(
            ElementId::Name(SharedString::from(format!("archive-ui:{}", self.tab))),
            cx,
            move |_, cx| {
                virtual_list::forget(&forget_key);
                let style = InputStyle::palette(&p);
                let search = cx.new(|cx| {
                    let mut input = TextInput::new("Search archive", cx);
                    input.set_style(style, cx);
                    input
                });
                cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Changed { .. }) {
                        cx.notify();
                    }
                })
                .detach();
                ArchiveUi {
                    search,
                    listed: None,
                }
            },
        );
        let ctx = Ctx {
            tab: self.tab.clone(),
            window: self.window.clone(),
            profile: self.profile.clone(),
            host: Arc::clone(&self.host),
            ui: ui.clone(),
            p,
        };
        let search = ui.read(cx).search.clone();
        let query = search.read(cx).text().to_owned();
        let archive = self.host.tab_archive();
        let any = archive.newest_first(&self.profile).next().is_some();
        let (revision, items) = ui.update(cx, |ui, _| ui.items(archive, &self.profile, &query));
        let clear = any.then(|| {
            let clear = ctx.clone();
            div()
                .debug_selector(|| "archive-clear".into())
                .child(
                    PushButton::new("archive-clear", "Clear Archive…", &p)
                        .kind(ButtonKind::Destructive)
                        .on_click(move |_, _, cx| clear.clear(cx)),
                )
                .into_any_element()
        });
        let header = head(
            self.library.as_ref(),
            "Archive",
            search_field_box(&search, &p),
            clear,
            &p,
        );
        let body = if items.is_empty() {
            list::empty_state(
                Icon::Archivebox,
                if any {
                    "No search results found"
                } else {
                    "Tabs you close appear here"
                },
                None,
                &p,
            )
            .size_full()
            .into_any_element()
        } else {
            let handle = virtual_list::scroll_handle(key.clone());
            let shown = Rc::clone(&items);
            let rows = virtual_list(key, &handle)
                .items_with(revision, items.len(), move |ix| match &shown[ix] {
                    ArchiveItem::Day(day) => {
                        VirtualItem::header(SharedString::from(format!("day:{day}")), DAY_HEADER)
                    }
                    ArchiveItem::Tab(tab) => {
                        VirtualItem::new(SharedString::from(tab.url.clone()), ROW_HEIGHT)
                    }
                })
                .render(|ix, _| match &items[ix] {
                    ArchiveItem::Day(day) => day_header(day, &p),
                    ArchiveItem::Tab(tab) => archive_row(&ctx, ix, tab),
                });
            div()
                .id("archive-list")
                .debug_selector(|| "archive-list".into())
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(div().w_full().pb(px(LIST_END_PAD)).child(rows))
                .into_any_element()
        };
        page_frame_with("archive-page", header, body, None)
    }
}

fn archive_row(ctx: &Ctx, at: usize, tab: &ArchivedTab) -> AnyElement {
    let p = ctx.p;
    let label = host_label(&tab.url);
    let shown = match ctx.host.page_favicon(&ctx.profile, &tab.url) {
        Some(image) => Favicon::Image(image),
        None => resolve_favicon(
            favicon_of(&tab.url, None, None, &label),
            ctx.host.as_ref(),
            &ctx.profile,
        ),
    };
    let title = SharedString::from(if tab.title.is_empty() {
        tab.url.clone()
    } else {
        tab.title.clone()
    });
    let open = ctx.clone();
    let open_tab = tab.url.clone();
    let middle = ctx.clone();
    let middle_tab = tab.url.clone();
    let remove = ctx.clone();
    let removed = tab.clone();
    div()
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .w(px(PAGE_WIDTH))
                .max_w_full()
                .px(px(ROW_INSET_X))
                .child(
                    ListRow::new(("archive-row", at), &p)
                        .height(ROW_HEIGHT)
                        .padding(ROW_PAD_X, 0.)
                        .corner(ardia_theme::tokens::radius::card())
                        .a11y(Role::Link, title.clone())
                        .debug_selector(move || format!("archive-row-{at}"))
                        .cursor_pointer()
                        .gap(px(space::ML))
                        .on_click(move |event: &ClickEvent, _, _| {
                            let modifiers = event.modifiers();
                            let mode = open_mode_for(
                                crate::keybindings::primary_held(&modifiers),
                                modifiers.shift,
                                modifiers.alt,
                                false,
                            );
                            open.open(&open_tab, mode);
                        })
                        .on_mouse_down(MouseButton::Middle, move |_, _, cx| {
                            cx.stop_propagation();
                            middle.open(&middle_tab, OpenMode::Background);
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(px(TIME_WIDTH))
                                .text_size(px(crate::primitives::tokens::type_size::small()))
                                .text_color(p.text_secondary)
                                .child(time_label(tab.archived_at)),
                        )
                        .child(render_favicon(&shown, 16., &p))
                        .child(
                            div()
                                .min_w_0()
                                .flex_shrink(1.)
                                .truncate()
                                .text_size(px(crate::primitives::tokens::type_size::body()))
                                .text_color(p.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .max_w(px(HOST_MAX_WIDTH))
                                .truncate()
                                .text_size(px(crate::primitives::tokens::type_size::small()))
                                .text_color(p.text_tertiary)
                                .child(SharedString::from(label)),
                        )
                        .child(
                            div()
                                .flex_none()
                                .ml_auto()
                                .debug_selector(move || format!("archive-remove-{at}"))
                                .child(
                                    IconButton::new(("archive-remove", at), Icon::XMark, &p)
                                        .size(icon_button::L)
                                        .glyph(icon_button::M.glyph)
                                        .tooltip("Remove from Archive", &p)
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            remove.forget(vec![removed.clone()], cx);
                                        }),
                                ),
                        ),
                ),
        )
        .into_any_element()
}
