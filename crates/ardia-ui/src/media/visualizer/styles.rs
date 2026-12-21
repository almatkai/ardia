use gpui::{Bounds, ContentMask, Pixels, Window, linear_color_stop, linear_gradient, point, size};

use crate::scale::{points, px};

use super::motion::VisualizerFrame;
use super::palette::VisualizerPalette;
use super::sparks::SparkPool;
use super::{Tuning, clear_of, paint_card_light, soft_light};

const HORIZON_GAP: f32 = 6.0;
const STRIP_WIDTH: f32 = 3.0;
pub(crate) const MAX_STRIPS: usize = 75;
const SHOULDER: [f32; 6] = [0.0, 0.104, 0.352, 0.648, 0.896, 1.0];
pub(crate) const SEGMENTS: usize = 10;

const DOT: f32 = 7.0;
const DOT_PITCH: f32 = 13.0;
const DOT_LIFT: f32 = 10.0;
const DOT_SPAN: f32 = 176.0 / 224.0;
pub(crate) const DOT_COLUMNS: usize = 14;
const DOT_ROWS: usize = 24;

const BEAM_WIDTH: f32 = 70.0 / 224.0;
const BEAM_REACH: f32 = 0.5 + 10.0 / 224.0;

pub(crate) const LAVA_DROPS: usize = 7;
pub(crate) const LAVA_REACH: f32 = 110.0;
#[cfg(test)]
pub(crate) const LAVA_LIGHTS: usize = 1 + 2 * LAVA_DROPS + CARD_LIGHTS;
#[cfg(test)]
const CARD_LIGHTS: usize = 7;
const LAVA_SIDE: f32 = 6.0;
const LAVA_EDGE: f32 = 22.0;
const LAVA_DRIFT: f32 = 6.0;
const LAVA_CARD: f32 = 0.6;

pub(super) struct Stage {
    card: Bounds<Pixels>,
    covered: Pixels,
    left: Pixels,
    width: Pixels,
    pub(super) horizon: Pixels,
}

impl Stage {
    pub(super) fn new(card: Bounds<Pixels>, covered: f32) -> Self {
        let inset = ardia_theme::layout::sidebar::INSET;
        Self {
            card,
            covered: px(covered),
            left: card.left() - px(inset),
            width: card.size.width + px(inset * 2.0),
            horizon: card.top() - px(HORIZON_GAP),
        }
    }

    pub(super) fn x(&self, position: f32) -> Pixels {
        self.left + self.width * position
    }

    fn uncovered(&self, window: &mut Window, paint: impl FnOnce(&mut Window)) {
        if self.covered <= Pixels::ZERO {
            return paint(window);
        }
        let mut bounds = window.content_mask().bounds;
        let floor = (self.card.top() - self.covered).max(bounds.top());
        bounds.size.height = floor - bounds.top();
        window.with_content_mask(Some(ContentMask { bounds }), paint);
    }

    fn lit(&self, window: &mut Window, paint: impl FnOnce(&mut Window)) {
        let top = window.content_mask().bounds.top().min(self.card.top());
        let bounds = Bounds::from_corners(
            point(self.left, top),
            point(self.x(1.0), self.card.bottom() + px(50.0)),
        );
        window.with_content_mask(Some(ContentMask { bounds }), paint);
    }
}

#[derive(Clone, Copy)]
struct Light {
    up: f32,
    alpha: f32,
}

#[derive(Clone, Copy)]
struct Falloff {
    below: f32,
    peak: f32,
}

const HORIZON: Falloff = Falloff {
    below: 34.0,
    peak: 0.7,
};
const BREATH: Falloff = Falloff {
    below: 40.0,
    peak: 0.75,
};

impl Falloff {
    fn stop(self, i: usize) -> (f32, f32) {
        let half = SEGMENTS / 2;
        if i <= half {
            (self.peak * i as f32 / half as f32, SHOULDER[i])
        } else {
            (
                self.peak + (1.0 - self.peak) * (i - half) as f32 / half as f32,
                SHOULDER[SEGMENTS - i],
            )
        }
    }
}

