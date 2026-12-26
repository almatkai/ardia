use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ardia_engine::mock::MockCall;
use ardia_engine::{BrowserEngine, EngineError, EngineEvent};
use ardia_state::settings::SettingsPatch;
use ardia_state::{Action, TabId};
use parking_lot::Mutex;
use serde_json::{Value, json};

use ardia_ui::media::session::NowPlaying;
use ardia_ui::media::track_wave::{self, TrackKey};

use super::cdp::{INSTALL, MOST_LATE, POLL_EVERY, READ, RECORD_EVERY, SEARCH_AFTER, STOP};
use super::detached::{ADOPT, HOLD, LET_GO, PROTOTYPE};
use crate::tab_lifecycle::tests::World;

struct Fixture {
    world: World,
    report: Arc<Mutex<Value>>,
    elapsed: Arc<AtomicU64>,
}

impl Fixture {
    fn new(tabs: usize) -> Self {
        let world = World::new(tabs);
        let clock = world.app.clock();
        let start = Instant::now();
        let elapsed = Arc::new(AtomicU64::new(0));
        let reading = elapsed.clone();
        clock.set(move || start + Duration::from_millis(reading.load(Ordering::Relaxed)));
        let report = Arc::new(Mutex::new(
            json!({"seq": 1, "state": "ok", "b": vec![120; 32]}),
        ));
        let latest = report.clone();
        world
            .engine
            .set_devtools_handler("Runtime.evaluate", move |_, params| {
                let expression = params["expression"].as_str().unwrap_or_default();
                let value = if expression == INSTALL {
                    json!(true)
                } else if expression == READ {
                    latest.lock().clone()
                } else {
                    Value::Null
                };
                Ok(json!({"result": {"value": value}}))
            });
        let window = world.app.window_of(&world.hidden[0]).unwrap();
        world.app.note_visualizer_visibility(&window, true);
        world.pump();
        Self {
            world,
            report,
            elapsed,
        }
    }

    fn pump(&self) {
        for _ in 0..3 {
            self.world.app.poll_parked();
            self.world.pump();
        }
    }

    fn patch(&self, key: &str, value: impl Into<Value>) {
        self.world.app.dispatch_quietly(Action::UpdateSettings {
            patch: SettingsPatch::new().set(key, value.into()),
            from_sync: false,
        });
        self.pump();
    }

    fn playing(&self, tab: &TabId, playback: &str) {
        self.world
            .engine
            .simulate_page_message(
                self.world.engine_tab(tab),
                "nowPlaying",
                &json!({"title": "Song", "playbackState": playback, "controllable": true})
                    .to_string(),
                "main",
                true,
            )
            .unwrap();
        self.pump();
    }

    fn playing_track(&self, tab: &TabId, position: f64) -> TrackKey {
        let report = json!({
            "title": "Song",
            "playbackState": "playing",
            "controllable": true,
            "position": position,
            "duration": 200.0,
            "playbackRate": 1.0,
            "timestamp": ardia_ui::media::mini_player::now_ms(),
        });
        self.world
            .engine
            .simulate_page_message(
                self.world.engine_tab(tab),
                "nowPlaying",
                &report.to_string(),
                "main",
                true,
            )
            .unwrap();
        self.pump();
        TrackKey::of(tab, &NowPlaying::sanitized(&report).unwrap())
    }

    fn hears(&self, sequence: u64, by: Duration) {
        *self.report.lock() = json!({"seq": sequence, "state": "ok", "b": vec![200; 32]});
        self.advance(by);
    }

    fn advance(&self, by: Duration) {
        self.elapsed
            .fetch_add(by.as_millis() as u64, Ordering::Relaxed);
        self.world.app.clock().moved();
        self.pump();
    }

    fn commands(&self, expression: &str) -> usize {
        self.world.engine.calls().iter().filter(|call| matches!(call, MockCall::DevTools(_, method, Some(params)) if method == "Runtime.evaluate" && params["expression"] == expression)).count()
    }
}

