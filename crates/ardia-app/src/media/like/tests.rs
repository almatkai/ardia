use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ardia_engine::mock::MockCall;
use ardia_engine::{EngineError, EngineEvent};
use ardia_state::TabId;
use ardia_ui::{HostCommand, UiHost as _};
use parking_lot::Mutex;
use serde_json::{Value, json};

use super::{LOOK_AGAIN, LOOK_EVERY, MOST_UNSUPPORTED, SETTLE, call};
use crate::tab_lifecycle::tests::World;

#[derive(Clone, Copy, Debug)]
enum Site {
    Unsupported,
    WithoutButton,
    Stalled,
    Reloaded,
    StallsWhenPressed,
    Button { liked: bool, obeys: bool },
}

struct Fixture {
    world: World,
    site: Arc<Mutex<Site>>,
    elapsed: Arc<AtomicU64>,
}

impl Fixture {
    fn new(tabs: usize, site: Site) -> Self {
        let world = World::new(tabs);
        let clock = world.app.clock();
        let start = Instant::now();
        let elapsed = Arc::new(AtomicU64::new(0));
        let reading = elapsed.clone();
        clock.set(move || start + Duration::from_millis(reading.load(Ordering::Relaxed)));
        let site = Arc::new(Mutex::new(site));
        let page = site.clone();
        world
            .engine
            .set_devtools_handler("Runtime.evaluate", move |_, params| {
                let mut site = page.lock();
                let value = match &mut *site {
                    Site::Unsupported => Value::Null,
                    Site::WithoutButton => json!({"liked": null}),
                    Site::Stalled => return Err(EngineError::failed("timed out")),
                    Site::Reloaded => return Err(EngineError::failed("cannot find context")),
                    Site::StallsWhenPressed => {
                        if params["expression"] == call(Some(true)) {
                            *site = Site::Stalled;
                        }
                        json!({"liked": false})
                    }
                    Site::Button { liked, obeys } => {
                        let answer = json!({"liked": *liked});
                        for want in [true, false] {
                            if params["expression"] == call(Some(want)) && *obeys {
                                *liked = want;
                            }
                        }
                        answer
                    }
                };
                Ok(json!({"result": {"value": value}}))
            });
        let window = world.app.window_of(&world.hidden[0]).unwrap();
        world.app.note_visualizer_visibility(&window, true);
        let fixture = Self {
            world,
            site,
            elapsed,
        };
        fixture.pump();
        fixture
    }

    fn pump(&self) {
        for _ in 0..4 {
            self.world.app.poll_parked();
            self.world.pump();
        }
    }

    fn playing(&self, tab: &TabId, title: &str) {
        self.world
            .engine
            .simulate_page_message(
                self.world.engine_tab(tab),
                "nowPlaying",
                &json!({"title": title, "playbackState": "playing", "controllable": true})
                    .to_string(),
                "main",
                true,
            )
            .unwrap();
        self.pump();
    }

    fn advance(&self, by: Duration) {
        self.elapsed
            .fetch_add(by.as_millis() as u64, Ordering::Relaxed);
        self.world.app.clock().moved();
        self.pump();
    }

    fn evaluated(&self, want: Option<bool>) -> usize {
        let expression = call(want);
        self.world
            .engine
            .calls()
            .iter()
            .filter(|made| {
                matches!(made, MockCall::DevTools(_, method, Some(params))
                    if method == "Runtime.evaluate" && params["expression"] == expression)
            })
            .count()
    }

    fn press(&self, tab: &TabId) {
        self.world
            .app
            .send(HostCommand::ToggleMediaLike(tab.clone()));
    }

    fn active(&self, tab: &TabId) -> bool {
        let state = self.world.app.store.snapshot();
        state
            .windows
            .values()
            .any(|window| window.active_tab_ids.get(&window.profile_id) == Some(tab))
    }
}

