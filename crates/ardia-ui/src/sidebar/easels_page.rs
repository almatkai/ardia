use std::collections::HashMap;
use std::sync::Arc;

use ardia_state::easels::{self, Easel};
use ardia_state::model::EffectiveLayout;
use ardia_state::windows::{BrowserWindow, WindowKind};
use ardia_state::{BrowserState, ProfileId, TabId, WindowId};
use ardia_theme::layout::sidebar;
use gpui::{
    AnyElement, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
};

use super::{GLOW_ROOM, row_look, scroll_edge, sidebar_top_gap, space_title, tab_row};
use crate::msg::Msg;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::TabControl;
use crate::primitives::icons::{Icon, icon};
use crate::scale::px;
use crate::sidebar::pager::{paging, with_pager};
use crate::window::chrome::Chrome;

const LIST_TOP_ROOM: f32 = 4.0;

#[derive(Default)]
struct Place {
    open: bool,
    sliding: bool,
    seen: Option<TabId>,
}

crate::window::forget::window_state! {
    static PLACES: HashMap<String, Place>;
}

fn with_place<R>(window: &str, act: impl FnOnce(&mut Place) -> R) -> R {
    PLACES.with_borrow_mut(|places| act(places.entry(window.to_owned()).or_default()))
}

pub fn is_open(window: &str) -> bool {
    with_place(window, |place| place.open)
}

pub fn shown_or_leaving(window: &str) -> bool {
    let sliding = paging(window);
    with_place(window, |place| {
        place.sliding &= sliding;
        place.open || place.sliding
    })
}

pub fn listed(c: &Chrome) -> Arc<Vec<Easel>> {
    c.host.easels(&c.window.profile_id)
}

pub fn slot_shown(c: &Chrome) -> bool {
    if c.window.kind == WindowKind::Incognito || c.layout.layout == EffectiveLayout::TopStrip {
        return false;
    }
    let window = c.window.id.as_str();
    shown_or_leaving(window) || !listed(c).is_empty()
}

pub fn page_count(c: &Chrome, spaces: usize) -> usize {
    spaces + usize::from(slot_shown(c))
}

pub fn note_open(state: &BrowserState, window: &str) {
    let seen = state.active_tab(window).map(|tab| tab.id.clone());
    with_place(window, |place| {
        place.open = true;
        place.sliding = true;
        place.seen = seen;
    });
}

pub fn note_left(window: &str) -> bool {
    with_place(window, |place| {
        let was = std::mem::take(&mut place.open);
        place.sliding |= was;
        was
    })
}

pub fn open(
    state: &BrowserState,
    window_id: &WindowId,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let key = window_id.as_str();
    let Some(browser) = state.window(key) else {
        return;
    };
    let slot = ardia_state::people::space_order(state, &browser.profile_id).len();
    note_open(state, key);
    crate::sidebar::hover_card::interrupt(key, window, cx);
    crate::sidebar::strip_hover::interrupt(key, window);
    row_look::clear_hovered(key);
    with_pager(key, |pager| {
        pager.page_to(
            &browser.profile_id,
            slot,
            super::motion_clock::now(),
            !cx.reduce_motion(),
        )
    });
    window.refresh();
}

pub fn back_to_tabs(state: &BrowserState, window: &str, animate: bool) -> bool {
    let Some(browser) = state.window(window) else {
        return false;
    };
    if !note_left(window) {
        return false;
    }
    if let Some(index) = ardia_state::people::space_order(state, &browser.profile_id)
        .iter()
        .position(|space| *space == browser.profile_id)
    {
        with_pager(window, |pager| {
            pager.page_to(
                &browser.profile_id,
                index,
                super::motion_clock::now(),
                animate,
            )
        });
    }
    true
}

fn leaves_for(state: &BrowserState, active: Option<&TabId>, seen: Option<&TabId>) -> bool {
    if active == seen {
        return false;
    }
    let shows_easel = active
        .and_then(|tab| state.tab(tab.as_str()))
        .is_none_or(|tab| easels::is_page(&tab.url));
    let seen_closed = seen.is_some_and(|tab| state.tab(tab.as_str()).is_none());
    !shows_easel && !seen_closed
}

pub fn follow(
    state: &BrowserState,
    browser: &BrowserWindow,
    shown: &ProfileId,
    animate: bool,
) -> bool {
    let window = browser.id.as_str();
    if !is_open(window) {
        return false;
    }
    if browser.profile_id != *shown {
        return note_left(window);
    }
    let active = state.active_tab(window).map(|tab| &tab.id);
    let leaves = with_place(window, |place| {
        let leaves = leaves_for(state, active, place.seen.as_ref());
        place.seen = active.cloned();
        leaves
    });
    leaves && back_to_tabs(state, window, animate)
}

