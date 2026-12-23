use crate::windows::BrowserWindow;
use crate::{Action, BrowserState, NewTab, WindowId};

pub const EXTENSION_ID: &str = "lklccinjdaocanlkpineagcgeglkhcab";
pub const HOME: &str = "chrome-extension://lklccinjdaocanlkpineagcgeglkhcab/easel.html";
pub const NEW: &str = "chrome-extension://lklccinjdaocanlkpineagcgeglkhcab/easel.html?new";

pub fn create(state: &BrowserState, window: &WindowId) -> Action {
    open(state, window, NEW)
}

pub fn show(state: &BrowserState, window: &WindowId) -> Action {
    let listed = state
        .window(window.as_str())
        .and_then(|shown| open_list(state, shown));
    match listed {
        Some(tab) => Action::ActivateTab { tab },
        None => open(state, window, HOME),
    }
}

fn open_list(state: &BrowserState, window: &BrowserWindow) -> Option<crate::TabId> {
    window
        .tab_ids
        .iter()
        .find(|id| {
            state
                .tab(id.as_str())
                .is_some_and(|tab| tab.profile_id == window.profile_id && tab.url == HOME)
        })
        .cloned()
}

fn open(state: &BrowserState, window: &WindowId, url: &str) -> Action {
    match state.active_tab(window.as_str()) {
        Some(active) if active.shows_new_tab() => Action::Navigate {
            tab: active.id.clone(),
            input: url.to_owned(),
        },
        _ => Action::NewTab {
            window: window.clone(),
            tab: NewTab {
                url: Some(url.to_owned()),
                ..NewTab::default()
            },
        },
    }
}
