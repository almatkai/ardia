use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use ardia_state::{ProfileId, WindowId};
use ardia_theme::page_palette::{Focus, MOST_COLORS, PageColors};
use ardia_theme::theme_art::{
    MAX_POINTS, PatternInk, PatternKind, PhotoFilter, ThemeArt, ThemeEffects, ThemePattern,
};
use ardia_theme::{ProfileTheme, ThemeColor, ThemeTexture};
use gpui::{
    App, Bounds, Context, FocusHandle, IntoElement, MouseButton, ParentElement, Pixels, Render,
    SharedString, Styled, Window, canvas, div, img, prelude::*, relative,
};

use crate::look::Palette;
use crate::msg::{Emit, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{
    ButtonKind, PopUp, PushButton, Segmented, Slider, StepperButton, TextButton, TextLook, Toggle,
};
use crate::primitives::icons::Icon;
use crate::primitives::theme_bridge::hsla;
use crate::scale::px;
use crate::settings::theme_section::{ThemeTarget, store_theme};

pub const COMMAND: &str = "theme-styler:open";
pub const CLOSE: &str = "theme-styler:close";

const PANEL: f32 = 650.0;
const PAD: f32 = 16.0;
const LEFT: f32 = 300.0;
const GUTTER: f32 = 20.0;
const RIGHT: f32 = PANEL - PAD * 2.0 - LEFT - GUTTER;
pub(crate) const PRESETS: usize = 8;
const TILE_GAP: f32 = 6.0;
const TILE_W: f32 = 36.0;
const TILE_H: f32 = 30.0;
const WHEEL: f32 = 120.0;
const WHEEL_KNOB: f32 = 16.0;
const WHEEL_DOT: f32 = 10.0;
const FILTERS: [&str; 5] = ["Tint", "Multiply", "Screen", "Overlay", "Color"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Colour,
    Photo,
    Pattern,
    Effects,
    Page,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::Colour,
        Tab::Photo,
        Tab::Pattern,
        Tab::Effects,
        Tab::Page,
    ];
}

pub type DraftSink = Rc<dyn Fn(Option<ProfileTheme>, &mut Window, &mut App)>;

pub fn open_draft(window_id: &WindowId, target: ThemeTarget, sink: DraftSink, cx: &mut App) {
    let Some(handle) = crate::window::WindowRegistry::get(window_id, cx) else {
        return;
    };
    let _ = handle.update(cx, |browser, window, cx| {
        browser.open_theme_styler_for(target, Some(sink), window, cx);
    });
}

pub fn open(window_id: &WindowId, profile: &ProfileId, cx: &mut App) {
    let Some(handle) = crate::window::WindowRegistry::get(window_id, cx) else {
        return;
    };
    let profile = profile.clone();
    let _ = handle.update(cx, |browser, window, cx| {
        browser.open_theme_styler(profile, window, cx);
    });
}

pub struct ThemeStyler {
    host: Arc<dyn crate::UiHost>,
    target: ThemeTarget,
    theme: ProfileTheme,
    art: ThemeArt,
    selected: usize,
    dragging: bool,
    wheel_drag: bool,
    dirty: bool,
    page_dirty: bool,
    page_colors: Option<PageColors>,
    shuffle: u64,
    emit: Emit,
    p: Palette,
    focus: FocusHandle,
    aspect: f64,
    sidebar: f32,
    page: crate::window::layout::Rect,
    image: Option<(Arc<gpui::BackdropRaster>, Arc<gpui::RenderImage>)>,
    presets: Option<(f64, Vec<Arc<gpui::Image>>)>,
    pattern_tiles: Option<(PatternInk, Vec<Arc<gpui::Image>>)>,
    tab: Tab,
    draft: Option<DraftSink>,
}

impl ThemeStyler {
    pub fn new(
        host: Arc<dyn crate::UiHost>,
        target: ThemeTarget,
        emit: Emit,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        ardia_telemetry::counts::count("theme_styler_opens");
        let size = window.viewport_size();
        let aspect = f64::from(f32::from(size.width) / f32::from(size.height).max(1.0));
        let theme = target.editing();
        let page_colors = target.look().page_colors;
        let art = theme
            .look
            .art
            .clone()
            .unwrap_or_else(|| ThemeArt::seeded(&target.shown().look.look, aspect));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.on_release_in(window, |this: &mut Self, window, _| {
            if let Some((_, image)) = this.image.take()
                && let Err(error) = window.drop_image(image)
            {
                log::warn!("the theme preview could not be freed: {error:#}");
            }
        })
        .detach();
        Self {
            host,
            target,
            theme,
            art,
            selected: 0,
            dragging: false,
            wheel_drag: false,
            dirty: false,
            page_dirty: false,
            page_colors,
            shuffle: 0x9e3779b97f4a7c15,
            emit,
            p,
            focus,
            aspect,
            sidebar: 190.0,
            page: crate::window::layout::Rect::new(
                190.0,
                9.0,
                f32::from(size.width) - 199.0,
                f32::from(size.height) - 18.0,
            ),
            image: None,
            presets: None,
            pattern_tiles: None,
            tab: Tab::Colour,
            draft: None,
        }
    }

    pub fn drafting(mut self, sink: Option<DraftSink>) -> Self {
        self.draft = sink;
        self
    }

    fn store(&self, theme: Option<ProfileTheme>, window: &mut Window, cx: &mut Context<Self>) {
        match &self.draft {
            Some(sink) => sink(theme, window, cx),
            None => self
                .emit
                .send(store_theme(&self.target.profile, theme), window, cx),
        }
    }

    pub fn position(&mut self, aspect: f64, page: crate::window::layout::Rect) {
        self.aspect = aspect;
        self.sidebar = page.x;
        self.page = page;
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        ardia_telemetry::counts::count("theme_styler_edits");
        self.dirty = true;
        self.theme.look.art = Some(self.art.clone());
        self.theme.look.stops = self.art.classic_stops();
        let mut next = self.target.look();
        if next.dark.is_some() && self.target.edits_dark() {
            next.dark = Some(self.theme.look.clone());
        } else {
            next.look = self.theme.look.clone();
        }
        next.page_colors = self.page_colors;
        self.store(Some(next), window, cx);
        cx.notify();
    }

