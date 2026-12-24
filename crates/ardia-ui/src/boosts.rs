use ardia_state::boosts::{Boost, matches_for, paint_id, script_id, style_id};

use crate::UiHost;

pub fn store(host: &dyn UiHost, site: &str, boost: Option<Boost>) {
    host.keep_boost(site, boost);
    apply(host, site);
}

pub fn apply(host: &dyn UiHost, site: &str) {
    let boosts = host.boosts();
    let boost = boosts.get(site);
    let css = boost.map(Boost::css_text).unwrap_or_default();
    let id = style_id(site);
    if css.is_empty() {
        host.clear_site_style(&id);
    } else {
        host.set_site_style(&id, matches_for(site), css);
    }
    let id = paint_id(site);
    match boost.and_then(Boost::paint) {
        Some(paint) => host.set_site_paint(&id, matches_for(site), paint),
        None => host.clear_site_paint(&id),
    }
    let id = script_id(site);
    match boost.and_then(Boost::script_text) {
        Some(code) => host.set_site_script(&id, matches_for(site), code.to_owned()),
        None => host.clear_site_script(&id),
    }
}
