use crate::windows::BrowserWindow;
use crate::{Action, BrowserState, NewTab, TabId, WindowId};

pub use ardia_omnibox::url::is_easel as is_page;

pub const EXTENSION_ID: &str = "lklccinjdaocanlkpineagcgeglkhcab";
pub const HOME: &str = ardia_omnibox::url::EASEL_PAGE;
pub const NEW: &str = "chrome-extension://lklccinjdaocanlkpineagcgeglkhcab/easel.html?new";

fn is_board_id(id: &str) -> bool {
    (8..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn board_of(url: &str) -> Option<&str> {
    let query = url.strip_prefix(HOME)?.strip_prefix('?')?;
    query
        .split('#')
        .next()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("id="))
        .filter(|id| is_board_id(id))
}

pub fn board_url(id: &str) -> String {
    format!("{HOME}?id={id}")
}

pub fn shown_elsewhere(state: &BrowserState, tab: &TabId) -> bool {
    let Some(closing) = state.tab(tab.as_str()) else {
        return false;
    };
    let Some(board) = board_of(&closing.url) else {
        return false;
    };
    let profile = state.engine_profile(&closing.profile_id);
    state.tabs.values().any(|other| {
        other.id != closing.id
            && board_of(&other.url) == Some(board)
            && state.engine_profile(&other.profile_id) == profile
    })
}

pub fn create(state: &BrowserState, window: &WindowId) -> Action {
    open(state, window, NEW)
}

pub fn show(state: &BrowserState, window: &WindowId) -> Action {
    let listed = state
        .window(window.as_str())
        .and_then(|shown| open_tab(state, shown, |url| url == HOME));
    match listed {
        Some(tab) => Action::ActivateTab { tab },
        None => open(state, window, HOME),
    }
}

fn open_tab(
    state: &BrowserState,
    window: &BrowserWindow,
    wanted: impl Fn(&str) -> bool,
) -> Option<TabId> {
    window
        .tab_ids
        .iter()
        .find(|id| {
            state
                .tab(id.as_str())
                .is_some_and(|tab| tab.profile_id == window.profile_id && wanted(&tab.url))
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

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0f3c2d1e-aaaa-4bbb-8ccc-123456789abc";

    #[test]
    fn only_a_board_address_names_an_easel() {
        assert_eq!(board_of(&board_url(ID)), Some(ID));
        assert_eq!(board_of(&format!("{HOME}?id={ID}#addLibrary=x")), Some(ID));
        for other in [
            HOME.to_owned(),
            NEW.to_owned(),
            format!("{HOME}?id=../../x"),
            format!("https://a.example/easel.html?id={ID}"),
        ] {
            assert_eq!(board_of(&other), None, "{other}");
        }
    }
}
