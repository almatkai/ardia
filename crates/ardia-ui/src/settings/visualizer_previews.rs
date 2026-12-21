use std::time::{Duration, Instant};

use ardia_state::settings::{MusicVisualizer, MusicVisualizerColors, Settings};
use ardia_theme::RgbaColor;
use gpui::{
    AnyElement, App, Bounds, ContentMask, Context, Entity, Hsla, IntoElement, ParentElement,
    Render, RenderOnce, SharedString, Styled, Window, canvas, div, point, relative,
};

use crate::look::Palette;
use crate::media::visualizer::motion::{Smoothing, VisualizerFrame};
use crate::media::visualizer::palette::VisualizerPalette;
use crate::media::visualizer::sparks::SparkPool;
use crate::media::visualizer::spectrum::{BANDS, Spectrum};
use crate::media::visualizer::{RenderOptions, Tuning, VisualizerSurface, chosen_palette, paint};
use crate::scale::px;
use crate::settings::mini_window::Look;

pub const STYLES: [(MusicVisualizer, &str); 7] = [
    (MusicVisualizer::Off, "Off"),
    (MusicVisualizer::Glow, "Glow"),
    (MusicVisualizer::Dots, "Dots"),
    (MusicVisualizer::Breathing, "Breathing"),
    (MusicVisualizer::Sparks, "Sparks"),
    (MusicVisualizer::Beam, "Beam"),
    (MusicVisualizer::Lava, "Lava"),
];
pub const PER_ROW: usize = 4;

const SCALE: f32 = 0.5;
const PAD: f32 = 8.0;
const SIDE: f32 = ardia_theme::layout::sidebar::INSET * SCALE;
const PLAYER: f32 = 24.0;
const PLAYER_RADIUS: f32 = 6.0;
const ART: f32 = 14.0;
const LINE: f32 = 4.0;
const TAB: f32 = 6.0;
const TAB_GAP: f32 = 4.0;
const TABS: [f32; 2] = [0.8, 0.6];
const BEATS_PER_SECOND: f32 = 104.0 / 60.0;
const WARM_UP: usize = 72;
const STEP: Duration = Duration::from_millis(33);

fn bump(position: f32, centre: f32, width: f32) -> f32 {
    (-((position - centre) / width).powi(2)).exp()
}

pub fn demo_bands(seconds: f32) -> [u8; BANDS] {
    const TUNE: [f32; 8] = [0.32, 0.46, 0.4, 0.58, 0.36, 0.64, 0.5, 0.7];
    let beat = seconds * BEATS_PER_SECOND;
    let half = beat * 2.0;
    let kick = (-5.0 * beat.fract()).exp();
    let snare = (-4.0 * (beat + 1.0).rem_euclid(2.0)).exp();
    let hat = (-7.0 * half.fract()).exp();
    let note = (-2.2 * half.fract()).exp();
    let tone = TUNE[half as usize % TUNE.len()];
    std::array::from_fn(|i| {
        let at = i as f32 / (BANDS - 1) as f32;
        let level = 0.14
            + 0.72 * kick * bump(at, 0.0, 0.16)
            + 0.45 * snare * bump(at, 0.5, 0.2)
            + 0.45 * hat * bump(at, 0.92, 0.16)
            + 0.5 * note * bump(at, tone, 0.12);
        (level.clamp(0.0, 1.0) * 255.0) as u8
    })
}

struct Demo {
    start: Instant,
    smoothing: Smoothing,
    sparks: SparkPool,
}

impl Demo {
    fn new(now: Instant) -> Self {
        let mut demo = Demo {
            start: now,
            smoothing: Smoothing::default(),
            sparks: SparkPool::default(),
        };
        for step in 0..WARM_UP {
            demo.step(now + STEP * step as u32, 1.0);
        }
        demo
    }

    fn step(&mut self, now: Instant, amount: f32) -> VisualizerFrame {
        let bands = demo_bands(now.saturating_duration_since(self.start).as_secs_f32());
        let frame = self.smoothing.step(
            Spectrum {
                bands,
                running: true,
                received: Some(now),
                started: Some(self.start),
                unavailable: false,
            },
            now,
            false,
        );
        self.sparks.step(&frame, amount);
        frame
    }
}

struct PreviewView {
    style: MusicVisualizer,
    palette: VisualizerPalette,
    tuning: Tuning,
    opened: Instant,
    demo: Demo,
    frame: VisualizerFrame,
}

impl PreviewView {
    fn new(style: MusicVisualizer, palette: VisualizerPalette, now: Instant) -> Self {
        let mut demo = Demo::new(now);
        let frame = demo.step(now + STEP * WARM_UP as u32, 1.0);
        PreviewView {
            style,
            palette,
            tuning: Tuning::PLAIN,
            opened: now,
            demo,
            frame,
        }
    }
}

