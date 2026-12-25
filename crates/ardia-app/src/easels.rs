use std::sync::Arc;
use std::time::Duration;

use ardia_state::actions::Action;
use ardia_state::easels;
use ardia_state::{BrowserState, ProfileId, TabId};
use ardia_ui::host::EaselRow;
use futures::channel::oneshot;
use serde_json::{Value, json};

use crate::close_warnings::without_warnings;
use crate::coordinator::AppCoordinator;
use crate::reconcile::canonical_profile_folder;

const DEADLINE: Duration = Duration::from_secs(8);

const MAX_LISTED: usize = 5_000;
const MAX_NAME: usize = 120;

fn when_ready(name: &str, call: &str) -> String {
    format!(
        r#"let left = 100;
const look = () => {{
  const ask = globalThis.{name};
  if (ask) {{
    {call}
  }} else if (left-- > 0) {{
    setTimeout(look, 50);
  }} else {{
    post("result", "false");
  }}
}};
look();"#
    )
}

fn remove_js(id: &str) -> String {
    when_ready(
        "removeEasel",
        &format!(
            r#"ask({}).then(() => post("result", "true"), () => post("result", "false"));"#,
            json!(id)
        ),
    )
}

fn list_js() -> String {
    when_ready(
        "easelNames",
        r#"ask().then((easels) => post("result", JSON.stringify(easels)), () => post("result", "false"));"#,
    )
}

fn listed(answer: &Value) -> Option<Vec<EaselRow>> {
    Some(
        answer
            .as_array()?
            .iter()
            .filter_map(|row| {
                let id = row.get("id")?.as_str()?;
                easels::board_of(&easels::board_url(id))?;
                Some(EaselRow {
                    id: id.to_owned(),
                    name: ardia_state::tabs::single_line(row.get("name")?.as_str()?)
                        .chars()
                        .take(MAX_NAME)
                        .collect(),
                    updated_at: row.get("updatedAt")?.as_f64()? as i64,
                })
            })
            .take(MAX_LISTED)
            .collect(),
    )
}

fn easel_tabs(state: &BrowserState, folder: &str) -> Vec<TabId> {
    state
        .tabs
        .values()
        .filter(|tab| !tab.profile_id.is_incognito() && easels::is_page(&tab.url))
        .filter(|tab| canonical_profile_folder(state, &tab.profile_id) == folder)
        .map(|tab| tab.id.clone())
        .collect()
}

impl AppCoordinator {
    async fn ask_easels(
        self: Arc<Self>,
        profile: &ProfileId,
        js: String,
        answered: fn(&Value) -> bool,
    ) -> Option<Value> {
        let state = self.store().snapshot();
        let folder = canonical_profile_folder(&state, profile);
        let live = easel_tabs(&state, &folder)
            .iter()
            .find_map(|tab| self.engine_tab(tab));
        if let Some(engine_tab) = live
            && let Some(answer) = self
                .evaluate_engine_tab(engine_tab, &js, Some(DEADLINE))
                .await
                .filter(answered)
        {
            return Some(answer);
        }
        let answer = crate::live::session::run_on_coordinator(
            Arc::clone(&self),
            profile.as_str().to_owned(),
            easels::HOME.to_owned(),
            js,
        )
        .await;
        match answer {
            Ok(answer) if answered(&answer) => Some(answer),
            other => {
                log::warn!("the easels page didn't answer: {other:?}");
                None
            }
        }
    }

    async fn remove_easel(self: Arc<Self>, profile: ProfileId, id: &str) -> bool {
        self.ask_easels(&profile, remove_js(id), |answer| {
            *answer == Value::Bool(true)
        })
        .await
        .is_some()
    }

    pub(crate) fn list_easels(
        &self,
        profile: ProfileId,
    ) -> oneshot::Receiver<Option<Vec<EaselRow>>> {
        let (answer, reply) = oneshot::channel();
        let me = self.weak();
        self.spawn(async move {
            let easels = match me.upgrade().filter(|_| !profile.is_incognito()) {
                Some(me) => me
                    .ask_easels(&profile, list_js(), Value::is_array)
                    .await
                    .and_then(|answer| listed(&answer)),
                None => None,
            };
            let _ = answer.send(easels);
        });
        reply
    }

    pub(crate) async fn delete_closing_easel(self: &Arc<Self>, closing: &[TabId], close: Action) {
        let state = self.store().snapshot();
        let Some((profile, id)) = closing.iter().find_map(|tab| {
            let tab = state.tab(tab.as_str())?;
            Some((tab.profile_id.clone(), easels::board_of(&tab.url)?))
        }) else {
            return;
        };
        if Arc::clone(self).remove_easel(profile, id).await
            && let Err(problem) = without_warnings(|| self.dispatch_action(close))
        {
            log::debug!("the deleted easel's tab was already gone: {problem}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_script_answers_as_text() {
        for js in [remove_js("0f3c2d1e-aaaa"), list_js()] {
            assert!(crate::page_script::posts_its_result(&js), "{js}");
            assert!(crate::page_script::posts_only_strings(&js), "{js}");
        }
    }

    #[test]
    fn only_well_formed_easels_are_listed() {
        let id = "0f3c2d1e-aaaa-4bbb-8ccc-123456789abc";
        let rows = listed(&json!([
            { "id": id, "name": "Road\nmap", "updatedAt": 1_798_000_000_000_i64 },
            { "id": "../../x", "name": "Path", "updatedAt": 1 },
            { "id": id, "updatedAt": 1 },
            "text",
        ]))
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].name.as_str(), rows[0].updated_at),
            ("Road map", 1_798_000_000_000)
        );
        assert_eq!(listed(&json!(false)), None);
    }
}
