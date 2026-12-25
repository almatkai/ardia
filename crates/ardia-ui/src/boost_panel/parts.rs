use ardia_state::boosts::{
    ADJUST_MAX, ADJUST_MIN, Boost, OPACITY_MIN, SATURATION_MAX, Shade, Tint,
};
use ardia_theme::profile_theme::{PAD_LIGHTNESS, ink_on, pad_color};
use gpui::{AnyElement, Context, FontWeight, IntoElement, Window, div, prelude::*};

use super::{BoostPanel, Surface, pad_point};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{line_height, type_size};
use crate::scale::px;

const SWATCH: f32 = 32.0;
const RING: f32 = 4.0;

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
    const EVERY: [(Part, &'static str, &'static str, Icon); 5] = [
        (Part::All, "boost-part-all", "All", Icon::Palette),
        (
            Part::Background,
            "boost-part-background",
            "Page",
            Icon::Window,
        ),
        (Part::Text, "boost-part-text", "Text", Icon::TextFormat),
        (Part::Accents, "boost-part-links", "Links", Icon::Link),
        (Part::Photos, "boost-part-photos", "Photos", Icon::Photo),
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
    pub(super) fn swatch(
        &self,
        glyph: Icon,
        tint: Option<Tint>,
        plain: bool,
        selected: bool,
    ) -> gpui::Div {
        let p = self.p;
        let color = tint.map(|tint| {
            let (x, y) = pad_point(Some(tint));
            pad_color(x, y, PAD_LIGHTNESS).to_rgba()
        });
        let (fill, edge, ink) = match color {
            Some(color) => (
                hsla(color),
                gpui::transparent_black(),
                hsla(ink_on(&[color], true)),
            ),
            None if plain && !selected => (p.control, p.control_border, p.text_secondary),
            None => (p.control, p.control_border, p.text),
        };
        div()
            .relative()
            .flex_none()
            .size(px(SWATCH))
            .rounded_full()
            .bg(fill)
            .border(px(1.0))
            .border_color(edge)
            .flex()
            .items_center()
            .justify_center()
            .when(color.is_none(), |this| {
                this.hover(move |style| style.bg(p.control_hover))
            })
            .child(icon(glyph, 15.0, ink))
            .when(selected, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset(px(-RING - 1.0))
                        .rounded_full()
                        .border(px(2.0))
                        .border_color(p.accent),
                )
            })
    }

    pub(super) fn part_tabs(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut tabs = Vec::new();
        for (part, id, label, glyph) in Part::EVERY {
            let selected = self.part == part;
            let plain = part.shade(boost).is_none_or(Shade::is_plain);
            let swatch = self.swatch(glyph, part.tint(boost), plain, selected);
            tabs.push(self.swatch_tab(
                id,
                label,
                selected,
                swatch,
                window,
                cx,
                move |this, _, cx| {
                    this.part = part;
                    cx.notify();
                },
            ));
        }
        self.swatch_row(tabs)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn swatch_tab(
        &self,
        id: &'static str,
        label: &'static str,
        selected: bool,
        swatch: gpui::Div,
        window: &mut Window,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let p = self.p;
        let bare = Surface {
            hover: gpui::transparent_black(),
            pressed: gpui::transparent_black(),
            ..self.clear_fill()
        };
        let label = crate::i18n::t(label);
        self.pressable(id, label, bare, window, cx, press)
            .a11y_toggled(selected)
            .flex_1()
            .min_w_0()
            .flex_col()
            .gap(px(RING + 4.0))
            .pt(px(RING))
            .child(swatch)
            .child(
                div()
                    .whitespace_nowrap()
                    .text_size(px(type_size::caption()))
                    .line_height(px(line_height::caption()))
                    .text_color(if selected { p.text } else { p.text_secondary })
                    .when(selected, |this| this.font_weight(FontWeight::MEDIUM))
                    .child(label),
            )
            .into_any_element()
    }

    pub(super) fn swatch_row(&self, tabs: Vec<AnyElement>) -> AnyElement {
        div()
            .id("boost-parts")
            .debug_selector(|| "boost-parts".into())
            .a11y(Role::Group, crate::i18n::t("What to color"))
            .flex_none()
            .w_full()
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
        let opacity = matches!(part, Part::All | Part::Background).then(|| {
            self.slider(
                "boost-opacity",
                "Opacity",
                boost.opacity,
                OPACITY_MIN..=100,
                boost.enabled,
                |boost, v| boost.opacity = v,
                window,
                cx,
            )
        });
        let Some(shade) = part.shade(boost).copied() else {
            return opacity;
        };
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
                .children(opacity)
                .into_any_element(),
        )
    }
}
