use ardia_state::boosts::{Boost, MAX_CODE_BYTES, MAX_SITES, site_of};
use serde_json::{Value, json};

use super::kit::{bad, failed, shown};
use super::schema;
use super::table::{SocketMethod, method};
use crate::coordinator::AppCoordinator;
use crate::ipc::ControlError;

const SITE_SHAPE: &str = "a site like example.com: a host name with no scheme, path or wildcard, and a port only for localhost or an IP address";

fn site_arg(value: Option<&Value>) -> Result<String, ControlError> {
    let typed = value.and_then(Value::as_str).unwrap_or_default().trim();
    let plain = !typed.is_empty()
        && !typed.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, '/' | '\\' | '*' | '?' | '#' | '@' | '%')
        });
    let site = plain
        .then(|| site_of(&format!("http://{typed}/")))
        .flatten();
    match site {
        Some(site) if !typed.contains(':') || site.contains(':') => Ok(site),
        _ => Err(bad(format!("{} isn't {SITE_SHAPE}.", shown(value)))),
    }
}

fn code_arg(params: &Value, key: &str) -> Result<Option<String>, ControlError> {
    let Some(code) = params.get(key).and_then(Value::as_str) else {
        return Ok(None);
    };
    if code.len() > MAX_CODE_BYTES {
        return Err(bad(format!(
            "{key} is {} KB; a Boost keeps at most {} KB of it.",
            code.len().div_ceil(1024),
            MAX_CODE_BYTES / 1024
        )));
    }
    Ok(Some(code.to_owned()))
}

fn row(site: &str, boost: &Boost) -> Value {
    json!({
        "site": site,
        "enabled": boost.enabled,
        "css": boost.css,
        "js": boost.js,
        "jsEnabled": boost.js_enabled,
    })
}

fn redraw_windows(c: &AppCoordinator) {
    for window in c.store().snapshot().window_order.iter() {
        c.touch(window.clone());
    }
    c.wake();
}

fn list(c: &AppCoordinator, _: u64, _: &Value) -> Result<Value, ControlError> {
    let boosts = c.kept_boosts();
    let mut kept: Vec<(&str, &Boost)> = boosts.iter().collect();
    kept.sort_by_key(|(site, _)| *site);
    Ok(Value::Array(
        kept.into_iter()
            .map(|(site, boost)| row(site, boost))
            .collect(),
    ))
}

fn get(c: &AppCoordinator, _: u64, p: &Value) -> Result<Value, ControlError> {
    let site = site_arg(p.get("site"))?;
    Ok(c.kept_boosts()
        .get(&site)
        .map_or(Value::Null, |boost| row(&site, boost)))
}

fn set(c: &AppCoordinator, _: u64, p: &Value) -> Result<Value, ControlError> {
    let site = site_arg(p.get("site"))?;
    let css = code_arg(p, "css")?;
    let js = code_arg(p, "js")?;
    let mut boost = c.kept_boosts().get(&site).cloned().unwrap_or_default();
    if let Some(css) = css {
        boost.css = css;
    }
    if let Some(js) = js {
        boost.js = js;
    }
    if let Some(on) = p.get("jsEnabled").and_then(Value::as_bool) {
        boost.js_enabled = on;
    }
    if let Some(on) = p.get("enabled").and_then(Value::as_bool) {
        boost.enabled = on;
    }
    let wanted = boost.clone().sanitized();
    ardia_ui::boosts::store(c, &site, Some(boost));
    let kept = c.kept_boosts();
    let stored = kept.get(&site);
    if stored.is_none() && !wanted.is_plain() {
        return Err(failed(format!(
            "Ardia keeps Boosts for at most {MAX_SITES} sites; remove one with boosts.remove first."
        )));
    }
    redraw_windows(c);
    Ok(row(&site, stored.unwrap_or(&wanted)))
}

fn remove(c: &AppCoordinator, _: u64, p: &Value) -> Result<Value, ControlError> {
    let site = site_arg(p.get("site"))?;
    let removed = c.kept_boosts().get(&site).is_some();
    if removed {
        ardia_ui::boosts::store(c, &site, None);
        redraw_windows(c);
    }
    Ok(json!({ "site": site, "removed": removed }))
}

fn site_param() -> Value {
    schema::text(
        "A site like example.com: no scheme, path or wildcard; www. is dropped, and a port is kept only for localhost or an IP address",
    )
}

fn site_params() -> Value {
    schema::obj(json!({ "site": site_param() }), &["site"])
}

