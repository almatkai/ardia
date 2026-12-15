use std::f32::consts::{FRAC_PI_2, TAU};

use gpui::{
    AnyElement, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas,
    point, px,
};

use crate::sidebar::pager::PullRing;

const DIAMETER: f32 = 24.0;
const STROKE: f32 = 2.0;
const GLYPH: f32 = 0.42;
const EDGE_GAP: f32 = 6.0;
const SLIDE: f32 = 10.0;
const FADE_IN: f32 = 0.25;
const ARMED_GROWTH: f32 = 1.1;
const ARC_STEP: f32 = TAU / 96.0;
const TRACK_ALPHA: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingPose {
    pub center: (f32, f32),
    pub radius: f32,
    pub sweep: f32,
    pub opacity: f32,
    pub armed: bool,
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

pub fn pose(ring: PullRing, bounds: [f32; 4], scale: f32) -> RingPose {
    let [x, y, w, h] = bounds;
    let progress = ring.progress.max(0.0);
    let radius = DIAMETER * scale / 2.0 * if ring.armed { ARMED_GROWTH } else { 1.0 };
    let reach = ease_out(progress);
    let right = x + w - radius - EDGE_GAP * scale;
    let center_x = right + SLIDE * scale * (1.0 - reach);
    let margin = radius + EDGE_GAP * scale;
    let center_y = ring.y.clamp(y + margin, (y + h - margin).max(y + margin));
    RingPose {
        center: (center_x, center_y),
        radius,
        sweep: progress.min(1.0) * TAU,
        opacity: (progress / FADE_IN).clamp(0.0, 1.0),
        armed: ring.armed,
    }
}

pub fn element(ring: PullRing, ink: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint(ring, ink, bounds, window),
    )
    .absolute()
    .size_full()
    .into_any_element()
}

fn paint(ring: PullRing, ink: Hsla, bounds: Bounds<Pixels>, window: &mut Window) {
    let scale = crate::scale::current();
    let pose = pose(
        ring,
        [
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height),
        ],
        scale,
    );
    let (cx, cy) = pose.center;
    let at = |angle: f32, reach: f32| -> Point<Pixels> {
        point(px(cx + reach * angle.cos()), px(cy + reach * angle.sin()))
    };
    let stroke = STROKE * scale;
    let glyph_ink = if pose.armed {
        if ink.l > 0.5 {
            gpui::hsla(0.0, 0.0, 0.0, 0.78)
        } else {
            gpui::hsla(0.0, 0.0, 1.0, 0.95)
        }
    } else {
        ink.opacity(pose.opacity)
    };
    if pose.armed {
        let r = pose.radius;
        window.paint_quad(
            gpui::fill(
                Bounds::new(
                    point(px(cx - r), px(cy - r)),
                    gpui::size(px(2.0 * r), px(2.0 * r)),
                ),
                ink,
            )
            .corner_radii(px(r)),
        );
    } else {
        let reach = pose.radius - stroke / 2.0;
        arc(
            window,
            &at,
            reach,
            TAU,
            stroke,
            ink.opacity(TRACK_ALPHA * pose.opacity),
        );
        arc(
            window,
            &at,
            reach,
            pose.sweep,
            stroke,
            ink.opacity(pose.opacity),
        );
    }
    let half = pose.radius * GLYPH;
    for (from, to) in [
        ((cx - half, cy), (cx + half, cy)),
        ((cx, cy - half), (cx, cy + half)),
    ] {
        let mut path = PathBuilder::stroke(px(stroke));
        path.move_to(point(px(from.0), px(from.1)));
        path.line_to(point(px(to.0), px(to.1)));
        if let Ok(path) = path.build() {
            window.paint_path(path, glyph_ink);
        }
    }
}

fn arc(
    window: &mut Window,
    at: &impl Fn(f32, f32) -> Point<Pixels>,
    reach: f32,
    sweep: f32,
    stroke: f32,
    colour: Hsla,
) {
    if sweep <= 0.0 {
        return;
    }
    let steps = ((sweep / ARC_STEP).ceil() as usize).max(2);
    let start = -FRAC_PI_2;
    let mut path = PathBuilder::stroke(px(stroke));
    path.move_to(at(start, reach));
    for step in 1..=steps {
        path.line_to(at(start + sweep * step as f32 / steps as f32, reach));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(progress: f32, y: f32) -> PullRing {
        PullRing {
            progress,
            armed: progress >= 1.0,
            y,
        }
    }

    #[test]
    fn the_ring_slides_in_from_the_edge_and_fills_toward_the_threshold() {
        let bounds = [0.0, 0.0, 200.0, 600.0];
        let start = pose(ring(0.05, 300.0), bounds, 1.0);
        let half = pose(ring(0.5, 300.0), bounds, 1.0);
        let full = pose(ring(1.0, 300.0), bounds, 1.0);
        assert!(start.center.0 > half.center.0 && half.center.0 > full.center.0);
        assert!(full.center.0 + full.radius <= 200.0);
        assert!(start.opacity < half.opacity && half.opacity == 1.0);
        assert!((half.sweep - TAU / 2.0).abs() < 1e-4);
        assert!(!half.armed && full.armed);
        assert_eq!(start.center.1, 300.0);
    }

    #[test]
    fn the_ring_stays_inside_the_sidebar_at_the_pointer_height() {
        let bounds = [10.0, 40.0, 200.0, 600.0];
        assert!(pose(ring(0.5, 0.0), bounds, 1.0).center.1 > 40.0 + DIAMETER / 2.0);
        assert!(pose(ring(0.5, 9999.0), bounds, 1.0).center.1 < 640.0 - DIAMETER / 2.0);
        assert_eq!(pose(ring(3.0, 300.0), bounds, 1.0).sweep, TAU);
    }
}
