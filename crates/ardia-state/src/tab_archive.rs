use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::closed::ClosedLists;
use crate::ids::{EntryId, ProfileId};
use crate::model::Millis;
use crate::persistence::documents::{DocRead, read_versioned, write_versioned};
use crate::persistence::{DataDir, PersistError};
use crate::tabs::TabSnapshot;

pub const DOCUMENT: &str = "archive.json";
pub const VERSION: u64 = 1;
pub const MAX_TABS: usize = 5000;
pub const MAX_URL_BYTES: usize = 4096;
pub const MAX_TITLE_CHARS: usize = 300;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivedTab {
    pub url: String,
    #[serde(default)]
    pub title: String,
    pub profile_id: ProfileId,
    pub archived_at: Millis,
}

impl ArchivedTab {
    pub fn new(url: &str, title: &str, profile: &ProfileId, at: Millis) -> Option<ArchivedTab> {
        let url = url.trim();
        if profile.is_incognito() || url.len() > MAX_URL_BYTES || !keeps(url) {
            return None;
        }
        Some(ArchivedTab {
            url: url.to_owned(),
            title: crate::tabs::single_line(title.trim())
                .chars()
                .take(MAX_TITLE_CHARS)
                .collect(),
            profile_id: profile.clone(),
            archived_at: at,
        })
    }

    fn of(snapshot: &TabSnapshot, at: Millis) -> Option<ArchivedTab> {
        let title = snapshot
            .custom_title
            .as_deref()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or(&snapshot.title);
        ArchivedTab::new(&snapshot.url, title, &snapshot.profile_id, at)
    }

    fn page(&self) -> (&str, &str) {
        (self.profile_id.as_str(), &self.url)
    }
}

fn keeps(url: &str) -> bool {
    ["http://", "https://", "file://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabArchive {
    tabs: Vec<ArchivedTab>,
}

impl TabArchive {
    pub fn from_value(doc: &Map<String, Value>) -> TabArchive {
        let mut archive = TabArchive::default();
        archive.add(
            doc.get("tabs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|row| ArchivedTab::deserialize(row).ok())
                .filter_map(|tab| {
                    ArchivedTab::new(&tab.url, &tab.title, &tab.profile_id, tab.archived_at)
                })
                .collect(),
        );
        archive
    }

    pub fn to_value(&self) -> Value {
        json!({ "tabs": self.tabs })
    }

    pub fn load(dir: &DataDir) -> Option<TabArchive> {
        match read_versioned(dir, DOCUMENT, "version", VERSION) {
            DocRead::Usable { doc, .. } => Some(TabArchive::from_value(&doc)),
            DocRead::Missing => None,
            _ => Some(TabArchive::default()),
        }
    }

    pub fn save(&self, dir: &DataDir) -> Result<bool, PersistError> {
        write_versioned(dir, DOCUMENT, "version", VERSION, self.to_value())
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn newest_first<'a>(
        &'a self,
        profile: &'a ProfileId,
    ) -> impl Iterator<Item = &'a ArchivedTab> {
        self.tabs
            .iter()
            .rev()
            .filter(move |tab| tab.profile_id == *profile)
    }

    pub fn add(&mut self, tabs: Vec<ArchivedTab>) -> usize {
        let before = self.tabs.len();
        let mut joined = std::mem::take(&mut self.tabs);
        joined.extend(tabs);
        joined.sort_by_key(|tab| tab.archived_at);
        let mut seen = HashSet::new();
        let mut kept: Vec<ArchivedTab> = joined
            .into_iter()
            .rev()
            .filter(|tab| seen.insert((tab.profile_id.clone(), tab.url.clone())))
            .take(MAX_TABS)
            .collect();
        kept.reverse();
        self.tabs = kept;
        self.tabs.len().saturating_sub(before)
    }

    pub fn forget(&mut self, tabs: &[ArchivedTab]) -> bool {
        let gone: HashSet<(&str, &str)> = tabs.iter().map(ArchivedTab::page).collect();
        self.keep_only(|tab| !gone.contains(&tab.page()))
    }

    pub fn remove(&mut self, profile: &ProfileId, urls: &[String]) -> bool {
        let urls: HashSet<&str> = urls.iter().map(|url| url.trim()).collect();
        self.keep_only(|tab| tab.profile_id != *profile || !urls.contains(tab.url.as_str()))
    }

    pub fn clear_between(
        &mut self,
        profile: &ProfileId,
        since: Option<Millis>,
        until: Millis,
    ) -> bool {
        let since = since.unwrap_or(Millis::MIN);
        self.keep_only(|tab| {
            tab.profile_id != *profile || tab.archived_at < since || tab.archived_at > until
        })
    }

    pub fn forget_profile(&mut self, profile: &ProfileId) -> bool {
        self.keep_only(|tab| tab.profile_id != *profile)
    }

    fn keep_only(&mut self, keep: impl Fn(&ArchivedTab) -> bool) -> bool {
        let before = self.tabs.len();
        self.tabs.retain(keep);
        self.tabs.len() != before
    }
}

fn entries(closed: &ClosedLists) -> impl Iterator<Item = (&str, Millis, Vec<&TabSnapshot>)> {
    closed
        .tabs
        .iter()
        .chain(&closed.cleaned_tabs)
        .map(|entry| (entry.id.as_str(), entry.closed_at, vec![&entry.tab]))
        .chain(closed.windows.iter().map(|entry| {
            let tabs = entry.tabs.iter().map(|tab| &tab.snapshot).collect();
            (entry.id.as_str(), entry.closed_at, tabs)
        }))
        .chain(
            closed
                .groups
                .iter()
                .chain(&closed.deleted_groups)
                .map(|entry| {
                    (
                        entry.id.as_str(),
                        entry.closed_at,
                        entry.tabs.iter().collect(),
                    )
                }),
        )
}

fn pages(closed: &ClosedLists, wanted: impl Fn(&str) -> bool) -> Vec<ArchivedTab> {
    entries(closed)
        .filter(|(id, _, _)| wanted(id))
        .flat_map(|(_, at, tabs)| {
            tabs.into_iter()
                .filter_map(move |tab| ArchivedTab::of(tab, at))
        })
        .collect()
}

pub fn closed_tabs(closed: &ClosedLists) -> Vec<ArchivedTab> {
    pages(closed, |_| true)
}

pub fn tabs_of(closed: &ClosedLists, ids: &HashSet<EntryId>) -> Vec<ArchivedTab> {
    let ids: HashSet<&str> = ids.iter().map(EntryId::as_str).collect();
    pages(closed, |id| ids.contains(id))
}

pub fn newly_closed(before: &ClosedLists, after: &ClosedLists) -> Vec<ArchivedTab> {
    let known: HashSet<&str> = entries(before).map(|(id, _, _)| id).collect();
    pages(after, |id| !known.contains(id))
}

#[cfg(test)]
#[path = "tab_archive_tests.rs"]
mod tests;
