use gpui::{AnyElement, Context, IntoElement, SharedString, Window, div, prelude::*};

use super::{BoostPanel, Press, Surface};
use crate::primitives::controls::tooltip;
use crate::primitives::icons::{Icon, icon};
use crate::scale::px;

pub(super) const SIDE: f32 = 18.0;
pub(super) const ON_CORNER: f32 = -6.0;
pub(super) const INSIDE: f32 = 7.0;

impl BoostPanel {
    pub(super) fn reset_button(
        &self,
        id: impl Into<SharedString>,
        label: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let surface = Surface {
            corner: SIDE / 2.0,
            ..self.fill(false)
        };
        let label = crate::i18n::t(label);
        self.pressable(id, label, surface, window, cx, move |this, window, cx| {
            window.focus(&this.focus, cx);
            press(this, window, cx);
        })
        .flex_none()
        .size(px(SIDE))
        .cursor_default()
        .tooltip(tooltip(label.into(), &self.p))
        .child(icon(Icon::ResetArrow, 9.0, self.p.text_secondary))
        .into_any_element()
    }

    pub(super) fn reset_mark(
        &self,
        id: Option<&'static str>,
        label: &'static str,
        edge: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
        press: Press,
    ) -> Option<AnyElement> {
        let button = self.reset_button(id?, label, window, cx, press);
        Some(
            div()
                .absolute()
                .top(px(edge))
                .right(px(edge))
                .rounded(px(SIDE / 2.0))
                .bg(self.p.panel)
                .occlude()
                .child(button)
                .into_any_element(),
        )
    }

    pub(super) fn resettable(
        &self,
        control: impl IntoElement,
        reset: Option<AnyElement>,
    ) -> gpui::Div {
        div().relative().flex().child(control).children(reset)
    }
}