#[test]
fn a_supported_player_shows_its_like_and_a_press_likes_the_track_at_once() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(
        1,
        Site::Button {
            liked: false,
            obeys: true,
        },
    );
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    assert_eq!(app.media_liked(tab), None);
    fixture.playing(tab, "Song");
    assert_eq!(app.media_liked(tab), Some(false));

    fixture.press(tab);
    assert_eq!(app.media_liked(tab), Some(true), "the heart fills at once");
    fixture.pump();
    assert_eq!(fixture.evaluated(Some(true)), 1);
    fixture.advance(SETTLE[0]);
    assert_eq!(app.media_liked(tab), Some(true));

    fixture.press(tab);
    fixture.pump();
    fixture.advance(SETTLE[0]);
    assert_eq!(fixture.evaluated(Some(false)), 1);
    assert_eq!(app.media_liked(tab), Some(false));
    assert!(!fixture.active(tab), "a like the site took never moves you");
}

#[test]
fn a_like_the_site_refuses_goes_back_and_shows_its_page() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(
        1,
        Site::Button {
            liked: false,
            obeys: false,
        },
    );
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    fixture.playing(tab, "Song");
    fixture.press(tab);
    fixture.pump();
    fixture.advance(SETTLE[0]);
    assert!(!fixture.active(tab), "a slow site gets a second look first");
    fixture.advance(SETTLE[1]);
    assert_eq!(app.media_liked(tab), Some(false));
    assert!(fixture.active(tab), "the site's own sign-in or menu shows");
    assert_eq!(fixture.evaluated(Some(true)), 1, "it is pressed only once");
}

#[test]
fn the_heart_follows_the_page_and_the_next_track() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(
        1,
        Site::Button {
            liked: false,
            obeys: true,
        },
    );
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    fixture.playing(tab, "Song");
    *fixture.site.lock() = Site::Button {
        liked: true,
        obeys: true,
    };
    fixture.advance(LOOK_EVERY);
    assert_eq!(app.media_liked(tab), Some(true), "liked on the page itself");

    *fixture.site.lock() = Site::Button {
        liked: false,
        obeys: true,
    };
    fixture.playing(tab, "Next song");
    assert_eq!(
        app.media_liked(tab),
        Some(false),
        "a new track is read without waiting for the next look"
    );
    *fixture.site.lock() = Site::WithoutButton;
    fixture.advance(LOOK_EVERY);
    assert_eq!(app.media_liked(tab), None, "no button, no heart");
}

#[test]
fn a_site_without_likes_stops_being_asked_until_its_next_track() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1, Site::Unsupported);
    let tab = &fixture.world.hidden[0];
    fixture.playing(tab, "Stream");
    for _ in 0..MOST_UNSUPPORTED + 4 {
        fixture.advance(LOOK_EVERY);
    }
    assert_eq!(fixture.evaluated(None), MOST_UNSUPPORTED);
    assert_eq!(fixture.world.app.media_liked(tab), None);
    fixture.press(tab);
    fixture.pump();
    assert_eq!(fixture.evaluated(Some(true)), 0);
    fixture.playing(tab, "Another stream");
    assert_eq!(fixture.evaluated(None), MOST_UNSUPPORTED + 1);
}

#[test]
fn only_the_player_on_screen_is_asked() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(
        1,
        Site::Button {
            liked: true,
            obeys: true,
        },
    );
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    let window = app.window_of(tab).unwrap();
    app.note_visualizer_visibility(&window, false);
    fixture.pump();
    fixture.playing(tab, "Song");
    assert_eq!(fixture.evaluated(None), 0);
    app.note_visualizer_visibility(&window, true);
    fixture.pump();
    assert_eq!(app.media_liked(tab), Some(true));
    app.note_visualizer_visibility(&window, false);
    fixture.pump();
    let looks = fixture.evaluated(None);
    fixture.advance(LOOK_EVERY * 3);
    assert_eq!(fixture.evaluated(None), looks);
}

