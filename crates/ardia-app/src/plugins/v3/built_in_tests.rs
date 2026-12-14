use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::json;

use super::fake_engine::{EngineEnv, FakeEngine, WAIT};
use super::pillars::{Pillars, Shared};
use super::scripts::{ScriptSet, parse_style};

#[test]
fn built_in_styles_install_outlive_plugin_cleanup_and_leave_when_empty() {
    let data = tempfile::tempdir().unwrap();
    let engine = FakeEngine::with_profiles(&["Default", "Profile 1"]);
    let env = Arc::new(EngineEnv {
        engine: Arc::clone(&engine),
    });
    let shared = Shared::new(data.path(), env, true);
    let mut set = ScriptSet::default();
    let spec = json!({ "matches": ["https://github.com/*"], "css": "a{}" });
    set.put_style(parse_style(&spec, Some(&[]), "one".into()).unwrap())
        .unwrap();
    let pages = Pillars::built_in("built-in", "Built In", set, &shared);
    shared.reconcile_orphans(BTreeSet::new());
    pages.start();
    assert!(shared.lane.settle(WAIT));
    assert_eq!(engine.total(), 2, "every profile gets the styles");

    shared.reconcile_orphans(BTreeSet::new());
    assert!(shared.lane.settle(WAIT));
    assert_eq!(engine.total(), 2, "plugin cleanup leaves them alone");

    *pages.scripts.lock() = ScriptSet::default();
    pages.rearm();
    assert!(shared.lane.settle(WAIT));
    assert_eq!(engine.total(), 0, "nothing stays once every style is gone");
    shared.stop();
}
