use ardia_state::boosts::{ADJUST_MAX, ADJUST_MIN, Boost, SATURATION_MAX, Shade, Tint};
use ardia_theme::profile_theme::{PAD_LIGHTNESS, pad_color};
use gpui::{AnyElement, Context, Hsla, IntoElement, Window, div, prelude::*};

use super::{BoostPanel, FONT_INSET, Surface, pad_point};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{radius, type_size};
use crate::scale::px;

const TAB: f32 = 34.0;
const DOT: f32 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Part {
    #[default]
    All,
    Background,
    Text,
    Accents,
    Photos,
}

impl Part {
    const EVERY: [(Part, &'static str, &'static str); 5] = [
        (Part::All, "boost-part-all", "All"),
        (Part::Background, "boost-part-background", "Background"),
        (Part::Text, "boost-part-text", "Text"),
        (Part::Accents, "boost-part-links", "Links"),
        (Part::Photos, "boost-part-photos", "Photos"),
    ];

    fn shade(self, boost: &Boost) -> Option<&Shade> {
        match self {
            Part::All => None,
            Part::Background => Some(&boost.background),
            Part::Text => Some(&boost.text),
            Part::Accents => Some(&boost.accents),
            Part::Photos => Some(&boost.photos),
        }
    }

    fn shade_mut(self, boost: &mut Boost) -> Option<&mut Shade> {
        match self {
            Part::All => None,
            Part::Background => Some(&mut boost.background),
            Part::Text => Some(&mut boost.text),
            Part::Accents => Some(&mut boost.accents),
            Part::Photos => Some(&mut boost.photos),
        }
    }

    pub(super) fn tint(self, boost: &Boost) -> Option<Tint> {
        self.shade(boost).map_or(boost.tint, |shade| shade.tint)
    }

    pub(super) fn set_tint(self, boost: &mut Boost, tint: Option<Tint>) {
        match self.shade_mut(boost) {
            Some(shade) => shade.tint = tint,
            None => boost.tint = tint,
        }
    }
}

impl BoostPanel {
    fn part_dot(&self, part: Part, boost: &Boost) -> Option<Hsla> {
        if let Some(tint) = part.tint(boost) {
            let (x, y) = pad_point(Some(tint));
            return Some(hsla(pad_color(x, y, PAD_LIGHTNESS).to_rgba()));
        }
        part.shade(boost)
            .is_some_and(|shade| !shade.is_plain())
            .then_some(self.p.text_secondary)
    }

    pub(super) fn part_tabs(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p;
        let mut tabs = Vec::new();
        for (part, id, label) in Part::EVERY {
            let selected = self.part == part;
            let surface = if selected {
                Surface {
                    rest: p.control_pressed,
                    hover: p.control_pressed,
                    ..self.clear_fill()
                }
            } else {
                self.clear_fill()
            };
            let dot = self
                .part_dot(part, boost)
                .unwrap_or_else(gpui::transparent_black);
            tabs.push(
                self.pressable(
                    id,
                    crate::i18n::t(label),
                    surface,
                    window,
                    cx,
                    move |this, _, cx| {
                        this.part = part;
                        cx.notify();
                    },
                )
                .a11y_toggled(selected)
                .flex_grow(1.0)
                .flex_col()
                .h(px(TAB))
                .px(px(4.0))
                .gap(px(3.0))
                .text_size(px(type_size::caption()))
                .text_color(if selected { p.text } else { p.text_secondary })
                .child(div().whitespace_nowrap().child(crate::i18n::t(label)))
                .child(div().size(px(DOT)).rounded(px(DOT / 2.0)).bg(dot)),
            );
        }
        div()
            .id("boost-parts")
            .debug_selector(|| "boost-parts".into())
            .a11y(Role::Group, crate::i18n::t("What to color"))
            .flex_none()
            .w_full()
            .p(px(FONT_INSET - 1.0))
            .border(px(1.0))
            .border_color(p.control_border)
            .rounded(px(radius::tile()))
            .bg(p.control)
            .flex()
            .children(tabs)
            .into_any_element()
    }

    pub(super) fn part_sliders(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let part = self.part;
        let shade = *part.shade(boost)?;
        let light = self.slider(
            "boost-shade-light",
            "Brightness",
            shade.light,
            ADJUST_MIN..=ADJUST_MAX,
            boost.enabled,
            move |boost, v| {
                if let Some(shade) = part.shade_mut(boost) {
                    shade.light = v;
                }
            },
            window,
            cx,
        );
        let saturation = (part == Part::Photos).then(|| {
            self.slider(
                "boost-shade-saturation",
                "Saturation",
                shade.saturation,
                0..=SATURATION_MAX,
                boost.enabled,
                |boost, v| boost.photos.saturation = v,
                window,
                cx,
            )
        });
        Some(
            div()
                .debug_selector(|| "boost-shade".into())
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(light)
                .children(saturation)
                .into_any_element(),
        )
    }
}
