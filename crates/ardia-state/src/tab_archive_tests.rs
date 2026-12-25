use super::*;
use crate::closed::{ClosedGroup, ClosedTab, ClosedWindow};
use crate::ids::WindowId;

fn work() -> ProfileId {
    ProfileId::new("p:work")
}

fn home() -> ProfileId {
    ProfileId::new("p:home")
}

fn page(profile: &ProfileId, url: &str, at: Millis) -> ArchivedTab {
    ArchivedTab::new(url, "Title", profile, at).unwrap()
}

fn urls(archive: &TabArchive, profile: &ProfileId) -> Vec<String> {
    archive
        .newest_first(profile)
        .map(|tab| tab.url.clone())
        .collect()
}

fn snapshot(url: &str, profile: &str) -> Value {
    json!({ "url": url, "title": "Title", "profileId": profile })
}

fn closed_tab(id: &str, url: &str, profile: &str, at: Millis) -> ClosedTab {
    serde_json::from_value(json!({
        "id": id,
        "tab": snapshot(url, profile),
        "windowId": "w",
        "index": 0,
        "closedAt": at,
    }))
    .unwrap()
}

#[test]
fn only_real_pages_outside_incognito_are_kept() {
    for url in ["", "about:blank", "ardia://newtab", "javascript:alert(1)"] {
        assert_eq!(ArchivedTab::new(url, "", &work(), 1), None, "{url}");
    }
    let private = ProfileId::incognito(&WindowId::new("w-1"), &work());
    assert_eq!(
        ArchivedTab::new("https://a.example/", "", &private, 1),
        None
    );
    let long = format!("https://a.example/{}", "a".repeat(MAX_URL_BYTES));
    assert_eq!(ArchivedTab::new(&long, "", &work(), 1), None);
    let titled = ArchivedTab::new("https://a.example/", " One\nTwo ", &work(), 1).unwrap();
    assert!(!titled.title.contains('\n'));
}

#[test]
fn a_page_is_listed_once_with_its_newest_time() {
    let mut archive = TabArchive::default();
    archive.add(vec![
        page(&work(), "https://a.example/", 1),
        page(&work(), "https://b.example/", 2),
        page(&home(), "https://a.example/", 3),
    ]);
    archive.add(vec![page(&work(), "https://a.example/", 9)]);
    assert_eq!(
        urls(&archive, &work()),
        ["https://a.example/", "https://b.example/"]
    );
    assert_eq!(urls(&archive, &home()), ["https://a.example/"]);
    assert_eq!(archive.len(), 3);
}

#[test]
fn the_oldest_pages_make_room() {
    let mut archive = TabArchive::default();
    archive.add(
        (0..MAX_TABS as Millis + 5)
            .map(|at| page(&work(), &format!("https://a.example/{at}"), at))
            .collect(),
    );
    assert_eq!(archive.len(), MAX_TABS);
    assert_eq!(
        urls(&archive, &work()).last().map(String::as_str),
        Some("https://a.example/5")
    );
}

#[test]
fn clearing_follows_the_profile_the_time_and_the_page() {
    let mut archive = TabArchive::default();
    archive.add(vec![
        page(&work(), "https://a.example/", 1),
        page(&work(), "https://b.example/", 5),
        page(&work(), "https://c.example/", 9),
        page(&home(), "https://b.example/", 5),
    ]);
    assert!(archive.clear_between(&work(), Some(5), 8));
    assert_eq!(
        urls(&archive, &work()),
        ["https://c.example/", "https://a.example/"]
    );
    assert!(archive.remove(&work(), &["https://c.example/".to_owned()]));
    assert!(!archive.remove(&work(), &["https://b.example/".to_owned()]));
    assert_eq!(urls(&archive, &home()), ["https://b.example/"]);
    assert!(archive.forget_profile(&home()));
    assert_eq!(archive.len(), 1);
}

#[test]
fn closed_tabs_windows_and_groups_are_found_once() {
    let mut before = ClosedLists::default();
    before
        .tabs
        .push(closed_tab("ct-1", "https://old.example/", "p:work", 1));
    let mut after = before.clone();
    after
        .cleaned_tabs
        .push(closed_tab("ct-2", "https://cleaned.example/", "p:work", 2));
    let window: ClosedWindow = serde_json::from_value(json!({
        "id": "cw-1",
        "window": {},
        "tabs": [snapshot("https://window.example/", "p:work")],
        "closedAt": 3,
    }))
    .unwrap();
    after.windows.push(window);
    let group: ClosedGroup = serde_json::from_value(json!({
        "id": "cg-1",
        "group": { "id": "g-1", "name": "Group" },
        "tabs": [snapshot("https://group.example/", "p:home")],
        "closedAt": 4,
    }))
    .unwrap();
    after.groups.push(group);
    let mut found: Vec<String> = newly_closed(&before, &after)
        .into_iter()
        .map(|tab| tab.url)
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "https://cleaned.example/",
            "https://group.example/",
            "https://window.example/"
        ]
    );
    assert!(newly_closed(&after, &after).is_empty());
    assert_eq!(closed_tabs(&after).len(), 4);
    let gone = [EntryId::new("cw-1")].into_iter().collect();
    let listed = tabs_of(&after, &gone);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].url, "https://window.example/");
}

#[test]
fn the_archive_survives_a_save_and_skips_bad_rows() {
    let folder = tempfile::tempdir().unwrap();
    let dir = DataDir::new(folder.path());
    assert_eq!(TabArchive::load(&dir), None);
    let mut archive = TabArchive::default();
    archive.add(vec![page(&work(), "https://a.example/", 1)]);
    archive.save(&dir).unwrap();
    assert_eq!(TabArchive::load(&dir), Some(archive));
    let doc = json!({ "tabs": [
        { "url": "javascript:alert(1)", "profileId": "p:work", "archivedAt": 1 },
        { "url": 5 },
        { "url": "https://b.example/", "profileId": "p:work", "archivedAt": 2 },
    ] });
    let read = TabArchive::from_value(doc.as_object().unwrap());
    assert_eq!(urls(&read, &work()), ["https://b.example/"]);
}
