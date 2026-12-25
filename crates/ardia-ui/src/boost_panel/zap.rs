use ardia_state::boosts::{Boost, MAX_ZAPS};
use gpui::{Context, MouseButton, SharedString, Window, div, prelude::*};

use super::{BoostPanel, FONT_INSET, Surface};
use crate::host::PickAim;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::tooltip;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::{radius, type_size};
use crate::scale::px;

pub(super) const ITEM: f32 = 28.0;
pub(super) const ITEMS_SHOWN: usize = 4;

fn zap_label(count: usize) -> SharedString {
    if count == 0 {
        return crate::i18n::t("Zap").into();
    }
    crate::i18n::tf("Zap · {count}", &[("count", &count.to_string())]).into()
}

impl BoostPanel {
    pub(super) fn stop_zapping(&mut self, cx: &mut Context<Self>) {
        if self.zapping.take().is_some() {
            cx.notify();
        }
    }

    fn toggle_zapping(&mut self, cx: &mut Context<Self>) {
        let boost = self.boost();
        let room = boost.enabled && boost.zaps.len() < MAX_ZAPS;
        self.toggle_picking(PickAim::Hide, room, cx);
    }

    pub(super) fn aiming(&self, aim: PickAim) -> bool {
        self.zapping.as_ref().is_some_and(|(now, _)| *now == aim)
    }

    pub(super) fn toggle_picking(&mut self, aim: PickAim, room: bool, cx: &mut Context<Self>) {
        let was = self.aiming(aim);
        self.stop_zapping(cx);
        if was || !room {
            return;
        }
        let Some(mut session) = self.host.pick_elements(&self.page.tab, &self.site, aim) else {
            return;
        };
        let task = cx.spawn(async move |this, cx| {
            while let Some(selector) = session.next().await {
                let more = this.update(cx, |this, cx| match aim {
                    PickAim::Hide => this.zap(&selector, cx),
                    PickAim::Style => {
                        this.show_element(&selector, cx);
                        false
                    }
                });
                if !more.unwrap_or_default() {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| this.stop_zapping(cx));
        });
        self.zapping = Some((aim, task));
        cx.notify();
    }

    fn zap(&mut self, selector: &str, cx: &mut Context<Self>) -> bool {
        self.edit(
            |boost| {
                if boost.zap(selector) {
                    ardia_telemetry::counts::count("boost_zaps_saved");
                }
            },
            cx,
        );
        self.boost().zaps.len() < MAX_ZAPS
    }

    pub(super) fn zap_section(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = self.p;
        let on = self.aiming(PickAim::Hide);
        let ink = if on {
            (p.on_accent, p.on_accent)
        } else {
            (p.text, p.icon)
        };
        let button = self
            .row(
                "boost-zap",
                Icon::BoltFill,
                zap_label(boost.zaps.len()),
                self.fill(on),
                ink,
                window,
                cx,
                |this, _, cx| this.toggle_zapping(cx),
            )
            .a11y_toggled(on);
        let restore_all = self.reset_mark(
            (boost.enabled && !boost.zaps.is_empty()).then_some("boost-zaps-reset"),
            "Restore All",
            super::reset::ON_CORNER,
            window,
            cx,
            |this, _, cx| this.edit(|boost| boost.zaps.clear(), cx),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.resettable(button, restore_all).flex_none())
            .when(!boost.zaps.is_empty(), |this| {
                this.child(self.zap_list(boost, window, cx))
            })
    }

    fn zap_list(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.p;
        let mut items = Vec::new();
        for (index, zap) in boost.zaps.iter().enumerate() {
            let selector: SharedString = zap.clone().into();
            let restored = selector.clone();
            let spoken = crate::i18n::tf("Restore {name}", &[("name", zap)]);
            let restore = self
                .pressable(
                    format!("boost-restore-{index}"),
                    spoken,
                    Surface {
                        corner: 10.0,
                        ..self.clear_fill()
                    },
                    window,
                    cx,
                    move |this, _, cx| {
                        this.edit(
                            |boost| {
                                boost.restore(&restored);
                            },
                            cx,
                        );
                    },
                )
                .flex_none()
                .size(px(20.0))
                .tooltip(tooltip(crate::i18n::t("Restore").into(), &p))
                .child(icon(Icon::XMark, 9.0, p.text_secondary));
            items.push(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(ITEM))
                    .pl(px(8.0))
                    .pr(px(4.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(crate::look::mono_font())
                            .text_size(px(type_size::caption()))
                            .text_color(p.text_secondary)
                            .child(selector),
                    )
                    .child(restore),
            );
        }
        let scrolls = boost.zaps.len() > ITEMS_SHOWN;
        div()
            .id("boost-zaps")
            .debug_selector(|| "boost-zaps".into())
            .a11y(Role::Group, crate::i18n::t("Zapped elements"))
            .flex_none()
            .max_h(px(ITEM * (ITEMS_SHOWN as f32 + 0.5) + FONT_INSET * 2.0))
            .overflow_y_scroll()
            .p(px(FONT_INSET))
            .border(px(1.0))
            .border_color(p.control_border)
            .rounded(px(radius::control()))
            .bg(p.control)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(scrolls, |this| {
                this.on_scroll(|_, _, cx| cx.stop_propagation())
            })
            .children(items)
    }
}
