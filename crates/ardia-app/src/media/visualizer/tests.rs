use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ardia_engine::mock::MockCall;
use ardia_engine::{BrowserEngine, EngineError, EngineEvent};
use ardia_state::settings::SettingsPatch;
use ardia_state::{Action, TabId};
use parking_lot::Mutex;
use serde_json::{Value, json};

use super::cdp::{INSTALL, POLL_EVERY, READ, STOP};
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
        6,
        "equalizer works without the player card"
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
