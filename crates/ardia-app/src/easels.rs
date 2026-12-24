use std::sync::Arc;
use std::time::Duration;

use ardia_state::actions::Action;
use ardia_state::easels;
use ardia_state::{BrowserState, ProfileId, TabId};
use serde_json::{Value, json};

use crate::close_warnings::without_warnings;
use crate::coordinator::AppCoordinator;
use crate::reconcile::canonical_profile_folder;

const DEADLINE: Duration = Duration::from_secs(8);

fn remove_js(id: &str) -> String {
    format!(
        r#"let left = 100;
const look = () => {{
  const remove = globalThis.removeEasel;
  if (remove) {{
    remove({}).then(() => post("result", "true"), () => post("result", "false"));
  }} else if (left-- > 0) {{
    setTimeout(look, 50);
  }} else {{
    post("result", "false");
  }}
}};
look();"#,
        json!(id)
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
    async fn remove_easel(self: Arc<Self>, profile: ProfileId, id: &str) -> bool {
        let state = self.store().snapshot();
        let folder = canonical_profile_folder(&state, &profile);
        let js = remove_js(id);
        let live = easel_tabs(&state, &folder)
            .iter()
            .find_map(|tab| self.engine_tab(tab));
        if let Some(engine_tab) = live
            && self
                .evaluate_engine_tab(engine_tab, &js, Some(DEADLINE))
                .await
                == Some(Value::Bool(true))
        {
            return true;
        }
        let answer = crate::live::session::run_on_coordinator(
            Arc::clone(&self),
            profile.as_str().to_owned(),
            easels::HOME.to_owned(),
            js,
        )
        .await;
        if matches!(answer, Ok(Value::Bool(true))) {
            return true;
        }
        log::warn!("an easel wasn't deleted, so its tab stays open: {answer:?}");
        false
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
        let js = remove_js("0f3c2d1e-aaaa");
        assert!(crate::page_script::posts_its_result(&js), "{js}");
        assert!(crate::page_script::posts_only_strings(&js), "{js}");
    }
}