    fn apply_page_colors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        ardia_telemetry::counts::count("theme_styler_page_color_edits");
        if self.dirty {
            self.apply(window, cx);
            return;
        }
        self.page_dirty = true;
        let mut next = self.target.look();
        next.page_colors = self.page_colors;
        self.store(Some(next), window, cx);
        cx.notify();
    }

    fn tune(&mut self, edit: impl FnOnce(&mut PageColors)) {
        edit(self.page_colors.get_or_insert_default());
    }

    pub(crate) fn edit_art(
        &mut self,
        edit: impl FnOnce(&mut ThemeArt),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        edit(&mut self.art);
        self.apply(window, cx);
    }

    pub(crate) fn choose_photo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose Photo".into()),
        });
        let host = Arc::clone(&self.host);
        cx.spawn_in(window, async move |view, cx| {
            let Some(source) = crate::file_prompt::chosen_path(paths, "theme photo").await else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move { host.import_theme_photo(&source) })
                .await;
            let prompt = view.update_in(cx, |this, window, cx| {
                let Ok(file) = result else {
                    return Some(window.prompt(
                        gpui::PromptLevel::Warning,
                        "Couldn’t import this photo",
                        Some("Choose a readable image up to 30 MB and check that storage is available."),
                        &["OK"],
                        cx,
                    ));
                };
                this.set_photo(file, window, cx);
                None
            });
            if let Ok(Some(prompt)) = prompt {
                let _ = prompt.await;
            }
        }).detach();
    }

    fn set_photo(&mut self, file: String, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_art(
            |art| art.photo.get_or_insert_default().file = file,
            window,
            cx,
        );
    }

    pub(crate) fn clear_photo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_art(|art| art.photo = None, window, cx);
    }

    pub(crate) fn close(&self, cancel: bool, window: &mut Window, cx: &mut Context<Self>) {
        if cancel && (self.dirty || self.page_dirty) {
            self.store(self.target.stored.as_deref().cloned(), window, cx);
        }
        self.emit.send(Msg::Command(CLOSE.into()), window, cx);
    }

    fn add(&mut self, x: f64, y: f64, window: &mut Window, cx: &mut Context<Self>) {
        if self.art.points.len() >= MAX_POINTS {
            return;
        }
        let [r, g, b, _] = self.art.sample(x, y, self.aspect);
        let (h, s, l) = ardia_theme::color::rgb_to_hsl(r, g, b);
        let (r, g, b) = ardia_theme::color::hsl_to_rgb(
            (h + 38.0 / 360.0) % 1.0,
            s.max(0.64),
            l.clamp(0.5, 0.64),
        );
        self.art.points.push(ardia_theme::ThemeStop {
            x,
            y,
            color: ThemeColor::new(r, g, b, 1.0),
        });
        self.selected = self.art.points.len() - 1;
        self.apply(window, cx);
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.art.points.len() <= 1 {
            return;
        }
        self.art.points.remove(self.selected);
        self.selected = self.selected.saturating_sub(1);
        self.apply(window, cx);
    }

    fn move_to(&mut self, x: f64, y: f64, window: &mut Window, cx: &mut Context<Self>) {
        let point = &mut self.art.points[self.selected];
        point.x = x.clamp(0.0, 1.0);
        point.y = y.clamp(0.0, 1.0);
        self.apply(window, cx);
    }

    fn emptiest(&self) -> (f64, f64) {
        let mut best = (-1.0, 0.5, 0.5);
        for col in 0..23 {
            for row in 0..23 {
                let x = 0.06 + col as f64 * 0.04;
                let y = 0.06 + row as f64 * 0.04;
                let distance = self
                    .art
                    .points
                    .iter()
                    .map(|p| ((p.x - x) * self.aspect).hypot(p.y - y))
                    .fold(f64::INFINITY, f64::min)
                    .min(0.45)
                    + if x < 0.28 { 0.07 } else { 0.0 };
                if distance > best.0 {
                    best = (distance, x, y);
                }
            }
        }
        (best.1, best.2)
    }

    fn slider(
        &self,
        label: &'static str,
        value: f64,
        maximum: f64,
        unit: &'static str,
        set: fn(&mut Self, f64),
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        self.ranged(label, value, 0.0, maximum, unit, set, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn ranged(
        &self,
        label: &'static str,
        value: f64,
        minimum: f64,
        maximum: f64,
        unit: &'static str,
        set: fn(&mut Self, f64),
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let entity = cx.entity().downgrade();
        let span = maximum - minimum;
        let shown = format!("{}{unit}", value.round() as i32);
        div()
            .debug_selector(move || format!("styler-{label}-row"))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(24.0))
            .child(
                div()
                    .w(px(84.0))
                    .flex_none()
                    .text_color(self.p.text)
                    .child(crate::i18n::t(label)),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Slider::new(
                        format!("styler-{label}"),
                        ((value - minimum) / span) as f32,
                        &self.p,
                    )
                    .steps(span as u32)
                    .keyboard(crate::i18n::t(label), shown.clone())
                    .on_change(move |v, window, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            set(this, minimum + f64::from(v) * span);
                            this.apply(window, cx);
                        });
                    }),
                ),
            )
            .child(
                div()
                    .w(px(40.0))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .text_color(self.p.text_tertiary)
                    .child(shown),
            )
            .into_any_element()
    }

    fn group_label(&self, label: &'static str, aside: Option<String>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_color(self.p.text_secondary)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(crate::i18n::t(label)),
            )
            .when_some(aside, |this, aside| {
                this.child(div().text_color(self.p.text_tertiary).child(aside))
            })
    }

    fn pattern_tiles(&mut self, ink: PatternInk) -> Vec<Arc<gpui::Image>> {
        if let Some((cached, images)) = &self.pattern_tiles
            && *cached == ink
        {
            return images.clone();
        }
        let ground = match ink {
            PatternInk::Light => 0x77777a,
            PatternInk::Dark => 0xdedcd8,
        };
        let images: Vec<_> = PatternKind::ALL
            .into_iter()
            .map(|kind| {
                let art = ThemeArt {
                    points: vec![ardia_theme::ThemeStop {
                        x: 0.5,
                        y: 0.5,
                        color: ThemeColor::from_rgba(ardia_theme::RgbaColor::hex(ground)),
                    }],
                    hardness: 0.0,
                    transparency: 0.0,
                    photo: None,
                    pattern: Some(ThemePattern {
                        kind,
                        opacity: 85.0,
                        scale: 200.0,
                        ink,
                    }),
                    effects: ThemeEffects::default(),
                };
                let big = crate::theme_mesh::raster(&art, [400.0, 250.0]);
                let width = ((TILE_W * 2.0) as usize).min(big.width);
                let height = ((TILE_H * 2.0) as usize).min(big.height);
                let rgba = (0..height)
                    .flat_map(|row| {
                        let start = row * big.width * 4;
                        big.rgba[start..start + width * 4].iter().copied()
                    })
                    .collect();
                crate::theme_mesh::image(Arc::new(gpui::BackdropRaster {
                    width,
                    height,
                    rgba,
                }))
            })
            .collect();
        self.pattern_tiles = Some((ink, images.clone()));
        images
    }

    fn choice_row(
        &self,
        id: &'static str,
        label: Option<&'static str>,
        options: &[&'static str],
        selected: usize,
        pick: fn(&mut Self, usize),
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let entity = cx.entity().downgrade();
        let control = options.iter().fold(
            Segmented::new(id, selected, &self.p).fill(true),
            |control, option| control.option(*option, None),
        );
        div()
            .debug_selector(move || format!("{id}-row"))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .when_some(label, |this, label| {
                this.child(div().text_color(self.p.text).child(crate::i18n::t(label)))
            })
            .child(control.on_select(move |index, window, cx| {
                let _ = entity.update(cx, |this, cx| {
                    pick(this, index);
                    this.apply(window, cx);
                });
            }))
            .into_any_element()
    }

    fn filter_mode(&self, mode: usize, cx: &Context<Self>) -> gpui::AnyElement {
        let entity = cx.entity().downgrade();
        let host = Arc::clone(&self.host);
        div()
            .debug_selector(|| "styler-photo-mode-row".into())
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(24.0))
            .child(
                div()
                    .w(px(84.0))
                    .flex_none()
                    .text_color(self.p.text)
                    .child(crate::i18n::t("Mode")),
            )
            .child(named(
                "styler-photo-mode",
                PopUp::new("styler-photo-mode", FILTERS[mode], &self.p)
                    .label(crate::i18n::t("Filter mode"))
                    .widest_of(
                        FILTERS
                            .iter()
                            .map(|name| crate::i18n::shared((*name).into()))
                            .collect(),
                    )
                    .on_click(move |_, window, cx| {
                        let choices: Vec<_> = FILTERS
                            .iter()
                            .enumerate()
                            .map(|(i, name)| {
                                crate::primitives::pop_up_menu::PopUpChoice::new(
                                    *name,
                                    i == mode,
                                    Vec::new(),
                                )
                            })
                            .collect();
                        let pick = entity.clone();
                        let set = move |index: usize, window: &mut Window, cx: &mut App| {
                            let _ = pick.update(cx, |this, cx| {
                                if let Some(photo) = &mut this.art.photo {
                                    photo.filter_mode = PhotoFilter::ALL[index];
                                }
                                this.apply(window, cx);
                            });
                        };
                        if !crate::primitives::pop_up_menu::show_native(
                            &host,
                            &choices,
                            window,
                            cx,
                            set.clone(),
                        ) {
                            set((mode + 1) % FILTERS.len(), window, cx);
                        }
                    }),
            ))
            .into_any_element()
    }

    fn photo_pane(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.p;
        let pane = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.group_label("Photo", None));
        let Some(photo) = self.art.photo.clone() else {
            return pane
                .child(
                    div()
                        .h(px(116.0))
                        .rounded(px(crate::primitives::tokens::radius::tile()))
                        .border(px(1.0))
                        .border_color(p.hairline)
                        .bg(p.control)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(10.0))
                        .px(px(16.0))
                        .child(named(
                            "styler-photo-choose",
                            PushButton::new("styler-photo-choose", "Choose Photo…", &p).on_click(
                                cx.listener(|this, _, window, cx| this.choose_photo(window, cx)),
                            ),
                        ))
                        .child(
                            div()
                                .text_color(p.text_tertiary)
                                .text_size(px(crate::primitives::tokens::type_size::caption()))
                                .text_center()
                                .child(crate::i18n::t(
                                    "JPEG or PNG up to 30 MB. It stays on this Mac.",
                                )),
                        ),
                )
                .into_any_element();
        };
        let mode = PhotoFilter::ALL
            .iter()
            .position(|mode| *mode == photo.filter_mode)
            .unwrap_or(0);
        pane.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(named(
                    "styler-photo-replace",
                    PushButton::new("styler-photo-replace", "Replace…", &p)
                        .on_click(cx.listener(|this, _, window, cx| this.choose_photo(window, cx))),
                ))
                .child(
                    TextButton::new("styler-photo-remove", "Remove", &p)
                        .look(TextLook::Panel)
                        .pad(6.0)
                        .on_click(cx.listener(|this, _, window, cx| this.clear_photo(window, cx))),
                ),
        )
        .child(self.slider(
            "Opacity",
            photo.opacity,
            100.0,
            "%",
            |this, v| {
                if let Some(photo) = &mut this.art.photo {
                    photo.opacity = v;
                }
            },
            cx,
        ))
        .child(self.slider(
            "Filter",
            photo.filter,
            100.0,
            "%",
            |this, v| {
                if let Some(photo) = &mut this.art.photo {
                    photo.filter = v;
                }
            },
            cx,
        ))
        .child(self.filter_mode(mode, cx))
        .into_any_element()
    }

    fn pattern_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.p;
        let current = self.art.pattern;
        let ink = current.map_or(PatternInk::Light, |pattern| pattern.ink);
        let tiles = self.pattern_tiles(ink);
        let names = [
            "Dots",
            "Grid",
            "Lines",
            "Diagonal",
            "Crosshatch",
            "Checks",
            "Waves",
            "Triangles",
            "Hexagons",
            "Plus",
        ];
        let tile = |index: usize,
                    label: &'static str,
                    image: Option<Arc<gpui::Image>>,
                    selected: bool,
                    window: &mut Window,
                    cx: &mut Context<Self>| {
            let focus = crate::primitives::controls::keyboard_focus(
                &format!("styler-pattern-{index}").into(),
                true,
                window,
                cx,
            );
            let ring = focus.is_focused(window);
            let pick = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.edit_art(
                    |art| {
                        art.pattern = (index > 0).then(|| ThemePattern {
                            kind: PatternKind::ALL[index - 1],
                            ..art.pattern.unwrap_or(ThemePattern {
                                opacity: 30.0,
                                ..ThemePattern::default()
                            })
                        });
                    },
                    window,
                    cx,
                );
            };
            div()
                .id(SharedString::from(format!("styler-pattern-{index}")))
                .debug_selector(move || format!("styler-pattern-{index}"))
                .a11y(Role::Button, crate::i18n::t(label))
                .track_focus(&focus)
                .relative()
                .w(px(TILE_W))
                .h(px(TILE_H))
                .rounded(px(crate::primitives::tokens::radius::control()))
                .overflow_hidden()
                .cursor_pointer()
                .bg(p.control)
                .flex()
                .items_center()
                .justify_center()
                .map(|this| match image {
                    Some(image) => {
                        this.child(img(image).size_full().object_fit(gpui::ObjectFit::Cover))
                    }
                    None => this.child(
                        div()
                            .text_color(p.text_tertiary)
                            .text_size(px(crate::primitives::tokens::type_size::caption()))
                            .child(crate::i18n::t(label)),
                    ),
                })
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(crate::primitives::tokens::radius::control()))
                        .border(px(if selected || ring { 2.0 } else { 1.0 }))
                        .border_color(if ring {
                            p.form_accent
                        } else if selected {
                            p.text
                        } else {
                            p.hairline
                        }),
                )
                .on_key_down(
                    cx.listener(move |this, e: &gpui::KeyDownEvent, window, cx| {
                        if crate::primitives::controls::presses_focused_button(&e.keystroke) {
                            pick(this, window, cx);
                            cx.stop_propagation();
                        }
                    }),
                )
                .on_click(cx.listener(move |this, _, window, cx| pick(this, window, cx)))
        };
        let mut grid = div().flex().flex_wrap().gap(px(TILE_GAP)).child(tile(
            0,
            "None",
            None,
            current.is_none(),
            window,
            cx,
        ));
        for (i, image) in tiles.into_iter().enumerate() {
            let selected = current.is_some_and(|pattern| pattern.kind == PatternKind::ALL[i]);
            grid = grid.child(tile(i + 1, names[i], Some(image), selected, window, cx));
        }
        let mut pane = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.group_label("Pattern", None))
            .child(grid);
        if let Some(pattern) = current {
            pane = pane
                .child(self.slider(
                    "Opacity",
                    pattern.opacity,
                    100.0,
                    "%",
                    |this, v| {
                        if let Some(pattern) = &mut this.art.pattern {
                            pattern.opacity = v;
                        }
                    },
                    cx,
                ))
                .child(self.ranged(
                    "Scale",
                    pattern.scale,
                    50.0,
                    200.0,
                    "%",
                    |this, v| {
                        if let Some(pattern) = &mut this.art.pattern {
                            pattern.scale = v;
                        }
                    },
                    cx,
                ))
                .child(self.choice_row(
                    "styler-pattern-ink",
                    Some("Ink"),
                    &["Light", "Dark"],
                    usize::from(pattern.ink == PatternInk::Dark),
                    |this, index| {
                        if let Some(pattern) = &mut this.art.pattern {
                            pattern.ink = if index == 0 {
                                PatternInk::Light
                            } else {
                                PatternInk::Dark
                            };
                        }
                    },
                    cx,
                ));
        }
        pane.into_any_element()
    }

    fn effects_pane(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let texture = ThemeTexture::ALL
            .iter()
            .position(|texture| *texture == self.theme.look.texture)
            .unwrap_or(0);
        let effects = self.art.effects;
        let background = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.group_label("Whole background", None))
            .child(self.slider(
                "Blur",
                effects.blur,
                40.0,
                " px",
                |this, v| this.art.effects.blur = v,
                cx,
            ))
            .child(self.slider(
                "Transparency",
                self.art.transparency,
                100.0,
                "%",
                |this, v| this.art.transparency = v,
                cx,
            ))
            .child(self.ranged(
                "Brightness",
                effects.brightness,
                -50.0,
                50.0,
                "%",
                |this, v| this.art.effects.brightness = v,
                cx,
            ))
            .child(self.slider(
                "Saturation",
                effects.saturation,
                200.0,
                "%",
                |this, v| this.art.effects.saturation = v,
                cx,
            ));
        let grain = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.group_label("Texture", None))
            .child(self.choice_row(
                "styler-texture",
                None,
                &["Grain", "Sand", "Denim", "Tweed"],
                texture,
                |this, index| {
                    this.theme.look.texture = ThemeTexture::ALL[index];
                    if this.theme.look.grain == 0.0 {
                        this.theme.look.grain = 0.4;
                    }
                },
                cx,
            ))
            .child(self.slider(
                "Amount",
                self.theme.look.grain * 100.0,
                100.0,
                "%",
                |this, v| this.theme.look.grain = v / 100.0,
                cx,
            ));
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(background)
            .child(grain)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn page_slider(
        &self,
        label: &'static str,
        value: f64,
        minimum: f64,
        maximum: f64,
        unit: &'static str,
        set: fn(&mut PageColors, f64),
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let entity = cx.entity().downgrade();
        let span = maximum - minimum;
        let shown = format!("{}{unit}", value.round() as i32);
        div()
            .debug_selector(move || format!("styler-page-{label}-row"))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(24.0))
            .child(
                div()
                    .w(px(84.0))
                    .flex_none()
                    .text_color(self.p.text)
                    .child(crate::i18n::t(label)),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Slider::new(
                        format!("styler-page-{label}"),
                        ((value - minimum) / span) as f32,
                        &self.p,
                    )
                    .steps(span as u32)
                    .keyboard(crate::i18n::t(label), shown.clone())
                    .on_change(move |v, window, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.tune(|tuning| set(tuning, minimum + f64::from(v) * span));
                            this.apply_page_colors(window, cx);
                        });
                    }),
                ),
            )
            .child(
                div()
                    .w(px(48.0))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .text_color(self.p.text_tertiary)
                    .child(shown),
            )
            .into_any_element()
    }

    fn page_pane(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = self.p;
        let on = self.page_colors.is_some();
        let tuning = self.page_colors.unwrap_or_default();
        let entity = cx.entity().downgrade();
        let switch = div()
            .debug_selector(|| "styler-page-colors-row".into())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_color(p.text)
                    .child(crate::i18n::t("Colours of the open page")),
            )
            .child(named(
                "styler-page-colors",
                Toggle::new("styler-page-colors", on, &p)
                    .label(crate::i18n::t("Colours of the open page"))
                    .on_toggle(move |on, window, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.page_colors = on.then(|| this.page_colors.unwrap_or_default());
                            this.apply_page_colors(window, cx);
                        });
                    }),
            ));
        let caption = |text: &'static str| {
            div()
                .text_size(px(crate::primitives::tokens::type_size::caption()))
                .line_height(px(crate::primitives::tokens::line_height::caption()))
                .text_color(p.text_secondary)
                .child(crate::i18n::t(text))
        };
        let head = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.group_label("Page", None))
            .child(switch)
            .child(caption(if on {
                "This space takes its colours from the page you’re on. Private windows keep the space’s own."
            } else {
                "Turn on to let this space take its colours from the page you’re on."
            }));
        if !on {
            return head.into_any_element();
        }
        let colors_entity = cx.entity().downgrade();
        let colours = div()
            .debug_selector(|| "styler-page-count-row".into())
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .w(px(84.0))
                    .flex_none()
                    .text_color(p.text)
                    .child(crate::i18n::t("Colours")),
            )
            .child(
                div().flex_1().min_w_0().child(
                    (1..=MOST_COLORS)
                        .fold(
                            Segmented::new(
                                "styler-page-count",
                                tuning.colors.clamp(1, MOST_COLORS) - 1,
                                &p,
                            )
                            .fill(true),
                            |control, count| control.option(count.to_string(), None),
                        )
                        .on_select(move |index, window, cx| {
                            let _ = colors_entity.update(cx, |this, cx| {
                                this.tune(|tuning| tuning.colors = index + 1);
                                this.apply_page_colors(window, cx);
                            });
                        }),
                ),
            );
        let focus_entity = cx.entity().downgrade();
        let focus = Focus::ALL
            .iter()
            .fold(
                Segmented::new(
                    "styler-page-focus",
                    Focus::ALL
                        .iter()
                        .position(|focus| *focus == tuning.focus)
                        .unwrap_or(0),
                    &p,
                )
                .fill(true),
                |control, focus| control.option(crate::i18n::t(focus_title(*focus)), None),
            )
            .on_select(move |index, window, cx| {
                let _ = focus_entity.update(cx, |this, cx| {
                    this.tune(|tuning| tuning.focus = Focus::ALL[index.min(Focus::ALL.len() - 1)]);
                    this.apply_page_colors(window, cx);
                });
            });
        let look = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.group_label("Follow", None))
            .child(named("styler-page-focus", focus))
            .child(caption(focus_caption(tuning.focus)))
            .child(div().pt(px(4.0)).child(colours));
        let reset_entity = cx.entity().downgrade();
        let reading = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.group_label("Reading the page", None))
            .child(self.page_slider(
                "Sensitivity",
                tuning.sensitivity,
                0.0,
                100.0,
                "%",
                |tuning, v| tuning.sensitivity = v,
                cx,
            ))
            .child(caption(
                "Higher picks up colour from pages with only a little of it. Pages with less give the space a quiet grey.",
            ))
            .child(self.page_slider(
                "Fade",
                tuning.fade_ms,
                0.0,
                PageColors::MOST_FADE_MS,
                " ms",
                |tuning, v| tuning.fade_ms = v,
                cx,
            ))
            .child(
                div().ml(px(-6.0)).child(named(
                    "styler-page-defaults",
                    TextButton::new("styler-page-defaults", "Default Tuning", &p)
                        .look(TextLook::Panel)
                        .pad(6.0)
                        .on_click(move |_, window, cx| {
                            let _ = reset_entity.update(cx, |this, cx| {
                                this.page_colors = Some(PageColors::default());
                                this.apply_page_colors(window, cx);
                            });
                        }),
                )),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(head)
            .child(look)
            .child(reading)
            .into_any_element()
    }

    fn preset_images(&mut self) -> Vec<Arc<gpui::Image>> {
        if let Some((aspect, images)) = &self.presets
            && (aspect - self.aspect).abs() < 1e-3
        {
            return images.clone();
        }
        let images: Vec<_> = (0..PRESETS)
            .map(|i| {
                crate::theme_mesh::image(crate::theme_mesh::raster(
                    &preset(i),
                    [self.aspect as f32 * 240.0, 240.0],
                ))
            })
            .collect();
        self.presets = Some((self.aspect, images.clone()));
        images
    }

    fn shuffled(&mut self) {
        let mut random = || {
            self.shuffle ^= self.shuffle << 13;
            self.shuffle ^= self.shuffle >> 7;
            self.shuffle ^= self.shuffle << 17;
            (self.shuffle >> 11) as f64 / (1u64 << 53) as f64
        };
        let hue = random();
        let offset = [25.0, 40.0, 150.0, 180.0][(random() * 4.0) as usize] / 360.0;
        let dark = random() < 0.5;
        let count = 4 + (random() * 5.0) as usize;
        let points = (0..count)
            .map(|i| {
                let (r, g, b) = ardia_theme::color::hsl_to_rgb(
                    (hue + if i % 2 == 1 { offset } else { 0.0 } + random() / 15.0) % 1.0,
                    0.25 + random() * 0.4,
                    if dark { 0.16 } else { 0.5 } + random() * 0.32,
                );
                ardia_theme::ThemeStop {
                    x: 0.06 + random() * 0.88,
                    y: 0.06 + random() * 0.88,
                    color: ThemeColor::new(r, g, b, 1.0),
                }
            })
            .collect();
        let hardness = random() * 45.0;
        self.art.points = points;
        self.art.hardness = hardness;
        self.selected = 0;
    }

    fn hsl(&self) -> (f64, f64, f64) {
        let c = self.art.points[self.selected].color;
        ardia_theme::color::rgb_to_hsl(c.r, c.g, c.b)
    }

    fn pick_wheel(&mut self, x: f64, y: f64, window: &mut Window, cx: &mut Context<Self>) {
        let (_, _, l) = self.hsl();
        self.art.points[self.selected].color = ardia_theme::profile_theme::pad_color(x, y, l);
        self.apply(window, cx);
    }

    fn nudge_wheel(
        &mut self,
        hue: f64,
        saturation: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (h, s, l) = self.hsl();
        self.set_hsl(
            (h + hue).rem_euclid(1.0),
            (s + saturation).clamp(0.0, 1.0),
            l,
        );
        self.apply(window, cx);
    }

    fn wheel(
        &self,
        bounds: Rc<Cell<Bounds<Pixels>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = self.p;
        let recorded = Rc::clone(&bounds);
        let focus =
            crate::primitives::controls::keyboard_focus(&"styler-wheel".into(), true, window, cx);
        let ring = focus.is_focused(window);
        let (h, s, _) = self.hsl();
        let spot = |color: ThemeColor, side: f32| {
            let (x, y) = ardia_theme::profile_theme::pad_position(color);
            div()
                .absolute()
                .left(px(x as f32 * WHEEL - side / 2.0))
                .top(px(y as f32 * WHEEL - side / 2.0))
                .size(px(side))
                .rounded_full()
                .bg(hsla(color.to_rgba()))
                .border_color(gpui::white())
        };
        let lift = vec![
            crate::primitives::controls::shadow(gpui::black().opacity(0.32), 1.0, 3.0),
            crate::primitives::controls::shadow(gpui::black().opacity(0.16), 0.0, 1.0),
        ];
        div()
            .id("styler-wheel")
            .debug_selector(|| "styler-wheel".into())
            .a11y(Role::Slider, crate::i18n::t("Colour wheel"))
            .aria_value(format!(
                "{}° {}%",
                (h * 360.0).round() as i32,
                (s * 100.0).round() as i32
            ))
            .track_focus(&focus)
            .relative()
            .flex_none()
            .size(px(WHEEL))
            .rounded_full()
            .cursor_crosshair()
            .child(img(crate::theme_editor::pad_image()).absolute().size_full())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .border(px(if ring { 2.0 } else { 1.0 }))
                    .border_color(if ring { p.form_accent } else { p.hairline }),
            )
            .child(
                canvas(move |b, _, _| recorded.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(
                self.art
                    .points
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != self.selected)
                    .map(|(i, point)| {
                        spot(point.color, WHEEL_DOT)
                            .id(SharedString::from(format!("styler-wheel-point-{i}")))
                            .debug_selector(move || format!("styler-wheel-point-{i}"))
                            .border(px(1.5))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.selected = i;
                                    window.focus(&this.focus, cx);
                                    cx.notify();
                                }),
                            )
                    }),
            )
            .child(
                spot(self.art.points[self.selected].color, WHEEL_KNOB)
                    .debug_selector(|| "styler-wheel-knob".into())
                    .border(px(2.0))
                    .shadow(lift),
            )
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, window, cx| {
                let step = if e.keystroke.modifiers.shift {
                    10.0
                } else {
                    1.0
                };
                match e.keystroke.key.as_str() {
                    "left" => this.nudge_wheel(-step / 360.0, 0.0, window, cx),
                    "right" => this.nudge_wheel(step / 360.0, 0.0, window, cx),
                    "up" => this.nudge_wheel(0.0, step / 100.0, window, cx),
                    "down" => this.nudge_wheel(0.0, -step / 100.0, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let b = bounds.get();
                    let x = f64::from(f32::from(e.position.x - b.left()) / f32::from(b.size.width));
                    let y = f64::from(f32::from(e.position.y - b.top()) / f32::from(b.size.height));
                    this.wheel_drag = true;
                    this.pick_wheel(x, y, window, cx);
                }),
            )
            .into_any_element()
    }

    fn set_hsl(&mut self, h: f64, s: f64, l: f64) {
        let (r, g, b) = ardia_theme::color::hsl_to_rgb(h, s, l);
        self.art.points[self.selected].color = ThemeColor::new(r, g, b, 1.0);
    }

    fn preview(&mut self, size: [f32; 2], window: &mut Window) -> Option<Arc<gpui::RenderImage>> {
        let scale = window.scale_factor();
        let path = self
            .art
            .photo
            .as_ref()
            .and_then(|photo| self.host.theme_photo_path(&photo.file));
        let raster = crate::theme_mesh::layers(&self.art, size.map(|v| v * scale), path.as_deref());
        if let Some((key, image)) = &self.image
            && Arc::ptr_eq(key, &raster)
        {
            return Some(Arc::clone(image));
        }
        let Some(image) = crate::theme_mesh::render_image(&raster) else {
            return self.image.as_ref().map(|(_, image)| Arc::clone(image));
        };
        if let Some((_, stale)) = self.image.replace((raster, Arc::clone(&image))) {
            window.on_next_frame(move |window, _| {
                if let Err(error) = window.drop_image(stale) {
                    log::warn!("the old theme preview could not be freed: {error:#}");
                }
            });
        }
        Some(image)
    }
}

