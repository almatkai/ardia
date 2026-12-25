use std::sync::Arc;

use ardia_state::boosts::{Boost, Boosts, TextCase};
use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Window, div,
};

use super::{
    LibraryBar, SectionBody, SectionRow, after_yes, row_button, section_page, section_row,
    section_search,
};
use crate::host::Confirmation;
use crate::msg::{Emit, Msg};
use crate::pages::history_model::matches_query;
use crate::primitives::controls::Toggle;
use crate::primitives::favicon::{Favicon, favicon_of, render_favicon, resolve_favicon};
use crate::primitives::icons::Icon;
use crate::primitives::text_input::TextInput;
use crate::share_sheet::ShareMsg;
use crate::window::chrome::Chrome;

pub fn what_it_changes(boost: &Boost) -> Vec<&'static str> {
    let mut parts = Vec::new();
    let colored = boost.tint.is_some()
        || boost.dark
        || [boost.background, boost.text, boost.accents, boost.photos]
            .iter()
            .any(|shade| !shade.is_plain())
        || [
            boost.opacity,
            boost.brightness,
            boost.contrast,
            boost.saturation,
        ]
        .iter()
        .any(|percent| *percent != 100);
    for (named, part) in [
        (colored, "Colors"),
        (
            boost.font.is_some() || boost.size != 100 || boost.case != TextCase::None,
            "Text",
        ),
        (!boost.elements.is_empty(), "Styled elements"),
        (!boost.zaps.is_empty(), "Hidden items"),
        (!boost.css.trim().is_empty(), "CSS"),
        (
            !boost.js.trim().is_empty() && boost.js_enabled,
            "JavaScript",
        ),
        (
            !boost.js.trim().is_empty() && !boost.js_enabled,
            "JavaScript (off)",
        ),
    ] {
        if named {
            parts.push(part);
        }
    }
    parts
}

