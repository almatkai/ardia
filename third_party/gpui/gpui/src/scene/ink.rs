use std::{fmt, rc::Rc};

use super::{PaintOperation, Primitive, Scene};
use crate::{Background, Bounds, Hsla, Pixels, Point, Rgba, ScaledPixels, color::BackgroundTag};

const LEAST_FILL_SIDE: f32 = 8.;
const MOST_LINE_SIDE: f32 = 2.;
const OPAQUE_FILL: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum InkKind {
    Text,
    Mark,
}

#[allow(missing_docs)]
pub trait InkGround {
    fn ink(&self, ink: Hsla, kind: InkKind, fills: &[Hsla], bounds: Bounds<Pixels>)
    -> Option<Hsla>;

    fn nearest_ink(&self, ink: Hsla, kind: InkKind, fills: &[Hsla], bounds: Bounds<Pixels>)
    -> Hsla;
}

#[derive(Clone)]
#[allow(missing_docs)]
pub struct InkScope {
    ground: Rc<dyn InkGround>,
    moved: Point<Pixels>,
}

impl InkScope {
    #[allow(missing_docs)]
    pub fn new(ground: impl InkGround + 'static) -> Self {
        Self {
            ground: Rc::new(ground),
            moved: Point::default(),
        }
    }

    #[allow(missing_docs)]
    pub fn moved(&self, moved: Point<Pixels>) -> Self {
        Self {
            ground: Rc::clone(&self.ground),
            moved,
        }
    }
}

impl PartialEq for InkScope {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.ground, &other.ground)
    }
}

impl fmt::Debug for InkScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InkScope")
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Asked {
    ink: Hsla,
    kind: InkKind,
    bounds: Bounds<ScaledPixels>,
    seen: usize,
}

#[derive(Default)]
pub(super) struct InkEffect {
    scopes: Vec<Option<InkScope>>,
    scale: f32,
    line: Option<Bounds<ScaledPixels>>,
    seen: usize,
    fills: Vec<(Bounds<ScaledPixels>, Option<Hsla>)>,
    last: Option<(Asked, Option<Hsla>)>,
    recorded: Option<Vec<RecordedLine>>,
}

pub(super) type RecordedLine = (usize, Option<Bounds<ScaledPixels>>);

impl InkEffect {
    pub(super) fn scope(&self) -> Option<&InkScope> {
        self.scopes.last()?.as_ref()
    }

    pub(super) fn active(&self) -> bool {
        self.scope().is_some()
    }

    pub(super) fn depth(&self) -> usize {
        self.scopes.len()
    }

    pub(super) fn rollback(&mut self, depth: usize) {
        self.scopes.truncate(depth);
        self.line = None;
        self.forget_fills(0);
    }

    pub(super) fn clear(&mut self) {
        self.rollback(0);
    }

    fn forget_fills(&mut self, seen: usize) {
        self.fills.clear();
        self.seen = seen;
        self.last = None;
    }

    fn see(&mut self, operations: &[PaintOperation]) {
        if self.seen > operations.len() {
            self.forget_fills(0);
        }
        let least = LEAST_FILL_SIDE * self.scale;
        let large =
            |bounds: &Bounds<ScaledPixels>| bounds.size.width.0.min(bounds.size.height.0) >= least;
        for operation in &operations[self.seen..] {
            let (bounds, fill) = match operation {
                PaintOperation::Primitive(Primitive::Quad(quad)) => {
                    let fill = mean_color(&quad.background);
                    if fill.is_some_and(|fill| fill.a <= 0.) {
                        continue;
                    }
                    (quad.bounds.intersect(&quad.content_mask.bounds), fill)
                }
                PaintOperation::Primitive(
                    primitive @ (Primitive::PolychromeSprite(_)
                    | Primitive::Surface(_)
                    | Primitive::NativeView(_)),
                ) => (primitive.clipped_bounds(), None),
                PaintOperation::LiquidGlass(region) => {
                    let Some(tint) = region.tint else { continue };
                    let tint = Hsla::from(tint).opacity(region.alpha);
                    (region.visible_bounds(), Some(tint))
                }
                PaintOperation::VisualEffect(region) => {
                    (region.bounds.intersect(&region.content_mask), None)
                }
                _ => continue,
            };
            if large(&bounds) {
                self.fills.push((bounds, fill));
            }
        }
        self.seen = operations.len();
    }

