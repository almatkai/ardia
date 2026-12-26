use ardia_theme::WindowTreatment;
use std::sync::Arc;

use gpui::{
    App, BackdropAppearance, BackdropGradient, BackdropGradients, BackdropRaster, BorderStyle,
    Bounds, BoxShadow, Div, GrainLayer, IntoElement, Pixels, RenderOnce, Styled,
    VisualEffectLayers, VisualEffectMaterial, Window, div, prelude::*,
};

use crate::look::Look;
use crate::primitives::theme_bridge::{
    backdrop_gradients, backdrop_spec_sized, hsla, themed_fill, vibrancy_under,
};
use crate::scale::px;
use crate::window::backdrop_fallback::{PanelFallback, panel_element};
use crate::window::layout::Rect;
use crate::window::place_at::PlaceAt;

pub const PANEL_RIM: f32 = 0.5;

#[derive(IntoElement)]
pub struct SidebarBackdrop {
    id: &'static str,
    treatment: WindowTreatment,
    dark: bool,
    window: [f32; 2],
    panel: Rect,
    radius: f32,
    continuous: bool,
    keep_active: bool,
    painted: Option<PanelFallback>,
    window_art: Option<WindowArt>,
}

impl SidebarBackdrop {
    pub fn new(id: &'static str, look: &Look, window: [f32; 2], panel: Rect, radius: f32) -> Self {
        let look = look.surface();
        SidebarBackdrop {
            id,
            treatment: look.treatment.clone(),
            dark: look.dark,
            window,
            panel,
            radius,
            continuous: true,
            keep_active: false,
            painted: None,
            window_art: None,
        }
    }

    pub fn window_art(mut self, window_art: Option<WindowArt>) -> Self {
        self.window_art = window_art;
        self
    }

    fn circular_corners(mut self) -> Self {
        self.continuous = false;
        self
    }

    fn sidebar_tint(mut self, glass: bool) -> Self {
        if glass {
            self.treatment.base_tint.a = crate::primitives::glass::GlassRole::Sidebar.opacity();
        }
        self
    }

    pub fn keep_active(mut self, keep: bool) -> Self {
        self.keep_active = keep;
        self
    }

    pub fn painted(mut self, painted: Option<PanelFallback>) -> Self {
        self.painted = painted;
        self
    }
}

impl RenderOnce for SidebarBackdrop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let active = crate::window::looks_active_in(window, cx);
        let backdrop = peek_backdrop(
            &self.treatment,
            active,
            self.window,
            self.panel,
            self.window_art.as_ref(),
        );
        let fallback = themed_fill(&self.treatment, self.window, vibrancy_under(self.dark));
        let id = self.id;
        let radius = self.radius;
        crate::primitives::glass::vibrancy_backdrop(
            backdrop.material,
            id,
            radius,
            self.keep_active,
            backdrop.appearance,
            backdrop.layers,
            fallback.under,
        )
        .when(!self.continuous, |mut panel| {
            panel.style().border_style = Some(BorderStyle::Solid);
            panel
        })
        .when(window.composites_visual_effects(), |panel| {
            let x = self.panel.x + self.panel.w / 2.0;
            let colour = |y| fallback.color_at(self.window, [x, y]);
            panel.bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(colour(self.panel.y), 0.0),
                gpui::linear_color_stop(colour(self.panel.bottom()), 1.0),
            ))
        })
        .children(self.painted.map(|painted| panel_element(painted, radius)))
    }
}

pub fn panel_shadow(look: &Look) -> Vec<BoxShadow> {
    raised_shadow(look, 1.0)
}

fn raised_shadow(look: &Look, elevation: f32) -> Vec<BoxShadow> {
    let mut shadow_color = look.surface().p.panel_shadow;
    shadow_color.a *= elevation.clamp(0.0, 1.0);
    vec![crate::primitives::controls::level_shadow(
        shadow_color,
        &ardia_theme::tokens::shadow::FLOATING_SIDEBAR,
    )]
}

