use std::sync::Arc;

use ardia_shell::{HostModule, Responder, Signature};
use ardia_state::docks::{DockOp, valid_panel_id};
use ardia_state::{Action, WindowId};
use ardia_ui::chrome_slots::DockPanelInfo;
use serde_json::{Map, Value};

use super::super::capabilities::Capability;
use super::super::ui::UiOp;
use super::browser::focused_window;
use super::state::window_visible;
use super::{PluginCtx, STOPPED, options_arg, text_arg};

#[derive(Clone, Copy)]
enum Verb {
    Show,
    Hide,
    Toggle,
    Shown,
}

const OPTIONS: &str = "{ windowId?: string }";

pub fn with_dock_visibility(module: HostModule, ctx: &Arc<PluginCtx>) -> HostModule {
    [
        ("showDock", Verb::Show),
        ("hideDock", Verb::Hide),
        ("toggleDock", Verb::Toggle),
        ("dockShown", Verb::Shown),
    ]
    .into_iter()
    .fold(module, |module, (name, verb)| {
        let ctx = Arc::clone(ctx);
        module.async_fn(
            name,
            Signature::new()
                .param("id", "string")
                .opt_param("options", OPTIONS)
                .returns("boolean"),
            move |args, responder| start(&ctx, verb, &args, responder),
        )
    })
}

fn start(ctx: &Arc<PluginCtx>, verb: Verb, args: &[Value], responder: Responder) {
    if !ctx.alive() {
        return responder.reject(STOPPED);
    }
    if !ctx.manifest.capabilities.has(Capability::Chrome) {
        return responder.reject("Dock panels require capabilities.chrome");
    }
    let id = match text_arg(args, 0, "id") {
        Ok(id) if valid_panel_id(&id) => id,
        _ => return responder.reject("id must be 1 to 128 bytes with no spaces"),
    };
    let options = options_arg(args, 1);
    if let Some(declared) = ctx.manifest.docks.iter().find(|dock| dock.id == id) {
        let info = DockPanelInfo {
            edge: declared.edge,
            owner: ctx.owner().into(),
            starts_hidden: declared.hidden,
        };
        return ctx.io(responder, move |ctx| apply(ctx, verb, &id, &info, &options));
    }
    let later = Arc::clone(ctx);
    let panel = id.clone();
    ctx.ui.send(UiOp::DockPanelInfo {
        owner: ctx.owner(),
        id,
        reply: Box::new(move |found| match found {
            Err(problem) => responder.reject(problem),
            Ok(info) => later.io(responder, move |ctx| {
                apply(ctx, verb, &panel, &info, &options)
            }),
        }),
    });
}

fn apply(
    ctx: &PluginCtx,
    verb: Verb,
    panel: &str,
    info: &DockPanelInfo,
    options: &Map<String, Value>,
) -> Result<Value, String> {
    let state = ctx.env.state().ok_or(STOPPED)?;
    let private_windows = ctx.effective.private_windows;
    let window = match options.get("windowId").and_then(Value::as_str) {
        Some(raw) => {
            let window = WindowId::new(raw);
            if !window_visible(&state, &window, private_windows) {
                return Err(format!("there's no window {raw}"));
            }
            window
        }
        None => focused_window(&state, private_windows).ok_or("there's no browser window open")?,
    };
    let shown = state
        .window(window.as_str())
        .ok_or_else(|| format!("there's no window {window}"))?
        .docks
        .is_visible(panel, info.starts_hidden);
    let visible = match verb {
        Verb::Shown => return Ok(Value::Bool(shown)),
        Verb::Show => true,
        Verb::Hide => false,
        Verb::Toggle => !shown,
    };
    ctx.env.dispatch(Action::Dock {
        window,
        op: DockOp::SetVisible {
            edge: info.edge,
            panel: panel.to_owned(),
            visible,
        },
    })?;
    Ok(Value::Bool(visible))
}
