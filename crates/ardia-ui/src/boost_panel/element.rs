use ardia_state::boosts::{ADJUST_MAX, ADJUST_MIN, Boost, ElementStyle, Shade};
use gpui::{AnyElement, Context, MouseButton, SharedString, Window, div, prelude::*};

use super::zap::{ITEM, ITEMS_SHOWN};
use super::{BoostPanel, FONT_INSET, Surface};
use crate::host::PickAim;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::tooltip;
use crate::primitives::icons::{Icon, icon};
use crate::primitives::tokens::{radius, type_size};
use crate::scale::px;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Layer {
    #[default]
    Fill,
    Text,
}

impl Layer {
    const EVERY: [(Layer, &'static str, &'static str, Icon); 2] = [
        (Layer::Fill, "boost-layer-fill", "Fill", Icon::Square),
        (Layer::Text, "boost-layer-text", "Text", Icon::TextFormat),
    ];

    pub(super) fn shade(self, element: &ElementStyle) -> &Shade {
        match self {
            Layer::Fill => &element.background,
            Layer::Text => &element.text,
        }
    }

    pub(super) fn shade_mut(self, element: &mut ElementStyle) -> &mut Shade {
        match self {
            Layer::Fill => &mut element.background,
            Layer::Text => &mut element.text,
        }
    }
}

impl BoostPanel {
    pub(super) fn show_element(&mut self, selector: &str, cx: &mut Context<Self>) {
        self.target = Some(selector.to_owned().into());
        self.layer = Layer::default();
        self.scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    pub(super) fn show_whole_page(&mut self, cx: &mut Context<Self>) {
        self.target = None;
        cx.notify();
    }

    fn forget_element(&mut self, selector: &str, cx: &mut Context<Self>) {
        self.edit(
            |boost| boost.elements.retain(|known| known.selector != selector),
            cx,
        );
    }

    fn selector_label(&self, selector: SharedString) -> gpui::Div {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .font_family(crate::look::mono_font())
            .text_size(px(type_size::caption()))
            .child(selector)
    }

    pub(super) fn target_bar(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let target = self.target.clone()?;
        let styled = boost.element(&target).is_some();
        let forgotten = target.clone();
        let reset = (boost.enabled && styled).then(|| {
            self.reset_button(
                "boost-element-reset",
                "Reset Element",
                window,
                cx,
                move |this, _, cx| this.forget_element(&forgotten, cx),
            )
        });
        let back = self
            .pressable(
                "boost-whole-page",
                crate::i18n::t("Back to Whole Page"),
                Surface {
                    corner: 10.0,
                    ..self.clear_fill()
                },
                window,
                cx,
                |this, _, cx| this.show_whole_page(cx),
            )
            .flex_none()
            .size(px(20.0))
            .tooltip(tooltip(
                crate::i18n::t("Back to Whole Page").into(),
                &self.p,
            ))
            .child(icon(Icon::ChevronLeft, 10.0, self.p.text_secondary));
        Some(
            div()
                .debug_selector(|| "boost-target".into())
                .flex()
                .items_center()
                .gap(px(6.0))
                .h(px(20.0))
                .child(back)
                .child(self.selector_label(target))
                .children(reset)
                .into_any_element(),
        )
    }

    pub(super) fn layer_tabs(
        &self,
        target: &str,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let element = boost.element(target);
        let mut tabs = Vec::new();
        for (layer, id, label, glyph) in Layer::EVERY {
            let selected = self.layer == layer;
            let tint = element.and_then(|element| layer.shade(element).tint);
            let swatch = self.swatch(glyph, tint, tint.is_none(), selected);
            tabs.push(self.swatch_tab(
                id,
                label,
                selected,
                swatch,
                window,
                cx,
                move |this, _, cx| {
                    this.layer = layer;
                    cx.notify();
                },
            ));
        }
        self.swatch_row(tabs)
    }

    pub(super) fn layer_sliders(
        &self,
        target: &SharedString,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let layer = self.layer;
        let element = boost.element(target);
        let shade = element.map(|element| *layer.shade(element));
        let light = shade.filter(|shade| shade.tint.is_some()).map(|shade| {
            let lit = target.clone();
            let plain = target.clone();
            self.slider_with(
                "boost-shade-light",
                "Brightness",
                shade.light,
                ADJUST_MIN..=ADJUST_MAX,
                boost.enabled && shade.light != 100,
                move |boost, v| {
                    boost.style_element(&lit, |element| layer.shade_mut(element).light = v);
                },
                move |boost| {
                    boost.style_element(&plain, |element| layer.shade_mut(element).light = 100);
                },
                window,
                cx,
            )
        });
        let opacity = (layer == Layer::Fill).then(|| {
            let own = element.and_then(|element| element.opacity);
            let faded = target.clone();
            let solid = target.clone();
            self.slider_with(
                "boost-element-opacity",
                "Opacity",
                own.unwrap_or(100),
                0..=100,
                boost.enabled && own.is_some(),
                move |boost, v| boost.style_element(&faded, |element| element.opacity = Some(v)),
                move |boost| boost.style_element(&solid, |element| element.opacity = None),
                window,
                cx,
            )
        });
        (light.is_some() || opacity.is_some()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(light)
                .children(opacity)
                .into_any_element()
        })
    }

