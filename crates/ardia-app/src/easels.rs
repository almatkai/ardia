use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ardia_engine::{EngineTabId, PageMessage};
use ardia_state::actions::Action;
use ardia_state::easels::{self, Easel, EaselLists};
use ardia_state::{BrowserState, DataDir, ProfileId, TabId, WindowId};
use ardia_ui::host_data::HostTopics;
use parking_lot::Mutex;
use serde_json::{Value, json};

use crate::close_warnings::without_warnings;
use crate::coordinator::AppCoordinator;
use crate::reconcile::canonical_profile_folder;

pub(crate) const LISTED: &str = "easels";
const SETTLE: Duration = Duration::from_millis(600);
const DEADLINE: Duration = Duration::from_secs(8);

#[derive(Default)]
pub(crate) struct EaselBook {
    lists: Mutex<Option<EaselLists>>,
    unsaved: AtomicBool,
}

fn with_shelf(found: &str, missing: &str) -> String {
    format!(
        r#"let left = 100;
const look = () => {{
  const shelf = globalThis.ardiaEasels;
  if (shelf) {{
    {found}
  }} else if (left-- > 0) {{
    setTimeout(look, 50);
  }} else {{
    post("result", "{missing}");
  }}
}};
look();"#
    )
}

fn watch_js() -> String {
    with_shelf(
        &format!(
            r#"shelf.watch((list) => post({}, String(list)));
    post("result", "true");"#,
            json!(LISTED)
        ),
        "false",
    )
}

fn remove_js(id: &str) -> String {
    with_shelf(
        &format!(
            r#"shelf.remove({}).then((list) => post("result", String(list)), () => post("result", "null"));"#,
            json!(id)
        ),
        "null",
    )
}

fn tabs_in_folder(state: &BrowserState, folder: &str, wanted: impl Fn(&str) -> bool) -> Vec<TabId> {
    state
        .tabs
        .values()
        .filter(|tab| !tab.profile_id.is_incognito() && wanted(&tab.url))
        .filter(|tab| canonical_profile_folder(state, &tab.profile_id) == folder)
        .map(|tab| tab.id.clone())
        .collect()
}

impl AppCoordinator {
    fn with_easel_lists<R>(&self, act: impl FnOnce(&mut EaselLists) -> R) -> R {
        let mut lists = self.easel_book.lists.lock();
        act(lists.get_or_insert_with(|| {
            self.config()
                .data_dir
                .as_deref()
                .map(|dir| EaselLists::load(&DataDir::new(dir)))
                .unwrap_or_default()
        }))
    }

    pub(crate) fn listed_easels(&self, profile: &ProfileId) -> Arc<Vec<Easel>> {
        if profile.is_incognito() {
            return Arc::default();
        }
        let folder = canonical_profile_folder(&self.store().snapshot(), profile);
        self.with_easel_lists(|lists| lists.of(&folder))
    }

    fn keep_easel_list(&self, folder: &str, listed: Vec<Easel>) {
        if !self.with_easel_lists(|lists| lists.note(folder, listed)) {
            return;
        }
        self.easel_book.unsaved.store(true, Ordering::Release);
        self.signal.emit(HostTopics::EASELS);
        let me = self.weak();
        crate::counted::schedule_under("ardia-easel-lists", SETTLE, move || {
            if let Some(me) = me.upgrade() {
                me.save_easel_lists();
            }
        });
    }

    pub(crate) fn save_easel_lists(&self) {
        if !self.easel_book.unsaved.swap(false, Ordering::AcqRel) {
            return;
        }
        let Some(dir) = self.config().data_dir.as_deref() else {
            return;
        };
        if let Err(problem) = self.with_easel_lists(|lists| lists.save(&DataDir::new(dir))) {
            log::warn!("the list of easels wasn't saved: {problem}");
        }
    }

    pub(crate) fn follow_easels(&self, tab: &TabId, waiting_url: Option<&str>) {
        let state = self.store().snapshot();
        let Some(listed) = state.tab(tab.as_str()) else {
            return;
        };
        let url = waiting_url.unwrap_or(&listed.url);
        if listed.profile_id.is_incognito() || !easels::is_page(url) {
            return;
        }
        let Some(engine_tab) = self.engine_tab(tab) else {
            return;
        };
        let watching = self.evaluate_engine_tab(engine_tab, &watch_js(), Some(DEADLINE));
        self.spawn(async move {
            if watching.await != Some(Value::Bool(true)) {
                log::info!("an easel page didn't offer its list");
            }
        });
    }