pub fn panel_rim(look: &Look, radius: f32) -> Div {
    raised_rim(look, radius, 1.0).continuous_corners()
}

fn raised_rim(look: &Look, radius: f32, elevation: f32) -> Div {
    let mut colour = hsla(look.surface().theme.roles.panel_border);
    colour.a *= elevation.clamp(0.0, 1.0);
    div()
        .absolute()
        .inset_0()
        .rounded(px(radius))
        .border(px(PANEL_RIM))
        .border_color(colour)
}

pub(crate) fn hover_card_look(look: &Look) -> &Look {
    if look.glass {
        look.surface()
    } else {
        look.ink()
    }
}

pub(crate) fn hover_card_surface(
    panel: gpui::Stateful<gpui::Div>,
    look: &crate::look::Look,
    window: [f32; 2],
    frame: crate::window::layout::Rect,
    painted: Option<PanelFallback>,
    body: impl IntoElement,
) -> gpui::Stateful<gpui::Div> {
    let radius = ardia_theme::tokens::radius::card();
    look.p
        .sidebar_hover_panel(
            panel
                .w(px(frame.w))
                .child(crate::content::web_slot::page_hole(radius)),
            radius,
            |shell| {
                shell
                    .shadow(panel_shadow(look))
                    .shadow_outside_only()
                    .child(
                        SidebarBackdrop::new("hover-card-backdrop", look, window, frame, radius)
                            .painted(painted),
                    )
            },
        )
        .child(body)
        .when(!look.glass, |this| this.child(panel_rim(look, radius)))
}

pub struct FloatingCard {
    pub backdrop_id: &'static str,
    pub window: [f32; 2],
    pub rect: Rect,
    pub radius: f32,
    pub keep_active: bool,
    pub painted: Option<PanelFallback>,
    pub window_art: Option<WindowArt>,
    pub elevation: f32,
}

pub fn floating_card(
    shell: gpui::Stateful<Div>,
    look: &Look,
    card: FloatingCard,
    body: impl IntoElement,
) -> gpui::Stateful<Div> {
    let FloatingCard {
        backdrop_id,
        window,
        rect,
        radius,
        keep_active,
        painted,
        window_art,
        elevation,
    } = card;
    let elevation = elevation.clamp(0.0, 1.0);
    let radius = radius * elevation;
    shell
        .place_at(rect)
        .rounded(px(radius))
        .occlude()
        .child(crate::content::web_slot::page_hole(radius))
        .shadow(raised_shadow(look, elevation))
        .shadow_outside_only()
        .child(
            div().absolute().inset_0().opacity(elevation).child(
                SidebarBackdrop::new(backdrop_id, look, window, rect, radius)
                    .circular_corners()
                    .sidebar_tint(look.glass)
                    .keep_active(keep_active)
                    .painted(painted)
                    .window_art(window_art),
            ),
        )
        .child(body)
        .child(raised_rim(look, radius, elevation))
}

pub const UNMEASURED_HEIGHT: f32 = 120.0;

pub fn measured_panel(measured: Option<Bounds<Pixels>>, origin: [f32; 2], width: f32) -> Rect {
    match measured {
        Some(bounds) => Rect::new(
            crate::scale::points(bounds.origin.x),
            crate::scale::points(bounds.origin.y),
            width,
            crate::scale::points(bounds.size.height),
        ),
        None => Rect::new(origin[0], origin[1], width, UNMEASURED_HEIGHT),
    }
}

pub const DARK_BACKDROP_MATERIAL: i64 = 29;
pub const LIGHT_BACKDROP_MATERIAL: i64 = 13;

