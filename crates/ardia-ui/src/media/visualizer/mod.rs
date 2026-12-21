pub mod motion;
pub mod palette;
pub mod sparks;
pub mod spectrum;
pub(crate) mod styles;

use std::sync::Arc;

use ardia_state::settings::{MusicVisualizer, MusicVisualizerColors};
use ardia_state::tabs::Tab;
use gpui::{
    AnyElement, App, Bounds, BoxShadow, ContentMask, Context, Corners, Entity, Hsla,
    InteractiveElement, IntoElement, ParentElement, Pixels, Render, RenderOnce, Styled, Window,
    canvas, div, point, prelude::*, size,
};

use crate::host_data::{HostLink, HostTopics};
use crate::scale::px;
use crate::window::chrome::Chrome;

use motion::{Smoothing, VisualizerFrame};
use palette::VisualizerPalette;
use sparks::SparkPool;
use spectrum::SpectrumChannel;
use styles::Stage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualizerSurface {
    Card(MusicVisualizer),
    Equalizer,
    RowTint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    pub surface: VisualizerSurface,
    pub palette: VisualizerPalette,
    pub trailing: f32,
}

pub fn palette_for(c: &Chrome, tab: &Tab) -> VisualizerPalette {
    if c.state.settings.music_visualizer_colors == MusicVisualizerColors::Cover
        && let Some(session) = c.host.media_session(&tab.id)
        && let Some(url) = session.now.artwork.as_deref()
        && let Some(palette) = c.host.media_visualizer_palette(&tab.profile_id, url)
    {
        return palette;
    }
    VisualizerPalette::space(
        c.look
            .theme
            .power_up_color
            .unwrap_or(c.look.theme.backdrop.tint.color),
    )
}

pub fn card(c: &Chrome, tab: &Tab, visible: bool, trailing: f32) -> Option<AnyElement> {
    let style = c.state.settings.music_visualizer;
    if !visible || !c.state.settings.sidebar_media_controls || style == MusicVisualizer::Off {
        return None;
    }
    element(c, tab, VisualizerSurface::Card(style), trailing)
}

pub fn equalizer_enabled(c: &Chrome, tab: &Tab) -> bool {
    c.state.settings.playing_tab_equalizer
        && tab.live.audible
        && ardia_state::mute::mute_state(c.state, tab).is_none()
        && c.host
            .media_session(&tab.id)
            .is_some_and(|session| session.now.is_playing())
}

pub fn equalizer(c: &Chrome, tab: &Tab) -> Option<AnyElement> {
    equalizer_enabled(c, tab)
        .then(|| element(c, tab, VisualizerSurface::Equalizer, 0.0))
        .flatten()
}

pub fn row_tint(c: &Chrome, tab: &Tab) -> Option<AnyElement> {
    equalizer_enabled(c, tab)
        .then(|| element(c, tab, VisualizerSurface::RowTint, 0.0))
        .flatten()
}

fn element(c: &Chrome, tab: &Tab, surface: VisualizerSurface, trailing: f32) -> Option<AnyElement> {
    let channel = c.host.media_spectrum(&tab.id)?;
    Some(
        VisualizerSlot {
            id: format!("music-visualizer:{surface:?}:{}", tab.id.as_str()).into(),
            channel,
            options: RenderOptions {
                surface,
                palette: palette_for(c, tab),
                trailing,
            },
        }
        .into_any_element(),
    )
}

#[derive(IntoElement)]
struct VisualizerSlot {
    id: gpui::SharedString,
    channel: Arc<SpectrumChannel>,
    options: RenderOptions,
}

impl RenderOnce for VisualizerSlot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let options = self.options;
        let view: Entity<VisualizerView> =
            window.use_keyed_state(self.id, cx, move |window, cx| {
                let link = HostLink::new(
                    Some(&self.channel.signal),
                    HostTopics::PAGE,
                    window,
                    cx,
                    |_, _, window, cx| {
                        if window.is_visible() {
                            cx.notify();
                        }
                    },
                );
                VisualizerView {
                    channel: self.channel,
                    options,
                    smoothing: Smoothing::default(),
                    sparks: SparkPool::default(),
                    _link: link,
                }
            });
        view.update(cx, |view, cx| {
            if view.options != options {
                view.options = options;
                cx.notify();
            }
        });
        view
    }
}

struct VisualizerView {
    channel: Arc<SpectrumChannel>,
    options: RenderOptions,
    smoothing: Smoothing,
    sparks: SparkPool,
    _link: HostLink,
}

