use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Hsla, IntoElement, ParentElement, Styled, div, relative};

use crate::look::Palette;
use crate::primitives::ambient;
use crate::scale::px;
use crate::settings::mini_window::{CARD_INNER_RADIUS, Look};

pub const LOOP: Duration = Duration::from_millis(4000);
pub const SWITCH_AT: [f32; 2] = [0.2, 0.7];
pub const FADE: f32 = 0.12;
const PAD: f32 = 8.;
const GAP: f32 = 6.;
const SIDEBAR_SHARE: f32 = 0.36;
const TAB_ROW: f32 = 7.;
const TAB_GAP: f32 = 5.;
const TAB_WIDTHS: [f32; 4] = [1., 0.8, 0.9, 0.7];
const RADIUS: f32 = 5.;
const POSTER_WIDTH: f32 = 0.34;
const PAGE_LINES: [f32; 3] = [0.9, 0.7, 0.8];
const LINE: f32 = 4.;

#[derive(Clone, Copy, PartialEq)]
struct Colors {
    own_theme: Hsla,
    first_page: Hsla,
    second_page: Hsla,
    first_theme: Hsla,
    second_theme: Hsla,
    bar: Hsla,
    page: Hsla,
}

fn colors(p: &Palette) -> Colors {
    let look = Look::settings(p);
    let (own_theme, first_theme, second_theme) = if p.dark {
        (
            gpui::hsla(0.77, 0.45, 0.32, 1.),
            gpui::hsla(0.60, 0.62, 0.30, 1.),
            gpui::hsla(0.02, 0.62, 0.30, 1.),
        )
    } else {
        (
            gpui::hsla(0.77, 0.50, 0.85, 1.),
            gpui::hsla(0.60, 0.70, 0.78, 1.),
            gpui::hsla(0.02, 0.70, 0.80, 1.),
        )
    };
    Colors {
        own_theme,
        first_page: gpui::hsla(0.60, 0.80, 0.50, 1.),
        second_page: gpui::hsla(0.01, 0.80, 0.52, 1.),
        first_theme,
        second_theme,
        bar: look.bar,
        page: look.page,
    }
}

pub fn second_page(t: f32) -> f32 {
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

fn scene(c: Colors, follows: bool, mix: f32) -> gpui::Div {
    let shown_page = if mix < 0.5 { 0 } else { 1 };
    let sidebar = div()
        .flex_none()
        .w(relative(SIDEBAR_SHARE))
        .flex()
        .flex_col()
        .gap(px(TAB_GAP))
        .children(TAB_WIDTHS.into_iter().enumerate().map(move |(i, width)| {
            div()
                .w(relative(width))
                .h(px(TAB_ROW))
                .rounded(px(TAB_ROW / 2.))
                .bg(c.bar)
                .when(i == shown_page, |row| {
                    row.bg(c.bar.opacity((c.bar.a * 2.5).min(1.)))
                })
        }));
    let poster = div()
        .relative()
        .flex_none()
        .w(relative(POSTER_WIDTH))
        .h_full()
        .rounded(px(3.))
        .overflow_hidden()
        .child(layered(c.first_page, c.second_page, mix));
    let page =
        div()
            .flex_1()
            .min_w_0()
            .rounded(px(RADIUS))
            .bg(c.page)
            .flex()
            .gap(px(GAP))
            .p(px(GAP))
            .child(poster)
            .child(div().flex_1().flex().flex_col().gap(px(GAP)).children(
                PAGE_LINES.into_iter().map(move |width| {
                    div()
                        .w(relative(width))
                        .h(px(LINE))
                        .rounded(px(LINE / 2.))
                        .bg(c.bar)
                }),
            ));
    let backdrop = if follows {
        layered(c.first_theme, c.second_theme, mix)
    } else {
        layered(c.own_theme, c.own_theme, 0.)
    };
    div()
        .relative()
        .size_full()
        .rounded(px(CARD_INNER_RADIUS))
        .overflow_hidden()
        .child(backdrop)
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
    follows: bool,
}

fn loop_id(follows: bool) -> &'static str {
    if follows {
        "page-colors-follow"
    } else {
        "page-colors-own"
    }
}

fn draw_playing(playing: &Playing, window: &mut gpui::Window, cx: &mut gpui::App) -> AnyElement {
    let elapsed = ambient::looping(loop_id(playing.follows), None, window, cx);
    let mix = second_page(ambient::phase(elapsed, LOOP));
    scene(playing.colors, playing.follows, mix).into_any_element()
}

pub fn preview(p: &Palette, follows: bool) -> AnyElement {
    let colors = colors(p);
    let style = gpui::StyleRefinement::default().relative().size_full();
    ambient::isolated(
        loop_id(follows),
        style,
        Playing { colors, follows },
        draw_playing,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_page_opens_once_and_closes_before_the_loop_restarts() {
        assert_eq!(second_page(0.), 0.);
        assert_eq!(second_page(0.5), 1.);
        assert_eq!(second_page(0.95), 0.);
    }
}
