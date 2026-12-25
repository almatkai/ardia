use std::collections::VecDeque;
use std::sync::Arc;

use ardia_engine::MockBrowserEngine;
use ardia_engine::mock::MockCall;
use ardia_engine::mock_gate::HeldKind;
use ardia_state::boosts::zaps::ZapReply;
use ardia_state::{Action, NewTab};
use futures::FutureExt as _;
use parking_lot::Mutex;

use super::*;
use crate::site_boosts::tests::{app, open};

const SITE: &str = "github.com";

fn pick(id: &str) -> Option<Value> {
    Some(json!({ "kind": "pick", "path": [
        { "tag": "div", "id": id, "classes": [], "nth": null }
    ]}))
}

fn answers(engine: &MockBrowserEngine, replies: impl IntoIterator<Item = Option<Value>>) {
    let replies = Arc::new(Mutex::new(replies.into_iter().collect::<VecDeque<_>>()));
    engine.set_evaluator(move |_, code| {
        Ok(code
            .contains("zap.next(")
            .then(|| replies.lock().pop_front().flatten())
            .flatten())
    });
}

fn settle(app: &AppCoordinator) {
    for _ in 0..40 {
        app.pump();
        app.poll_parked();
    }
}

fn received(session: &mut ZapSession) -> (Vec<String>, bool) {
    let mut picks = Vec::new();
    loop {
        match session.next().now_or_never() {
            Some(Some(selector)) => picks.push(selector),
            Some(None) => return (picks, true),
            None => return (picks, false),
        }
    }
}

fn zap_calls(engine: &MockBrowserEngine) -> Vec<String> {
    engine
        .take_calls()
        .into_iter()
        .filter_map(|call| match call {
            MockCall::Evaluate(_, code) if code.contains("ardia.site.zap.") => Some(code),
            _ => None,
        })
        .collect()
}

#[test]
fn picks_keep_coming_until_the_page_leaves() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    let tab = open(&app, "https://gist.github.com/a");
    answers(
        &engine,
        [
            pick("one"),
            Some(json!({ "kind": "idle" })),
            pick("two"),
            Some(json!({ "kind": "left" })),
            pick("late"),
        ],
    );
    engine.take_calls();
    let mut session = app.zap_in(&tab, SITE, PickAim::Hide).expect("zap mode");
    settle(&app);
    assert_eq!(
        received(&mut session),
        (vec!["#one".to_owned(), "#two".to_owned()], true)
    );
    let calls = zap_calls(&engine);
    assert_eq!(calls.len(), 5, "four asks and one clean up");
    assert!(calls[0].contains("const installZapPicker"));
    assert!(
        calls[1..4]
            .iter()
            .all(|code| !code.contains("installZapPicker"))
    );
    assert!(calls[4].contains(".leave()"));
}

#[test]
fn a_message_the_picker_could_not_have_sent_ends_zap_mode() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    let tab = open(&app, "https://github.com/a");
    for hostile in [
        json!({ "kind": "pick", "selector": "a{}body{display:none}" }),
        json!({ "kind": "pick", "path": [] }),
        json!("#ad"),
    ] {
        answers(&engine, [Some(hostile.clone()), pick("later")]);
        let mut session = app.zap_in(&tab, SITE, PickAim::Hide).expect("zap mode");
        settle(&app);
        assert_eq!(received(&mut session), (Vec::new(), true), "{hostile}");
    }
}

fn hold_picks(engine: &MockBrowserEngine) {
    engine
        .gate()
        .hold(|kind| matches!(kind, HeldKind::Evaluate { code, .. } if code.contains("zap.next(")));
}

#[test]
fn leaving_stops_the_page_and_ignores_what_it_sends_later() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    let tab = open(&app, "https://github.com/a");
    answers(&engine, [pick("late")]);
    hold_picks(&engine);
    engine.take_calls();
    let session = app.zap_in(&tab, SITE, PickAim::Hide).expect("zap mode");
    settle(&app);
    assert_eq!(zap_calls(&engine).len(), 1, "waiting for a pick");
    drop(session);
    settle(&app);
    let calls = zap_calls(&engine);
    assert_eq!(calls.len(), 1);
    assert!(calls[0].contains(".leave()"));
    engine.gate().release_all();
    settle(&app);
    assert!(zap_calls(&engine).is_empty());
}

#[test]
fn a_pick_from_a_page_that_is_no_longer_the_site_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    let tab = open(&app, "https://github.com/a");
    answers(&engine, [pick("late")]);
    hold_picks(&engine);
    let mut session = app.zap_in(&tab, SITE, PickAim::Hide).expect("zap mode");
    settle(&app);
    app.dispatch_action(Action::Navigate {
        tab: tab.clone(),
        input: "https://example.com/".into(),
    })
    .expect("navigates");
    engine.gate().release_all();
    settle(&app);
    assert_eq!(received(&mut session), (Vec::new(), true));
}

#[test]
fn only_the_boosted_site_in_an_ordinary_window_can_be_zapped() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    let other = open(&app, "https://example.com/");
    let tab = open(&app, "https://github.com/a");
    engine.take_calls();
    assert!(app.zap_in(&other, SITE, PickAim::Hide).is_none());
    assert!(app.zap_in(&tab, "example.com", PickAim::Hide).is_none());
    let window = app
        .dispatch_action(Action::OpenWindow {
            kind: ardia_state::windows::WindowKind::Incognito,
            profile: None,
            url: None,
            frame: None,
        })
        .expect("opens")
        .window
        .expect("a window");
    let private = app
        .dispatch_action(Action::NewTab {
            window,
            tab: NewTab {
                url: Some("https://github.com/b".into()),
                ..NewTab::default()
            },
        })
        .expect("opens")
        .tab
        .expect("a tab");
    app.pump();
    assert!(app.zap_in(&private, SITE, PickAim::Hide).is_none());
    assert!(zap_calls(&engine).is_empty());
    assert!(app.zap_in(&tab, SITE, PickAim::Hide).is_some());
}

#[test]
fn every_script_posts_a_result_the_evaluator_accepts() {
    let name = session_name();
    assert_ne!(name, session_name());
    for js in [
        start_js(&name, 0, PickAim::Hide),
        start_js(&name, 0, PickAim::Style),
        next_js(&name, 5),
        stop_js(&name),
    ] {
        assert!(crate::page_script::posts_its_result(&js), "{js}");
        assert!(crate::page_script::posts_only_strings(&js), "{js}");
    }
    assert_eq!(zaps::read_reply(None), ZapReply::Left);
}