impl Render for ThemeStyler {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let size = window.viewport_size();
        let width = crate::scale::points(size.width);
        let tall = crate::scale::points(size.height);
        let height = LEFT / self.aspect as f32;
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let recorded = Rc::clone(&bounds);
        let down_bounds = Rc::clone(&bounds);
        let move_bounds = Rc::clone(&bounds);
        let wheel_bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let wheel_moves = Rc::clone(&wheel_bounds);
        let count = self.art.points.len();
        let lift = vec![
            crate::primitives::controls::shadow(gpui::black().opacity(0.32), 1.0, 4.0),
            crate::primitives::controls::shadow(gpui::black().opacity(0.16), 0.0, 1.0),
        ];
        let canvas = div()
            .id("styler-canvas")
            .debug_selector(|| "styler-canvas".into())
            .relative()
            .w(px(LEFT))
            .h(px(height))
            .rounded(px(crate::primitives::tokens::radius::tile()))
            .overflow_hidden()
            .bg(p.control)
            .cursor_crosshair()
            .children(
                self.preview([f32::from(size.width), f32::from(size.height)], window)
                    .map(|preview| {
                        img(preview)
                            .absolute()
                            .size_full()
                            .object_fit(gpui::ObjectFit::Fill)
                    }),
            )
            .child(
                canvas(move |b, _, _| recorded.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(self.page.x / width))
                    .right(relative((width - self.page.right()) / width))
                    .top(relative(self.page.y / tall))
                    .bottom(relative((tall - self.page.bottom()) / tall))
                    .rounded(px(3.0))
                    .bg(gpui::rgba(0xffffff1f))
                    .border(px(1.0))
                    .border_color(gpui::rgba(0xffffffa6)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(crate::primitives::tokens::radius::tile()))
                    .border(px(1.0))
                    .border_color(p.hairline),
            )
            .children(self.art.points.iter().enumerate().map(|(i, point)| {
                let selected = i == self.selected;
                let side = if selected { 22.0 } else { 16.0 };
                let focus = crate::primitives::controls::keyboard_focus(
                    &format!("styler-point-{i}").into(),
                    true,
                    window,
                    cx,
                );
                let ring = focus.is_focused(window);
                div()
                    .id(SharedString::from(format!("styler-point-{i}")))
                    .debug_selector(move || format!("styler-point-{i}"))
                    .a11y(
                        Role::Button,
                        format!("{} {}", crate::i18n::t("Point"), i + 1),
                    )
                    .track_focus(&focus)
                    .absolute()
                    .left(relative(point.x as f32))
                    .top(relative(point.y as f32))
                    .ml(px(-side / 2.0))
                    .mt(px(-side / 2.0))
                    .size(px(side))
                    .rounded_full()
                    .bg(hsla(point.color.to_rgba()))
                    .border(px(if selected || ring { 3.0 } else { 2.0 }))
                    .border_color(gpui::white())
                    .shadow(lift.clone())
                    .cursor_grab()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.selected = i;
                            window.focus(&this.focus, cx);
                            if e.click_count == 2 {
                                this.remove(window, cx);
                            } else {
                                this.dragging = true;
                                cx.notify();
                            }
                        }),
                    )
                    .on_key_down(cx.listener(move |this, _, _, _| {
                        this.selected = i;
                    }))
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let b = down_bounds.get();
                    let x = f64::from(f32::from(e.position.x - b.left()) / f32::from(b.size.width));
                    let y = f64::from(f32::from(e.position.y - b.top()) / f32::from(b.size.height));
                    this.add(x.clamp(0.0, 1.0), y.clamp(0.0, 1.0), window, cx);
                    this.dragging = true;
                    window.focus(&this.focus, cx);
                }),
            );
        let chips = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .children((0..MAX_POINTS).map(|i| {
                let point = self.art.points.get(i);
                let selected = i == self.selected;
                let focus = crate::primitives::controls::keyboard_focus(
                    &format!("styler-chip-{i}").into(),
                    point.is_some(),
                    window,
                    cx,
                );
                let ring = focus.is_focused(window);
                div()
                    .id(SharedString::from(format!("styler-chip-{i}")))
                    .a11y(
                        Role::Button,
                        format!("{} {}", crate::i18n::t("Point"), i + 1),
                    )
                    .aria_disabled(point.is_none())
                    .track_focus(&focus)
                    .on_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, _, cx| {
                        if crate::primitives::controls::presses_focused_button(&e.keystroke)
                            && i < this.art.points.len()
                        {
                            this.selected = i;
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    .size(px(18.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border(px(if (selected && point.is_some()) || ring {
                        2.0
                    } else {
                        0.0
                    }))
                    .border_color(if ring { p.form_accent } else { p.text })
                    .child(
                        div()
                            .size(px(if point.is_some() { 12.0 } else { 5.0 }))
                            .rounded_full()
                            .map(|dot| match point {
                                Some(point) => dot
                                    .bg(hsla(point.color.to_rgba()))
                                    .border(px(1.0))
                                    .border_color(p.hairline),
                                None => dot.bg(p.control_border),
                            }),
                    )
                    .when(point.is_some(), |chip| chip.cursor_pointer())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if i < this.art.points.len() {
                            this.selected = i;
                            cx.notify();
                        }
                    }))
            }));
        let presets = self.preset_images();
        let preset_width = (LEFT - 6.0 * (PRESETS as f32 - 1.0)) / PRESETS as f32;
        let left = div()
            .w(px(LEFT))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(canvas)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(chips)
                    .child(
                        div()
                            .flex()
                            .gap(px(4.0))
                            .child(
                                StepperButton::new(
                                    "styler-remove",
                                    Icon::Minus,
                                    "Remove point",
                                    &p,
                                )
                                .size(24.0, 22.0)
                                .disabled(count == 1)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.remove(window, cx)),
                                ),
                            )
                            .child(
                                StepperButton::new("styler-add", Icon::Plus, "Add point", &p)
                                    .size(24.0, 22.0)
                                    .disabled(count == MAX_POINTS)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let (x, y) = this.emptiest();
                                        this.add(x, y, window, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .pt(px(4.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(self.group_label("Presets", None))
                    .child(div().flex().gap(px(6.0)).children(
                        presets.into_iter().enumerate().map(|(i, image)| {
                            let focus = crate::primitives::controls::keyboard_focus(
                                &format!("styler-preset-{i}").into(),
                                true,
                                window,
                                cx,
                            );
                            let ring = focus.is_focused(window);
                            div()
                                .id(SharedString::from(format!("styler-preset-{i}")))
                                .debug_selector(move || format!("styler-preset-{i}"))
                                .track_focus(&focus)
                                .on_key_down(cx.listener(
                                    move |this, e: &gpui::KeyDownEvent, window, cx| {
                                        if crate::primitives::controls::presses_focused_button(
                                            &e.keystroke,
                                        ) {
                                            this.art.points = preset(i).points;
                                            this.selected = 0;
                                            this.apply(window, cx);
                                            cx.stop_propagation();
                                        }
                                    },
                                ))
                                .a11y(
                                    Role::Button,
                                    format!("{} {}", crate::i18n::t("Preset"), i + 1),
                                )
                                .relative()
                                .w(px(preset_width))
                                .h(px(22.0))
                                .rounded(px(crate::primitives::tokens::radius::control()))
                                .overflow_hidden()
                                .cursor_pointer()
                                .child(img(image).size_full().object_fit(gpui::ObjectFit::Cover))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded(px(crate::primitives::tokens::radius::control()))
                                        .border(px(if ring { 2.0 } else { 1.0 }))
                                        .border_color(if ring {
                                            p.form_accent
                                        } else {
                                            p.hairline
                                        }),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.art.points = preset(i).points;
                                    this.selected = 0;
                                    this.apply(window, cx);
                                }))
                        }),
                    )),
            );
        let (_, _, l) = self.hsl();
        let entity = cx.entity().downgrade();
        let hex = crate::theme_editor::hex::HexEntry {
            id: "styler-hex".into(),
            target: format!("{}:{}", self.target.profile.as_str(), self.selected).into(),
            color: self.art.points[self.selected].color.to_rgba(),
            apply: Rc::new(move |color, _, window, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.art.points[this.selected].color = ThemeColor::from_rgba(color);
                    this.apply(window, cx);
                });
            }),
            p,
            width: RIGHT - WHEEL - 12.0,
        };
        let colour = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.group_label(
                "Colour",
                Some(format!("{} {}", crate::i18n::t("Point"), self.selected + 1)),
            ))
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(self.wheel(Rc::clone(&wheel_bounds), window, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .rounded(px(crate::primitives::tokens::radius::tile()))
                                    .bg(hsla(self.art.points[self.selected].color.to_rgba()))
                                    .border(px(1.0))
                                    .border_color(p.hairline),
                            )
                            .child(hex),
                    ),
            )
            .child(self.slider(
                "Lightness",
                l * 100.0,
                100.0,
                "%",
                |this, v| {
                    let (h, s, _) = this.hsl();
                    this.set_hsl(h, s, v / 100.0);
                },
                cx,
            ));
        let blend = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.group_label("Blend", None))
            .child(self.slider(
                "Hardness",
                self.art.hardness,
                100.0,
                "%",
                |this, v| this.art.hardness = v,
                cx,
            ));
        let right = div()
            .w(px(RIGHT))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(20.0));
        let right = match self.tab {
            Tab::Colour => right.child(colour).child(blend),
            Tab::Photo => right.child(self.photo_pane(cx)),
            Tab::Pattern => right.child(self.pattern_pane(window, cx)),
            Tab::Effects => right.child(self.effects_pane(cx)),
            Tab::Page => right.child(self.page_pane(cx)),
        };
        let tabs = {
            let entity = cx.entity().downgrade();
            let selected = Tab::ALL
                .iter()
                .position(|tab| *tab == self.tab)
                .unwrap_or(0);
            div()
                .debug_selector(|| "styler-tabs".into())
                .w(px(RIGHT))
                .flex_none()
                .child(
                    Segmented::new("styler-tabs", selected, &p)
                        .fill(true)
                        .option("Colour", None)
                        .option("Photo", None)
                        .option("Pattern", None)
                        .option("Effects", None)
                        .option("Page", None)
                        .on_select(move |index, _, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.tab = Tab::ALL[index];
                                cx.notify();
                            });
                        }),
                )
        };
        let title = div()
            .w(px(LEFT))
            .flex_none()
            .flex()
            .items_baseline()
            .gap(px(8.0))
            .min_w_0()
            .child(
                div()
                    .flex_none()
                    .text_size(px(crate::primitives::tokens::type_size::body()))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(crate::i18n::t("Theme")),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(p.text_secondary)
                    .child(self.target.name.clone()),
            );
        let header = div()
            .flex()
            .items_center()
            .gap(px(GUTTER))
            .child(title)
            .child(tabs);
        let footer = div()
            .mx(px(-PAD))
            .px(px(PAD))
            .pt(px(12.0))
            .border_t(px(1.0))
            .border_color(p.divider)
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .gap(px(2.0))
                    .ml(px(-6.0))
                    .child(
                        TextButton::new("styler-reset", "Reset", &p)
                            .look(TextLook::Panel)
                            .pad(6.0)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.art = preset(0);
                                this.selected = 0;
                                this.apply(window, cx);
                            })),
                    )
                    .child(
                        TextButton::new("styler-shuffle", "Shuffle", &p)
                            .look(TextLook::Panel)
                            .pad(6.0)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.shuffled();
                                this.apply(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(named(
                        "styler-cancel",
                        PushButton::new("styler-cancel", "Cancel", &p).on_click(
                            cx.listener(|this, _, window, cx| this.close(true, window, cx)),
                        ),
                    ))
                    .child(named(
                        "styler-done",
                        PushButton::new("styler-done", "Done", &p)
                            .kind(ButtonKind::Primary)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.close(false, window, cx)),
                            ),
                    )),
            );
        div()
            .id("theme-styler")
            .occlude()
            .absolute()
            .inset_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, window, cx| {
                let step = if e.keystroke.modifiers.shift {
                    0.05
                } else {
                    0.01
                };
                let p = this.art.points[this.selected];
                match e.keystroke.key.as_str() {
                    "escape" => this.close(true, window, cx),
                    "enter" => this.close(false, window, cx),
                    "delete" | "backspace" => this.remove(window, cx),
                    "left" => this.move_to(p.x - step, p.y, window, cx),
                    "right" => this.move_to(p.x + step, p.y, window, cx),
                    "up" => this.move_to(p.x, p.y - step, window, cx),
                    "down" => this.move_to(p.x, p.y + step, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close(false, window, cx)),
            )
            .on_mouse_move(
                cx.listener(move |this, e: &gpui::MouseMoveEvent, window, cx| {
                    if e.pressed_button != Some(MouseButton::Left) {
                        this.dragging = false;
                        this.wheel_drag = false;
                        return;
                    }
                    if this.wheel_drag {
                        let b = wheel_moves.get();
                        this.pick_wheel(
                            f64::from(f32::from(e.position.x - b.left()) / f32::from(b.size.width)),
                            f64::from(f32::from(e.position.y - b.top()) / f32::from(b.size.height)),
                            window,
                            cx,
                        );
                        return;
                    }
                    if !this.dragging {
                        return;
                    }
                    let b = move_bounds.get();
                    this.move_to(
                        f64::from(f32::from(e.position.x - b.left()) / f32::from(b.size.width)),
                        f64::from(f32::from(e.position.y - b.top()) / f32::from(b.size.height)),
                        window,
                        cx,
                    );
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.dragging = false;
                    this.wheel_drag = false;
                }),
            )
            .pl(px(self.sidebar))
            .pr(px((width - self.page.right()).max(0.0)))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("theme-styler-panel")
                    .debug_selector(|| "theme-styler-panel".into())
                    .a11y(Role::Dialog, crate::i18n::t("Edit Theme…"))
                    .relative()
                    .w(px(PANEL))
                    .p(px(PAD))
                    .rounded(px(crate::primitives::tokens::radius::panel()))
                    .bg(p.panel)
                    .shadow(crate::primitives::controls::panel_shadows(&p))
                    .border(px(1.0))
                    .border_color(p.panel_border)
                    .text_color(p.text)
                    .text_size(px(crate::primitives::tokens::type_size::small()))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(crate::content::web_slot::page_hole(
                        crate::primitives::tokens::radius::panel(),
                    ))
                    .child(header)
                    .child(div().flex().gap(px(GUTTER)).child(left).child(right))
                    .child(footer),
            )
    }
}

