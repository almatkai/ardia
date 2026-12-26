use std::sync::Arc;

use ardia_engine::{BrowserEngine, MockBrowserEngine, mock::MockCall};
use ardia_state::boosts::{Boost, paint_id};
use ardia_state::ids::IdGen;
use ardia_state::persistence::session::{LoadOptions, SessionData};
use ardia_state::{Action, BrowserState, BrowserStore, DataDir, NewTab, TabId};
use ardia_ui::boosts::store;

use super::*;
use crate::coordinator::CoordinatorConfig;

pub(crate) fn app(data_dir: &std::path::Path) -> (Arc<AppCoordinator>, Arc<MockBrowserEngine>) {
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

pub(crate) fn open(app: &AppCoordinator, url: &str) -> TabId {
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
            MockCall::Evaluate(tab, code) if code.contains("ardia.site.boost") => Some((tab, code)),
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
            assert!(code.contains("\"dark\":true"));
            tab
        })
        .collect();
    tabs.sort();
    let mut wanted = vec![engine_tab(&one), engine_tab(&two)];
    wanted.sort();
    assert_eq!(tabs, wanted);
    assert!(!tabs.contains(&engine_tab(&other)));
    assert_eq!(app.site_boosts.set.lock().scripts.len(), 1);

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
            .all(|(_, code)| code.contains("(null);\npost("))
    );
    assert!(app.site_boosts.set.lock().scripts.is_empty());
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
    assert_eq!(set.scripts.len(), 1, "a boost that's off stays out");
    assert_eq!(set.scripts[0].id, paint_id("github.com"));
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
    assert_eq!(manifest["content_scripts"][0]["world"], json!("MAIN"));
    assert_eq!(
        manifest["content_scripts"][0]["matches"],
        json!(ardia_state::boosts::matches_for("github.com"))
    );
    manager.shutdown();
}

#[test]
fn the_live_update_posts_a_result_the_evaluator_accepts() {
    for js in [
        live_js("boost-s-x", "a{content:\"</style>\"}"),
        live_paint_js(dark().paint().as_ref()),
        live_paint_js(None),
    ] {
        assert!(crate::page_script::posts_its_result(&js));
        assert!(crate::page_script::posts_only_strings(&js));
    }
}

fn script_of(app: &AppCoordinator, site: &str) -> Option<LiveScript> {
    let id = ardia_state::boosts::script_id(site);
    let set = app.site_boosts.set.lock();
    set.scripts.iter().find(|script| script.id == id).cloned()
}

fn scripted() -> Boost {
    Boost {
        js: "document.title = 'boosted'".into(),
        js_enabled: true,
        ..Boost::default()
    }
}

#[test]
fn javascript_is_registered_only_while_on_and_only_for_its_site() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    open(&app, "https://github.com/a");
    engine.take_calls();
    store(
        app.as_ref(),
        "github.com",
        Some(Boost {
            js_enabled: false,
            ..scripted()
        }),
    );
    assert_eq!(script_of(&app, "github.com"), None, "off by default");

    store(app.as_ref(), "github.com", Some(scripted()));
    let script = script_of(&app, "github.com").expect("a script");
    assert_eq!(script.world, World::Isolated);
    assert_eq!(
        script.rule.matches,
        ardia_state::boosts::matches_for("github.com")
    );
    assert!(!script.rule.all_frames);
    assert!(script.code[0].contains("document.title = 'boosted'"));
    assert_eq!(app.site_boosts.set.lock().scripts.len(), 1);
    assert!(
        !engine
            .take_calls()
            .iter()
            .any(|call| matches!(call, MockCall::Evaluate(_, code) if code.contains("boosted"))),
        "the open page waits for its next navigation"
    );

    store(
        app.as_ref(),
        "github.com",
        Some(Boost {
            enabled: false,
            dark: true,
            ..scripted()
        }),
    );
    let set = app.site_boosts.set.lock().clone();
    assert!(
        set.scripts.is_empty() && set.styles.is_empty(),
        "Off stops both"
    );

    store(app.as_ref(), "github.com", Some(scripted()));
    store(app.as_ref(), "github.com", None);
    assert_eq!(script_of(&app, "github.com"), None);
}

