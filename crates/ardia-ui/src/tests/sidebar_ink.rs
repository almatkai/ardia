use std::sync::Arc;

use ardia_state::Action;
use ardia_state::actions::ProfilePatch;
use ardia_state::settings::SettingsPatch;
use ardia_theme::theme_art::{ThemeArt, ThemeEffects};
use ardia_theme::{ProfileTheme, RgbaColor, ThemeColor, ThemeStop};
use gpui::{Bounds, Hsla, Pixels, TestAppContext, px};

use super::support::Browser;
use crate::UiHost as _;
use crate::primitives::theme_bridge::theme_color;
use crate::window::backdrop_fallback::FallbackBackdrop;

fn split_theme(top: f64, bottom: f64) -> ProfileTheme {
    let stop = |y: f64, grey: f64| ThemeStop {
        x: 0.1,
        y,
        color: ThemeColor::new(grey, grey, grey, 1.0),
    };
    let mut theme = ProfileTheme::starting(RgbaColor::new(0.5, 0.5, 0.5, 1.0));
    let art = ThemeArt {
        points: vec![stop(0.0, top), stop(1.0, bottom)],
        hardness: 60.0,
        transparency: 0.0,
        photo: None,
        pattern: None,
        effects: ThemeEffects::default(),
    };
    theme.look.stops = art.classic_stops();
    theme.look.art = Some(art);
    theme
}

fn open(theme: Option<ProfileTheme>, cx: &mut TestAppContext) -> Browser {
    let browser = Browser::open_with(cx, |host| {
        host.dispatch(Action::UpdateSettings {
            patch: SettingsPatch::new().set("appearance", "dark"),
            from_sync: false,
        });
        host.dispatch(Action::CreateProfile {
            name: "Work".into(),
            color: None,
            icon: None,
        });
        let theme = theme.map(Arc::new);
        let snapshot = host.store().snapshot();
        for profile in snapshot.profile_order.iter().cloned() {
            host.dispatch(Action::UpdateProfile {
                profile,
                patch: ProfilePatch {
                    theme: Some(theme.clone()),
                    ..Default::default()
                },
            });
        }
    });
    browser.redraw(cx);
    browser
}

struct Marks {
    marks: Vec<(Bounds<Pixels>, Hsla)>,
    dots: Vec<(Bounds<Pixels>, Hsla)>,
    backdrop: FallbackBackdrop,
    size: [f32; 2],
}

fn sidebar_marks(browser: &Browser, cx: &mut TestAppContext) -> Marks {
    let sidebar = browser.bounds(cx, "sidebar").expect("a docked sidebar");
    let viewport = browser.update(cx, |_, window, _| window.viewport_size());
    let size = [f32::from(viewport.width), f32::from(viewport.height)];
    let backdrop = browser.update(cx, |view, window, _| FallbackBackdrop {
        spec: view
            .look()
            .backdrop_in(true, size, [size[0] / 2.0, size[1] / 2.0]),
        gradients: view.look().backdrop_gradients(window, view.host.as_ref()),
        active: true,
    });
    let (marks, dots) = browser.update(cx, |_, window, _| {
        let scale = window.scale_factor();
        let scene = window.painted_scene();
        let mono = scene
            .monochrome_sprites
            .iter()
            .map(|sprite| (sprite.bounds, sprite.content_mask.bounds, sprite.color));
        let subpixel = scene
            .subpixel_sprites
            .iter()
            .map(|sprite| (sprite.bounds, sprite.content_mask.bounds, sprite.color));
        let dots = scene.quads.iter().filter_map(|quad| {
            let size = quad.bounds.size.map(|side| side.0 / scale);
            let dot = size.width.max(size.height) < 8.0;
            let fill = quad.background.as_solid().filter(|_| dot)?;
            Some((quad.bounds, quad.content_mask.bounds, fill))
        });
        let shown = |(bounds, mask, color): (
            Bounds<gpui::ScaledPixels>,
            Bounds<gpui::ScaledPixels>,
            Hsla,
        )| {
            let shown = bounds.intersect(&mask).map(|value| px(value.0 / scale));
            let seen = shown.size.width > px(1.0)
                && shown.size.height > px(1.0)
                && color.a > 0.3
                && sidebar.contains(&shown.center());
            seen.then_some((shown, color))
        };
        (
            mono.chain(subpixel).filter_map(shown).collect::<Vec<_>>(),
            dots.filter_map(shown).collect::<Vec<_>>(),
        )
    });
    Marks {
        marks,
        dots,
        backdrop,
        size,
    }
}