pub(crate) fn preset_theme(index: usize, color: ardia_theme::ProfileColor) -> ProfileTheme {
    let mut theme = ProfileTheme::starting(color.spec().swatch);
    let art = preset(index);
    theme.look.stops = art.classic_stops();
    theme.look.art = Some(art);
    theme
}

pub(crate) fn preset(index: usize) -> ThemeArt {
    let colors = [
        [0xe5484d, 0xf2913a, 0x67c95a, 0x3b7cf0, 0xf0c24a],
        [0xf3cfa8, 0xe58f6a, 0x8d3f45, 0x3a2430, 0x8d3f45],
        [0xd7dccb, 0x8fae92, 0x2f5c50, 0x173230, 0x2f5c50],
        [0x1d2b36, 0x2f6272, 0xc98a4b, 0x7b3a2c, 0xc98a4b],
        [0xf6ecd9, 0xe9c8bb, 0xb9cbd2, 0xd8d3b0, 0xb9cbd2],
        [0x2a2a2c, 0x3d3a38, 0x191a1d, 0x59504a, 0x191a1d],
        [0xf1b6c1, 0xc9566f, 0xf0a35e, 0x7c2f4a, 0xf0a35e],
        [0xc9dde6, 0x6b9ab8, 0x26435c, 0x91a35a, 0x26435c],
    ][index];
    let positions = if index == 0 {
        vec![
            (0.12, 0.1),
            (0.88, 0.12),
            (0.5, 0.5),
            (0.12, 0.9),
            (0.9, 0.9),
        ]
    } else {
        vec![(0.1, 0.08), (0.9, 0.1), (0.1, 0.92), (0.9, 0.9)]
    };
    ThemeArt {
        points: positions
            .into_iter()
            .zip(colors)
            .map(|((x, y), color)| ardia_theme::ThemeStop {
                x,
                y,
                color: ThemeColor::from_rgba(ardia_theme::RgbaColor::hex(color)),
            })
            .collect(),
        hardness: 10.0,
        transparency: 0.0,
        photo: None,
        pattern: None,
        effects: ThemeEffects::default(),
    }
}

fn named(id: &'static str, element: impl IntoElement) -> gpui::Div {
    div().debug_selector(move || id.into()).child(element)
}

fn focus_title(focus: Focus) -> &'static str {
    match focus {
        Focus::Main => "Main",
        Focus::Accent => "Accent",
        Focus::Vivid => "Vivid",
        Focus::Mix => "Mix",
    }
}

fn focus_caption(focus: Focus) -> &'static str {
    match focus {
        Focus::Main => "The colour that covers most of the page.",
        Focus::Accent => "A small colour that stands out, like a logo or a button.",
        Focus::Vivid => "The brightest colour on the page, however little of it there is.",
        Focus::Mix => "The main colour together with an accent.",
    }
}
