use std::cell::RefCell;
use std::sync::Arc;

use ardia_theme::profile_theme::legible::{
    GLYPH_CONTRAST, TEXT_CONTRAST, clearest_ink, legible_ink, legible_mark,
};
use ardia_theme::{RgbaColor, WindowTreatment};
use gpui::{
    AnyElement, App, BackdropRaster, Bounds, Element, GlobalElementId, Hsla, InkGround, InkKind,
    InkScope, InspectorElementId, LayoutId, Pixels, Window,
};

use crate::UiHost;
use crate::look::Look;
use crate::primitives::theme_bridge::{hsla, theme_color};
use crate::window::backdrop_fallback::FallbackBackdrop;
use crate::window::layout::Rect;

const CELL: f32 = 24.0;
const SAMPLES: usize = 4;
const OUTLIERS: usize = 1;
const KEPT_GROUNDS: usize = 6;

#[derive(Clone, Debug, PartialEq)]
struct GroundGrid {
    rect: Rect,
    columns: usize,
    rows: usize,
    cells: Vec<[RgbaColor; 2]>,
}

impl GroundGrid {
    fn new(backdrop: &FallbackBackdrop, rect: Rect, size: [f32; 2]) -> Self {
        let count = |side: f32| (side.max(1.0) / CELL).ceil() as usize;
        let (columns, rows) = (count(rect.w), count(rect.h));
        let color_at = backdrop.colors(size);
        let step = CELL / SAMPLES as f32;
        let cells = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .map(|(column, row)| {
                let mut colors: Vec<(f32, RgbaColor)> = (0..SAMPLES * SAMPLES)
                    .map(|index| {
                        let along =
                            |cell: usize, at: usize| cell as f32 * CELL + (at as f32 + 0.5) * step;
                        let shown = color_at([
                            (rect.x + along(column, index % SAMPLES)).clamp(0.0, size[0]),
                            (rect.y + along(row, index / SAMPLES)).clamp(0.0, size[1]),
                        ]);
                        let color = RgbaColor::new(shown.r, shown.g, shown.b, 1.0);
                        (color.luminance(), color)
                    })
                    .collect();
                colors.sort_by(|a, b| a.0.total_cmp(&b.0));
                [colors[OUTLIERS].1, colors[colors.len() - 1 - OUTLIERS].1]
            })
            .collect();
        Self {
            rect,
            columns,
            rows,
            cells,
        }
    }

    fn extremes(&self, fills: &[Hsla], bounds: Bounds<Pixels>) -> [RgbaColor; 2] {
        let span = |from: Pixels, to: Pixels, origin: f32, count: usize| {
            let cell = |at: f32| (((at - origin) / CELL).max(0.0) as usize).min(count - 1);
            let first = cell(f32::from(from));
            first..=cell(f32::from(to) - 0.01).max(first)
        };
        let columns = span(bounds.left(), bounds.right(), self.rect.x, self.columns);
        let rows = span(bounds.top(), bounds.bottom(), self.rect.y, self.rows);
        let shown = rows.flat_map(|row| {
            columns
                .clone()
                .flat_map(move |column| self.cells[row * self.columns + column])
        });
        extremes(shown, fills)
    }

    fn reads_everywhere(&self, ink: RgbaColor, target: f32) -> bool {
        let grounds = extremes(self.cells.iter().flatten().copied(), &[]);
        legible_ink(ink, &grounds, target) == Some(ink)
    }
}

fn extremes(shown: impl Iterator<Item = RgbaColor>, fills: &[Hsla]) -> [RgbaColor; 2] {
    let mut darkest = (f32::INFINITY, RgbaColor::WHITE);
    let mut lightest = (f32::NEG_INFINITY, RgbaColor::BLACK);
    for color in shown {
        let color = fills
            .iter()
            .fold(color, |under, fill| theme_color(*fill).over(under));
        let luminance = color.luminance();
        if luminance < darkest.0 {
            darkest = (luminance, color);
        }
        if luminance > lightest.0 {
            lightest = (luminance, color);
        }
    }
    [darkest.1, lightest.1]
}

fn picked(ink: RgbaColor, kind: InkKind, grounds: &[RgbaColor]) -> Option<RgbaColor> {
    match kind {
        InkKind::Text => legible_ink(ink, grounds, TEXT_CONTRAST),
        InkKind::Mark => legible_mark(ink, grounds),
    }
}

impl InkGround for GroundGrid {
    fn ink(
        &self,
        ink: Hsla,
        kind: InkKind,
        fills: &[Hsla],
        bounds: Bounds<Pixels>,
    ) -> Option<Hsla> {
        let given = theme_color(ink);
        let grounds = self.extremes(fills, bounds);
        let picked = picked(given, kind, &grounds)?;
        Some(if picked == given { ink } else { hsla(picked) })
    }

    fn nearest_ink(
        &self,
        ink: Hsla,
        kind: InkKind,
        fills: &[Hsla],
        bounds: Bounds<Pixels>,
    ) -> Hsla {
        let given = theme_color(ink);
        let grounds = self.extremes(fills, bounds);
        let picked = picked(given, kind, &grounds)
            .unwrap_or_else(|| clearest_ink(given, &grounds, TEXT_CONTRAST));
        if picked == given { ink } else { hsla(picked) }
    }
}

#[derive(Clone)]
struct GroundKey {
    treatment: WindowTreatment,
    raster: Option<Arc<BackdropRaster>>,
    inks: [Hsla; 2],
    rect: Rect,
    size: [f32; 2],
    active: bool,
}

impl PartialEq for GroundKey {
    fn eq(&self, other: &Self) -> bool {
        let same_raster = match (&self.raster, &other.raster) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same_raster
            && self.rect == other.rect
            && self.size == other.size
            && self.active == other.active
            && self.inks == other.inks
            && self.treatment == other.treatment
    }
}