#[test]
fn a_page_that_ends_takes_its_heart_with_it() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(
        1,
        Site::Button {
            liked: true,
            obeys: true,
        },
    );
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    fixture.playing(tab, "Song");
    assert_eq!(app.media_liked(tab), Some(true));
    fixture.world.engine.emit(EngineEvent::DocumentCommitted {
        tab: fixture.world.engine_tab(tab),
    });
    fixture.pump();
    assert_eq!(app.media_liked(tab), None);
    assert!(app.bridge.lock().media.likes.watches.is_empty());
}

#[test]
fn a_page_that_stalls_after_a_press_never_loses_the_heart() {
    let _scope = crate::control_scope::ControlScope::isolated();
    for comes_back in [true, false] {
        let fixture = Fixture::new(1, Site::StallsWhenPressed);
        let app = &fixture.world.app;
        let tab = &fixture.world.hidden[0];
        fixture.playing(tab, "Song");
        fixture.press(tab);
        fixture.pump();
        for wait in &SETTLE[..2] {
            fixture.advance(*wait);
            assert_eq!(app.media_liked(tab), Some(true), "no answer is no refusal");
            assert!(!fixture.active(tab));
        }
        if comes_back {
            *fixture.site.lock() = Site::Button {
                liked: false,
                obeys: false,
            };
        }
        for wait in &SETTLE[2..] {
            fixture.advance(*wait);
        }
        assert_eq!(app.media_liked(tab), Some(false));
        assert!(fixture.active(tab), "an unconfirmed like shows its page");
        assert_eq!(fixture.evaluated(Some(true)), 1);
    }
}

#[test]
fn a_press_that_never_reached_the_page_is_pressed_again() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let taking = Site::Button {
        liked: false,
        obeys: true,
    };
    let fixture = Fixture::new(1, taking);
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    fixture.playing(tab, "Song");
    *fixture.site.lock() = Site::Reloaded;
    fixture.press(tab);
    fixture.pump();
    *fixture.site.lock() = taking;
    fixture.advance(SETTLE[0]);
    fixture.advance(SETTLE[1]);
    assert_eq!(app.media_liked(tab), Some(true));
    assert!(matches!(
        *fixture.site.lock(),
        Site::Button { liked: true, .. }
    ));
    assert!(!fixture.active(tab));
}

#[test]
fn a_page_that_misses_a_look_is_asked_again_soon() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1, Site::Stalled);
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    fixture.playing(tab, "Song");
    assert_eq!(app.media_liked(tab), None);
    fixture.advance(LOOK_AGAIN[0]);
    *fixture.site.lock() = Site::WithoutButton;
    fixture.advance(LOOK_AGAIN[1]);
    *fixture.site.lock() = Site::Button {
        liked: true,
        obeys: true,
    };
    fixture.advance(LOOK_AGAIN[2]);
    assert_eq!(app.media_liked(tab), Some(true));
    let looks = fixture.evaluated(None);
    fixture.advance(LOOK_AGAIN[2]);
    assert_eq!(fixture.evaluated(None), looks, "an answered page rests");
}

#[test]
fn a_player_that_comes_back_shows_its_heart_at_once_for_the_same_track() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(
        1,
        Site::Button {
            liked: true,
            obeys: true,
        },
    );
    let app = &fixture.world.app;
    let tab = &fixture.world.hidden[0];
    let window = app.window_of(tab).unwrap();
    let show = |visible: bool| {
        app.note_visualizer_visibility(&window, visible);
        fixture.pump();
    };
    fixture.playing(tab, "Song");
    show(false);
    *fixture.site.lock() = Site::Stalled;
    show(true);
    assert_eq!(app.media_liked(tab), Some(true), "the page is still waking");
    show(false);
    fixture.playing(tab, "Next song");
    show(true);
    assert_eq!(app.media_liked(tab), None, "another track is not known yet");
}
