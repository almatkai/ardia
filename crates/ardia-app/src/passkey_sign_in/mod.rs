pub mod browsers;
pub mod cookies;
pub mod devtools_pipe;
pub mod session;

use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use ardia_state::windows::{Toast, ToastKind};
use ardia_state::{Action, BrowserState, ProfileId, TabId, WindowId};
use ardia_ui::HostCommand;
use ardia_ui::popovers::toast::{
    PASSKEY_SIGN_IN_ACTION, PASSKEY_SIGN_IN_CANCEL, PASSKEY_SIGN_IN_DONE,
};
use parking_lot::Mutex;
use serde_json::{Value, json};

use crate::coordinator::AppCoordinator;
use crate::menu_bridge::CommandOutcome;
use browsers::SignInBrowser;
use session::{Collected, Control, SignInError};

const ICON: &str = "person.badge.key";
const RESCAN_AFTER: Duration = Duration::from_secs(5 * 60);

struct Scan {
    browsers: Vec<SignInBrowser>,
    at: Instant,
}

struct Active {
    control: Sender<Control>,
    window: WindowId,
    toast: u64,
}

static SCAN: Mutex<Option<Scan>> = Mutex::new(None);
static SCANNING: Mutex<bool> = Mutex::new(false);
static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

pub fn installed() -> Vec<SignInBrowser> {
    SCAN.lock()
        .as_ref()
        .map(|scan| scan.browsers.clone())
        .unwrap_or_default()
}

pub fn chosen_in(state: &BrowserState) -> Option<SignInBrowser> {
    browsers::chosen(&state.settings.passkey_sign_in_browser, &installed()).cloned()
}

pub fn signs_in(url: &str) -> bool {
    url::Url::parse(url)
        .is_ok_and(|url| matches!(url.scheme(), "https" | "http") && url.host_str().is_some())
}

fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| url.to_owned())
}

fn toast(
    message: String,
    kind: ToastKind,
    action: Option<String>,
    expires_in: Option<i64>,
) -> Toast {
    let now = ardia_state::store::now_ms();
    Toast {
        id: ardia_state::windows::next_toast_id(),
        kind,
        message,
        action,
        icon: Some(ICON.to_owned()),
        created_at: now,
        expires_at: expires_in.map(|ms| now + ms),
    }
}

impl AppCoordinator {
    pub(crate) fn refresh_passkey_sign_in_browsers(&self) {
        let fresh = SCAN
            .lock()
            .as_ref()
            .is_some_and(|scan| scan.at.elapsed() < RESCAN_AFTER);
        if fresh {
            return;
        }
        {
            let mut scanning = SCANNING.lock();
            if *scanning {
                return;
            }
            *scanning = true;
        }
        let me = self.weak();
        let carried = crate::counted::carried();
        let spawned = std::thread::Builder::new()
            .name("ardia-passkey-browsers".into())
            .spawn(move || {
                let _counting = carried.enter();
                let browsers = browsers::installed();
                *SCAN.lock() = Some(Scan {
                    browsers,
                    at: Instant::now(),
                });
                *SCANNING.lock() = false;
                if let Some(coordinator) = me.upgrade() {
                    coordinator.post(|coordinator| coordinator.mark_dirty());
                }
            });
        if let Err(problem) = spawned {
            *SCANNING.lock() = false;
            log::warn!("couldn't look for passkey sign-in browsers: {problem}");
        }
    }

    pub(crate) fn passkey_sign_in_choices(&self) -> Vec<(String, String)> {
        self.refresh_passkey_sign_in_browsers();
        installed()
            .into_iter()
            .map(|browser| (browser.bundle_id, browser.name))
            .collect()
    }

    pub(crate) fn passkey_sign_in_browser_name(&self) -> Option<String> {
        self.refresh_passkey_sign_in_browsers();
        chosen_in(&self.store().snapshot()).map(|browser| browser.name)
    }

    pub(crate) fn sign_in_with_browser(&self, tab: &TabId) -> Result<CommandOutcome, String> {
        let state = self.store().snapshot();
        let page = state.tab(tab.as_str()).ok_or("there's no tab")?;
        if page.profile_id.is_incognito() {
            return Err("private windows don't take sign-ins from another browser".into());
        }
        if !signs_in(&page.url) {
            return Err("this page has no website to sign in to".into());
        }
        let Some(browser) = chosen_in(&state) else {
            self.refresh_passkey_sign_in_browsers();
            let _ = self.dispatch_quietly(Action::PushToast {
                window: page.window_id.clone(),
                toast: toast(
                    "No browser for passkey sign-in\nInstall Chrome, Brave or Edge, or pick one in Settings › Profiles › Passwords and autofill.".into(),
                    ToastKind::Error,
                    None,
                    Some(6_000),
                ),
            });
            return Ok(CommandOutcome::Ran);
        };
        if ACTIVE.lock().is_some() {
            return Err("a sign-in with another browser is already open".into());
        }
        let host = host_of(&page.url);
        let prompt = toast(
            format!(
                "Signing in with {name}\nFinish signing in to {host} in the {name} window, then click Done.",
                name = browser.name
            ),
            ToastKind::Info,
            Some(PASSKEY_SIGN_IN_ACTION.to_owned()),
            None,
        );
        let (control, controls) = std::sync::mpsc::channel();
        *ACTIVE.lock() = Some(Active {
            control,
            window: page.window_id.clone(),
            toast: prompt.id,
        });
        let _ = self.dispatch_quietly(Action::PushToast {
            window: page.window_id.clone(),
            toast: prompt,
        });
        ardia_telemetry::counts::count("passkey_sign_in_started");
        let me = self.weak();
        let url = page.url.clone();
        let tab = tab.clone();
        let profile = page.profile_id.clone();
        let window = page.window_id.clone();
        let carried = crate::counted::carried();
        let spawned = std::thread::Builder::new()
            .name("ardia-passkey-sign-in".into())
            .spawn(move || {
                let _counting = carried.enter();
                let result = session::run(&browser, &url, &controls);
                if let Some(coordinator) = me.upgrade() {
                    coordinator.post(move |coordinator| {
                        coordinator.finish_sign_in(result, browser, tab, profile, window, host);
                    });
                }
            });
        if let Err(problem) = spawned {
            ACTIVE.lock().take();
            return Err(format!("couldn't start the sign-in: {problem}"));
        }
        Ok(CommandOutcome::Ran)
    }

