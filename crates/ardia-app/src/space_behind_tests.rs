use std::time::{Duration, Instant};

use ardia_engine::{MockBrowserEngine, mock::MockCall};
use ardia_state::boosts::Boost;
use ardia_ui::boosts::store;

use super::*;
use crate::site_boosts::tests::{app, open};

fn sent(engine: &MockBrowserEngine) -> Vec<String> {
    engine
        .take_calls()
        .into_iter()
        .filter_map(|call| match call {
            MockCall::Evaluate(_, code) if code.contains("ardia.space.behind") && code != CHECK => {
                Some(code)
            }
            _ => None,
        })
        .collect()
}

fn wait_for_a_picture(app: &AppCoordinator, engine: &MockBrowserEngine) -> Vec<String> {
    let started = Instant::now();
    loop {
        app.pump();
        let found = sent(engine);
        if !found.is_empty() || started.elapsed() > Duration::from_secs(60) {
            return found;
        }
        std::thread::yield_now();
    }
}

fn clear(opacity: u16) -> Option<Boost> {
    Some(Boost {
        opacity,
        ..Boost::default()
    })
}

#[test]
fn the_space_goes_behind_see_through_pages_once_and_leaves_when_solid_again() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    let boosted = open(&app, "https://github.com/a");
    open(&app, "https://example.com/");
    engine.take_calls();

    store(app.as_ref(), "github.com", clear(60));
    let first = wait_for_a_picture(&app, &engine);
    assert_eq!(first.len(), 1, "only the boosted site");
    assert!(first[0].contains("\"data\":\"/9j/"), "a JPEG");

    store(app.as_ref(), "github.com", clear(40));
    assert!(sent(&engine).is_empty(), "dragging resends nothing");

    app.space_behind_page_loaded(&boosted);
    app.pump();
    assert!(
        sent(&engine).is_empty(),
        "a page that keeps it is left alone"
    );

    engine.set_evaluator(|_, code| Ok((code == CHECK).then(|| json!(false))));
    app.space_behind_page_loaded(&boosted);
    app.pump();
    assert_eq!(sent(&engine).len(), 1, "a reloaded page gets it again");

    app.space_behind_document_changed(&boosted);
    assert_eq!(sent(&engine).len(), 1, "a new page gets the picture again");

    store(app.as_ref(), "github.com", None);
    let gone = sent(&engine);
    assert_eq!(gone.len(), 1);
    assert!(gone[0].contains("(null);\npost("));
}

#[test]
fn the_picture_scripts_post_a_result_the_evaluator_accepts() {
    for js in [
        CHECK.to_owned(),
        script(Value::Null),
        script(json!({ "id": 1, "data": "AA==" })),
    ] {
        assert!(crate::page_script::posts_its_result(&js));
        assert!(crate::page_script::posts_only_strings(&js));
    }
}