fn row(
    c: &Chrome,
    key: SharedString,
    label: SharedString,
    mark: Icon,
    active: bool,
) -> gpui::Stateful<gpui::Div> {
    let window = c.window.id.as_str().to_owned();
    let hovered = row_look::is_hovered(&window, &key);
    let redraw = crate::window::panes::redraw_part();
    let glow = if active && !row_look::quiet(c) {
        row_look::selected_glow(c)
    } else {
        Vec::new()
    };
    let ink = row_look::title_color(c, active);
    let press_window = window.clone();
    let item = key.clone();
    TabControl::action(
        key,
        label.clone(),
        sidebar::row_height(),
        row_look::chrome_radius(),
    )
    .a11y_toggled(active)
    .relative()
    .flex_none()
    .map(|row| TabControl::content_inset(row, sidebar::ROW_CONTENT_LEFT, row_look::close_inset()))
    .gap(px(tab_row::TITLE_GAP))
    .map(|row| {
        tab_row::paint_row(
            row,
            row_look::row_fill(c, active, false),
            glow,
            !active,
            Some(hovered),
        )
    })
    .on_hover(move |hovered, window_handle, cx| {
        row_look::set_hovered(&window, &item, *hovered, redraw, window_handle, cx)
    })
    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
        crate::sidebar::hover_card::dismiss(&press_window, window, cx)
    })
    .child(
        div()
            .flex_none()
            .size(px(row_look::icon_size(c)))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(mark, row_look::icon_size(c) - 2.0, ink)),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(row_look::title_size(c)))
            .text_color(ink)
            .child(label),
    )
}

fn easel_row(c: &Chrome, easel: &Easel, shown: Option<&str>) -> AnyElement {
    let key = SharedString::from(format!("easel-row:{}", easel.id));
    let name = SharedString::from(match easel.name.trim() {
        "" => crate::i18n::t("Untitled Easel").to_string(),
        name => name.to_owned(),
    });
    let hovered = row_look::is_hovered(c.window.id.as_str(), &key);
    let host = Arc::clone(c.host);
    let (window, id) = (c.window.id.clone(), easel.id.clone());
    let emit = c.emit.clone();
    let store = c.host.store().clone();
    let (open_window, open_id) = (window.clone(), id.clone());
    row(c, key, name, Icon::Paintbrush, shown == Some(&easel.id))
        .debug_selector({
            let id = easel.id.clone();
            move || format!("easel-row:{id}")
        })
        .on_click(move |_, window, cx| {
            let action = easels::open_board(&store.snapshot(), &open_window, &open_id);
            emit.send(Msg::Store(action), window, cx);
        })
        .when(hovered, |this| {
            this.child(
                row_look::close_button(
                    SharedString::from(format!("easel-delete:{}", easel.id)),
                    Icon::Trash,
                    crate::i18n::t("Delete Easel"),
                    c.p,
                )
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    host.delete_easel(&window, &id);
                }),
            )
        })
        .into_any_element()
}

fn title(c: &Chrome) -> AnyElement {
    let p = *c.p;
    let height = sidebar::row_height();
    let lead = row_look::icon_size(c);
    let name = crate::i18n::t("Easels");
    div()
        .id("sidebar-easels-title")
        .debug_selector(|| "sidebar-easels-title".into())
        .a11y_raw(Role::Heading, name)
        .flex_none()
        .h(px(height))
        .pl(px(sidebar::ROW_CONTENT_LEFT))
        .pr(px(sidebar::ROW_TRAILING))
        .rounded(px(sidebar::row_radius(height)))
        .bg(p.tab_hover.opacity(0.5))
        .flex()
        .items_center()
        .gap(px(space_title::TITLE_GAP))
        .child(
            div()
                .flex_none()
                .size(px(lead))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(Icon::Paintbrush, lead - 2.0, p.text)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(row_look::title_size(c)))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(name),
        )
        .into_any_element()
}

pub(super) fn page(c: &Chrome) -> AnyElement {
    let easels = listed(c);
    let shown = c.active.and_then(|tab| easels::board_of(&tab.url));
    let handle = scroll_edge::handle(&format!("{}:easels", c.window.id));
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(div().flex_none().h(px(sidebar_top_gap(c).max(0.0))))
        .child(title(c))
        .child(div().flex_none().h(px(space_title::TITLE_TO_ROWS)))
        .child(
            row(
                c,
                "easels-new".into(),
                crate::i18n::t("New Easel").into(),
                Icon::Plus,
                false,
            )
            .debug_selector(|| "easels-new".into())
            .on_click(c.emit.click(Msg::command("newEasel"))),
        )
        .child(
            div()
                .id("sidebar-easels-list")
                .debug_selector(|| "sidebar-easels-list".into())
                .flex_1()
                .min_h_0()
                .mx(px(-sidebar::INSET - GLOW_ROOM))
                .px(px(sidebar::INSET + GLOW_ROOM))
                .mt(px(-LIST_TOP_ROOM))
                .pt(px(LIST_TOP_ROOM))
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&handle)
                .children(easels.iter().map(|easel| easel_row(c, easel, shown))),
        )
        .into_any_element()
}
