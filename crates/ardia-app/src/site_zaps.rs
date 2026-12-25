use std::time::Duration;

use ardia_engine::TabCommand;
use ardia_state::boosts::{covers, zaps};
use ardia_state::{BrowserState, TabId};
use ardia_ui::host::{PickAim, ZapSession};
use ardia_webkit::page::EVALUATE_TIMEOUT_MS;
use futures::channel::{mpsc, oneshot};
use futures::future::{Either, LocalBoxFuture, select};
use serde_json::{Value, json};

use crate::coordinator::AppCoordinator;

const PICKER: &str = include_str!("../assets/boosts/zap_picker.js");
const WEBKIT_WAIT_MS: u32 = EVALUATE_TIMEOUT_MS - 500;

pub fn session_name() -> String {
    format!("ardia.site.zap.{}", uuid::Uuid::new_v4().simple())
}

pub fn next_js(name: &str, wait_ms: u32) -> String {
    format!(
        r#"const zap = globalThis[Symbol.for({name})];
if (!zap) post("result", "{{\"kind\":\"left\"}}");
else zap.next({wait_ms}).then((reply) => post("result", JSON.stringify(reply)));"#,
        name = json!(name),
    )
}

pub fn start_js(name: &str, wait_ms: u32, aim: PickAim) -> String {
    format!(
        "{PICKER}\ninstallZapPicker({name}, {styling});\n{next}",
        name = json!(name),
        styling = aim == PickAim::Style,
        next = next_js(name, wait_ms),
    )
}

pub fn stop_js(name: &str) -> String {
    format!(
        r#"const key = Symbol.for({name});
globalThis[key]?.leave();
delete globalThis[key];
post("result", "null");"#,
        name = json!(name),
    )
}

pub fn zappable(state: &BrowserState, tab: &TabId, site: &str) -> bool {
    state
        .tab(tab.as_str())
        .is_some_and(|tab| !tab.profile_id.is_incognito() && covers(site, &tab.url))
}

impl AppCoordinator {
    pub(crate) fn zap_in(&self, tab: &TabId, site: &str, aim: PickAim) -> Option<ZapSession> {
        if !zappable(&self.store().snapshot(), tab, site) {
            return None;
        }
        let name = session_name();
        let first = self.ask_zap_picker(tab, |wait| start_js(&name, wait, aim))?;
        if let Some(engine) = self.engine()
            && let Some(page) = self.engine_tab(tab)
        {
            let _ = engine.tab_command(page, TabCommand::Focus);
        }
        ardia_telemetry::counts::count(match aim {
            PickAim::Hide => "boost_zap_starts",
            PickAim::Style => "boost_element_pick_starts",
        });
        let (picked, picks) = mpsc::unbounded();
        let (stop, stopped) = oneshot::channel();
        let me = self.weak();
        let tab = tab.clone();
        let site = site.to_owned();
        self.spawn(async move {
            let mut stopped = stopped;
            let mut reply = first;
            loop {
                let value = match select(reply, &mut stopped).await {
                    Either::Left((value, _)) => value,
                    Either::Right(_) => break,
                };
                let Some(me) = me.upgrade() else {
                    return;
                };
                if !zappable(&me.store().snapshot(), &tab, &site) {
                    break;
                }
                match zaps::read_reply(value.as_ref()) {
                    zaps::ZapReply::Picked(selector) => {
                        if picked.unbounded_send(selector).is_err() {
                            break;
                        }
                    }
                    zaps::ZapReply::Idle => {}
                    zaps::ZapReply::Left => break,
                    zaps::ZapReply::Refused => {
                        ardia_telemetry::counts::count("boost_zap_messages_refused");
                        break;
                    }
                }
                let Some(next) = me.ask_zap_picker(&tab, |wait| next_js(&name, wait)) else {
                    break;
                };
                reply = next;
            }
            drop(picked);
            let Some(me) = me.upgrade() else {
                return;
            };
            let cleared = me.evaluate_page(&tab, &stop_js(&name));
            drop(me);
            cleared.await;
        });
        Some(ZapSession::new(picks, stop))
    }

    fn ask_zap_picker(
        &self,
        tab: &TabId,
        script: impl FnOnce(u32) -> String,
    ) -> Option<LocalBoxFuture<'static, Option<Value>>> {
        if crate::webkit::page::has(tab) {
            let deadline = Duration::from_millis(EVALUATE_TIMEOUT_MS.into());
            return Some(self.evaluate_page_within(tab, &script(WEBKIT_WAIT_MS), deadline));
        }
        let page = self.engine_tab(tab)?;
        self.engine()?;
        Some(self.evaluate_engine_tab(page, &script(0), None))
    }
}

#[cfg(test)]
#[path = "site_zaps_tests.rs"]
mod tests;