    fn pick(
        &mut self,
        ink: Hsla,
        kind: InkKind,
        bounds: Bounds<ScaledPixels>,
        nearest: bool,
    ) -> Option<Hsla> {
        let asked = Asked {
            ink,
            kind,
            bounds,
            seen: self.fills.len(),
        };
        if !nearest
            && let Some((last, answer)) = self.last
            && last == asked
        {
            return answer;
        }
        let scope = self.scope()?.clone();
        let center = bounds.center();
        let mut fills = Vec::new();
        for (covered, fill) in &self.fills {
            if !covered.contains(&center) {
                continue;
            }
            match fill {
                Some(fill) if fill.a < OPAQUE_FILL => fills.push(*fill),
                _ => return Some(ink),
            }
        }
        let scale = self.scale;
        let mut shown = bounds.map(|value| Pixels(value.0 / scale));
        shown.origin -= scope.moved;
        if nearest {
            return Some(scope.ground.nearest_ink(ink, kind, &fills, shown));
        }
        let answer = scope.ground.ink(ink, kind, &fills, shown);
        self.last = Some((asked, answer));
        answer
    }

    fn adapted(&mut self, ink: Hsla, bounds: Bounds<ScaledPixels>) -> Hsla {
        if ink.a <= 0. {
            return ink;
        }
        let line = self.line.filter(|line| line.contains(&bounds.center()));
        let kind = if line.is_some() {
            InkKind::Text
        } else {
            InkKind::Mark
        };
        line.and_then(|line| self.pick(ink, kind, line, false))
            .or_else(|| self.pick(ink, kind, bounds, true))
            .unwrap_or(ink)
    }
}

fn mean_color(background: &Background) -> Option<Hsla> {
    match background.tag {
        BackgroundTag::Solid => Some(background.solid),
        BackgroundTag::LinearGradient => {
            let [from, to] = background.colors.map(|stop| Rgba::from(stop.color));
            let mean = |a: f32, b: f32| (a + b) / 2.;
            Some(
                Rgba {
                    r: mean(from.r, to.r),
                    g: mean(from.g, to.g),
                    b: mean(from.b, to.b),
                    a: mean(from.a, to.a),
                }
                .into(),
            )
        }
        _ => None,
    }
}

impl Scene {
    pub(crate) fn push_ink(&mut self, scope: Option<InkScope>, scale: f32) {
        if self.ink.scopes.is_empty() {
            self.ink.forget_fills(self.paint_operations.len());
        }
        self.ink.scale = scale;
        self.ink.last = None;
        self.ink.scopes.push(scope);
    }

    pub(crate) fn pop_ink(&mut self) {
        self.ink.scopes.pop();
        self.ink.last = None;
        if self.ink.scopes.is_empty() {
            self.ink.forget_fills(0);
        }
    }

    pub(crate) fn set_ink_line(
        &mut self,
        line: Option<Bounds<ScaledPixels>>,
    ) -> Option<Bounds<ScaledPixels>> {
        let at = self.paint_operations.len();
        if let Some(recorded) = &mut self.ink.recorded {
            recorded.push((at, line));
            return None;
        }
        let line = line
            .filter(|_| self.ink.active())
            .map(|line| self.ink_bounds(line));
        std::mem::replace(&mut self.ink.line, line)
    }

    pub(crate) fn recording_ink_lines() -> Self {
        let mut scene = Self::default();
        scene.ink.recorded = Some(Vec::new());
        scene
    }

    pub(super) fn recorded_ink_lines(&mut self) -> Vec<RecordedLine> {
        self.ink.recorded.take().unwrap_or_default()
    }

    fn ink_bounds(&self, bounds: Bounds<ScaledPixels>) -> Bounds<ScaledPixels> {
        match self.paint_transform {
            Some(transform) => transform.bounds(bounds),
            None => bounds,
        }
    }

