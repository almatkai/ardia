use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use ardia_state::boosts::{Boost, Boosts, Paint};
use ardia_state::{BrowserState, TabId};
use parking_lot::Mutex;
use serde_json::{Value, json};

use crate::coordinator::AppCoordinator;
use crate::plugins::v3::Manager;
use crate::plugins::v3::contributions::{RunAt, World};
use crate::plugins::v3::pillars::Pillars;
use crate::plugins::v3::scripts::{
    LiveScript, LiveStyle, Rule, ScriptSet, WEBKIT_STYLE_ID, WEBKIT_STYLE_MARK,
};
use crate::plugins::v3::url_match;

pub const OWNER: &str = "ardia-site-boosts";
pub const SETTLE: Duration = Duration::from_millis(600);
const NAME: &str = "Boosts";
const PAINTER: &str = include_str!("../assets/boosts/page_paint.js");
const RESTYLER: &str = include_str!("../assets/boosts/page_look.js");

#[derive(Default)]
pub struct SiteBoosts {
    kept: Mutex<Option<Arc<Boosts>>>,
    pub(crate) set: Mutex<ScriptSet>,
    pages: Mutex<Option<Arc<Pillars>>>,
    edits: Arc<AtomicU64>,
    unsaved: AtomicBool,
}

pub fn live_js(id: &str, css: &str) -> String {
    format!(
        r#"(() => {{
  const key = Symbol.for("ardia.site.boosts");
  if (!globalThis[key]) Object.defineProperty(globalThis, key, {{ value: new Map() }});
  const sheets = globalThis[key];
  const id = {id};
  const css = {css};
  for (const old of document.querySelectorAll("style[{mark}]")) {{
    if (old.getAttribute({mark_text}) === {owner} && old.getAttribute({id_mark}) === id) old.textContent = "";
  }}
  let sheet = sheets.get(id);
  if (!sheet) {{
    sheet = new CSSStyleSheet();
    sheets.set(id, sheet);
  }}
  sheet.replaceSync(css);
  if (!document.adoptedStyleSheets.includes(sheet)) {{
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  }}
}})();
post("result", "null");"#,
        id = Value::from(id),
        css = Value::from(css),
        mark = WEBKIT_STYLE_MARK,
        mark_text = json!(WEBKIT_STYLE_MARK),
        id_mark = json!(WEBKIT_STYLE_ID),
        owner = json!(crate::plugins::v3::host::owner_of(OWNER)),
    )
}

fn paint_js(paint: Option<&Paint>) -> String {
    let look = paint.and_then(|paint| paint.look);
    format!(
        "({})({});\n({})({});",
        RESTYLER.trim(),
        json!(look),
        PAINTER.trim(),
        json!(paint)
    )
}

pub fn live_paint_js(paint: Option<&Paint>) -> String {
    format!("{}\npost(\"result\", \"null\");", paint_js(paint))
}

fn scoped(code: &str) -> String {
    format!("(() => {{\n{code}\n}})();")
}

pub fn shown_tabs(state: &BrowserState, matches: &[String]) -> Vec<TabId> {
    state
        .tabs
        .values()
        .filter(|tab| !tab.profile_id.is_incognito())
        .filter(|tab| url_match::matches_url(matches, &[], &tab.url))
        .map(|tab| tab.id.clone())
        .collect()
}

impl AppCoordinator {
    pub fn kept_boosts(&self) -> Arc<Boosts> {
        let mut kept = self.site_boosts.kept.lock();
        Arc::clone(kept.get_or_insert_with(|| {
            let dir = self.config().data_dir.as_deref();
            Arc::new(
                dir.map(|dir| Boosts::load(&ardia_state::DataDir::new(dir)))
                    .unwrap_or_default(),
            )
        }))
    }

    pub(crate) fn keep_site_boost(&self, site: &str, boost: Option<Boost>) {
        let mut next = self.kept_boosts();
        if !Arc::make_mut(&mut next).set(site, boost) {
            return;
        }
        *self.site_boosts.kept.lock() = Some(next);
        self.site_boosts.unsaved.store(true, Ordering::Release);
        self.settle_site_boosts();
    }

    pub(crate) fn save_site_boosts(&self) {
        if !self.site_boosts.unsaved.swap(false, Ordering::AcqRel) {
            return;
        }
        let Some(dir) = self.config().data_dir.as_deref() else {
            return;
        };
        let boosts = self.kept_boosts();
        if let Err(problem) = boosts.save(&ardia_state::DataDir::new(dir)) {
            log::warn!("boosts weren't saved: {problem}");
        }
    }

    pub(crate) fn start_site_boosts(&self, manager: &Arc<Manager>) {
        let boosts = self.kept_boosts();
        for (site, _) in boosts.iter() {
            ardia_ui::boosts::apply(self, site);
        }
        let set = self.site_boosts.set.lock().clone();
        let pages = manager.built_in_page_assets(OWNER, NAME, set);
        pages.start();
        *self.site_boosts.pages.lock() = Some(pages);
    }