#[test]
fn spectrum_tap_follows_settings_playback_selection_and_window_visibility() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(2);
    let world = &fixture.world;
    let tab = &world.hidden[0];
    let window = world.app.window_of(tab).unwrap();
    fixture.playing(tab, "playing");
    assert_eq!(fixture.commands(INSTALL), 0);
    fixture.patch("musicVisualizer", "glow");
    assert_eq!(fixture.commands(INSTALL), 1);
    world.app.apply_spectrum();
    fixture.pump();
    assert_eq!(fixture.commands(INSTALL), 1);
    world.app.note_visualizer_visibility(&window, false);
    fixture.pump();
    assert_eq!(fixture.commands(STOP), 1);
    world.app.note_visualizer_visibility(&window, true);
    fixture.pump();
    assert_eq!(fixture.commands(INSTALL), 2);
    fixture.playing(tab, "paused");
    assert_eq!(fixture.commands(STOP), 2);
    fixture.playing(tab, "playing");
    assert_eq!(fixture.commands(INSTALL), 3);
    fixture.playing(&world.hidden[1], "playing");
    assert_eq!(fixture.commands(INSTALL), 3);
    let profile = world.app.store.snapshot().tabs[tab].profile_id.clone();
    world
        .app
        .choose_sidebar_player_for(&window, &profile, &world.hidden[1]);
    fixture.pump();
    assert_eq!(fixture.commands(STOP), 3);
    assert_eq!(fixture.commands(INSTALL), 4);
    fixture.patch("musicVisualizer", "off");
    assert_eq!(fixture.commands(STOP), 4);
    fixture.patch("playerTrackWave", true);
    assert_eq!(fixture.commands(INSTALL), 5);
    fixture.patch("playerTrackWave", false);
    fixture.patch("sidebarMediaControls", false);
    fixture.patch("playingTabEqualizer", true);
    assert_eq!(
        fixture.commands(INSTALL),
        7,
        "without the player card the equalizer hears both playing tabs"
    );
    fixture.patch("playingTabEqualizer", false);
}

#[test]
fn spectrum_cdp_samples_skip_unchanged_sequences_and_never_update_the_store() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    let tab = &world.hidden[0];
    fixture.playing(tab, "playing");
    fixture.patch("musicVisualizer", "glow");
    let channel = world.app.spectrum_channel(tab).unwrap();
    assert_eq!(channel.snapshot().bands, [120; 32]);
    let revision = world.app.store.current().0;
    *fixture.report.lock() = json!({"seq": 1, "state": "ok", "b": vec![200; 32]});
    fixture.advance(POLL_EVERY);
    assert_eq!(channel.snapshot().bands, [120; 32]);
    *fixture.report.lock() = json!({"seq": 2, "state": "ok", "b": vec![200; 32]});
    fixture.advance(POLL_EVERY);
    assert_eq!(channel.snapshot().bands, [200; 32]);
    assert_eq!(world.app.store.current().0, revision);
    *fixture.report.lock() = json!({"seq": 3, "state": "unavailable:protected-media"});
    fixture.advance(POLL_EVERY);
    assert!(channel.snapshot().unavailable);
    fixture.patch("musicVisualizer", "off");
}

#[test]
fn spectrum_polling_is_single_flight_and_cancellation_ends_it() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    fixture.playing(&world.hidden[0], "playing");
    fixture.patch("musicVisualizer", "glow");
    let gate = world.engine.gate();
    gate.hold(|kind| matches!(kind, ardia_engine::mock_gate::HeldKind::DevTools { method, .. } if method == "Runtime.evaluate"));
    fixture.advance(POLL_EVERY);
    assert_eq!(gate.held().len(), 1);
    let polls = fixture.commands(READ);
    for _ in 0..5 {
        fixture.advance(Duration::from_secs(1));
        world.app.apply_spectrum();
        fixture.pump();
    }
    assert_eq!(fixture.commands(READ), polls);
    gate.stop_holding();
    fixture.patch("musicVisualizer", "off");
    assert_eq!(fixture.commands(STOP), 1);
    assert!(world.app.bridge.lock().media.spectrum_taps.is_empty());
    gate.release_all();
    fixture.advance(Duration::from_secs(1));
    assert_eq!(fixture.commands(READ), polls);
}

