use std::time::Duration;

use ardia_engine::{BrowserEngine, EngineTabId};
use ardia_ui::media::visualizer::spectrum::SpectrumChannel;
use futures::FutureExt;
use futures::channel::oneshot;
use serde_json::{Value, json};

use crate::clock::Clock;

pub(super) const INSTALL: &str = include_str!("../spectrum_tap.js");
pub(super) const READ: &str = "globalThis.__ardiaSpectrumRead?.() ?? null";
pub(super) const STOP: &str = "globalThis.__ardiaSpectrumStop?.(); true";
pub(super) const POLL_EVERY: Duration = Duration::from_millis(33);
pub(super) const RECORD_EVERY: Duration = Duration::from_millis(125);
pub(super) const MOST_LATE: usize = 25;
const WORLD: &str = "ardia-music-spectrum";
pub(super) const SEARCH_AFTER: [Duration; 4] = [
    Duration::from_millis(500),
    Duration::from_secs(3),
    Duration::from_secs(10),
    Duration::from_secs(30),
];
const DEADLINE: Duration = crate::page_script::EVALUATE_DEADLINE;

pub(in crate::media) async fn open_world(
    engine: &dyn BrowserEngine,
    tab: EngineTabId,
    name: &str,
    deadline: Duration,
) -> Option<i64> {
    let tree = engine
        .devtools_call(tab, "Page.getFrameTree", Some(json!({})), deadline)
        .await
        .ok()?;
    let frame = tree.pointer("/frameTree/frame/id")?.as_str()?;
    let world = engine
        .devtools_call(
            tab,
            "Page.createIsolatedWorld",
            Some(json!({"frameId": frame, "worldName": name, "grantUniveralAccess": false})),
            deadline,
        )
        .await
        .ok()?;
    world.get("executionContextId")?.as_i64()
}

pub(in crate::media) enum Evaluation {
    Value(Value),
    Gone,
    Late,
    Failed,
}

pub(in crate::media) async fn evaluate(
    engine: &dyn BrowserEngine,
    tab: EngineTabId,
    context: i64,
    expression: &str,
    deadline: Duration,
) -> Evaluation {
    match engine
        .devtools_call(
            tab,
            "Runtime.evaluate",
            Some(json!({"expression": expression, "contextId": context, "returnByValue": true})),
            deadline,
        )
        .await
    {
        Ok(mut answer) if answer.get("exceptionDetails").is_none() => answer
            .pointer_mut("/result/value")
            .map(Value::take)
            .map_or(Evaluation::Gone, Evaluation::Value),
        Ok(_) => Evaluation::Failed,
        Err(error) => {
            let text = error.to_string().to_ascii_lowercase();
            if text.contains("context")
                && (text.contains("cannot find")
                    || text.contains("destroyed")
                    || text.contains("not found"))
            {
                Evaluation::Gone
            } else if text.contains("timed out") {
                Evaluation::Late
            } else {
                Evaluation::Failed
            }
        }
    }
}

pub(super) fn consume(
    channel: &SpectrumChannel,
    value: &Value,
    previous: &mut Option<u64>,
) -> bool {
    let Some(sequence) = value.get("seq").and_then(Value::as_u64) else {
        return false;
    };
    if *previous == Some(sequence) {
        return false;
    }
    let Some(state) = value.get("state").and_then(Value::as_str) else {
        return false;
    };
    let now = ardia_ui::sidebar::motion_clock::now();
    let accepted = match state {
        "ok" | "silent" => channel.note(value, now),
        state if state.starts_with("unavailable:") && state.len() <= 64 => {
            channel.note(&json!({"unavailable": true}), now)
        }
        _ => false,
    };
    if accepted {
        *previous = Some(sequence);
        if state.starts_with("unavailable:") {
            ardia_telemetry::counts::count("music_visualizer_unavailable");
        }
    }
    accepted
}

fn unavailable(channel: &SpectrumChannel) {
    channel.note(
        &json!({"unavailable": true}),
        ardia_ui::sidebar::motion_clock::now(),
    );
    ardia_telemetry::counts::count("music_visualizer_unavailable");
}

pub(super) async fn run(
    engine: &dyn BrowserEngine,
    tab: EngineTabId,
    channel: &SpectrumChannel,
    clock: Clock,
    canceled: oneshot::Receiver<()>,
    pace: impl Fn() -> Duration,
    heard: impl Fn(),
) {
    let mut canceled = canceled.fuse();
    let mut context = None;
    let mut previous = None;
    let mut reinstalls = 0;
    let mut terminal = false;
    let mut lost_since = None;
    let mut searches = 0;
    let mut late = 0;
    loop {
        if terminal {
            let _ = canceled.await;
            break;
        }
        if context.is_none() {
            let opened = open_world(engine, tab, WORLD, DEADLINE).fuse();
            futures::pin_mut!(opened);
            context = futures::select_biased! {
                _ = canceled => break,
                world = opened => world,
            };
            let Some(world) = context else {
                unavailable(channel);
                terminal = true;
                continue;
            };
            let installed = evaluate(engine, tab, world, INSTALL, DEADLINE).fuse();
            futures::pin_mut!(installed);
            let installed = futures::select_biased! {
                _ = canceled => break,
                result = installed => result,
            };
            match installed {
                Evaluation::Value(Value::Bool(true)) => {}
                Evaluation::Gone if reinstalls == 0 => {
                    reinstalls += 1;
                    context = None;
                    continue;
                }
                Evaluation::Late if late < MOST_LATE => {
                    late += 1;
                    context = None;
                    continue;
                }
                _ => {
                    unavailable(channel);
                    terminal = true;
                    continue;
                }
            }
        }
        let Some(world) = context else {
            break;
        };
        let due = clock.now() + pace();
        let polled = evaluate(engine, tab, world, READ, DEADLINE).fuse();
        futures::pin_mut!(polled);
        let polled = futures::select_biased! {
            _ = canceled => break,
            result = polled => result,
        };
        match polled {
            Evaluation::Value(value) if !value.is_null() => {
                late = 0;
                if consume(channel, &value, &mut previous) {
                    heard();
                }
                if value.get("lost").and_then(Value::as_bool) == Some(true) {
                    let since = *lost_since.get_or_insert_with(|| clock.now());
                    let waited = clock.now().saturating_duration_since(since);
                    if SEARCH_AFTER
                        .get(searches)
                        .is_some_and(|after| waited >= *after)
                    {
                        searches += 1;
                        let adopted = super::detached::adopt(engine, tab, world).fuse();
                        futures::pin_mut!(adopted);
                        futures::select_biased! {
                            _ = canceled => break,
                            () = adopted => {},
                        }
                    }
                } else {
                    lost_since = None;
                }
            }
            Evaluation::Late if late < MOST_LATE => late += 1,
            Evaluation::Gone | Evaluation::Value(Value::Null) if reinstalls == 0 => {
                reinstalls += 1;
                context = None;
                previous = None;
                continue;
            }
            _ => {
                unavailable(channel);
                terminal = true;
                continue;
            }
        }
        let delay = clock.sleep_until("music-spectrum", due).fuse();
        futures::pin_mut!(delay);
        futures::select_biased! {
            _ = canceled => break,
            _ = delay => {},
        }
    }
    if let Some(world) = context {
        let _ = evaluate(engine, tab, world, STOP, DEADLINE).await;
    }
}
