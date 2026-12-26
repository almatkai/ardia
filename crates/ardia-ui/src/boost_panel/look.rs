use ardia_state::boosts::{Boost, Look};
use gpui::{Context, Window, div, prelude::*};

use super::BoostPanel;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::tokens::type_size;
use crate::scale::px;

const LOOKS: [(Look, &str, &str); 3] = [
    (Look::Soft, "boost-look-soft", "Soft"),
    (Look::Night, "boost-look-night", "Night"),
    (Look::Paper, "boost-look-paper", "Paper"),
];

impl BoostPanel {
    pub(super) fn look_section(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = self.p;
        let mut choices = Vec::new();
        for (look, id, label) in LOOKS {
            let on = boost.look == Some(look);
            let label = crate::i18n::t(label);
            choices.push(
                self.pressable(id, label, self.fill(on), window, cx, move |this, _, cx| {
                    this.edit(
                        |boost| boost.look = (boost.look != Some(look)).then_some(look),
                        cx,
                    );
                })
                .a11y_toggled(on)
                .flex_1()
                .h(px(32.0))
                .text_size(px(type_size::body()))
                .text_color(if on { p.on_accent } else { p.text })
                .child(label),
            );
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .text_color(p.text_secondary)
                    .child(crate::i18n::t("Redesign")),
            )
            .child(
                div()
                    .id("boost-looks")
                    .debug_selector(|| "boost-looks".into())
                    .a11y(Role::Group, crate::i18n::t("Redesign"))
                    .flex()
                    .gap(px(8.0))
                    .children(choices),
            )
    }
}