#[test]
fn spectrum_reinstalls_a_lost_context_once_then_falls_back_without_retrying_forever() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = reads.clone();
    world
        .engine
        .set_devtools_handler("Runtime.evaluate", move |_, params| {
            if params["expression"] == READ {
                counted.fetch_add(1, Ordering::Relaxed);
                return Err(EngineError::failed("Cannot find context with specified id"));
            }
            Ok(json!({"result": {"value": true}}))
        });
    fixture.playing(&world.hidden[0], "playing");
    fixture.patch("musicVisualizer", "glow");
    assert_eq!(fixture.commands(INSTALL), 2);
    assert_eq!(reads.load(Ordering::Relaxed), 2);
    assert!(
        world
            .app
            .spectrum_channel(&world.hidden[0])
            .unwrap()
            .snapshot()
            .unavailable
    );
    fixture.advance(Duration::from_secs(10));
    assert_eq!(reads.load(Ordering::Relaxed), 2);
    fixture.patch("musicVisualizer", "off");
}

#[test]
fn spectrum_tap_stops_for_discard_navigation_and_close() {
    let _scope = crate::control_scope::ControlScope::isolated();
    for end in ["discard", "navigate", "close"] {
        let fixture = Fixture::new(1);
        let world = &fixture.world;
        let tab = &world.hidden[0];
        fixture.playing(tab, "playing");
        fixture.patch("musicVisualizer", "glow");
        let channel = world.app.spectrum_channel(tab).unwrap();
        match end {
            "discard" => {
                world.engine.discard(world.engine_tab(tab)).unwrap();
            }
            "navigate" => {
                world.engine.emit(EngineEvent::DocumentCommitted {
                    tab: world.engine_tab(tab),
                });
            }
            _ => {
                world.app.dispatch_quietly(Action::CloseTabs {
                    tabs: vec![tab.clone()],
                    last_closes_window: false,
                });
            }
        }
        fixture.pump();
        assert!(!channel.snapshot().running, "{end}");
        assert!(
            world.app.bridge.lock().media.spectrum_taps.is_empty(),
            "{end}"
        );
    }
}