fn paint_rising_light(
    stage: &Stage,
    palette: VisualizerPalette,
    opacity: f32,
    falloff: Falloff,
    window: &mut Window,
    light: impl Fn(f32) -> Light,
) {
    let room = points(stage.horizon - window.content_mask().bounds.top()).max(0.0);
    let strips = ((points(stage.width) / STRIP_WIDTH).ceil() as usize).clamp(1, MAX_STRIPS);
    for strip in 0..strips {
        let position = (strip as f32 + 0.5) / strips as f32;
        let Light { up, alpha } = light(position);
        let up = up.min(room);
        let color = palette.at(position);
        let left = stage.x(strip as f32 / strips as f32);
        let right = stage.x((strip + 1) as f32 / strips as f32);
        let y = |at: f32| stage.horizon + px((up + falloff.below) * at - up);
        for segment in 0..SEGMENTS {
            let (from, from_level) = falloff.stop(segment);
            let (to, to_level) = falloff.stop(segment + 1);
            window.paint_quad(gpui::fill(
                Bounds::from_corners(point(left, y(from)), point(right, y(to))),
                linear_gradient(
                    180.0,
                    linear_color_stop(color.opacity(alpha * from_level * opacity), 0.0),
                    linear_color_stop(color.opacity(alpha * to_level * opacity), 1.0),
                ),
            ));
        }
    }
}

fn paint_horizon(
    stage: &Stage,
    frame: &VisualizerFrame,
    palette: VisualizerPalette,
    reach: f32,
    window: &mut Window,
    weight: impl Fn(f32) -> f32,
) {
    let soft = frame.softened().softened();
    paint_rising_light(stage, palette, frame.opacity, HORIZON, window, |position| {
        let energy = soft.at(position) * weight(position);
        Light {
            up: 8.0 + energy * reach,
            alpha: 0.28 + energy * 0.65,
        }
    });
}

pub(super) fn paint_breathing(
    stage: &Stage,
    frame: &VisualizerFrame,
    palette: VisualizerPalette,
    tuning: &Tuning,
    window: &mut Window,
) {
    let mut light = breath(frame.average, frame.seconds);
    light.up *= tuning.height;
    stage.lit(window, |window| {
        paint_rising_light(stage, palette, frame.opacity, BREATH, window, |_| light);
        let color = palette
            .at(0.15)
            .opacity((0.25 + frame.mean(0.0, 0.15) * 0.6) * frame.opacity / 2.0);
        let floor = window.content_mask().bounds.bottom();
        for spread in [0.25, 0.5, 0.75] {
            let core = stage.card.size.map(|side| side * spread);
            let core = Bounds::new(
                stage.card.center() - point(core.width / 2.0, core.height / 2.0),
                core,
            );
            soft_light(window, clear_of(floor, core, 16.0), color, 16.0);
        }
    });
}

fn breath(loudness: f32, seconds: f64) -> Light {
    let slow = 0.5 + 0.5 * (seconds * 1.3).sin() as f32;
    let energy = (loudness * 1.65 + slow * 0.12).tanh();
    Light {
        up: 30.0 + energy * 240.0,
        alpha: 0.2 + energy * 0.6,
    }
}

pub(super) fn paint_sparks(
    stage: &Stage,
    frame: &VisualizerFrame,
    sparks: &SparkPool,
    palette: VisualizerPalette,
    tuning: &Tuning,
    window: &mut Window,
) {
    stage.lit(window, |window| {
        paint_horizon(stage, frame, palette, 110.0 * tuning.height, window, |_| {
            0.85
        });
        paint_card_light(frame, palette, stage.card, 0.8, window);
        stage.uncovered(window, |window| {
            sparks.paint(stage, palette, frame.opacity, tuning.height, window);
        });
    });
}

pub(super) fn paint_beam(
    stage: &Stage,
    frame: &VisualizerFrame,
    palette: VisualizerPalette,
    tuning: &Tuning,
    window: &mut Window,
) {
    let centre = beam_centre(frame.seconds);
    stage.lit(window, |window| {
        paint_horizon(
            stage,
            frame,
            palette,
            170.0 * tuning.height,
            window,
            |position| beam_weight(position, centre, tuning.detail),
        );
        paint_card_light(frame, palette, stage.card, 0.9, window);
    });
}

fn beam_centre(seconds: f64) -> f32 {
    0.5 + (seconds * 0.35).sin() as f32 * BEAM_REACH
}

fn beam_weight(position: f32, centre: f32, width: f32) -> f32 {
    0.35 + 0.95 * (-((position - centre) / (BEAM_WIDTH * width)).powi(2)).exp()
}

