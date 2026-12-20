use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::browsers::SignInBrowser;
use super::devtools_pipe::{DevtoolsPipe, PipeError};

const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const CLOSE_GRACE: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(150);
pub const LONGEST_SIGN_IN: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Done,
    Cancel,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Ending {
    Done,
    WindowClosed,
}

#[derive(Debug, thiserror::Error)]
pub enum SignInError {
    #[error(transparent)]
    Pipe(#[from] PipeError),
    #[error("couldn't make the sign-in profile: {0}")]
    Profile(std::io::Error),
    #[error("cancelled")]
    Cancelled,
    #[error("the sign-in window stayed open too long")]
    TimedOut,
}

pub struct Collected {
    pub cookies: Vec<Value>,
    pub ending: Ending,
}

pub fn launch_args(profile: &Path, url: &str) -> Vec<String> {
    vec![
        format!("--user-data-dir={}", profile.display()),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-sync".into(),
        "--use-mock-keychain".into(),
        "--window-size=520,760".into(),
        format!("--app={url}"),
    ]
}

pub fn page_targets_left(open: &mut Vec<String>, event: &Value) -> usize {
    let params = event.get("params").cloned().unwrap_or(Value::Null);
    match event.get("method").and_then(Value::as_str) {
        Some("Target.targetCreated") | Some("Target.targetInfoChanged") => {
            let info = &params["targetInfo"];
            if info["type"] == "page"
                && let Some(id) = info["targetId"].as_str()
                && !open.iter().any(|known| known == id)
            {
                open.push(id.to_owned());
            }
        }
        Some("Target.targetDestroyed") => {
            if let Some(id) = params["targetId"].as_str() {
                open.retain(|known| known != id);
            }
        }
        _ => {}
    }
    open.len()
}

struct ScratchProfile(PathBuf);

impl ScratchProfile {
    fn new() -> std::io::Result<Self> {
        let base = std::env::temp_dir();
        let dir = base.join(format!("ardia-sign-in-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(Self(dir))
    }
}

impl Drop for ScratchProfile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn run(
    browser: &SignInBrowser,
    url: &str,
    control: &Receiver<Control>,
) -> Result<Collected, SignInError> {
    let profile = ScratchProfile::new().map_err(SignInError::Profile)?;
    let mut pipe = DevtoolsPipe::launch(&browser.executable, &launch_args(&profile.0, url))?;
    pipe.call(
        "Target.setDiscoverTargets",
        json!({ "discover": true }),
        CALL_TIMEOUT,
    )?;
    let mut open = Vec::new();
    let mut seen_a_page = false;
    let started = Instant::now();
    let ending = loop {
        match control.try_recv() {
            Ok(Control::Done) => break Ending::Done,
            Ok(Control::Cancel) | Err(TryRecvError::Disconnected) => {
                pipe.close(CLOSE_GRACE);
                return Err(SignInError::Cancelled);
            }
            Err(TryRecvError::Empty) => {}
        }
        if started.elapsed() > LONGEST_SIGN_IN {
            pipe.close(CLOSE_GRACE);
            return Err(SignInError::TimedOut);
        }
        if let Some(event) = pipe.next_event(POLL)? {
            let left = page_targets_left(&mut open, &event);
            seen_a_page |= left > 0;
            if seen_a_page && left == 0 {
                break Ending::WindowClosed;
            }
        }
    };
    let reply = pipe.call("Storage.getCookies", json!({}), CALL_TIMEOUT)?;
    pipe.close(CLOSE_GRACE);
    let cookies = reply
        .get("cookies")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(Collected { cookies, ending })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn created(id: &str, kind: &str) -> Value {
        json!({ "method": "Target.targetCreated", "params": { "targetInfo": { "targetId": id, "type": kind } } })
    }

    #[test]
    fn closing_the_last_page_ends_the_sign_in() {
        let mut open = Vec::new();
        assert_eq!(page_targets_left(&mut open, &created("a", "page")), 1);
        assert_eq!(
            page_targets_left(&mut open, &created("w", "service_worker")),
            1
        );
        assert_eq!(page_targets_left(&mut open, &created("b", "page")), 2);
        assert_eq!(page_targets_left(&mut open, &created("a", "page")), 2);
        let destroyed =
            |id: &str| json!({ "method": "Target.targetDestroyed", "params": { "targetId": id } });
        assert_eq!(page_targets_left(&mut open, &destroyed("a")), 1);
        assert_eq!(page_targets_left(&mut open, &destroyed("b")), 0);
    }

    #[test]
    fn the_window_opens_on_the_page_in_a_throwaway_profile() {
        let args = launch_args(
            Path::new("/tmp/ardia-sign-in-x"),
            "https://example.com/login",
        );
        assert!(args.contains(&"--user-data-dir=/tmp/ardia-sign-in-x".to_owned()));
        assert!(args.contains(&"--app=https://example.com/login".to_owned()));
        assert!(args.contains(&"--use-mock-keychain".to_owned()));
    }
}