#[test]
fn spectrum_hands_over_players_the_page_keeps_out_of_its_document() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    let report = fixture.report.clone();
    *report.lock() = json!({"seq": 0, "state": "silent", "b": vec![0; 32], "lost": true});
    let latest = report.clone();
    world
        .engine
        .set_devtools_handler("Runtime.evaluate", move |_, params| {
            let expression = params["expression"].as_str().unwrap_or_default();
            Ok(if expression == PROTOTYPE {
                json!({"result": {"objectId": "prototype"}})
            } else if expression == READ {
                json!({"result": {"value": latest.lock().clone()}})
            } else {
                json!({"result": {"value": true}})
            })
        });
    let searches = Arc::new(AtomicUsize::new(0));
    let counted = searches.clone();
    world
        .engine
        .set_devtools_handler("Runtime.queryObjects", move |_, params| {
            assert_eq!(params["prototypeObjectId"], "prototype");
            counted.fetch_add(1, Ordering::Relaxed);
            Ok(json!({"objects": {"objectId": "list"}}))
        });
    world
        .engine
        .set_devtools_handler("Runtime.getProperties", |_, _| {
            Ok(json!({"result": [
                {"name": "0", "value": {"objectId": "subclass", "type": "object"}},
                {"name": "1", "value": {"objectId": "player", "subtype": "node"}},
            ]}))
        });
    world
        .engine
        .set_devtools_handler("DOM.describeNode", |_, params| {
            assert_eq!(
                params["objectId"], "player",
                "only elements are handed over"
            );
            Ok(json!({"node": {"backendNodeId": 15}}))
        });
    world
        .engine
        .set_devtools_handler("DOM.resolveNode", |_, params| {
            assert_eq!(params["backendNodeId"], 15);
            assert!(params["executionContextId"].is_i64());
            Ok(json!({"object": {"objectId": "ours"}}))
        });
    let found = report;
    let adopts = Arc::new(AtomicUsize::new(0));
    let adopted = adopts;
    world
        .engine
        .set_devtools_handler("Runtime.callFunctionOn", move |_, params| {
            assert_eq!(params["objectId"], "ours");
            assert_eq!(params["functionDeclaration"], ADOPT);
            if adopted.fetch_add(1, Ordering::Relaxed) == 1 {
                *found.lock() = json!({"seq": 1, "state": "ok", "b": vec![90; 32], "lost": false});
            }
            Ok(json!({"result": {"value": true}}))
        });
    fixture.playing(&world.hidden[0], "playing");
    fixture.patch("musicVisualizer", "glow");
    assert_eq!(
        searches.load(Ordering::Relaxed),
        0,
        "the page is searched first"
    );
    let mut waited = Duration::ZERO;
    while waited < SEARCH_AFTER[0] {
        fixture.advance(POLL_EVERY);
        waited += POLL_EVERY;
    }
    assert_eq!(searches.load(Ordering::Relaxed), 1);
    let steps: Vec<_> = world
        .engine
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            MockCall::DevTools(_, method, params) => {
                let expression = params?["expression"].as_str().map(str::to_owned);
                Some(expression.unwrap_or(method))
            }
            _ => None,
        })
        .skip_while(|step| step != HOLD)
        .collect();
    assert_eq!(
        steps[..8],
        [
            HOLD,
            PROTOTYPE,
            "Runtime.queryObjects",
            "Runtime.getProperties",
            "DOM.describeNode",
            "DOM.resolveNode",
            "Runtime.callFunctionOn",
            LET_GO,
        ],
        "one open call keeps the session, and with it every object id, alive"
    );
    fixture.advance(POLL_EVERY);
    assert_eq!(
        searches.load(Ordering::Relaxed),
        1,
        "the next search waits longer"
    );
    while waited < SEARCH_AFTER[1] + POLL_EVERY {
        fixture.advance(POLL_EVERY);
        waited += POLL_EVERY;
    }
    assert_eq!(searches.load(Ordering::Relaxed), 2);
    fixture.advance(POLL_EVERY);
    let channel = world.app.spectrum_channel(&world.hidden[0]).unwrap();
    assert_eq!(channel.snapshot().bands, [90; 32]);
    fixture.advance(Duration::from_secs(60));
    fixture.advance(POLL_EVERY);
    assert_eq!(
        searches.load(Ordering::Relaxed),
        2,
        "a found player ends the search"
    );
    fixture.patch("musicVisualizer", "off");
}

#[test]
fn a_page_with_no_player_to_find_is_searched_a_bounded_number_of_times() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    *fixture.report.lock() = json!({"seq": 0, "state": "silent", "b": vec![0; 32], "lost": true});
    fixture.playing(&world.hidden[0], "playing");
    fixture.patch("musicVisualizer", "glow");
    for _ in 0..200 {
        fixture.advance(Duration::from_secs(1));
    }
    assert_eq!(fixture.commands(PROTOTYPE), SEARCH_AFTER.len());
    fixture.patch("musicVisualizer", "off");
}

#[test]
fn a_page_that_stalls_keeps_its_tap_and_a_dead_one_gives_up() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    let stalled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stalls = stalled.clone();
    world
        .engine
        .set_devtools_handler("Runtime.evaluate", move |_, params| {
            if params["expression"] != READ {
                return Ok(json!({"result": {"value": true}}));
            }
            if stalls.load(Ordering::Relaxed) {
                return Err(EngineError::failed("timed out"));
            }
            Ok(json!({"result": {"value": {"seq": 1, "state": "ok", "b": vec![90; 32]}}}))
        });
    fixture.playing(&world.hidden[0], "playing");
    fixture.patch("musicVisualizer", "glow");
    let channel = world.app.spectrum_channel(&world.hidden[0]).unwrap();
    stalled.store(true, Ordering::Relaxed);
    for _ in 1..MOST_LATE {
        fixture.advance(POLL_EVERY);
    }
    assert!(!channel.snapshot().unavailable);
    stalled.store(false, Ordering::Relaxed);
    fixture.advance(POLL_EVERY);
    assert_eq!(channel.snapshot().bands, [90; 32]);
    stalled.store(true, Ordering::Relaxed);
    for _ in 0..MOST_LATE + 2 {
        fixture.advance(POLL_EVERY);
    }
    assert!(channel.snapshot().unavailable);
    fixture.patch("musicVisualizer", "off");
}