    pub(crate) fn note_easels_listed(&self, tab: EngineTabId, message: &PageMessage) {
        if message.origin.as_deref() != Some(easels::ORIGIN) {
            return;
        }
        let Some(listed) = message.data().as_ref().and_then(easels::listed_in) else {
            return;
        };
        let state = self.store().snapshot();
        let Some(tab) = self
            .state_tab(tab)
            .and_then(|tab| state.tab(tab.as_str()))
            .filter(|tab| !tab.profile_id.is_incognito())
        else {
            return;
        };
        self.keep_easel_list(&canonical_profile_folder(&state, &tab.profile_id), listed);
    }

    async fn remove_easel(self: Arc<Self>, profile: ProfileId, id: String) -> bool {
        let state = self.store().snapshot();
        let folder = canonical_profile_folder(&state, &profile);
        let js = remove_js(&id);
        let live = tabs_in_folder(&state, &folder, easels::is_page)
            .iter()
            .find_map(|tab| self.engine_tab(tab));
        let mut answer = None;
        if let Some(engine_tab) = live {
            answer = self
                .evaluate_engine_tab(engine_tab, &js, Some(DEADLINE))
                .await;
        }
        if !answer.as_ref().is_some_and(Value::is_array) {
            answer = crate::live::session::run_on_coordinator(
                Arc::clone(&self),
                profile.as_str().to_owned(),
                easels::HOME.to_owned(),
                js,
            )
            .await
            .inspect_err(|problem| log::warn!("no page could delete the easel: {problem:?}"))
            .ok();
        }
        let Some(listed) = answer.as_ref().and_then(easels::listed_in) else {
            log::warn!("an easel wasn't deleted, so it stays in the list");
            return false;
        };
        self.keep_easel_list(&folder, listed);
        true
    }

    pub(crate) async fn delete_closing_easel(self: &Arc<Self>, closing: &[TabId], close: Action) {
        let state = self.store().snapshot();
        let Some((profile, id)) = closing.iter().find_map(|tab| {
            let tab = state.tab(tab.as_str())?;
            Some((
                tab.profile_id.clone(),
                easels::board_of(&tab.url)?.to_owned(),
            ))
        }) else {
            return;
        };
        if Arc::clone(self).remove_easel(profile, id).await
            && let Err(problem) = without_warnings(|| self.dispatch_action(close))
        {
            log::debug!("the deleted easel's tab was already gone: {problem}");
        }
    }

    pub(crate) fn delete_easel_asked_in(&self, window: &WindowId, id: &str) {
        let state = self.store().snapshot();
        let Some(profile) = state
            .window(window.as_str())
            .map(|window| window.profile_id.clone())
        else {
            return;
        };
        let Some(easel) = self
            .listed_easels(&profile)
            .iter()
            .find(|easel| easel.id == id)
            .cloned()
        else {
            return;
        };
        let answer = self.ask_in_window(
            window,
            ardia_ui::Confirmation {
                title: format!("Delete \u{201c}{}\u{201d}?", easel.name),
                message:
                    "Everything on it is deleted from this computer. You can\u{2019}t undo this."
                        .to_owned(),
                confirm: crate::close_warnings::EASEL_DELETE.to_owned(),
                destructive: true,
            },
        );
        let me = self.weak();
        self.spawn(async move {
            if answer.await != Ok(true) {
                return;
            }
            let Some(me) = me.upgrade() else {
                return;
            };
            if !Arc::clone(&me)
                .remove_easel(profile.clone(), easel.id.clone())
                .await
            {
                return;
            }
            let state = me.store().snapshot();
            let folder = canonical_profile_folder(&state, &profile);
            let tabs = tabs_in_folder(&state, &folder, |url| {
                easels::board_of(url) == Some(&easel.id)
            });
            if tabs.is_empty() {
                return;
            }
            if let Err(problem) = without_warnings(|| {
                me.dispatch_action(Action::CloseTabs {
                    tabs,
                    last_closes_window: false,
                })
            }) {
                log::debug!("the deleted easel's tab was already gone: {problem}");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_scripts_answer_as_text() {
        for js in [watch_js(), remove_js("0f3c2d1e-aaaa")] {
            assert!(crate::page_script::posts_its_result(&js), "{js}");
            assert!(crate::page_script::posts_only_strings(&js), "{js}");
        }
    }
}