pub(super) fn paint_dots(
    stage: &Stage,
    frame: &VisualizerFrame,
    palette: VisualizerPalette,
    tuning: &Tuning,
    window: &mut Window,
) {
    stage.uncovered(window, |window| {
        let top = window.content_mask().bounds.top();
        let rows = (DOT_ROWS as f32 * tuning.height).round().max(1.0);
        let radius = px(DOT * tuning.detail / 2.0);
        let span = stage.width * DOT_SPAN - px(DOT);
        let first = stage.x(0.5) - span / 2.0;
        for column in 0..DOT_COLUMNS {
            let position = column as f32 / (DOT_COLUMNS - 1) as f32;
            let color = palette.at(position);
            let level = frame.at(position) * rows;
            let lit = level.round() as usize;
            let peak = (frame.peak_at(position) * rows).round() as usize;
            let x = first + span * position;
            let mut dot = |row: usize, color: gpui::Hsla| {
                let center = point(x, stage.card.top() - px(DOT_LIFT + row as f32 * DOT_PITCH));
                if center.y - radius < top {
                    return;
                }
                window.paint_quad(
                    gpui::fill(
                        Bounds::new(
                            center - point(radius, radius),
                            size(radius * 2.0, radius * 2.0),
                        ),
                        color,
                    )
                    .corner_radii(radius),
                );
            };
            for row in 0..lit {
                let settled = (level + 0.5 - row as f32).clamp(0.0, 1.0);
                dot(
                    row,
                    color.opacity(dot_alpha(row, rows) * settled * frame.opacity),
                );
            }
            if peak > lit {
                let mut lighter = color;
                lighter.l += (1.0 - lighter.l) * 0.6;
                dot(
                    peak,
                    lighter.opacity(peak_alpha(peak, rows) * frame.opacity),
                );
            }
        }
    });
}

struct Drop {
    x: f32,
    rise: f32,
    radius: f32,
    shade: f32,
}

fn drop_at(i: usize, energy: f32, width: f32, seconds: f64, tuning: &Tuning) -> Drop {
    let reach = LAVA_REACH * tuning.height;
    let f = i as f32 / (LAVA_DROPS - 1) as f32;
    let phase = i as f64 * 2.399;
    let speed = 0.25 + ((i * 37) % 10) as f64 * 0.035;
    let radius = (6.0 + energy * 11.0 - f * 2.0).max(4.0) * tuning.detail;
    let swell = 0.5 + 0.5 * (seconds * speed + phase).sin() as f32;
    let rise = (6.0 + swell * (LAVA_REACH - 30.0) * tuning.height * (0.3 + 0.7 * energy))
        .min(reach - radius)
        .max(0.0);
    let span = (width - 2.0 * LAVA_EDGE).max(0.0);
    Drop {
        x: LAVA_EDGE + span * f + (seconds * 0.6 + phase).sin() as f32 * LAVA_DRIFT,
        rise,
        radius,
        shade: (rise / reach).clamp(0.0, 1.0),
    }
}

pub(super) fn paint_lava(
    stage: &Stage,
    frame: &VisualizerFrame,
    palette: VisualizerPalette,
    tuning: &Tuning,
    window: &mut Window,
) {
    let card = stage.card;
    let width = points(card.size.width);
    stage.lit(window, |window| {
        soft_light(
            window,
            Bounds::new(
                point(card.left() + px(LAVA_SIDE), card.top() - px(5.0)),
                size(
                    (card.size.width - px(2.0 * LAVA_SIDE)).max(px(0.0)),
                    px(12.0),
                ),
            ),
            palette
                .at(0.0)
                .opacity((0.32 + frame.average * 0.3) * frame.opacity),
            9.0,
        );
        for i in 0..LAVA_DROPS {
            let f = i as f32 / (LAVA_DROPS - 1) as f32;
            let energy = frame.at(f);
            let drop = drop_at(i, energy, width, frame.seconds, tuning);
            let x = card.left() + px(drop.x);
            let neck = drop.radius * 0.6;
            soft_light(
                window,
                circle(x, card.top() - px(drop.rise * 0.45), neck),
                palette
                    .at(drop.shade * 0.45)
                    .opacity((0.22 + energy * 0.3) * frame.opacity),
                neck * 1.4,
            );
            soft_light(
                window,
                circle(x, card.top() - px(drop.rise), drop.radius),
                palette
                    .at(drop.shade)
                    .opacity((0.38 + energy * 0.5) * frame.opacity),
                drop.radius * 0.7,
            );
        }
        paint_card_light(frame, palette, card, LAVA_CARD, window);
    });
}

fn circle(x: Pixels, y: Pixels, radius: f32) -> Bounds<Pixels> {
    Bounds::new(
        point(x - px(radius), y - px(radius)),
        size(px(radius * 2.0), px(radius * 2.0)),
    )
}

fn dot_alpha(row: usize, rows: f32) -> f32 {
    0.85 * (1.0 - row as f32 / rows).max(0.0).powf(1.6)
}