#[test]
fn every_playing_tab_is_heard_for_its_own_equalizer_up_to_a_limit() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(6);
    let world = &fixture.world;
    fixture.patch("musicVisualizer", "glow");
    for tab in &world.hidden[..2] {
        fixture.playing(tab, "playing");
    }
    let taps = || world.app.bridge.lock().media.spectrum_taps.len();
    assert_eq!(taps(), 1, "the card alone needs one tab");
    fixture.patch("playingTabEqualizer", true);
    assert_eq!(taps(), 2);
    for tab in &world.hidden[..2] {
        assert!(world.app.spectrum_channel(tab).unwrap().snapshot().running);
    }
    for tab in &world.hidden[2..] {
        fixture.playing(tab, "playing");
    }
    assert!((4..=5).contains(&taps()), "{} tabs polled", taps());
    fixture.patch("musicVisualizer", "off");
    fixture.patch("playingTabEqualizer", false);
    assert_eq!(taps(), 0);
}

fn recorded(key: TrackKey) -> usize {
    track_wave::with_book(|book| book.get(key).map_or(0, |wave| wave.recorded()))
}

#[test]
fn a_track_keeps_recording_while_its_window_is_out_of_sight() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    let tab = &world.hidden[0];
    let window = world.app.window_of(tab).unwrap();
    fixture.patch("playerTrackWave", true);
    let key = fixture.playing_track(tab, 10.0);
    assert_eq!(recorded(key), 1);
    world.app.note_visualizer_visibility(&window, false);
    fixture.pump();
    assert_eq!(fixture.commands(STOP), 0);
    fixture.playing_track(tab, 60.0);
    fixture.hears(2, RECORD_EVERY);
    assert_eq!(recorded(key), 2);
    let polls = fixture.commands(READ);
    fixture.hears(3, POLL_EVERY);
    assert_eq!(
        fixture.commands(READ),
        polls,
        "a hidden window is polled less often"
    );
    world.app.note_visualizer_visibility(&window, true);
    fixture.pump();
    fixture.advance(RECORD_EVERY);
    let polls = fixture.commands(READ);
    fixture.advance(POLL_EVERY);
    assert_eq!(fixture.commands(READ), polls + 1);
    assert_eq!(fixture.commands(INSTALL), 1, "one tap serves throughout");
    fixture.patch("playerTrackWave", false);
    assert_eq!(fixture.commands(STOP), 1);
}

#[test]
fn a_track_keeps_recording_while_its_own_tab_is_in_front() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let world = &fixture.world;
    let tab = &world.hidden[0];
    fixture.patch("playerTrackWave", true);
    let key = fixture.playing_track(tab, 10.0);
    world
        .app
        .dispatch_quietly(Action::ActivateTab { tab: tab.clone() });
    fixture.pump();
    assert_eq!(fixture.commands(STOP), 0);
    fixture.playing_track(tab, 60.0);
    fixture.hears(2, RECORD_EVERY);
    assert_eq!(recorded(key), 2);
    fixture.playing(tab, "paused");
    assert_eq!(fixture.commands(STOP), 1);
}

#[test]
fn nothing_records_while_the_waveform_is_off() {
    let _scope = crate::control_scope::ControlScope::isolated();
    let fixture = Fixture::new(1);
    let tab = &fixture.world.hidden[0];
    fixture.patch("musicVisualizer", "glow");
    let key = fixture.playing_track(tab, 10.0);
    fixture.hears(2, POLL_EVERY);
    assert!(fixture.commands(READ) > 0);
    assert_eq!(recorded(key), 0);
    fixture.patch("musicVisualizer", "off");
}
