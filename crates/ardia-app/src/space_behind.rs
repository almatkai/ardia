use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ardia_state::store::Subscription;
use ardia_state::{BrowserState, Interest, ProfileId, TabId, Topics};
use ardia_theme::WindowTreatment;
use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use parking_lot::Mutex;
use serde_json::{Value, json};

use crate::coordinator::AppCoordinator;

const PAINTER: &str = include_str!("../assets/boosts/space_behind.js");
const CHECK: &str =
    r#"post("result", String(Boolean(globalThis[Symbol.for("ardia.space.behind")])));"#;
const SIZE: [f32; 2] = [1600.0, 1000.0];
const QUALITY: u8 = 84;
const PUSH_DEADLINE: Duration = Duration::from_secs(4);

#[derive(Clone, PartialEq)]
struct Look {
    treatment: WindowTreatment,
    photo: Option<PathBuf>,
}

struct Drawn {
    look: Look,
    id: u64,
    script: Arc<str>,
}

#[derive(Default)]
struct Kept {
    drawn: HashMap<ProfileId, Drawn>,
    drawing: HashSet<ProfileId>,
    shown: HashMap<TabId, u64>,
    checking: HashMap<TabId, bool>,
    last_id: u64,
}

#[derive(Default)]
pub struct SpaceBehind {
    kept: Mutex<Kept>,
    watch: Mutex<Option<Subscription>>,
}

fn says_missing(answer: &Value) -> bool {
    *answer == false || answer == "false"
}

fn script(picture: Value) -> String {
    format!(
        "({})({picture});\npost(\"result\", \"true\");",
        PAINTER.trim()
    )
}

fn encoded(look: &Look) -> Option<String> {
    let drawn = ardia_ui::space_picture::draw(&look.treatment, look.photo.as_deref(), SIZE);
    let mut bytes = Cursor::new(Vec::new());
    JpegEncoder::new_with_quality(&mut bytes, QUALITY)
        .encode_image(&image::DynamicImage::ImageRgba8(drawn).into_rgb8())
        .ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(bytes.into_inner()))
}

impl AppCoordinator {
    pub(crate) fn watch_space_behind(&self) {
        let me = self.weak();
        let watch = self.store().subscribe(
            Interest::Topics(Topics::PROFILES | Topics::SETTINGS),
            move |_| {
                if let Some(me) = me.upgrade() {
                    me.post(|me| me.refresh_space_behind());
                }
            },
        );
        *self.space_behind.watch.lock() = Some(watch);
    }

    pub(crate) fn refresh_space_behind(&self) {
        let state = self.store().snapshot();
        {
            let mut kept = self.space_behind.kept.lock();
            kept.shown
                .retain(|tab, _| state.tab(tab.as_str()).is_some());
        }
        for tab in state.tabs.values() {
            self.show_space_behind_in(&state, &tab.id);
        }
    }

    pub(crate) fn show_space_behind(&self, tab: &TabId) {
        self.show_space_behind_in(&self.store().snapshot(), tab);
    }

    pub(crate) fn space_behind_document_changed(&self, tab: &TabId) {
        self.space_behind.kept.lock().shown.remove(tab);
        self.show_space_behind(tab);
    }

    pub(crate) fn space_behind_page_loaded(&self, tab: &TabId) {
        self.show_space_behind(tab);
        self.check_space_behind(tab);
    }

    pub(crate) fn check_space_behind(&self, tab: &TabId) {
        {
            let mut kept = self.space_behind.kept.lock();
            if !kept.shown.contains_key(tab) {
                return;
            }
            if let Some(again) = kept.checking.get_mut(tab) {
                *again = true;
                return;
            }
            kept.checking.insert(tab.clone(), false);
        }
        let answer = self.evaluate_page_within(tab, CHECK, PUSH_DEADLINE);
        let me = self.weak();
        let tab = tab.clone();
        self.spawn(async move {
            let missing = answer.await.is_some_and(|answer| says_missing(&answer));
            let Some(me) = me.upgrade() else {
                return;
            };
            let again = {
                let mut kept = me.space_behind.kept.lock();
                if missing {
                    kept.shown.remove(&tab);
                }
                kept.checking.remove(&tab) == Some(true)
            };
            if missing {
                me.show_space_behind(&tab);
            } else if again {
                me.check_space_behind(&tab);
            }
        });
    }

    fn show_space_behind_in(&self, state: &BrowserState, tab: &TabId) {
        let Some(listed) = state.tab(tab.as_str()) else {
            return;
        };
        let wanted =
            !listed.profile_id.is_incognito() && self.kept_boosts().see_through_on(&listed.url);
        if !wanted {
            let was_shown = self.space_behind.kept.lock().shown.remove(tab).is_some();
            if was_shown {
                self.send_space_behind(tab, &script(Value::Null));
            }
            return;
        }
        if self.engine_tab(tab).is_none() && !crate::webkit::page::has(tab) {
            return;
        }
        let profile = listed.profile_id.clone();
        let look = self.space_look(state, &profile);
        let mut kept = self.space_behind.kept.lock();
        let ready = kept
            .drawn
            .get(&profile)
            .filter(|drawn| drawn.look == look)
            .map(|drawn| (drawn.id, Arc::clone(&drawn.script)));
        if let Some((id, script)) = ready {
            let fresh = kept.shown.insert(tab.clone(), id) != Some(id);
            drop(kept);
            if fresh {
                self.send_space_behind(tab, &script);
            }
            return;
        }
        let idle = kept.drawing.insert(profile.clone());
        drop(kept);
        if idle {
            self.draw_space_behind(profile, look);
        }
    }

    fn space_look(&self, state: &BrowserState, profile: &ProfileId) -> Look {
        let treatment = state
            .profile_theme(profile, false, self.system_dark(), false)
            .treatment();
        let photo = treatment
            .custom
            .as_ref()
            .and_then(|custom| custom.art.as_ref()?.photo.as_ref())
            .and_then(|photo| ardia_ui::UiHost::theme_photo_path(self, &photo.file));
        Look { treatment, photo }
    }

    fn draw_space_behind(&self, profile: ProfileId, look: Look) {
        let me = self.weak();
        let drawn_for = profile.clone();
        let started = crate::counted::thread_under(
            "ardia-space-behind",
            crate::counted::token(),
            move || {
                let data = encoded(&look);
                if let Some(me) = me.upgrade() {
                    me.post(move |me| me.space_behind_drawn(drawn_for, look, data));
                }
            },
        );
        if let Err(problem) = started {
            log::debug!("the space behind the page wasn't drawn: {problem}");
            self.space_behind.kept.lock().drawing.remove(&profile);
        }
    }

    fn space_behind_drawn(&self, profile: ProfileId, look: Look, data: Option<String>) {
        {
            let mut kept = self.space_behind.kept.lock();
            kept.drawing.remove(&profile);
            let Some(data) = data else {
                return;
            };
            kept.last_id += 1;
            let id = kept.last_id;
            let script = script(json!({ "id": id, "data": data })).into();
            kept.drawn.insert(profile, Drawn { look, id, script });
        }
        ardia_telemetry::counts::count("boost_space_behind_drawn");
        self.refresh_space_behind();
    }

    fn send_space_behind(&self, tab: &TabId, script: &str) {
        let sent = self.evaluate_page_within(tab, script, PUSH_DEADLINE);
        self.spawn(async move {
            sent.await;
        });
    }
}

#[cfg(test)]
#[path = "space_behind_tests.rs"]
mod tests;
