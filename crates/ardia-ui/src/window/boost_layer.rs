use std::sync::Arc;

use ardia_state::Action;
use gpui::{Context, Entity, IntoElement, Window, deferred, prelude::*};

use super::browser_window::BrowserWindowView;
use crate::boost_panel::{BoostPanel, Page};
use crate::window::layout::ChromeLayout;

impl BrowserWindowView {
    fn boost_site(&self) -> Option<(String, Page)> {
        let tab = self.active_tab()?;
        if tab.profile_id.is_incognito() {
            return None;
        }
        let site = self.host.boosts().site_for(&tab.url)?;
        Some((site, Page::of(&tab)))
    }

    fn boost_panel_for(
        &self,
        site: String,
        page: Page,
        adjusting: bool,
        cx: &mut Context<Self>,
    ) -> Entity<BoostPanel> {
        let host = Arc::clone(&self.host);
        let emit = self.emit.clone();
        let p = self.look.surface().p;
        cx.new(|cx| BoostPanel::new(host, site, page, emit, p, cx).keeping(adjusting))
    }

    pub fn open_boost_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((site, page)) = self.boost_site() else {
            return;
        };
        self.close_panel(window, cx);
        let same = self
            .boost_panel
            .clone()
            .filter(|panel| panel.read(cx).site() == site);
        let panel = same.unwrap_or_else(|| self.boost_panel_for(site, page, false, cx));
        let focus = panel.read(cx).focus().clone();
        window.focus(&focus, cx);
        self.boost_panel = Some(panel);
        cx.notify();
    }

    pub(crate) fn edit_boost_of(
        &mut self,
        site: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.host.boosts().get(site).is_none() {
            return;
        }
        let profile = self.active_tab().map(|tab| tab.profile_id.clone());
        let shown = self
            .state
            .window(self.window_id.as_str())
            .into_iter()
            .flat_map(|browser| &browser.tab_ids)
            .filter_map(|id| self.state.tab(id.as_str()))
            .find(|tab| {
                Some(&tab.profile_id) == profile.as_ref()
                    && ardia_state::boosts::covers(site, &tab.url)
            })
            .map(|tab| tab.id.clone());
        let action = match shown {
            Some(tab) => Action::ActivateTab { tab },
            None => Action::NewTab {
                window: self.window_id.clone(),
                tab: ardia_state::NewTab {
                    url: Some(crate::pages::library::site_address(site)),
                    ..ardia_state::NewTab::default()
                },
            },
        };
        self.dispatch(action, window, cx);
        self.open_boost_panel(window, cx);
    }

    pub(crate) fn close_boost_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.boost_panel.take() else {
            return;
        };
        panel.update(cx, |panel, cx| panel.leave(cx));
        if panel.read(cx).focus().contains_focused(window, cx) {
            self.refocus_page(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn escape_boost_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.boost_panel.clone() {
            panel.update(cx, |panel, cx| panel.escape(window, cx));
        }
    }

    pub(crate) fn follow_boost_site(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.boost_panel.clone() else {
            return;
        };
        let Some((site, page)) = self.boost_site() else {
            self.close_boost_panel(window, cx);
            return;
        };
        if panel.read(cx).site() == site {
            panel.update(cx, |panel, cx| panel.show_page(page, cx));
            return;
        }
        panel.update(cx, |panel, cx| panel.leave(cx));
        let focused = panel.read(cx).focus().contains_focused(window, cx);
        let adjusting = panel.read(cx).adjusting();
        let next = self.boost_panel_for(site, page, adjusting, cx);
        if focused {
            let focus = next.read(cx).focus().clone();
            window.focus(&focus, cx);
        }
        self.boost_panel = Some(next);
        cx.notify();
    }

    pub(crate) fn boost_panel_takes_escape(&self) -> bool {
        self.boost_panel.is_some()
            && !self.panel.is_open()
            && self.ui().menu.is_none()
            && self.ui().rename.is_none()
            && self
                .state
                .window(self.window_id.as_str())
                .is_none_or(|browser| browser.chrome.popover.is_none())
    }

    pub(crate) fn boost_panel_layer(
        &self,
        layout: &ChromeLayout,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.boost_panel.clone()?;
        let p = self.look.surface().p;
        panel.update(cx, |panel, cx| {
            panel.place(layout.page(), layout.trailing, p, cx)
        });
        Some(deferred(panel).with_priority(1))
    }
}