    pub(super) fn adapt_ink(&mut self, primitive: Primitive) -> Primitive {
        if !self.ink.active() {
            return primitive;
        }
        let most_line = MOST_LINE_SIDE * self.ink.scale;
        let least_fill = LEAST_FILL_SIDE * self.ink.scale;
        let a_line_or_a_dot = |bounds: Bounds<ScaledPixels>| {
            let (width, height) = (bounds.size.width.0, bounds.size.height.0);
            width.min(height) <= most_line || width.max(height) < least_fill
        };
        let (ink, bounds) = match &primitive {
            Primitive::MonochromeSprite(sprite) => (sprite.color, sprite.bounds),
            Primitive::SubpixelSprite(sprite) => (sprite.color, sprite.bounds),
            Primitive::Underline(line) => (line.color, line.bounds),
            Primitive::Quad(quad) if a_line_or_a_dot(quad.bounds) => {
                match quad.background.as_solid() {
                    Some(fill) => (fill, quad.bounds),
                    None => return primitive,
                }
            }
            _ => return primitive,
        };
        let bounds = self.ink_bounds(bounds);
        self.ink.see(&self.paint_operations);
        let ink = self.ink.adapted(ink, bounds);
        match primitive {
            Primitive::MonochromeSprite(mut sprite) => {
                sprite.color = ink;
                sprite.into()
            }
            Primitive::SubpixelSprite(mut sprite) => {
                sprite.color = ink;
                sprite.into()
            }
            Primitive::Underline(mut line) => {
                line.color = ink;
                line.into()
            }
            Primitive::Quad(mut quad) => {
                quad.background = ink.into();
                quad.into()
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ContentMask, Quad, point, size};

    struct Split;

    impl InkGround for Split {
        fn ink(
            &self,
            ink: Hsla,
            _: InkKind,
            fills: &[Hsla],
            bounds: Bounds<Pixels>,
        ) -> Option<Hsla> {
            if !fills.is_empty() {
                return Some(ink);
            }
            if bounds.left() < Pixels(0.) {
                return Some(crate::red());
            }
            let left = bounds.left() < Pixels(50.);
            let right = bounds.right() > Pixels(50.);
            match (left, right) {
                (true, true) => None,
                (true, false) => Some(crate::black()),
                _ => Some(crate::white()),
            }
        }

        fn nearest_ink(&self, _: Hsla, _: InkKind, fills: &[Hsla], bounds: Bounds<Pixels>) -> Hsla {
            if fills.is_empty() && bounds.center().x < Pixels(50.) {
                crate::black()
            } else {
                crate::white()
            }
        }
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<ScaledPixels> {
        Bounds::new(
            point(ScaledPixels(x), ScaledPixels(y)),
            size(ScaledPixels(w), ScaledPixels(h)),
        )
    }

    fn quad(bounds: Bounds<ScaledPixels>, color: Hsla) -> Quad {
        Quad {
            bounds,
            content_mask: ContentMask {
                bounds: rect(0., 0., 1000., 1000.),
            },
            background: color.into(),
            ..Default::default()
        }
    }

    fn painted(scene: &Scene) -> Vec<Hsla> {
        scene
            .quads
            .iter()
            .filter(|quad| quad.bounds.size.height.0 <= 1.)
            .filter_map(|quad| quad.background.as_solid())
            .collect()
    }

    #[test]
    fn a_rule_takes_the_ink_of_where_it_is_and_only_inside_the_scope() {
        let mut scene = Scene::default();
        let grey = crate::hsla(0., 0., 0.5, 1.);
        scene.insert_primitive(quad(rect(0., 0., 20., 1.), grey));
        scene.push_ink(Some(InkScope::new(Split)), 1.);
        scene.insert_primitive(quad(rect(0., 20., 20., 1.), grey));
        scene.insert_primitive(quad(rect(60., 20., 20., 1.), grey));
        scene.pop_ink();
        scene.insert_primitive(quad(rect(60., 40., 20., 1.), grey));
        assert_eq!(
            painted(&scene),
            vec![grey, crate::black(), crate::white(), grey]
        );
        assert!(!scene.effects_active());
    }

    #[test]
    fn a_dot_is_ink_and_a_larger_fill_is_not() {
        let mut scene = Scene::default();
        let grey = crate::hsla(0., 0., 0.5, 1.);
        scene.push_ink(Some(InkScope::new(Split)), 2.);
        scene.insert_primitive(quad(rect(0., 0., 12., 12.), grey));
        scene.insert_primitive(quad(rect(0., 20., 16., 16.), grey));
        scene.insert_primitive(quad(rect(0., 40., 60., 12.), grey));
        scene.pop_ink();
        let shown: Vec<_> = scene
            .quads
            .iter()
            .filter_map(|quad| quad.background.as_solid())
            .collect();
        assert_eq!(shown, vec![crate::black(), grey, grey]);
    }

    #[test]
    fn a_translucent_fill_painted_first_is_part_of_the_ground() {
        let mut scene = Scene::default();
        let grey = crate::hsla(0., 0., 0.5, 1.);
        scene.push_ink(Some(InkScope::new(Split)), 1.);
        scene.insert_primitive(quad(rect(0., 0., 40., 40.), crate::white().opacity(0.4)));
        scene.insert_primitive(quad(rect(4., 20., 20., 1.), grey));
        scene.insert_primitive(quad(rect(4., 80., 20., 1.), grey));
        scene.pop_ink();
        assert_eq!(painted(&scene), vec![crate::white(), crate::black()]);
    }

    #[test]
    fn an_opaque_fill_keeps_the_ink_its_maker_chose_for_it() {
        let mut scene = Scene::default();
        let grey = crate::hsla(0., 0., 0.5, 1.);
        scene.push_ink(Some(InkScope::new(Split)), 1.);
        scene.insert_primitive(quad(rect(0., 0., 40., 40.), crate::red()));
        scene.insert_primitive(quad(rect(4., 20., 20., 1.), grey));
        scene.pop_ink();
        assert_eq!(painted(&scene), vec![grey]);
    }

    #[test]
    fn a_moved_scope_reads_the_ground_where_its_content_rests() {
        let mut scene = Scene::default();
        let grey = crate::hsla(0., 0., 0.5, 1.);
        let scope = InkScope::new(Split);
        let moved = scope.moved(point(Pixels(60.), Pixels(0.)));
        assert_eq!(scope, moved);
        scene.push_ink(Some(moved), 1.);
        scene.insert_primitive(quad(rect(70., 0., 20., 1.), grey));
        scene.pop_ink();
        assert_eq!(painted(&scene), vec![crate::black()]);
    }

    #[test]
    fn a_replayed_snapshot_reads_its_lines_as_wholes_where_they_land() {
        let grey = crate::hsla(0., 0., 0.5, 1.);
        let mut taken = Scene::recording_ink_lines();
        let previous = taken.set_ink_line(Some(rect(0., 0., 40., 10.)));
        taken.insert_primitive(quad(rect(2., 4., 5., 1.), grey));
        taken.insert_primitive(quad(rect(30., 4., 5., 1.), grey));
        taken.set_ink_line(previous);
        taken.insert_primitive(quad(rect(30., 40., 5., 1.), grey));
        assert_eq!(painted(&taken), vec![grey; 3]);
        let snapshot = taken.into_snapshot();
        let mut scene = Scene::default();
        let clip = rect(0., 0., 1000., 1000.);
        scene.push_ink(Some(InkScope::new(Split)), 1.);
        scene.replay_snapshot_translated(
            &snapshot,
            point(ScaledPixels(55.), ScaledPixels(0.)),
            clip,
        );
        scene.replay_snapshot_translated(
            &snapshot,
            point(ScaledPixels(-20.), ScaledPixels(20.)),
            clip,
        );
        scene.pop_ink();
        assert_eq!(
            painted(&scene),
            vec![
                crate::white(),
                crate::white(),
                crate::white(),
                crate::red(),
                crate::black()
            ]
        );
    }

    #[test]
    fn a_line_no_single_ink_covers_falls_back_to_each_piece() {
        let mut scene = Scene::default();
        let grey = crate::hsla(0., 0., 0.5, 1.);
        scene.push_ink(Some(InkScope::new(Split)), 1.);
        let previous = scene.set_ink_line(Some(rect(0., 0., 100., 10.)));
        scene.insert_primitive(quad(rect(10., 4., 5., 1.), grey));
        scene.insert_primitive(quad(rect(80., 4., 5., 1.), grey));
        scene.set_ink_line(previous);
        scene.pop_ink();
        assert_eq!(painted(&scene), vec![crate::black(), crate::white()]);
    }

    #[test]
    fn an_empty_scope_turns_the_outer_one_off() {
        let mut scene = Scene::default();
        let grey = crate::hsla(0., 0., 0.5, 1.);
        scene.push_ink(Some(InkScope::new(Split)), 1.);
        scene.push_ink(None, 1.);
        assert!(!scene.effects_active());
        scene.insert_primitive(quad(rect(0., 0., 20., 1.), grey));
        scene.pop_ink();
        assert!(scene.effects_active());
        scene.pop_ink();
        assert_eq!(painted(&scene), vec![grey]);
    }
}