#[derive(Clone, Debug, PartialEq)]
pub struct PeekBackdrop {
    pub material: VisualEffectMaterial,
    pub appearance: BackdropAppearance,
    pub layers: VisualEffectLayers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlainBackdrop {
    pub material: VisualEffectMaterial,
    pub appearance: BackdropAppearance,
    tint: Option<gpui::Rgba>,
    base: Option<BackdropGradient>,
    overlay: Option<BackdropGradient>,
    opacity: f32,
    grain: Option<GrainLayer>,
    display_p3: bool,
}

impl PlainBackdrop {
    pub fn without_art(backdrop: &PeekBackdrop) -> Self {
        let layers = &backdrop.layers;
        Self {
            material: backdrop.material,
            appearance: backdrop.appearance,
            tint: layers.tint,
            base: layers.gradients.base,
            overlay: layers.gradients.overlay,
            opacity: layers.gradients.opacity,
            grain: layers.grain,
            display_p3: layers.display_p3,
        }
    }

    pub fn peek(&self) -> PeekBackdrop {
        PeekBackdrop {
            material: self.material,
            appearance: self.appearance,
            layers: VisualEffectLayers {
                tint: self.tint,
                gradients: BackdropGradients {
                    base: self.base,
                    overlay: self.overlay,
                    opacity: self.opacity,
                    ..BackdropGradients::default()
                },
                grain: self.grain,
                display_p3: self.display_p3,
            },
        }
    }
}

pub fn peek_backdrop(
    treatment: &WindowTreatment,
    active: bool,
    window: [f32; 2],
    panel: Rect,
    window_art: Option<&WindowArt>,
) -> PeekBackdrop {
    let art_cut = window_art.and_then(|art| art_cut(treatment, art, window, panel));
    let mut classic = treatment.clone();
    if let Some(custom) = &mut classic.custom {
        custom.art = None;
    }
    let treatment = &classic;
    let focus = [panel.x + panel.w / 2.0, panel.y + panel.h / 2.0];
    let spec = backdrop_spec_sized(treatment, active, window, focus);
    let window_gradients = backdrop_gradients(treatment, window);
    let mut gradients = if let Some(raster) = art_cut {
        BackdropGradients {
            raster: Some(raster),
            cross_fade: None,
            base: Some(BackdropGradient::even(
                &[gpui::Rgba::default()],
                [0.0, 0.0],
                [1.0, 1.0],
            )),
            overlay: None,
            opacity: 1.0,
        }
    } else if window_gradients.is_empty() {
        let (start, end) = gradient_points(spec.gradient_angle, window);
        BackdropGradients {
            raster: None,
            cross_fade: None,
            base: Some(BackdropGradient::new(
                [spec.top, spec.mid, spec.bottom]
                    .into_iter()
                    .zip(spec.gradient_stops),
                start,
                end,
            )),
            overlay: None,
            opacity: 1.0,
        }
    } else {
        window_gradients
    };
    let art_raster = gradients.raster.take();
    let material = if treatment.dark {
        DARK_BACKDROP_MATERIAL
    } else {
        LIGHT_BACKDROP_MATERIAL
    };
    PeekBackdrop {
        material: VisualEffectMaterial::Raw(material),
        appearance: spec.appearance,
        layers: VisualEffectLayers {
            tint: Some(spec.base_tint),
            gradients: BackdropGradients {
                raster: art_raster,
                ..reframe_gradients(gradients, window, panel)
            },
            grain: (spec.grain_intensity > 0.0).then_some(GrainLayer {
                texture: spec.grain_texture,
                intensity: spec.grain_intensity,
                seed: spec.grain_seed,
            }),
            display_p3: spec.display_p3,
        },
    }
}

#[derive(Clone)]
pub struct WindowArt {
    pub raster: Arc<BackdropRaster>,
}

fn art_cut(
    treatment: &WindowTreatment,
    art: &WindowArt,
    window: [f32; 2],
    panel: Rect,
) -> Option<Arc<BackdropRaster>> {
    treatment
        .custom
        .as_ref()
        .filter(|custom| custom.art.is_some())?;
    crate::theme_mesh::cropped(&art.raster, panel_span(window, panel))
}

pub fn panel_span([width, height]: [f32; 2], panel: Rect) -> [f32; 4] {
    let (w, h) = (width.max(1.0), height.max(1.0));
    [
        panel.x / w,
        panel.y / h,
        (panel.x + panel.w) / w,
        (panel.y + panel.h) / h,
    ]
}

fn gradient_points(angle: f32, [width, height]: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let radians = angle.to_radians();
    let (dx, dy) = (radians.sin(), radians.cos());
    let (reach_x, reach_y) = if width > 0.0 && height > 0.0 {
        let half = (width * dx.abs() + height * dy.abs()) / 2.0;
        (dx * half / width, dy * half / height)
    } else {
        (dx / 2.0, dy / 2.0)
    };
    (
        [0.5 - reach_x, 0.5 - reach_y],
        [0.5 + reach_x, 0.5 + reach_y],
    )
}

pub(crate) fn reframe_gradients(
    gradients: BackdropGradients,
    frame: [f32; 2],
    area: Rect,
) -> BackdropGradients {
    let project = |gradient| reframe(&gradient, frame, area);
    BackdropGradients {
        raster: gradients
            .raster
            .and_then(|raster| crate::theme_mesh::cropped(&raster, panel_span(frame, area))),
        cross_fade: None,
        base: gradients.base.map(project),
        overlay: gradients.overlay.map(project),
        opacity: gradients.opacity,
    }
}

fn reframe(
    gradient: &BackdropGradient,
    [width, height]: [f32; 2],
    panel: Rect,
) -> BackdropGradient {
    let (w, h) = (width.max(1.0), height.max(1.0));
    let [sx, sy] = gradient.start_point();
    let [ex, ey] = gradient.end_point();
    let along = [ex - sx, ey - sy];
    let length = along[0] * along[0] + along[1] * along[1];
    let stops = gradient
        .colors()
        .iter()
        .copied()
        .zip(gradient.locations().iter().copied());
    if !length.is_finite() || length <= f32::EPSILON || panel.w <= 0.0 || panel.h <= 0.0 {
        return BackdropGradient::new(stops, gradient.start_point(), gradient.end_point());
    }
    let k = [along[0] / length, along[1] / length];
    let origin = [panel.x / w, 1.0 - (panel.y + panel.h) / h];
    let slope = [k[0] * panel.w / w, k[1] * panel.h / h];
    let offset = k[0] * (origin[0] - sx) + k[1] * (origin[1] - sy);
    let reach = slope[0] * slope[0] + slope[1] * slope[1];
    if !reach.is_finite() || reach <= f32::EPSILON {
        return BackdropGradient::new(stops, gradient.start_point(), gradient.end_point());
    }
    let step = [slope[0] / reach, slope[1] / reach];
    let start = [-offset * step[0], -offset * step[1]];
    let end = [start[0] + step[0], start[1] + step[1]];
    BackdropGradient::new(stops, start, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ardia_theme::{ProfileColor, Theme, ThemeFamily};
    use gpui::Rgba;

    #[test]
    fn the_floating_sidebar_casts_its_token_shadow_at_the_theme_panel_opacity() {
        let state = ardia_state::BrowserState::from_session(
            ardia_state::persistence::session::SessionData::fresh(
                ardia_state::persistence::session::LoadOptions::default(),
            ),
            0,
        );
        for appearance in [gpui::WindowAppearance::Light, gpui::WindowAppearance::Dark] {
            let look = Look::new(&state, "missing", appearance);
            let level = ardia_theme::tokens::shadow::FLOATING_SIDEBAR;
            let shadows = panel_shadow(&look);
            assert_eq!(shadows.len(), 1);
            assert_eq!(
                shadows[0].blur_radius,
                gpui::px(level.radius * crate::scale::current())
            );
            assert_eq!(
                shadows[0].offset.y,
                gpui::px(level.offset[1] * crate::scale::current())
            );
            assert!(
                (shadows[0].color.a - look.theme.roles.panel_shadow_opacity).abs() < 1e-4,
                "{appearance:?}"
            );
            assert!((level.opacity(look.dark) - shadows[0].color.a).abs() < 1e-4);
        }
    }

    #[test]
    fn a_hover_card_backdrop_frames_its_measured_bounds_and_falls_back_to_its_origin() {
        let scale = crate::scale::current();
        let measured = Bounds::new(
            gpui::point(gpui::px(40. * scale), gpui::px(90. * scale)),
            gpui::size(gpui::px(264. * scale), gpui::px(96. * scale)),
        );
        assert_eq!(
            measured_panel(Some(measured), [0., 0.], 264.),
            Rect::new(40., 90., 264., 96.)
        );
        assert_eq!(
            measured_panel(Some(measured), [0., 0.], 300.),
            Rect::new(40., 90., 300., 96.)
        );
        assert_eq!(
            measured_panel(None, [12., 34.], 264.),
            Rect::new(12., 34., 264., UNMEASURED_HEIGHT)
        );
    }

    fn t_at(gradient: &BackdropGradient, point: [f32; 2]) -> f32 {
        let [sx, sy] = gradient.start_point();
        let [ex, ey] = gradient.end_point();
        let along = [ex - sx, ey - sy];
        ((point[0] - sx) * along[0] + (point[1] - sy) * along[1])
            / (along[0] * along[0] + along[1] * along[1])
    }

    fn window_unit(window: [f32; 2], at: [f32; 2]) -> [f32; 2] {
        [at[0] / window[0], 1.0 - at[1] / window[1]]
    }

    fn panel_unit(panel: Rect, at: [f32; 2]) -> [f32; 2] {
        [
            (at[0] - panel.x) / panel.w,
            1.0 - (at[1] - panel.y) / panel.h,
        ]
    }

    #[test]
    fn a_reframed_gradient_shows_the_window_colour_at_every_panel_point() {
        let window = [1512.0, 949.0];
        let panel = Rect::new(4.0, 4.0, 233.0, 941.0);
        let colors = [
            Rgba {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 1.0,
                a: 1.0,
            },
        ];
        for (start, end) in [
            ([0.5, 1.0], [0.5, 0.0]),
            ([0.0, 1.0], [1.0, 0.0]),
            ([0.1, 0.3], [0.8, 0.9]),
        ] {
            let window_gradient = BackdropGradient::even(&colors, start, end);
            let framed = reframe(&window_gradient, window, panel);
            for at in [[4.0, 4.0], [120.0, 500.0], [237.0, 945.0], [60.0, 30.0]] {
                let expected = t_at(&window_gradient, window_unit(window, at));
                let shown = t_at(&framed, panel_unit(panel, at));
                assert!((expected - shown).abs() < 1e-3, "{start:?} {at:?}");
            }
        }
    }

    fn striped_window(width: usize, height: usize) -> Arc<BackdropRaster> {
        let mut rgba = Vec::with_capacity(width * height * 4);
        for _ in 0..height {
            for col in 0..width {
                let value = (col * 255 / (width - 1)) as u8;
                rgba.extend_from_slice(&[value, 0, 255 - value, 255]);
            }
        }
        Arc::new(BackdropRaster {
            width,
            height,
            rgba,
        })
    }

    fn art_treatment(sidebar: Option<ardia_theme::theme_art::ArtSidebar>) -> WindowTreatment {
        let look = ardia_theme::ProfileTheme::starting(ProfileColor::Green.spec().swatch);
        let mut custom =
            ardia_theme::CustomBackdrop::of(&look.look, true, ardia_theme::ThemeMode::Dark);
        custom.art = Some(ardia_theme::theme_art::ThemeArt::seeded(&look.look, 1.5));
        custom.sidebar = sidebar;
        WindowTreatment::custom(custom, true)
    }

    fn dark_ink_sidebar() -> ardia_theme::theme_art::ArtSidebar {
        ardia_theme::theme_art::ArtSidebar {
            tint: [ardia_theme::RgbaColor::WHITE, ardia_theme::RgbaColor::BLACK],
            dark_ink: true,
        }
    }

    fn red_at(raster: &BackdropRaster, col: usize, row: usize) -> u8 {
        raster.rgba[(row * raster.width + col) * 4]
    }

    #[test]
    fn a_cropped_window_raster_shows_the_window_colour_under_the_panel() {
        let window = striped_window(256, 64);
        let cut = crate::theme_mesh::cropped(&window, [0.25, 0.0, 0.5, 1.0]).expect("a cut");
        assert_eq!((cut.width, cut.height), (64, 64));
        assert!(cut.valid());
        let near = |a: u8, b: u8| a.abs_diff(b) <= 2;
        assert!(near(red_at(&cut, 0, 10), red_at(&window, 64, 10)));
        assert!(near(red_at(&cut, 63, 10), red_at(&window, 127, 10)));
        assert!(Arc::ptr_eq(
            &cut,
            &crate::theme_mesh::cropped(&window, [0.25, 0.0, 0.5, 1.0]).expect("a cut")
        ));
        assert!(crate::theme_mesh::cropped(&window, [0.5, 0.0, 0.5, 1.0]).is_none());
    }

    #[test]
    fn the_floating_panel_paints_the_window_art_instead_of_three_classic_stops() {
        let window = [1000.0, 500.0];
        let panel = Rect::new(4.0, 4.0, 240.0, 492.0);
        let raster = striped_window(200, 100);
        let art = WindowArt {
            raster: Arc::clone(&raster),
        };
        let backdrop = peek_backdrop(&art_treatment(None), true, window, panel, Some(&art));
        let shown = backdrop.layers.gradients.raster.expect("the art raster");
        assert!((48..=49).contains(&shown.width));
        assert!(red_at(&shown, shown.width - 1, 50) < red_at(&raster, 60, 50));
        let classic = peek_backdrop(&art_treatment(None), true, window, panel, None);
        assert!(classic.layers.gradients.raster.is_none());
    }

    #[test]
    fn a_floating_panel_shows_the_art_unshaded_under_sidebar_ink() {
        let window = [1000.0, 500.0];
        let panel = Rect::new(4.0, 4.0, 240.0, 492.0);
        let raster = striped_window(200, 100);
        let shown = peek_backdrop(
            &art_treatment(Some(dark_ink_sidebar())),
            true,
            window,
            panel,
            Some(&WindowArt {
                raster: Arc::clone(&raster),
            }),
        )
        .layers
        .gradients
        .raster
        .expect("the art raster");
        let cut = crate::theme_mesh::cropped(&raster, panel_span(window, panel)).expect("a cut");
        assert_eq!(shown.rgba, cut.rgba);
    }

    #[test]
    fn the_peek_backdrop_uses_the_window_material_for_its_appearance() {
        let panel = Rect::new(4.0, 4.0, 233.0, 941.0);
        for (dark, material, appearance) in [
            (true, DARK_BACKDROP_MATERIAL, BackdropAppearance::Dark),
            (false, LIGHT_BACKDROP_MATERIAL, BackdropAppearance::Light),
        ] {
            let treatment =
                Theme::preset(ThemeFamily::Preset(ProfileColor::Plum), dark).treatment();
            let backdrop = peek_backdrop(&treatment, true, [1512.0, 949.0], panel, None);
            assert_eq!(backdrop.material, VisualEffectMaterial::Raw(material));
            assert_eq!(backdrop.appearance, appearance);
            assert!(backdrop.layers.tint.is_some());
            assert!(!backdrop.layers.gradients.is_empty());
        }
    }
}
