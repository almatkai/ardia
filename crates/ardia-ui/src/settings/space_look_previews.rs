use std::time::Duration;

use gpui::{AnyElement, Hsla, IntoElement, ParentElement, Styled, div, relative};

use crate::look::Palette;
use crate::primitives::ambient;
use crate::scale::px;
use crate::settings::mini_window::{CARD_INNER_RADIUS, Look};

pub const LOOP: Duration = Duration::from_millis(4000);
pub const SWITCH_AT: [f32; 2] = [0.2, 0.7];
pub const FADE: f32 = 0.08;
const PAD: f32 = 8.;
const GAP: f32 = 6.;
const SIDEBAR_SHARE: f32 = 0.36;
const SPACE_ROW: f32 = 18.;
const SPACE_ICON: f32 = 8.;
const AVATAR: f32 = 11.;
const ROW_INSET: f32 = 4.;
const TAB_ROW: f32 = 7.;
const TAB_GAP: f32 = 5.;
const TAB_WIDTHS: [f32; 3] = [1., 0.8, 0.9];
const RADIUS: f32 = 5.;
const PAGE_LINES: [f32; 4] = [0.85, 0.6, 0.75, 0.5];
const LINE: f32 = 4.;

#[derive(Clone, Copy, PartialEq)]
struct Colors {
    first_theme: Hsla,
    second_theme: Hsla,
    first_person: Hsla,
    second_person: Hsla,
    bar: Hsla,
    strong: Hsla,
    page: Hsla,
}

fn colors(p: &Palette) -> Colors {
    let look = Look::settings(p);
    let (first_theme, second_theme) = if p.dark {
        (
            gpui::hsla(0.77, 0.45, 0.32, 1.),
            gpui::hsla(0.55, 0.60, 0.30, 1.),
        )
    } else {
        (
            gpui::hsla(0.77, 0.50, 0.85, 1.),
            gpui::hsla(0.50, 0.45, 0.80, 1.),
        )
    };
    Colors {
        first_theme,
        second_theme,
        first_person: gpui::hsla(0.07, 0.90, 0.60, 1.),
        second_person: gpui::hsla(0.58, 0.90, 0.62, 1.),
        bar: look.bar,
        strong: look.bar.opacity((look.bar.a * 2.).min(1.)),
        page: look.page,
    }
}

pub fn second_profile(t: f32) -> f32 {
    let [show, hide] = SWITCH_AT;
    let rise = ((t - show) / FADE).clamp(0., 1.);
    let fall = ((t - hide) / FADE).clamp(0., 1.);
    rise - fall
}

fn layered(first: Hsla, second: Hsla, mix: f32) -> gpui::Div {
    div()
        .absolute()
        .size_full()
        .bg(first)
        .child(div().absolute().size_full().bg(second).opacity(mix))
}

fn avatar(c: Colors, mix: f32) -> gpui::Div {
    div()
        .relative()
        .flex_none()
        .size(px(AVATAR))
        .rounded(px(AVATAR / 2.))
        .overflow_hidden()
        .child(layered(c.first_person, c.second_person, mix))
}

fn scene(c: Colors, shared: bool, mix: f32) -> gpui::Div {
    let space_row = div()
        .flex_none()
        .h(px(SPACE_ROW))
        .rounded(px(RADIUS))
        .bg(c.bar)
        .flex()
        .items_center()
        .gap(px(ROW_INSET))
        .px(px(ROW_INSET))
        .child(
            div()
                .flex_none()
                .size(px(SPACE_ICON))
                .rounded(px(2.))
                .bg(c.strong),
        )
        .child(
            div()
                .flex_1()
                .h(px(LINE))
                .rounded(px(LINE / 2.))
                .bg(c.strong),
        )
        .child(avatar(c, mix));
    let sidebar = div()
        .flex_none()
        .w(relative(SIDEBAR_SHARE))
        .flex()
        .flex_col()
        .gap(px(TAB_GAP))
        .child(space_row)
        .children(TAB_WIDTHS.into_iter().map(move |width| {
            div()
                .w(relative(width))
                .h(px(TAB_ROW))
                .rounded(px(TAB_ROW / 2.))
                .bg(c.bar)
        }));
    let page = div()
        .flex_1()
        .min_w_0()
        .rounded(px(RADIUS))
        .bg(c.page)
        .flex()
        .flex_col()
        .gap(px(GAP))
        .p(px(GAP))
        .children(PAGE_LINES.into_iter().map(move |width| {
            div()
                .w(relative(width))
                .h(px(LINE))
                .rounded(px(LINE / 2.))
                .bg(c.bar)
        }));
    let theme_mix = if shared { 0. } else { mix };
    div()
        .relative()
        .size_full()
        .rounded(px(CARD_INNER_RADIUS))
        .overflow_hidden()
        .child(layered(c.first_theme, c.second_theme, theme_mix))
        .child(
            div()
                .absolute()
                .size_full()
                .p(px(PAD))
                .flex()
                .gap(px(GAP))
                .child(sidebar)
                .child(page),
        )
}

#[derive(Clone, Copy, PartialEq)]
struct Playing {
    colors: Colors,
    shared: bool,
}

fn loop_id(shared: bool) -> &'static str {
    if shared {
        "space-look-shared"
    } else {
        "space-look-own"
    }
}

fn draw_playing(playing: &Playing, window: &mut gpui::Window, cx: &mut gpui::App) -> AnyElement {
    let mix = if cx.reduce_motion() {
        1.
    } else {
        let elapsed = ambient::looping(loop_id(playing.shared), None, window, cx);
        second_profile(ambient::phase(elapsed, LOOP))
    };
    scene(playing.colors, playing.shared, mix).into_any_element()
}

pub fn preview(p: &Palette, shared: bool) -> AnyElement {
    let colors = colors(p);
    let style = gpui::StyleRefinement::default().relative().size_full();
    ambient::isolated(
        loop_id(shared),
        style,
        Playing { colors, shared },
        draw_playing,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_switches_once_and_switches_back_before_the_loop_restarts() {
        assert_eq!(second_profile(0.), 0.);
        assert_eq!(second_profile(0.5), 1.);
        assert_eq!(second_profile(0.95), 0.);
    }
}