    pub(crate) fn passkey_sign_in_toast_command(&self, command: &str) -> bool {
        let control = match command {
            PASSKEY_SIGN_IN_DONE => Control::Done,
            PASSKEY_SIGN_IN_CANCEL => Control::Cancel,
            _ => return false,
        };
        if let Some(active) = ACTIVE.lock().as_ref() {
            let _ = active.control.send(control);
        }
        true
    }

    fn finish_sign_in(
        &self,
        result: Result<Collected, SignInError>,
        browser: SignInBrowser,
        tab: TabId,
        profile: ProfileId,
        window: WindowId,
        host: String,
    ) {
        if let Some(active) = ACTIVE.lock().take() {
            let _ = self.dispatch_quietly(Action::DismissToast {
                window: active.window,
                id: active.toast,
            });
        }
        let mut collected = match result {
            Ok(collected) => collected,
            Err(SignInError::Cancelled) => {
                ardia_telemetry::counts::count("passkey_sign_in_cancelled");
                return;
            }
            Err(problem) => {
                ardia_telemetry::counts::count("passkey_sign_in_failed");
                log::warn!("passkey sign-in with {} failed: {problem}", browser.name);
                self.tell(
                    &window,
                    format!("Couldn't sign in with {}\n{problem}", browser.name),
                    ToastKind::Error,
                );
                return;
            }
        };
        if collected.cookies.is_empty() {
            self.tell(
                &window,
                format!(
                    "Nothing came back from {}\nThe window closed before you signed in to {host}.",
                    browser.name
                ),
                ToastKind::Info,
            );
            return;
        }
        let (Some(engine), Some(dir)) = (self.engine(), self.service_profile_dir(&profile)) else {
            cookies::wipe(&mut collected.cookies);
            self.tell(
                &window,
                "Couldn't sign in\nThe profile closed.".into(),
                ToastKind::Error,
            );
            return;
        };
        let created = ardia_state::store::now_ms() as f64;
        let wire: Vec<Value> = collected
            .cookies
            .iter()
            .filter_map(|cookie| cookies::wire(cookie, created))
            .collect();
        let sites = cookies::sites_of(&collected.cookies);
        cookies::wipe(&mut collected.cookies);
        let consent = ardia_telemetry::counts::consent_in_scope();
        let me = self.weak();
        self.spawn(async move {
            let mut landed = 0;
            let mut failed = None;
            for batch in wire.chunks(cookies::BATCH) {
                let reply = ardia_engine::Services::new(engine.as_ref(), &dir).call_secret(
                    "ac_cookies_import",
                    json!({ "cookies": batch, "replaceOlder": true }),
                );
                match reply.await {
                    Ok(reply) => {
                        let count = |key: &str| reply.get(key).and_then(Value::as_u64).unwrap_or(0);
                        landed += count("imported") + count("replaced");
                    }
                    Err(problem) => {
                        failed = Some(problem.to_string());
                        break;
                    }
                }
            }
            let mut wire = wire;
            for entry in wire.iter_mut() {
                if let Some(Value::String(value)) = entry.get_mut("value") {
                    zeroize::Zeroize::zeroize(value);
                }
            }
            let Some(me) = me.upgrade() else {
                return;
            };
            if let Some(problem) = failed {
                ardia_telemetry::counts::add_for(consent.as_ref(), "passkey_sign_in_failed", 1);
                log::warn!("passkey sign-in cookies didn't land: {problem}");
                me.tell(
                    &window,
                    format!("Couldn't sign in with {}\n{problem}", browser.name),
                    ToastKind::Error,
                );
                return;
            }
            ardia_telemetry::counts::add_for(consent.as_ref(), "passkey_sign_in_finished", 1);
            ardia_telemetry::counts::add_for(consent.as_ref(), "passkey_sign_in_cookies", landed);
            me.send_reload(&tab);
            let sites = if sites == 1 {
                "1 site".to_owned()
            } else {
                format!("{sites} sites")
            };
            me.tell(
                &window,
                format!(
                    "Signed in to {host}\nBrought the sign-in back from {} for {sites}.",
                    browser.name
                ),
                ToastKind::Info,
            );
        });
    }

    fn tell(&self, window: &WindowId, message: String, kind: ToastKind) {
        let _ = self.dispatch_quietly(Action::PushToast {
            window: window.clone(),
            toast: toast(message, kind, None, Some(6_000)),
        });
    }

    fn send_reload(&self, tab: &TabId) {
        if self.store().snapshot().tab(tab.as_str()).is_some() {
            ardia_ui::UiHost::send(self, HostCommand::Reload(tab.clone(), false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_websites_sign_in() {
        assert!(signs_in("https://accounts.example.com/login"));
        assert!(signs_in("http://localhost:3000/"));
        assert!(!signs_in("ardia://settings"));
        assert!(!signs_in("file:///Users/me/page.html"));
        assert!(!signs_in("about:blank"));
    }
}