    pub(super) fn element_section(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = self.p;
        let on = self.aiming(PickAim::Style);
        let (label, ink) = if on {
            ("Click Something on the Page", (p.on_accent, p.on_accent))
        } else {
            ("Style an Element", (p.text, p.icon))
        };
        let button = self
            .row(
                "boost-element",
                Icon::Paintbrush,
                crate::i18n::t(label).into(),
                self.fill(on),
                ink,
                window,
                cx,
                |this, _, cx| {
                    let boost = this.boost();
                    let room = boost.enabled && boost.has_room_for_element();
                    this.toggle_picking(PickAim::Style, room, cx);
                },
            )
            .a11y_toggled(on);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(button)
            .when(!boost.elements.is_empty(), |this| {
                this.child(self.element_list(boost, window, cx))
            })
    }

    fn element_list(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.p;
        let mut items = Vec::new();
        for (index, element) in boost.elements.iter().enumerate() {
            let selector: SharedString = element.selector.clone().into();
            let shown = selector.clone();
            let forgotten = selector.clone();
            let selected = self.target.as_ref() == Some(&selector);
            let name = [("name", element.selector.as_str())];
            let open = self
                .pressable(
                    format!("boost-element-{index}"),
                    crate::i18n::tf("Style {name}", &name),
                    self.clear_fill(),
                    window,
                    cx,
                    move |this, _, cx| this.show_element(&shown, cx),
                )
                .a11y_toggled(selected)
                .flex_1()
                .min_w_0()
                .h(px(24.0))
                .px(px(6.0))
                .child(self.selector_label(selector).text_color(if selected {
                    p.text
                } else {
                    p.text_secondary
                }));
            let forget = self
                .pressable(
                    format!("boost-forget-{index}"),
                    crate::i18n::tf("Remove {name}", &name),
                    Surface {
                        corner: 10.0,
                        ..self.clear_fill()
                    },
                    window,
                    cx,
                    move |this, _, cx| this.forget_element(&forgotten, cx),
                )
                .flex_none()
                .size(px(20.0))
                .tooltip(tooltip(crate::i18n::t("Remove").into(), &p))
                .child(icon(Icon::XMark, 9.0, p.text_secondary));
            items.push(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .h(px(ITEM))
                    .pr(px(4.0))
                    .child(open)
                    .child(forget),
            );
        }
        let scrolls = boost.elements.len() > ITEMS_SHOWN;
        div()
            .id("boost-elements")
            .debug_selector(|| "boost-elements".into())
            .a11y(Role::Group, crate::i18n::t("Styled elements"))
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