pub const METHODS: &[SocketMethod] = &[
    method! {
        "boosts.list", false, Now(list), "[{site, enabled, css, js, jsEnabled}]",
        "Every site Boost, sorted by site: whether it's on, its custom CSS, its custom JavaScript and whether that JavaScript runs",
        schema::empty()
    },
    method! {
        "boosts.get", false, Now(get), "{site, enabled, css, js, jsEnabled} | null",
        "One site's Boost, or null when the site has none",
        site_params()
    },
    method! {
        "boosts.set", true, Now(set), "{site, enabled, css, js, jsEnabled}",
        "Create or change a site's Boost, as the Boost panel does: only the fields given change, the panel's colors, fonts and hidden elements stay, it applies to the site's open tabs at once, and it covers the site's subdomains. JavaScript runs only while jsEnabled is true, which stays as it was unless given. css and js are at most 256 KB each",
        schema::obj(json!({
            "site": site_param(),
            "css": schema::text("Custom CSS for the site"),
            "js": schema::text("Custom JavaScript for the site, run in an isolated world once the page is idle"),
            "jsEnabled": schema::bool("Whether the custom JavaScript runs"),
            "enabled": schema::bool("Whether the whole Boost is on")
        }), &["site"])
    },
    method! {
        "boosts.remove", true, Now(remove), "{site, removed}",
        "Delete a site's Boost, as the Boost panel's reset does, and take it off the site's open tabs",
        site_params()
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site_boosts::tests::{app, open};
    use ardia_engine::mock::MockCall;
    use ardia_state::boosts::{script_id, style_id};

    fn call(c: &AppCoordinator, method: &str, params: Value) -> Result<Value, ControlError> {
        c.answer_control(method, &params)
    }

    fn looked() -> Boost {
        Boost {
            dark: true,
            brightness: 120,
            zaps: vec![".ad".into()],
            css: "body { margin: 0 }".into(),
            ..Boost::default()
        }
    }

    #[test]
    fn set_creates_a_boost_the_panel_reads_and_get_and_list_show_it() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app(dir.path());
        assert_eq!(call(&app, "boosts.list", json!({})).unwrap(), json!([]));
        assert_eq!(
            call(&app, "boosts.get", json!({ "site": "example.com" })).unwrap(),
            Value::Null
        );

        let made = call(
            &app,
            "boosts.set",
            json!({ "site": "WWW.Example.com", "css": "p { color: red }" }),
        )
        .unwrap();
        let wanted = json!({
            "site": "example.com",
            "enabled": true,
            "css": "p { color: red }",
            "js": "",
            "jsEnabled": false,
        });
        assert_eq!(made, wanted);
        assert_eq!(
            app.kept_boosts().get("example.com").map(|b| b.css.as_str()),
            Some("p { color: red }")
        );
        assert_eq!(
            call(&app, "boosts.get", json!({ "site": "example.com" })).unwrap(),
            wanted
        );
        call(
            &app,
            "boosts.set",
            json!({ "site": "alpha.dev", "css": "a{}" }),
        )
        .unwrap();
        let sites: Vec<Value> = call(&app, "boosts.list", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["site"].clone())
            .collect();
        assert_eq!(sites, vec![json!("alpha.dev"), json!("example.com")]);
    }

    #[test]
    fn set_merges_into_the_kept_boost_and_leaves_every_look_field_alone() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app(dir.path());
        ardia_ui::boosts::store(app.as_ref(), "github.com", Some(looked()));

        let changed = call(
            &app,
            "boosts.set",
            json!({ "site": "github.com", "js": "document.title = 'x'" }),
        )
        .unwrap();
        assert_eq!(changed["css"], "body { margin: 0 }");
        assert_eq!(changed["js"], "document.title = 'x'");
        assert_eq!(
            changed["jsEnabled"], false,
            "new JavaScript doesn't switch itself on"
        );
        let kept = app.kept_boosts().get("github.com").cloned().unwrap();
        assert_eq!(
            kept,
            Boost {
                js: "document.title = 'x'".into(),
                ..looked()
            }
        );

        call(
            &app,
            "boosts.set",
            json!({ "site": "github.com", "jsEnabled": true }),
        )
        .unwrap();
        call(
            &app,
            "boosts.set",
            json!({ "site": "github.com", "enabled": false }),
        )
        .unwrap();
        let kept = app.kept_boosts().get("github.com").cloned().unwrap();
        assert_eq!(
            kept,
            Boost {
                js: "document.title = 'x'".into(),
                js_enabled: true,
                enabled: false,
                ..looked()
            }
        );
    }

    #[test]
    fn a_set_reaches_open_tabs_and_redraws_windows_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let (app, engine) = app(dir.path());
        let tab = open(&app, "https://news.example.com/today");
        let engine_tab = app.engine_tab(&tab).expect("an engine tab");
        let window = app.focused_window().expect("a window");
        app.pump();
        engine.take_calls();

        call(
            &app,
            "boosts.set",
            json!({ "site": "example.com", "css": "h1 { color: teal }", "js": "1", "jsEnabled": true }),
        )
        .unwrap();
        let restyled = engine.take_calls().into_iter().any(|call| {
            matches!(call, MockCall::Evaluate(tab, code)
                if tab == engine_tab && code.contains("h1 { color: teal }"))
        });
        assert!(restyled, "the open tab is restyled at once");
        let set = app.site_boosts.set.lock().clone();
        assert!(
            set.styles
                .iter()
                .any(|style| style.id == style_id("example.com")
                    && style.css.contains("h1 { color: teal }"))
        );
        assert!(
            set.scripts
                .iter()
                .any(|script| script.id == script_id("example.com"))
        );
        assert!(app.pump().refresh.contains(&window));

        call(
            &app,
            "boosts.set",
            json!({ "site": "example.com", "jsEnabled": false }),
        )
        .unwrap();
        assert!(
            !app.site_boosts
                .set
                .lock()
                .scripts
                .iter()
                .any(|script| script.id == script_id("example.com"))
        );
    }

    #[test]
    fn remove_deletes_the_boost_and_says_whether_there_was_one() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app(dir.path());
        ardia_ui::boosts::store(app.as_ref(), "github.com", Some(looked()));

        assert_eq!(
            call(&app, "boosts.remove", json!({ "site": "github.com" })).unwrap(),
            json!({ "site": "github.com", "removed": true })
        );
        assert!(app.kept_boosts().get("github.com").is_none());
        assert!(
            !app.site_boosts
                .set
                .lock()
                .styles
                .iter()
                .any(|style| style.id == style_id("github.com"))
        );
        assert_eq!(
            call(&app, "boosts.remove", json!({ "site": "github.com" })).unwrap(),
            json!({ "site": "github.com", "removed": false })
        );
    }

    #[test]
    fn sites_that_arent_one_host_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app(dir.path());
        for site in [
            "",
            "*.example.com",
            "https://example.com",
            "example.com/path",
            "example.com:8080",
            "exa mple.com",
            "user@example.com",
            "[::1]",
            "..",
        ] {
            for method in ["boosts.get", "boosts.set", "boosts.remove"] {
                let problem = call(&app, method, json!({ "site": site })).unwrap_err();
                assert_eq!(problem.code, "bad_request", "{method} {site}");
                assert!(
                    problem.message.contains("isn't a site like example.com"),
                    "{method} {site}: {}",
                    problem.message
                );
            }
        }
        assert!(app.kept_boosts().iter().next().is_none());
        assert_eq!(
            call(
                &app,
                "boosts.set",
                json!({ "site": "localhost:3000", "css": "a{}" })
            )
            .unwrap()["site"],
            "localhost:3000"
        );
        assert!(call(&app, "boosts.set", json!({ "site": 3 })).is_err());
        assert!(call(&app, "boosts.set", json!({ "site": "a.com", "extra": 1 })).is_err());
    }

    #[test]
    fn oversized_code_is_refused_and_nothing_changes() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _) = app(dir.path());
        ardia_ui::boosts::store(app.as_ref(), "github.com", Some(looked()));
        let big = "a".repeat(MAX_CODE_BYTES + 1);
        for key in ["css", "js"] {
            let problem = call(
                &app,
                "boosts.set",
                json!({ "site": "github.com", key: big }),
            )
            .unwrap_err();
            assert_eq!(problem.code, "bad_request", "{key}");
            assert!(
                problem.message.contains("at most 256 KB"),
                "{}",
                problem.message
            );
        }
        assert_eq!(app.kept_boosts().get("github.com"), Some(&looked()));
        let fits = "a".repeat(MAX_CODE_BYTES);
        call(
            &app,
            "boosts.set",
            json!({ "site": "github.com", "css": fits }),
        )
        .unwrap();
        assert_eq!(
            app.kept_boosts().get("github.com").unwrap().css.len(),
            MAX_CODE_BYTES
        );
    }

    #[test]
    fn plugins_can_reach_every_boost_method() {
        for method in METHODS {
            assert_eq!(
                crate::plugins::v3::host::browser::call_refusal(method.name),
                None,
                "{}",
                method.name
            );
            assert!(
                crate::control_ops::table::listed().any(|listed| listed.name == method.name),
                "{} is listed",
                method.name
            );
        }
    }
}