fn peak_alpha(row: usize, rows: f32) -> f32 {
    0.9 * (1.0 - row as f32 / rows).max(0.0).powf(1.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: f32 = DOT_ROWS as f32;
    const PLAIN: Tuning = Tuning::PLAIN;

    #[test]
    fn dots_fade_with_height_to_nothing_at_the_top() {
        assert_eq!(dot_alpha(0, ROWS), 0.85);
        assert!((dot_alpha(12, ROWS) - 0.85 * 0.5_f32.powf(1.6)).abs() < 0.0001);
        for row in 0..DOT_ROWS {
            assert!(dot_alpha(row + 1, ROWS) < dot_alpha(row, ROWS));
            assert!(peak_alpha(row + 1, ROWS) < peak_alpha(row, ROWS));
        }
        assert_eq!(dot_alpha(DOT_ROWS, ROWS), 0.0);
    }

    #[test]
    fn the_beam_sweeps_slowly_across_both_edges_and_back() {
        let half = std::f64::consts::PI / 0.35;
        assert_eq!(beam_centre(0.0), 0.5);
        assert!(beam_centre(half / 2.0) > 1.0);
        assert!((beam_centre(half) - 0.5).abs() < 0.001);
        assert!(beam_centre(half * 1.5) < 0.0);
        for i in 0..1000 {
            let at = f64::from(i) / 10.0;
            let moved = (beam_centre(at + 1.0 / 60.0) - beam_centre(at)).abs();
            assert!(moved < 0.01);
        }
        assert!(beam_weight(0.5, 0.5, 1.0) > 1.2);
        assert!(beam_weight(0.0, 1.0, 1.0) < 0.36);
    }

    #[test]
    fn breathing_follows_loudness_and_a_slow_breath() {
        let quiet = breath(0.1, 0.0);
        let loud = breath(0.5, 0.0);
        assert!(loud.up > quiet.up + 80.0 && loud.alpha > quiet.alpha + 0.2);
        assert!(breath(0.9, 0.0).up > loud.up + 10.0);
        let inhale = breath(0.1, std::f64::consts::FRAC_PI_2 / 1.3);
        let exhale = breath(0.1, std::f64::consts::PI * 1.5 / 1.3);
        assert!(inhale.up > exhale.up + 20.0 && inhale.alpha > exhale.alpha);
        assert!(breath(1.0, 0.0).up < 270.0 && breath(1.0, 0.0).alpha < 0.8);
    }

    #[test]
    fn louder_lava_drops_are_bigger_and_rise_higher_but_stay_in_reach() {
        for i in 0..LAVA_DROPS {
            for seconds in [0.0, 1.3, 7.7, 42.0] {
                let quiet = drop_at(i, 0.05, 200.0, seconds, &PLAIN);
                let loud = drop_at(i, 0.95, 200.0, seconds, &PLAIN);
                assert!(loud.radius > quiet.radius);
                assert!(loud.rise >= quiet.rise);
                assert!(loud.rise + loud.radius <= LAVA_REACH);
                assert!(loud.shade >= quiet.shade);
            }
        }
        assert!(
            drop_at(0, 0.5, 200.0, 0.0, &PLAIN).x
                < drop_at(LAVA_DROPS - 1, 0.5, 200.0, 0.0, &PLAIN).x
        );
    }

    #[test]
    fn each_lava_drop_rises_and_falls_on_its_own_clock() {
        let rises = |seconds: f64| {
            (0..LAVA_DROPS)
                .map(|i| drop_at(i, 0.5, 200.0, seconds, &PLAIN).rise)
                .collect::<Vec<_>>()
        };
        let early = rises(0.0);
        let later = rises(3.0);
        assert!(early.iter().zip(&later).all(|(a, b)| (a - b).abs() > 0.01));
        assert!(early.windows(2).any(|pair| (pair[0] - pair[1]).abs() > 1.0));
    }

    #[test]
    fn rising_light_has_no_line_at_the_horizon() {
        for falloff in [HORIZON, BREATH] {
            assert_eq!(falloff.stop(0), (0.0, 0.0));
            assert_eq!(falloff.stop(SEGMENTS), (1.0, 0.0));
            for i in 0..SEGMENTS {
                let (from, a) = falloff.stop(i);
                let (to, b) = falloff.stop(i + 1);
                assert!(to > from);
                assert!((b - a).abs() <= 0.5, "no edge is sharper than half a step");
            }
        }
    }

    #[test]
    fn tuned_lava_stays_in_its_own_reach_and_grows_with_its_drop_size() {
        for (height, detail) in [(0.2, 1.6), (0.2, 0.4), (2.0, 1.6), (1.0, 0.4)] {
            let tuning = Tuning {
                height,
                detail,
                ..PLAIN
            };
            for i in 0..LAVA_DROPS {
                let drop = drop_at(i, 0.9, 200.0, 3.0, &tuning);
                assert!(drop.rise >= 0.0 && drop.rise <= LAVA_REACH * height);
                assert!((0.0..=1.0).contains(&drop.shade));
                assert_eq!(
                    drop.radius,
                    drop_at(i, 0.9, 200.0, 3.0, &PLAIN).radius * detail
                );
            }
        }
    }
}