pub fn summary(boost: &Boost) -> String {
    what_it_changes(boost)
        .into_iter()
        .map(crate::i18n::t)
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn site_address(site: &str) -> String {
    let host = site.split(':').next().unwrap_or(site);
    let local = host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok();
    format!("{}://{site}/", if local { "http" } else { "https" })
}

struct BoostsUi {
    search: Entity<TextInput>,
}

#[derive(IntoElement)]
pub struct BoostsSection {
    bar: LibraryBar,
    boosts: Arc<Boosts>,
    profile: ardia_state::ProfileId,
    emit: Emit,
}

impl BoostsSection {
    pub fn new(c: &Chrome, bar: LibraryBar) -> Self {
        BoostsSection {
            boosts: c.host.boosts(),
            profile: c.window.profile_id.clone(),
            emit: c.emit.clone(),
            bar,
        }
    }

    fn command(&self, command: SharedString) -> impl Fn(&mut Window, &mut App) + use<> {
        let emit = self.emit.clone();
        move |window, cx| emit.send(Msg::Command(command.clone()), window, cx)
    }

    fn row(&self, ui: &Entity<BoostsUi>, site: &str, boost: &Boost) -> AnyElement {
        let p = self.bar.p;
        let host = &self.bar.host;
        let url = site_address(site);
        let mark = match host.page_favicon(&self.profile, &url) {
            Some(image) => Favicon::Image(image),
            None => resolve_favicon(
                favicon_of(&url, None, None, site),
                host.as_ref(),
                &self.profile,
            ),
        };
        let named = [("name", site)];
        let toggled = (
            Arc::clone(host),
            site.to_owned(),
            boost.clone(),
            ui.downgrade(),
        );
        let edit = || self.command(format!("{}:{site}", crate::boost_panel::EDIT_SITE).into());
        let open = edit();
        let remove = (
            Arc::clone(host),
            self.bar.window.clone(),
            site.to_owned(),
            ui.downgrade(),
        );
        section_row(
            SectionRow {
                id: format!("library-boost:{site}").into(),
                mark: render_favicon(&mark, 16., &p),
                title: site.to_owned().into(),
                detail: summary(boost).into(),
                label: crate::i18n::tf("Edit the Boost for {name}", &named).into(),
                controls: vec![
                    div()
                        .debug_selector({
                            let site = site.to_owned();
                            move || format!("library-boost-on:{site}")
                        })
                        .child(
                            Toggle::new(
                                SharedString::from(format!("library-boost-on:{site}")),
                                boost.enabled,
                                &p,
                            )
                            .label(crate::i18n::tf("Use the Boost for {name}", &named))
                            .on_toggle(move |on, _, cx| {
                                let (host, site, boost, ui) = &toggled;
                                crate::boosts::store(
                                    host.as_ref(),
                                    site,
                                    Some(Boost {
                                        enabled: on,
                                        ..boost.clone()
                                    }),
                                );
                                let _ = ui.update(cx, |_, cx| cx.notify());
                            }),
                        )
                        .into_any_element(),
                    row_button(
                        format!("library-boost-edit:{site}"),
                        Icon::Pencil,
                        "Edit Boost",
                        &p,
                        edit(),
                    ),
                    row_button(
                        format!("library-boost-share:{site}"),
                        Icon::Share,
                        "Share as File…",
                        &p,
                        self.command(ShareMsg::Boost(site.to_owned()).command()),
                    ),
                    row_button(
                        format!("library-boost-remove:{site}"),
                        Icon::Trash,
                        "Remove Boost…",
                        &p,
                        move |_, cx| {
                            let (host, window, site, ui) = remove.clone();
                            after_yes(
                                &Arc::clone(&host),
                                &window,
                                Confirmation {
                                    title: crate::i18n::tf(
                                        "Remove the Boost for {name}?",
                                        &[("name", &site)],
                                    ),
                                    message: crate::i18n::t(
                                        "Its colors, hidden items and code are deleted. This can’t be undone.",
                                    )
                                    .to_owned(),
                                    confirm: crate::i18n::t("Remove Boost").to_owned(),
                                    destructive: true,
                                },
                                cx,
                                move |cx| {
                                    crate::boosts::store(host.as_ref(), &site, None);
                                    let _ = ui.update(cx, |_, cx| cx.notify());
                                },
                            );
                        },
                    ),
                ],
                open: Box::new(move |_, window, cx| open(window, cx)),
            },
            &p,
        )
    }
}

impl RenderOnce for BoostsSection {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.bar.p;
        let key = SharedString::from(format!("library-boosts:{}", self.bar.tab));
        let ui = window.use_keyed_state(key, cx, move |_, cx| BoostsUi {
            search: section_search("Search Boosts", &p, cx),
        });
        let search = ui.read(cx).search.clone();
        let query = search.read(cx).text().to_owned();
        let rows = self
            .boosts
            .iter()
            .filter(|(site, _)| matches_query(&query, &[site]))
            .map(|(site, boost)| self.row(&ui, site, boost))
            .collect();
        section_page(
            &self.bar,
            &search,
            None,
            SectionBody {
                id: "library-boosts",
                empty: (
                    Icon::WandStars,
                    "Sites you Boost appear here",
                    Some(
                        "Open a site and choose Boost This Site to change its colors and fonts or hide parts of it.",
                    ),
                ),
                searching: !query.is_empty(),
                rows,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boost_is_summed_up_by_what_it_changes() {
        let mut boost = Boost::default();
        assert_eq!(summary(&boost), "");
        boost.dark = true;
        boost.zap("#promo");
        boost.js = "run()".into();
        assert_eq!(summary(&boost), "Colors, Hidden items, JavaScript (off)");
        boost.js_enabled = true;
        assert_eq!(summary(&boost), "Colors, Hidden items, JavaScript");
    }

    #[test]
    fn a_site_opens_over_https_unless_it_is_this_computer() {
        assert_eq!(site_address("news.example"), "https://news.example/");
        assert_eq!(site_address("localhost:3000"), "http://localhost:3000/");
        assert_eq!(site_address("127.0.0.1:8"), "http://127.0.0.1:8/");
    }
}