impl Marks {
    fn least_contrast(&self) -> f32 {
        self.marks
            .iter()
            .chain(&self.dots)
            .map(|(bounds, color)| {
                let at = bounds.center();
                let shown = self
                    .backdrop
                    .color_at([f32::from(at.x), f32::from(at.y)], self.size);
                let ground = RgbaColor::new(shown.r, shown.g, shown.b, 1.0);
                theme_color(*color).over(ground).contrast_ratio(ground)
            })
            .fold(f32::INFINITY, f32::min)
    }

    fn near(&self, bottom: bool) -> Vec<Hsla> {
        let middle = self.size[1] / 2.0;
        self.marks
            .iter()
            .filter(|(bounds, _)| (f32::from(bounds.center().y) > middle) == bottom)
            .map(|(_, color)| *color)
            .collect()
    }
}

#[gpui::test]
fn sidebar_marks_read_on_the_part_of_the_art_behind_each_of_them(cx: &mut TestAppContext) {
    for (top, bottom) in [(0.02, 0.98), (0.98, 0.02)] {
        let browser = open(Some(split_theme(top, bottom)), cx);
        let marks = sidebar_marks(&browser, cx);
        let (above, below) = (marks.near(false), marks.near(true));
        assert!(
            !above.is_empty() && !below.is_empty(),
            "the header and the footer both paint marks: {} and {}",
            above.len(),
            below.len()
        );
        let light = |marks: &[Hsla]| marks.iter().filter(|color| color.l > 0.5).count();
        assert_eq!(
            (light(&above), light(&below)),
            if top < bottom {
                (above.len(), 0)
            } else {
                (0, below.len())
            },
            "top {top}, bottom {bottom}: the ink turns with the art"
        );
        assert!(!marks.dots.is_empty(), "the footer paints a dot per space");
        let turned = |(_, color): &(_, Hsla)| (color.l > 0.5) == (top > bottom);
        assert!(marks.dots.iter().all(turned), "the dots turn with the art");
        let least = marks.least_contrast();
        assert!(
            least >= 2.9,
            "top {top}, bottom {bottom}: least contrast {least}"
        );
        browser.update(cx, |_, window, _| window.remove_window());
        cx.run_until_parked();
    }
}

#[gpui::test]
fn a_theme_one_ink_reads_on_everywhere_paints_no_other(cx: &mut TestAppContext) {
    for theme in [None, Some(split_theme(0.05, 0.1))] {
        let browser = open(theme, cx);
        let grounded = browser.update(cx, |view, window, _| {
            let rect = crate::window::layout::Rect::new(0.0, 0.0, 240.0, 800.0);
            crate::window::ink_ground::scope(view.look(), rect, window, view.host.as_ref())
                .is_some()
        });
        assert!(!grounded);
        browser.update(cx, |_, window, _| window.remove_window());
        cx.run_until_parked();
    }
}

#[gpui::test]
fn the_ink_ground_is_kept_between_frames(cx: &mut TestAppContext) {
    let browser = open(Some(split_theme(0.02, 0.98)), cx);
    let scopes = browser.update(cx, |view, window, _| {
        let rect = crate::window::layout::Rect::new(0.0, 0.0, 240.0, 800.0);
        [(); 2].map(|()| {
            crate::window::ink_ground::scope(view.look(), rect, window, view.host.as_ref())
        })
    });
    assert!(scopes[0].is_some());
    assert_eq!(scopes[0], scopes[1]);
}