impl Render for PreviewView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moves = self.style != MusicVisualizer::Off && !cx.reduce_motion();
        if moves {
            let shown =
                crate::sidebar::motion_clock::now_in(cx).saturating_duration_since(self.opened);
            self.frame = self.demo.step(
                self.opened + STEP * WARM_UP as u32 + shown,
                self.tuning.detail,
            );
        }
        let view = cx.entity();
        let frame = self.frame;
        let options = RenderOptions {
            surface: VisualizerSurface::Card(self.style),
            palette: self.palette,
            trailing: 0.0,
            tuning: self.tuning,
        };
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let seen = window.content_mask().bounds.intersect(&bounds);
                if !window.is_visible() || seen.is_empty() {
                    return;
                }
                let card = Bounds::from_corners(
                    point(
                        bounds.left() + px(SIDE),
                        bounds.bottom() - px(SIDE + PLAYER),
                    ),
                    point(bounds.right() - px(SIDE), bounds.bottom() - px(SIDE)),
                );
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    crate::scale::shrunk(SCALE, || {
                        paint(options, &frame, &view.read(cx).demo.sparks, card, window)
                    });
                });
                if moves {
                    let view = view.downgrade();
                    window.on_next_frame(move |_, cx| {
                        let _ = view.update(cx, |_, cx| cx.notify());
                    });
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

#[derive(IntoElement)]
struct Light {
    style: MusicVisualizer,
    palette: VisualizerPalette,
    tuning: Tuning,
}

impl RenderOnce for Light {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Light {
            style,
            palette,
            tuning,
        } = self;
        let view: Entity<PreviewView> = window.use_keyed_state(
            SharedString::from(format!("visualizer-preview:{}", style.key())),
            cx,
            move |_, cx| PreviewView::new(style, palette, crate::sidebar::motion_clock::now_in(cx)),
        );
        view.update(cx, |view, cx| {
            if (view.palette, view.tuning) != (palette, tuning) {
                view.palette = palette;
                view.tuning = tuning;
                cx.notify();
            }
        });
        div().absolute().inset_0().child(view)
    }
}

fn line(width: f32, height: f32, color: Hsla) -> gpui::Div {
    div()
        .w(relative(width))
        .h(px(height))
        .rounded(px(height / 2.0))
        .bg(color)
}

pub fn preview(p: &Palette, style: MusicVisualizer, settings: &Settings) -> AnyElement {
    let look = Look::settings(p);
    let accent = p.form_accent.to_rgb();
    let chosen = settings.visualizer_tuning(style);
    let palette = if settings.visualizer_colors(style) == MusicVisualizerColors::Custom {
        chosen_palette(&chosen)
    } else {
        VisualizerPalette::space(RgbaColor {
            r: accent.r,
            g: accent.g,
            b: accent.b,
            a: 1.0,
        })
    };
    let tuning = Tuning::of(&chosen);
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .rounded(px(crate::settings::mini_window::CARD_INNER_RADIUS))
        .bg(look.window)
        .child(Light {
            style,
            palette,
            tuning,
        })
        .child(
            div()
                .absolute()
                .top(px(PAD))
                .left(px(SIDE))
                .right(px(SIDE))
                .flex()
                .flex_col()
                .gap(px(TAB_GAP))
                .children(TABS.map(|width| line(width, TAB, look.bar))),
        )
        .child(
            div()
                .absolute()
                .left(px(SIDE))
                .right(px(SIDE))
                .bottom(px(SIDE))
                .h(px(PLAYER))
                .px(px((PLAYER - ART) / 2.0))
                .rounded(px(PLAYER_RADIUS))
                .bg(look.page)
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_none()
                        .size(px(ART))
                        .rounded(px(3.0))
                        .bg(look.bar),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(line(0.7, LINE, look.bar))
                        .child(line(0.45, LINE, look.bar)),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_tune_moves_bass_and_highs_apart() {
        let kick = demo_bands(0.0);
        let after = demo_bands(0.3);
        assert!(kick[0] > 180 && after[0] < kick[0] / 2);
        let frames: Vec<_> = (0..60).map(|i| demo_bands(i as f32 / 30.0)).collect();
        for band in [0, 12, 20, 29] {
            let levels = frames.iter().map(|bands| bands[band]);
            let span = levels.clone().max().unwrap() - levels.min().unwrap();
            assert!(span > 60, "band {band} moves by {span}");
        }
        assert!(kick.iter().max() != kick.iter().min());
    }

    #[test]
    fn a_preview_opens_already_lit_and_keeps_moving() {
        let now = Instant::now();
        let mut view = PreviewView::new(
            MusicVisualizer::Dots,
            VisualizerPalette::space(RgbaColor {
                r: 0.2,
                g: 0.4,
                b: 0.9,
                a: 1.0,
            }),
            now,
        );
        assert!(view.frame.opacity == 1.0 && !view.frame.fallback && !view.frame.still);
        assert!(view.frame.average > 0.1);
        let later = view.demo.step(now + STEP * (WARM_UP as u32 + 6), 1.0);
        assert_ne!(later.bands, view.frame.bands);
    }

    #[test]
    fn every_visualizer_style_has_a_preview() {
        let keys: Vec<_> = STYLES.iter().map(|(style, _)| style.key()).collect();
        assert_eq!(
            keys,
            ["off", "glow", "dots", "breathing", "sparks", "beam", "lava"]
        );
    }
}
