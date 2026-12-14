use std::sync::Arc;

use ardia_engine::{BrowserEngine, MockBrowserEngine, mock::MockCall};
use ardia_state::boosts::{Boost, style_id};
use ardia_state::ids::IdGen;
use ardia_state::persistence::session::{LoadOptions, SessionData};
use ardia_state::{Action, BrowserState, BrowserStore, DataDir, NewTab, TabId};
use ardia_ui::boosts::store;

use super::*;
use crate::coordinator::CoordinatorConfig;

fn app(data_dir: &std::path::Path) -> (Arc<AppCoordinator>, Arc<MockBrowserEngine>) {
    let state = BrowserState::from_session(
        SessionData::fresh(LoadOptions::default()),
        1_795_000_000_000,
    );
    let browser = Arc::new(BrowserStore::in_memory(state, IdGen::with_launch("boost")));
    let mock = Arc::new(MockBrowserEngine::started());
    let engine: Arc<dyn BrowserEngine> = mock.clone();
    let app = AppCoordinator::new(
        browser,
        engine,
        CoordinatorConfig {
            data_dir: Some(data_dir.to_path_buf()),
            ..CoordinatorConfig::default()
        },
    );
    app.start();
    app.pump();
    (app, mock)
}

fn open(app: &AppCoordinator, url: &str) -> TabId {
    let tab = app
        .dispatch_action(Action::NewTab {
            window: app.focused_window().expect("a window"),
            tab: NewTab {
                url: Some(url.into()),
                ..NewTab::default()
            },
        })
        .expect("opens")
        .tab
        .expect("a tab");
    app.pump();
    tab
}

fn restyled(engine: &MockBrowserEngine) -> Vec<(ardia_engine::EngineTabId, String)> {
    engine
        .take_calls()
        .into_iter()
        .filter_map(|call| match call {
            MockCall::Evaluate(tab, code) if code.contains("ardia.site.boosts") => {
                Some((tab, code))
            }
            _ => None,
        })
        .collect()
}

fn dark() -> Boost {
    Boost {
        dark: true,
        ..Boost::default()
    }
}

#[test]
fn a_boost_restyles_every_open_tab_of_its_site_and_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    let one = open(&app, "https://github.com/a");
    let two = open(&app, "https://gist.github.com/b");
    let other = open(&app, "https://example.com/");
    let engine_tab = |tab: &TabId| app.engine_tab(tab).expect("an engine tab");
    engine.take_calls();

    store(app.as_ref(), "github.com", Some(dark()));
    let mut tabs: Vec<_> = restyled(&engine)
        .into_iter()
        .map(|(tab, code)| {
            assert!(code.contains("invert(1)"));
            tab
        })
        .collect();
    tabs.sort();
    let mut wanted = vec![engine_tab(&one), engine_tab(&two)];
    wanted.sort();
    assert_eq!(tabs, wanted);
    assert!(!tabs.contains(&engine_tab(&other)));
    assert_eq!(app.site_boosts.set.lock().styles.len(), 1);

    store(app.as_ref(), "github.com", Some(dark()));
    assert!(
        restyled(&engine).is_empty(),
        "an unchanged boost does nothing"
    );

    store(app.as_ref(), "github.com", None);
    let cleared = restyled(&engine);
    assert_eq!(cleared.len(), 2);
    assert!(
        cleared
            .iter()
            .all(|(_, code)| code.contains("const css = \"\""))
    );
    assert!(app.site_boosts.set.lock().styles.is_empty());
}

#[test]
fn boosts_are_read_back_and_injected_when_the_browser_starts() {
    let dir = tempfile::tempdir().unwrap();
    {
        let (app, _) = app(dir.path());
        store(app.as_ref(), "github.com", Some(dark()));
        store(
            app.as_ref(),
            "off.example",
            Some(Boost {
                enabled: false,
                ..dark()
            }),
        );
        app.save_site_boosts();
    }
    assert!(
        Boosts::load(&DataDir::new(dir.path()))
            .get("off.example")
            .is_some()
    );
    let (app, _) = app(dir.path());
    let manager = crate::plugins::v3::create(&app, dir.path(), true);
    app.start_site_boosts(&manager);
    let pages = app.site_boosts.pages.lock().clone().expect("page styles");
    let set = pages.scripts.lock().clone();
    assert_eq!(set.styles.len(), 1, "a boost that's off stays out");
    assert_eq!(set.styles[0].id, style_id("github.com"));
    let files = set.synthesize(OWNER, NAME, None);
    let manifest = &files
        .iter()
        .find(|(name, _)| name == "manifest.json")
        .unwrap()
        .1;
    let manifest: Value = serde_json::from_str(manifest).unwrap();
    assert_eq!(
        manifest["content_scripts"][0]["run_at"],
        json!("document_start")
    );
    assert_eq!(
        manifest["content_scripts"][0]["matches"],
        json!(ardia_state::boosts::matches_for("github.com"))
    );
    manager.shutdown();
}

#[test]
fn the_live_update_posts_a_result_the_evaluator_accepts() {
    let js = live_js("boost-s-x", "a{content:\"</style>\"}");
    assert!(crate::page_script::posts_its_result(&js));
    assert!(crate::page_script::posts_only_strings(&js));
}
