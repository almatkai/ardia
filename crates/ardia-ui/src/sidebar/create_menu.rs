use ardia_state::people::person_of;
use ardia_state::shortcuts::Platform;
use ardia_state::splits::SplitSide;
use ardia_state::windows::{BrowserWindow, WindowKind};
use ardia_state::{Action, BrowserState, NewTab};
use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
};

use crate::keybindings::hint;
use crate::msg::{MenuTarget, Msg};
use crate::popovers::context_menu::{MenuEntry, MenuItem, sections};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::tooltip;
use crate::primitives::icons::{Icon, icon};
use crate::profiles::layer::PeopleMsg;
use crate::scale::px;
use crate::sidebar::header::{DOWNLOADS_GLYPH, DOWNLOADS_SIZE};
use crate::window::caption_buttons::platform;
use crate::window::chrome::Chrome;

pub fn shown(c: &Chrome) -> bool {
    !crate::sidebar::header::minimal_parts_hidden(c)
}

pub const NEW_BOOST: &str = "editBoost";

pub fn menu(state: &BrowserState, window: &BrowserWindow) -> Vec<MenuEntry> {
    let tab = state.active_tab(window.id.as_str());
    let active = tab.is_some();
    let boostable = tab.is_some_and(|tab| ardia_state::boosts::site_of(&tab.url).is_some());
    let incognito = window.kind == WindowKind::Incognito;
    let mut first: Vec<MenuEntry> = person_of(state, &window.profile_id)
        .filter(|_| !incognito)
        .map(|person| {
            vec![
                MenuItem::new("create:newSpace", "New Space…")
                    .icon(Icon::Plus)
                    .msg(Msg::People(PeopleMsg::CreateSpace(person.key)))
                    .entry(),
                MenuItem::new("create:newProfile", "New Profile…")
                    .icon(Icon::Person)
                    .msg(Msg::People(PeopleMsg::CreatePerson))
                    .entry(),
            ]
        })
        .unwrap_or_default();
    first.push(
        MenuItem::new("create:newFolder", "New Folder")
            .icon(Icon::Folder)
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
    );
    let mut tabs = Vec::new();
    if !incognito {
        tabs.push(
            MenuItem::new("create:newBoost", "New Boost")
                .icon(Icon::WandStars)
                .enabled(boostable)
                .shortcut(hint(state, NEW_BOOST))
                .msg(Msg::command(NEW_BOOST))
                .entry(),
        );
        tabs.push(
            MenuItem::new("create:newEasel", "New Easel")
                .icon(Icon::Paintbrush)
                .shortcut(hint(state, "newEasel"))
                .msg(Msg::command("newEasel"))
                .entry(),
        );
    }
    tabs.push(
        MenuItem::new("create:newSplit", "New Split")
            .icon(Icon::Split)
            .enabled(active)
            .shortcut(hint(state, "openSplitPane"))
            .msg(Msg::Store(Action::OpenSplitPane {
                window: window.id.clone(),
                side: SplitSide::Right,
                url: None,
            }))
            .entry(),
    );
    tabs.push(
        MenuItem::new("create:newTab", "New Tab")
            .icon(Icon::Plus)
            .shortcut(hint(state, "newTab"))
            .msg(Msg::command("newTab"))
            .entry(),
    );
    let windows = vec![
        MenuItem::new("create:newWindow", "New Window")
            .icon(Icon::Window)
            .shortcut(hint(state, "newWindow"))
            .msg(Msg::command("newWindow"))
            .entry(),
        MenuItem::new("create:newIncognitoWindow", "New Incognito Window")
            .icon(Icon::Incognito)
            .shortcut(hint(state, "newIncognitoWindow"))
            .msg(Msg::command("newIncognitoWindow"))
            .entry(),
    ];
    let mut entries = sections(vec![first, tabs, windows]);
    if platform() == Platform::Windows {
        entries.push(MenuEntry::Separator);
        entries.extend(crate::sidebar::app_menu::beyond_new(state, window));
    }
    entries
}

pub fn button(c: &Chrome) -> AnyElement {
    let p = *c.p;
    let open = matches!(c.ui.menu, Some((MenuTarget::Create, _)));
    div()
        .id("sidebar-create")
        .debug_selector(|| "sidebar-create".into())
        .a11y(Role::Button, crate::i18n::t("Create"))
        .flex_none()
        .size(px(DOWNLOADS_SIZE))
        .rounded(px(ardia_theme::tokens::radius::toolbar()))
        .flex()
        .items_center()
        .justify_center()
        .when(open, |this| this.bg(p.toolbar_pressed))
        .hover(move |style| style.bg(p.toolbar_hover))
        .active(move |style| style.bg(p.toolbar_pressed))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_click({
            let emit = c.emit.clone();
            move |event, window, cx| {
                emit.send(
                    Msg::Menu(Some((MenuTarget::Create, event.position()))),
                    window,
                    cx,
                )
            }
        })
        .when(!open, |this| {
            this.tooltip(tooltip(crate::i18n::t("Create").into(), c.p))
        })
        .child(icon(Icon::Plus, DOWNLOADS_GLYPH, p.downloads_tint))
        .into_any_element()
}