impl Render for VisualizerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = crate::sidebar::motion_clock::now_in(cx);
        let frame = self
            .smoothing
            .step(self.channel.snapshot(), now, cx.reduce_motion());
        if frame.moving && window.is_visible() {
            cx.on_next_frame(window, |_, window, cx| {
                if window.is_visible() {
                    cx.notify();
                }
            });
        }
        let options = self.options;
        if options.surface == VisualizerSurface::Card(MusicVisualizer::Sparks) {
            self.sparks.step(&frame);
        }
        let view = cx.entity();
        let selector = match options.surface {
            VisualizerSurface::Card(MusicVisualizer::Glow) => "music-visualizer-glow",
            VisualizerSurface::Card(MusicVisualizer::Dots) => "music-visualizer-dots",
            VisualizerSurface::Card(MusicVisualizer::Breathing) => "music-visualizer-breathing",
            VisualizerSurface::Card(MusicVisualizer::Sparks) => "music-visualizer-sparks",
            VisualizerSurface::Card(MusicVisualizer::Beam) => "music-visualizer-beam",
            VisualizerSurface::Card(MusicVisualizer::Lava) => "music-visualizer-lava",
            VisualizerSurface::Card(MusicVisualizer::Off) => "music-visualizer-pending",
            VisualizerSurface::Equalizer => "playing-tab-equalizer",
            VisualizerSurface::RowTint => "playing-tab-tint",
        };
        div()
            .absolute()
            .inset_0()
            .when(frame.opacity > 0.0, |this| {
                this.debug_selector(move || selector.into())
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        if window.is_visible() && frame.opacity > 0.0 {
                            paint(options, &frame, &view.read(cx).sparks, bounds, window);
                        }
                    },
                )
                .size_full(),
            )
    }
}

pub fn paint(
    options: RenderOptions,
    frame: &VisualizerFrame,
    sparks: &SparkPool,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    if frame.opacity <= 0.0 {
        return;
    }
    let RenderOptions {
        surface,
        palette,
        trailing,
    } = options;
    match surface {
        VisualizerSurface::Card(MusicVisualizer::Off) => {}
        VisualizerSurface::Card(style) => {
            let stage = Stage::new(bounds, trailing);
            match style {
                MusicVisualizer::Dots if !frame.still => {
                    styles::paint_dots(&stage, frame, palette, window);
                }
                MusicVisualizer::Breathing if !frame.still => {
                    styles::paint_breathing(&stage, frame, palette, window);
                }
                MusicVisualizer::Sparks if !frame.still => {
                    styles::paint_sparks(&stage, frame, sparks, palette, window);
                }
                MusicVisualizer::Beam if !frame.still => {
                    styles::paint_beam(&stage, frame, palette, window);
                }
                MusicVisualizer::Lava if !frame.still => {
                    styles::paint_lava(&stage, frame, palette, window);
                }
                _ => paint_card_light(frame, palette, bounds, 1.0, window),
            }
        }
        VisualizerSurface::Equalizer => paint_equalizer(frame, palette, bounds, window),
        VisualizerSurface::RowTint => {
            let core = Bounds::new(
                point(
                    bounds.left() + bounds.size.width * 0.2,
                    bounds.top() + bounds.size.height * 0.4,
                ),
                size(bounds.size.width * 0.6, bounds.size.height * 0.2),
            );
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                soft_light(
                    window,
                    core,
                    palette
                        .at(0.35)
                        .opacity((0.12 + frame.at(0.05) * 0.25) * frame.opacity),
                    8.0,
                );
            });
        }
    }
}

fn soft_light(window: &mut Window, bounds: Bounds<Pixels>, color: Hsla, blur: f32) {
    window.paint_drop_shadows(
        bounds,
        Corners::all(bounds.size.height / 2.0),
        &[BoxShadow {
            color,
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(blur),
            spread_radius: px(0.0),
            inset: false,
        }],
    );
}

fn paint_card_light(
    frame: &VisualizerFrame,
    palette: VisualizerPalette,
    bounds: Bounds<Pixels>,
    strength: f32,
    window: &mut Window,
) {
    let clip = Bounds::new(
        point(bounds.left() - px(8.0), bounds.top() - px(50.0)),
        size(bounds.size.width + px(16.0), bounds.size.height + px(100.0)),
    );
    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
        for i in 0..7 {
            let f = i as f32 / 6.0;
            let energy = frame.at(f) * strength;
            let width = px(30.0 + energy * 34.0);
            let height = px(20.0 + energy * 30.0);
            let x = bounds.left() + px(14.0) + (bounds.size.width - px(28.0)).max(px(0.0)) * f;
            let core = Bounds::new(
                point(x - width / 2.0, bounds.center().y - height / 2.0),
                size(width, height),
            );
            soft_light(
                window,
                core,
                palette
                    .at(f)
                    .opacity((0.22 + energy * 0.40) * frame.opacity),
                8.0 + energy * 3.0,
            );
        }
    });
}

fn paint_equalizer(
    frame: &VisualizerFrame,
    palette: VisualizerPalette,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let width = bounds.size.width.min(px(14.0));
    let height = bounds.size.height.min(px(12.0));
    let origin = bounds.center() - point(width / 2.0, height / 2.0);
    for (i, at) in [0.05, 0.3, 0.55, 0.85].into_iter().enumerate() {
        let level = if frame.fallback {
            frame.average
        } else {
            frame.at(at)
        };
        let h = px(2.0) + (height - px(2.0)) * (level * 1.5).min(1.0);
        let bar = Bounds::new(
            point(
                origin.x + width * (i as f32 * 3.6 / 14.0),
                origin.y + height - h,
            ),
            size(width * (2.4 / 14.0), h),
        );
        window.paint_quad(
            gpui::fill(
                bar,
                palette
                    .at(0.6 + i as f32 * 0.12)
                    .opacity(0.95 * frame.opacity),
            )
            .corner_radii(px(1.2)),
        );
    }
}
