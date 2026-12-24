use std::time::Duration;

use ardia_engine::{BrowserEngine, EngineTabId};
use serde_json::{Value, json};

const DEADLINE: Duration = Duration::from_secs(5);
const MOST: usize = 32;
pub(super) const PROTOTYPE: &str = "HTMLMediaElement.prototype";
pub(super) const HOLD: &str = "new Promise((done) => { globalThis.__ardiaSpectrumHold = done; })";
pub(super) const LET_GO: &str =
    "globalThis.__ardiaSpectrumHold?.(); delete globalThis.__ardiaSpectrumHold;";
pub(super) const ADOPT: &str =
    "function () { return globalThis.__ardiaSpectrumAdopt?.(this) ?? false; }";

async fn call(
    engine: &dyn BrowserEngine,
    tab: EngineTabId,
    method: &str,
    params: Value,
) -> Option<Value> {
    engine
        .devtools_call(tab, method, Some(params), DEADLINE)
        .await
        .ok()
}

async fn elements(engine: &dyn BrowserEngine, tab: EngineTabId) -> Option<Vec<String>> {
    let prototype = call(
        engine,
        tab,
        "Runtime.evaluate",
        json!({"expression": PROTOTYPE}),
    )
    .await?;
    let found = call(
        engine,
        tab,
        "Runtime.queryObjects",
        json!({
            "prototypeObjectId": prototype.pointer("/result/objectId")?.as_str()?,
        }),
    )
    .await?;
    let listed = call(
        engine,
        tab,
        "Runtime.getProperties",
        json!({
            "objectId": found.pointer("/objects/objectId")?.as_str()?,
            "ownProperties": true,
        }),
    )
    .await?;
    Some(
        listed
            .get("result")?
            .as_array()?
            .iter()
            .filter(|entry| entry.pointer("/value/subtype").and_then(Value::as_str) == Some("node"))
            .filter_map(|entry| {
                entry
                    .pointer("/value/objectId")?
                    .as_str()
                    .map(str::to_owned)
            })
            .take(MOST)
            .collect(),
    )
}

async fn hand_over(
    engine: &dyn BrowserEngine,
    tab: EngineTabId,
    world: i64,
    element: &str,
) -> Option<()> {
    let node = call(
        engine,
        tab,
        "DOM.describeNode",
        json!({"objectId": element}),
    )
    .await?;
    let ours = call(
        engine,
        tab,
        "DOM.resolveNode",
        json!({
            "backendNodeId": node.pointer("/node/backendNodeId")?.as_i64()?,
            "executionContextId": world,
        }),
    )
    .await?;
    call(
        engine,
        tab,
        "Runtime.callFunctionOn",
        json!({
            "objectId": ours.pointer("/object/objectId")?.as_str()?,
            "functionDeclaration": ADOPT,
            "returnByValue": true,
        }),
    )
    .await?;
    Some(())
}

pub(super) async fn adopt(engine: &dyn BrowserEngine, tab: EngineTabId, world: i64) {
    let open = engine.devtools_call(
        tab,
        "Runtime.evaluate",
        Some(json!({"expression": HOLD, "contextId": world, "awaitPromise": true})),
        DEADLINE * 2,
    );
    for element in elements(engine, tab).await.unwrap_or_default() {
        let _ = hand_over(engine, tab, world, &element).await;
    }
    let _ = call(
        engine,
        tab,
        "Runtime.evaluate",
        json!({"expression": LET_GO, "contextId": world}),
    )
    .await;
    let _ = open.await;
}