    pub(crate) fn put_site_style(&self, id: &str, matches: Vec<String>, css: String) {
        let style = LiveStyle {
            id: id.to_owned(),
            rule: Rule {
                matches: matches.clone(),
                ..Rule::default()
            },
            css: css.clone(),
            runtime: true,
        };
        {
            let mut set = self.site_boosts.set.lock();
            match set.styles.iter_mut().find(|known| known.id == id) {
                Some(known) if *known == style => return,
                Some(known) => *known = style,
                None => set.styles.push(style),
            }
        }
        self.site_assets_changed();
        self.restyle_open_tabs(id, &matches, &css);
    }

    pub(crate) fn drop_site_style(&self, id: &str) {
        let matches = {
            let mut set = self.site_boosts.set.lock();
            let Some(at) = set.styles.iter().position(|known| known.id == id) else {
                return;
            };
            set.styles.remove(at).rule.matches
        };
        self.site_assets_changed();
        self.restyle_open_tabs(id, &matches, "");
    }

    pub(crate) fn put_site_paint(&self, id: &str, matches: Vec<String>, paint: Paint) {
        let script = LiveScript {
            id: id.to_owned(),
            rule: Rule {
                matches: matches.clone(),
                ..Rule::default()
            },
            run_at: RunAt::DocumentStart,
            world: World::Main,
            code: vec![paint_js(Some(&paint))],
            runtime: true,
        };
        if self.keep_script(script) {
            self.site_assets_changed();
            self.repaint_open_tabs(&matches, Some(&paint));
        }
    }

    pub(crate) fn drop_site_paint(&self, id: &str) {
        let matches = {
            let mut set = self.site_boosts.set.lock();
            let Some(at) = set.scripts.iter().position(|known| known.id == id) else {
                return;
            };
            set.scripts.remove(at).rule.matches
        };
        self.site_assets_changed();
        self.repaint_open_tabs(&matches, None);
    }

    fn keep_script(&self, script: LiveScript) -> bool {
        let mut set = self.site_boosts.set.lock();
        match set.scripts.iter_mut().find(|known| known.id == script.id) {
            Some(known) if *known == script => return false,
            Some(known) => *known = script,
            None => set.scripts.push(script),
        }
        true
    }

    pub(crate) fn put_site_script(&self, id: &str, matches: Vec<String>, code: String) {
        let script = LiveScript {
            id: id.to_owned(),
            rule: Rule {
                matches,
                ..Rule::default()
            },
            run_at: RunAt::DocumentIdle,
            world: World::Isolated,
            code: vec![scoped(&code)],
            runtime: true,
        };
        if self.keep_script(script) {
            self.site_assets_changed();
        }
    }

    pub(crate) fn drop_site_script(&self, id: &str) {
        if self.site_boosts.set.lock().remove_script(id) {
            self.site_assets_changed();
        }
    }

    fn site_assets_changed(&self) {
        let pages = self.site_boosts.pages.lock().clone();
        if let Some(pages) = pages {
            *pages.scripts.lock() = self.site_boosts.set.lock().clone();
            pages.publish_webkit();
        }
        self.settle_site_boosts();
    }

    fn settle_site_boosts(&self) {
        let edits = Arc::clone(&self.site_boosts.edits);
        let edit = edits.fetch_add(1, Ordering::AcqRel) + 1;
        let me = self.weak();
        crate::counted::schedule_under("ardia-site-boosts", SETTLE, move || {
            if edits.load(Ordering::Acquire) != edit {
                return;
            }
            let Some(me) = me.upgrade() else {
                return;
            };
            me.save_site_boosts();
            let pages = me.site_boosts.pages.lock().clone();
            if let Some(pages) = pages {
                pages.rearm();
            }
        });
    }

    fn repaint_open_tabs(&self, matches: &[String], paint: Option<&Paint>) {
        let js = live_paint_js(paint);
        for tab in shown_tabs(&self.store().snapshot(), matches) {
            let shown = self.evaluate_page(&tab, &js);
            self.spawn(async move {
                shown.await;
            });
            self.show_space_behind(&tab);
        }
    }

    fn restyle_open_tabs(&self, id: &str, matches: &[String], css: &str) {
        let js = live_js(id, css);
        for tab in shown_tabs(&self.store().snapshot(), matches) {
            if crate::webkit::page::has(&tab) {
                continue;
            }
            let Some(engine_tab) = self.engine_tab(&tab) else {
                continue;
            };
            let shown = self.evaluate_engine_tab(
                engine_tab,
                &js,
                Some(crate::page_script::EVALUATE_DEADLINE),
            );
            self.spawn(async move {
                shown.await;
            });
        }
    }
}

#[cfg(test)]
#[path = "site_boosts_tests.rs"]
pub(crate) mod tests;
