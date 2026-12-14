use ardia_state::boosts::{Boost, matches_for, style_id};

use crate::UiHost;

pub fn store(host: &dyn UiHost, site: &str, boost: Option<Boost>) {
    host.keep_boost(site, boost);
    apply(host, site);
}

pub fn apply(host: &dyn UiHost, site: &str) {
    let css = host
        .boosts()
        .get(site)
        .map(Boost::css_text)
        .unwrap_or_default();
    let id = style_id(site);
    if css.is_empty() {
        host.clear_site_style(&id);
    } else {
        host.set_site_style(&id, matches_for(site), css);
    }
}