thread_local! {
    static GROUNDS: RefCell<Vec<(GroundKey, Option<InkScope>)>> = const { RefCell::new(Vec::new()) };
}

pub fn scope(look: &Look, rect: Rect, window: &Window, host: &dyn UiHost) -> Option<InkScope> {
    let surface = look.surface();
    if !surface.theme.adaptive_ink || surface.treatment.custom.is_none() {
        return None;
    }
    let viewport = window.viewport_size();
    let size = [f32::from(viewport.width), f32::from(viewport.height)];
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return None;
    }
    let gradients = surface.backdrop_gradients(window, host);
    let ink = &look.ink().p;
    let key = GroundKey {
        treatment: surface.treatment.clone(),
        raster: gradients.raster.clone(),
        inks: [ink.text_tab, ink.icon],
        rect: scaled(rect),
        size,
        active: crate::window::looks_active(window),
    };
    GROUNDS.with_borrow_mut(|kept| {
        if let Some(at) = kept.iter().position(|(kept, _)| *kept == key) {
            let entry = kept.remove(at);
            let scope = entry.1.clone();
            kept.push(entry);
            return scope;
        }
        let backdrop = FallbackBackdrop {
            spec: surface.backdrop_in(key.active, size, [size[0] / 2.0, size[1] / 2.0]),
            gradients,
            active: key.active,
        };
        let grid = GroundGrid::new(&backdrop, key.rect, size);
        let [text, icon] = key.inks.map(theme_color);
        let reads = grid.reads_everywhere(text, TEXT_CONTRAST)
            && grid.reads_everywhere(icon, GLYPH_CONTRAST);
        let scope = (!reads).then(|| InkScope::new(grid));
        if kept.len() >= KEPT_GROUNDS {
            kept.remove(0);
        }
        kept.push((key, scope.clone()));
        scope
    })
}

fn scaled(rect: Rect) -> Rect {
    let at = |value: f32| f32::from(crate::scale::px(value));
    Rect::new(at(rect.x), at(rect.y), at(rect.w), at(rect.h))
}

pub fn inked(scope: Option<InkScope>, child: AnyElement) -> InkedElement {
    InkedElement { scope, child }
}

pub struct InkedElement {
    scope: Option<InkScope>,
    child: AnyElement,
}

impl Element for InkedElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let Self { scope, child } = self;
        window.with_ink_ground(scope.clone(), |window| {
            child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut Self::RequestLayoutState,
        (): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Self { scope, child } = self;
        window.with_ink_ground(scope.clone(), |window| child.paint(window, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        BackdropAppearance, BackdropGradient, BackdropGradients, BackdropLayerSpec, Rgba, point,
        px, size,
    };

    const SIZE: [f32; 2] = [1000.0, 800.0];

    fn grey(value: f32) -> Rgba {
        Rgba {
            r: value,
            g: value,
            b: value,
            a: 1.0,
        }
    }

    fn black_over_white() -> GroundGrid {
        let backdrop = FallbackBackdrop {
            spec: BackdropLayerSpec::treatment(BackdropAppearance::Dark, grey(0.5)),
            gradients: BackdropGradients {
                base: Some(BackdropGradient::even(
                    &[grey(0.0), grey(0.0), grey(1.0), grey(1.0)],
                    [0.5, 1.0],
                    [0.5, 0.0],
                )),
                opacity: 1.0,
                ..Default::default()
            },
            active: true,
        };
        GroundGrid::new(&backdrop, Rect::new(0.0, 0.0, 240.0, SIZE[1]), SIZE)
    }

    fn line(y: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(20.0), px(y)), size(px(180.0), px(height)))
    }

    #[test]
    fn text_is_white_on_the_dark_part_and_black_on_the_pale_part() {
        let grid = black_over_white();
        for ink in [gpui::black(), gpui::white()] {
            let shown = |y| grid.ink(ink, InkKind::Text, &[], line(y, 16.0));
            assert_eq!(shown(20.0), Some(gpui::white()));
            assert_eq!(shown(760.0), Some(gpui::black()));
        }
    }

    #[test]
    fn a_region_no_ink_reads_across_is_picked_piece_by_piece() {
        let grid = black_over_white();
        let ink = gpui::black();
        assert_eq!(grid.ink(ink, InkKind::Text, &[], line(0.0, 800.0)), None);
        let nearest = |y| grid.nearest_ink(ink, InkKind::Text, &[], line(y, 10.0));
        assert_eq!((nearest(40.0), nearest(700.0)), (gpui::white(), ink));
    }

    #[test]
    fn a_pill_under_the_text_counts_as_its_ground() {
        let grid = black_over_white();
        let pill = gpui::white().opacity(0.9);
        let ink = grid.ink(gpui::white(), InkKind::Text, &[pill], line(20.0, 16.0));
        assert_eq!(ink, Some(gpui::black()));
    }

    #[test]
    fn a_coloured_ink_that_reads_keeps_its_colour() {
        let grid = black_over_white();
        let red = gpui::hsla(0.0, 1.0, 0.3, 1.0);
        assert_eq!(
            grid.ink(red, InkKind::Mark, &[], line(760.0, 16.0)),
            Some(red)
        );
    }

    #[test]
    fn content_past_the_edge_reads_the_nearest_ground() {
        let grid = black_over_white();
        let far = Bounds::new(point(px(-400.0), px(-90.0)), size(px(20.0), px(20.0)));
        assert_eq!(
            grid.ink(gpui::black(), InkKind::Mark, &[], far),
            Some(gpui::white())
        );
    }
}
