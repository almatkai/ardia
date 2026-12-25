use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use ardia_state::closed::ClosedLists;
use ardia_state::store::Subscription;
use ardia_state::tab_archive::{self, ArchivedTab, TabArchive};
use ardia_state::{Action, BrowserState, DataDir, Interest, ProfileId, Topics};
use parking_lot::Mutex;

use crate::coordinator::AppCoordinator;

pub const SETTLE: Duration = Duration::from_millis(1500);

struct Seen {
    closed: Arc<ClosedLists>,
    profiles: Vec<ProfileId>,
}

impl Seen {
    fn of(state: &BrowserState) -> Seen {
        Seen {
            closed: Arc::clone(&state.closed),
            profiles: state.profiles.keys().cloned().collect(),
        }
    }
}

#[derive(Default)]
pub struct KeptArchive {
    kept: Mutex<Option<Arc<TabArchive>>>,
    seen: Mutex<Option<Seen>>,
    watch: Mutex<Option<Subscription>>,
    edits: Arc<AtomicU64>,
    unsaved: AtomicBool,
}

impl AppCoordinator {
    pub fn kept_archive(&self) -> Arc<TabArchive> {
        if let Some(kept) = self.tab_archive.kept.lock().as_ref() {
            return Arc::clone(kept);
        }
        let state = self.store().snapshot();
        let mut kept = self.tab_archive.kept.lock();
        Arc::clone(kept.get_or_insert_with(|| {
            let dir = self.config().data_dir.as_deref();
            Arc::new(
                dir.and_then(|dir| TabArchive::load(&DataDir::new(dir)))
                    .unwrap_or_else(|| {
                        let mut first = TabArchive::default();
                        first.add(tab_archive::closed_tabs(&state.closed));
                        first
                    }),
            )
        }))
    }

    fn change_archive(&self, edit: impl FnOnce(&mut TabArchive) -> bool) {
        self.kept_archive();
        {
            let mut kept = self.tab_archive.kept.lock();
            let mut next = kept.clone().unwrap_or_default();
            if !edit(Arc::make_mut(&mut next)) {
                return;
            }
            *kept = Some(next);
        }
        self.tab_archive.unsaved.store(true, Ordering::Release);
        self.settle_archive();
    }

    pub(crate) fn archive_tabs(&self, tabs: Vec<ArchivedTab>) {
        if !tabs.is_empty() {
            self.change_archive(|archive| {
                archive.add(tabs);
                true
            });
        }
    }

    pub(crate) fn forget_archived_tabs(&self, tabs: &[ArchivedTab]) {
        self.change_archive(|archive| archive.forget(tabs));
    }

    pub(crate) fn watch_closed_tabs(&self) {
        *self.tab_archive.seen.lock() = Some(Seen::of(&self.store().snapshot()));
        let me = self.weak();
        let watch = self.store().subscribe(
            Interest::Topics(Topics::CLOSED | Topics::PROFILES),
            move |update| {
                if let Some(me) = me.upgrade() {
                    me.archive_closed_in(&update.state);
                }
            },
        );
        *self.tab_archive.watch.lock() = Some(watch);
    }

    pub(crate) fn already_archived(&self, state: &BrowserState) {
        self.kept_archive();
        *self.tab_archive.seen.lock() = Some(Seen::of(state));
    }

    fn archive_closed_in(&self, state: &BrowserState) {
        let now = Seen::of(state);
        let (closed, gone) = {
            let mut seen = self.tab_archive.seen.lock();
            let Some(before) = seen.as_ref() else {
                *seen = Some(now);
                return;
            };
            let closed = if Arc::ptr_eq(&before.closed, &now.closed) {
                Vec::new()
            } else {
                tab_archive::newly_closed(&before.closed, &now.closed)
            };
            let gone: Vec<ProfileId> = before
                .profiles
                .iter()
                .filter(|profile| !now.profiles.contains(profile))
                .cloned()
                .collect();
            *seen = Some(now);
            (closed, gone)
        };
        self.archive_tabs(closed);
        for profile in gone {
            self.change_archive(|archive| archive.forget_profile(&profile));
        }
    }

    pub(crate) fn archive_follows(&self, action: &Action) {
        match action {
            Action::ClearHistory {
                profile,
                since,
                until,
            } => self.change_archive(|archive| archive.clear_between(profile, *since, *until)),
            Action::RemoveHistory { profile, url } => {
                self.change_archive(|archive| archive.remove(profile, std::slice::from_ref(url)))
            }
            Action::RemoveHistoryPages { profile, urls } => {
                self.change_archive(|archive| archive.remove(profile, urls))
            }
            Action::ClearRecentlyClosed { window } => {
                let state = self.store().snapshot();
                let gone = ardia_state::closed::recently_closed_to_clear(&state, window.as_ref());
                self.forget_archived_tabs(&tab_archive::tabs_of(&state.closed, &gone));
            }
            _ => {}
        }
    }

    pub(crate) fn save_tab_archive(&self) {
        if !self.tab_archive.unsaved.swap(false, Ordering::AcqRel) {
            return;
        }
        let Some(dir) = self.config().data_dir.as_deref() else {
            return;
        };
        if let Err(problem) = self.kept_archive().save(&DataDir::new(dir)) {
            log::warn!("the tab archive wasn't saved: {problem}");
        }
    }

    fn settle_archive(&self) {
        let edits = Arc::clone(&self.tab_archive.edits);
        let edit = edits.fetch_add(1, Ordering::AcqRel) + 1;
        let me = self.weak();
        crate::counted::schedule_under("ardia-tab-archive", SETTLE, move || {
            if edits.load(Ordering::Acquire) == edit
                && let Some(me) = me.upgrade()
            {
                me.save_tab_archive();
            }
        });
    }
}
