use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::persistence::documents::{DocRead, read_versioned, write_versioned};
use crate::persistence::{DataDir, PersistError};
use crate::windows::BrowserWindow;
use crate::{Action, BrowserState, NewTab, TabId, WindowId};

pub use ardia_omnibox::url::is_easel as is_page;

pub const EXTENSION_ID: &str = "lklccinjdaocanlkpineagcgeglkhcab";
pub const HOME: &str = ardia_omnibox::url::EASEL_PAGE;
pub const NEW: &str = "chrome-extension://lklccinjdaocanlkpineagcgeglkhcab/easel.html?new";

pub const ORIGIN: &str = "chrome-extension://lklccinjdaocanlkpineagcgeglkhcab";
pub const DOCUMENT: &str = "easels.json";
pub const VERSION: u64 = 1;
pub const MOST_LISTED: usize = 400;
const MOST_NAME_CHARS: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Easel {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EaselLists {
    folders: BTreeMap<String, Arc<Vec<Easel>>>,
}

impl EaselLists {
    pub fn of(&self, folder: &str) -> Arc<Vec<Easel>> {
        self.folders.get(folder).cloned().unwrap_or_default()
    }

    pub fn note(&mut self, folder: &str, easels: Vec<Easel>) -> bool {
        if *self.of(folder) == easels {
            return false;
        }
        if easels.is_empty() {
            self.folders.remove(folder);
        } else {
            self.folders.insert(folder.to_owned(), Arc::new(easels));
        }
        true
    }

    pub fn load(dir: &DataDir) -> Self {
        let DocRead::Usable { doc, .. } = read_versioned(dir, DOCUMENT, "version", VERSION) else {
            return Self::default();
        };
        let mut lists = Self::default();
        for (folder, listed) in doc
            .get("profiles")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            lists.note(folder, listed_in(listed).unwrap_or_default());
        }
        lists
    }

    pub fn save(&self, dir: &DataDir) -> Result<bool, PersistError> {
        let profiles: BTreeMap<_, _> = self
            .folders
            .iter()
            .map(|(folder, easels)| (folder, easels.as_ref()))
            .collect();
        write_versioned(
            dir,
            DOCUMENT,
            "version",
            VERSION,
            json!({ "version": VERSION, "profiles": profiles }),
        )
    }
}

pub fn listed_in(value: &Value) -> Option<Vec<Easel>> {
    let easels = value
        .as_array()?
        .iter()
        .take(MOST_LISTED)
        .filter_map(|listed| serde_json::from_value::<Easel>(listed.clone()).ok())
        .filter(|easel| is_board_id(&easel.id))
        .map(|easel| Easel {
            name: easel.name.chars().take(MOST_NAME_CHARS).collect(),
            ..easel
        })
        .collect();
    Some(easels)
}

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

pub fn open_board(state: &BrowserState, window: &WindowId, id: &str) -> Action {
    let shown = state
        .window(window.as_str())
        .and_then(|shown| open_tab(state, shown, |url| board_of(url) == Some(id)));
    match shown {
        Some(tab) => Action::ActivateTab { tab },
        None => open(state, window, &board_url(id)),
    }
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

    #[test]
    fn a_list_from_the_page_keeps_only_well_formed_easels() {
        let listed = listed_in(&json!([
            { "id": ID, "name": "x".repeat(500) },
            { "id": "\"><script>", "name": "bad" },
            { "id": ID },
            7,
        ]))
        .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name.len(), MOST_NAME_CHARS);
        assert_eq!(listed_in(&json!({ "id": ID })), None);
    }

    #[test]
    fn lists_survive_a_restart_for_each_profile() {
        let folder = tempfile::tempdir().unwrap();
        let dir = DataDir::new(folder.path());
        let easel = Easel {
            id: ID.to_owned(),
            name: "Trip".to_owned(),
        };
        let mut lists = EaselLists::default();
        assert!(lists.note("Default", vec![easel.clone()]));
        assert!(!lists.note("Default", vec![easel.clone()]));
        assert!(lists.note("Work", vec![easel.clone()]));
        assert!(lists.note("Work", Vec::new()));
        lists.save(&dir).unwrap();
        let loaded = EaselLists::load(&dir);
        assert_eq!(loaded, lists);
        assert_eq!(*loaded.of("Default"), vec![easel]);
        assert!(loaded.of("Work").is_empty());
    }
}
