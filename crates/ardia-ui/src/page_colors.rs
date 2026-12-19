use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use ardia_state::BrowserState;
use ardia_state::TabId;
use ardia_state::windows::WindowKind;

pub const FIRST_LOOK: Duration = Duration::from_millis(600);
pub const SECOND_LOOK: Duration = Duration::from_millis(2400);

type Seen = (TabId, String, bool);

thread_local! {
    static WATCH: RefCell<HashMap<String, (Option<Seen>, u64)>> = RefCell::new(HashMap::new());
}

pub fn wanted(state: &BrowserState, window: &str) -> Option<TabId> {
    if !state.settings.page_color_theme {
        return None;
    }
    let w = state.window(window)?;
    if w.kind == WindowKind::Incognito || w.profile_id.is_incognito() {
        return None;
    }
    let tab = state.active_tab(window)?;
    if tab.url.is_empty() || tab.live.loading {
        return None;
    }
    let known = tab
        .live
        .page_palette
        .as_ref()
        .is_some_and(|palette| palette.url == tab.url);
    (!known).then(|| tab.id.clone())
}

pub fn settle_target(state: &BrowserState, window: &str) -> Option<(u64, TabId)> {
    let seen = state
        .active_tab(window)
        .map(|tab| (tab.id.clone(), tab.url.clone(), tab.live.loading));
    let changed = WATCH.with(|watch| {
        let mut watch = watch.borrow_mut();
        let entry = watch.entry(window.to_owned()).or_insert((None, 0));
        if entry.0 == seen {
            return None;
        }
        entry.0 = seen;
        entry.1 += 1;
        Some(entry.1)
    })?;
    wanted(state, window).map(|tab| (changed, tab))
}

pub fn settle_current(window: &str, generation: u64) -> bool {
    WATCH.with(|watch| {
        watch
            .borrow()
            .get(window)
            .is_some_and(|w| w.1 == generation)
    })
}

pub fn forget(window: &str) {
    WATCH.with(|watch| {
        watch.borrow_mut().remove(window);
    });
}

#[cfg(test)]
#[path = "page_colors_tests.rs"]
mod tests;