#[test]
fn javascript_runs_in_the_isolated_world_of_its_own_site_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    {
        let (app, _) = app(dir.path());
        store(app.as_ref(), "github.com", Some(scripted()));
        store(
            app.as_ref(),
            "quiet.example",
            Some(Boost {
                js_enabled: false,
                ..scripted()
            }),
        );
        app.save_site_boosts();
    }
    let (app, _) = app(dir.path());
    let manager = crate::plugins::v3::create(&app, dir.path(), true);
    app.start_site_boosts(&manager);
    let pages = app.site_boosts.pages.lock().clone().expect("page assets");
    let files = pages.scripts.lock().synthesize(OWNER, NAME, None);
    let manifest = &files
        .iter()
        .find(|(name, _)| name == "manifest.json")
        .unwrap()
        .1;
    let manifest: Value = serde_json::from_str(manifest).unwrap();
    let listed = manifest["content_scripts"].as_array().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["world"], json!("ISOLATED"));
    assert_eq!(
        listed[0]["matches"],
        json!(ardia_state::boosts::matches_for("github.com"))
    );
    manager.shutdown();
}

#[test]
fn zapped_selectors_reach_every_open_tab_of_the_site() {
    let dir = tempfile::tempdir().unwrap();
    let (app, engine) = app(dir.path());
    open(&app, "https://github.com/a");
    open(&app, "https://gist.github.com/b");
    engine.take_calls();
    let mut boost = Boost::default();
    assert!(boost.zap("#ad"));
    store(app.as_ref(), "github.com", Some(boost.clone()));
    let shown = restyled(&engine);
    assert_eq!(shown.len(), 2);
    assert!(
        shown
            .iter()
            .all(|(_, code)| code.contains("#ad{display:none !important}"))
    );
    boost.restore("#ad");
    store(app.as_ref(), "github.com", Some(boost));
    assert!(
        restyled(&engine)
            .iter()
            .all(|(_, code)| code.contains("const css = \"\""))
    );
}

#[test]
fn the_painter_never_adds_a_shadow_to_text() {
    assert!(!PAINTER.contains("text-shadow"));
}

#[test]
fn the_toolbar_is_told_after_every_repaint() {
    for repaint in [
        "roots.forEach(undress);",
        "root.adoptedStyleSheets = next;",
        "made.replaceSync(out.join(\"\\n\"));",
        "if (changed || !document.adoptedStyleSheets.includes(base)) roots.forEach(dress);",
    ] {
        let after: Vec<&str> = PAINTER.split(repaint).skip(1).collect();
        assert!(!after.is_empty(), "{repaint}");
        for rest in after {
            assert!(rest.trim_start().starts_with("tell();"), "{repaint}");
        }
    }
    assert!(PAINTER.contains("root.setAttribute(\"class\", marked)"));
    for sampler in [
        include_str!("../../ardia-engine/src/page_script.js"),
        include_str!("../../ardia-webkit/assets/webkit/world.js"),
    ] {
        assert!(sampler.contains("attributeFilter: [\"class\", \"style\", \"data-theme\"]"));
    }
}
#[test]
fn a_look_reaches_the_page_and_is_taken_off_with_the_boost() {
    let look = Boost {
        look: Some(ardia_state::boosts::Look::Soft),
        ..Boost::default()
    };
    let on = live_paint_js(look.paint().as_ref());
    assert!(on.contains("(\"soft\");\n("));
    assert!(on.contains("\"look\":\"soft\""));
    let off = live_paint_js(None);
    assert_eq!(off.matches("(null);\n").count(), 2);
}
