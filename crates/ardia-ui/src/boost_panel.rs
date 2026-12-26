use std::cell::Cell;
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::sync::Arc;

use ardia_state::TabId;
use ardia_state::boosts::{ADJUST_MAX, ADJUST_MIN, Boost, TextCase, Tint};
use ardia_theme::profile_theme::{PAD_LIGHTNESS, pad_color};
use gpui::{
    AnyElement, App, Bounds, Context, DragMoveEvent, EntityId, FocusHandle, FontWeight, Hsla,
    IntoElement, MouseButton, ParentElement, Pixels, Point, Render, ScrollHandle, SharedString,
    Stateful, Styled, Subscription, Task, Window, canvas, div, img, prelude::*,
};

use crate::host::PickAim;
use crate::look::Palette;
use crate::msg::{Emit, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{
    EmptyDrag, Slider, keyboard_focus, keyboard_only, panel_shadows, shadow, tooltip,
};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::pop_up_menu::PopUpChoice;
use crate::primitives::sheets::sheet_tab_back;
use crate::primitives::theme_bridge::hsla;
use crate::primitives::tokens::{radius, type_size};
use crate::scale::px;
use crate::window::layout::Rect;

mod code;
mod element;
mod look;
mod menu;
mod parts;
mod reset;
mod zap;

use code::CodeSection;
pub use code::SAVE_AFTER;
use element::Layer;
use menu::{MenuPlace, PanelMenu};
use parts::Part;

pub const CLOSE: &str = "boost-panel:close";
pub const EDIT_SITE: &str = "boost-panel:edit";

pub const WIDTH: f32 = 264.0;
pub const INSET: f32 = 12.0;
const PAD: f32 = 12.0;
const INNER: f32 = WIDTH - PAD * 2.0 - 2.0;
const WHEEL: f32 = 212.0;
const KNOB: f32 = 16.0;
const FONT_COLUMNS: usize = 5;
const FONT_CELL: f32 = 34.0;
const FONT_INSET: f32 = 4.0;
const DIMMED: f32 = 0.4;
const ROW: f32 = 40.0;
const CENTER_PULL: f64 = 0.06;
const SYSTEM_FACES: [&str; 2] = [
    "/System/Library/Fonts/NewYork.ttf",
    "/System/Library/Fonts/SFNSMono.ttf",
];

#[cfg(target_os = "windows")]
pub const FONTS: [(&str, &str); 20] = [
    ("system-ui", "Segoe UI"),
    ("Arial", "Arial"),
    ("Verdana", "Verdana"),
    ("Tahoma", "Tahoma"),
    ("Trebuchet MS", "Trebuchet MS"),
    ("Calibri", "Calibri"),
    ("Candara", "Candara"),
    ("Corbel", "Corbel"),
    ("Georgia", "Georgia"),
    ("Cambria", "Cambria"),
    ("Constantia", "Constantia"),
    ("Palatino Linotype", "Palatino Linotype"),
    ("Times New Roman", "Times New Roman"),
    ("Bahnschrift", "Bahnschrift"),
    ("Franklin Gothic Medium", "Franklin Gothic Medium"),
    ("Consolas", "Consolas"),
    ("Courier New", "Courier New"),
    ("Lucida Console", "Lucida Console"),
    ("Comic Sans MS", "Comic Sans MS"),
    ("Impact", "Impact"),
];

#[cfg(not(target_os = "windows"))]
pub const FONTS: [(&str, &str); 20] = [
    ("system-ui", "SF Pro"),
    ("ui-serif", "New York"),
    ("ui-monospace", "SF Mono"),
    ("Helvetica Neue", "Helvetica Neue"),
    ("Avenir Next", "Avenir Next"),
    ("Futura", "Futura"),
    ("Gill Sans", "Gill Sans"),
    ("Optima", "Optima"),
    ("Georgia", "Georgia"),
    ("Baskerville", "Baskerville"),
    ("Palatino", "Palatino"),
    ("Didot", "Didot"),
    ("Hoefler Text", "Hoefler Text"),
    ("Iowan Old Style", "Iowan Old Style"),
    ("Menlo", "Menlo"),
    ("Courier New", "Courier New"),
    ("American Typewriter", "American Typewriter"),
    ("Rockwell", "Rockwell"),
    ("Copperplate", "Copperplate"),
    ("Marker Felt", "Marker Felt"),
];

#[derive(Clone, Copy)]
struct PadDrag(EntityId);

type Press = fn(&mut BoostPanel, &mut Window, &mut Context<BoostPanel>);

#[derive(Clone, Copy)]
struct Surface {
    rest: Hsla,
    hover: Hsla,
    pressed: Hsla,
    border: Hsla,
    corner: f32,
}

pub struct BoostPanel {
    host: Arc<dyn crate::UiHost>,
    site: String,
    emit: Emit,
    p: Palette,
    focus: FocusHandle,
    adjusting: bool,
    part: Part,
    at: Point<f32>,
    room: f32,
    page: Page,
    target: Option<SharedString>,
    layer: Layer,
    zapping: Option<(PickAim, Task<()>)>,
    code: CodeSection,
    menu: PanelMenu,
    scroll: ScrollHandle,
    _saves_code: Subscription,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    tab: TabId,
    url: String,
}

impl Page {
    pub fn of(tab: &ardia_state::tabs::Tab) -> Page {
        let url = tab.url.split('#').next().unwrap_or_default();
        Page {
            tab: tab.id.clone(),
            url: url.to_owned(),
        }
    }
}

struct SampleFonts;

impl gpui::Global for SampleFonts {}

fn load_sample_fonts(cx: &mut App) {
    if !cfg!(target_os = "macos") || cx.has_global::<SampleFonts>() {
        return;
    }
    cx.set_global(SampleFonts);
    let fonts: Vec<std::borrow::Cow<'static, [u8]>> = SYSTEM_FACES
        .iter()
        .filter_map(|path| std::fs::read(path).ok())
        .map(Into::into)
        .collect();
    if !fonts.is_empty() && cx.text_system().add_fonts(fonts).is_err() {
        ardia_telemetry::counts::count("boost_sample_fonts_refused");
    }
}

fn sample_family(font: &str) -> SharedString {
    match font {
        "system-ui" => crate::look::ui_font(),
        "ui-serif" if cfg!(target_os = "macos") => ".New York".into(),
        "ui-serif" => "Georgia".into(),
        "ui-monospace" if cfg!(target_os = "macos") => ".SF NS Mono".into(),
        "ui-monospace" => crate::look::mono_font(),
        name => SharedString::from(name.to_owned()),
    }
}

fn case_label(case: TextCase) -> &'static str {
    match case {
        TextCase::None => "Aa",
        TextCase::Lowercase => "aa",
        TextCase::Uppercase => "AA",
        TextCase::Capitalize => "Title",
    }
}

pub(crate) fn pad_point(tint: Option<Tint>) -> (f64, f64) {
    let Some(tint) = tint else {
        return (0.5, 0.5);
    };
    let angle = tint.hue.to_radians();
    (
        0.5 + 0.5 * tint.strength * angle.cos(),
        0.5 + 0.5 * tint.strength * angle.sin(),
    )
}

pub(crate) fn pad_tint(x: f64, y: f64) -> Option<Tint> {
    let (dx, dy) = (x - 0.5, y - 0.5);
    Tint::new(
        dy.atan2(dx).to_degrees(),
        (dx.hypot(dy) / 0.5).clamp(0.0, 1.0),
    )
}

impl BoostPanel {
    pub fn new(
        host: Arc<dyn crate::UiHost>,
        site: String,
        page: Page,
        emit: Emit,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        ardia_telemetry::counts::count("boost_panel_opens");
        load_sample_fonts(cx);
        Self {
            host,
            site,
            emit,
            p,
            focus: cx.focus_handle(),
            adjusting: false,
            part: Part::default(),
            at: gpui::point(0.0, 0.0),
            room: f32::MAX,
            page,
            target: None,
            layer: Layer::default(),
            zapping: None,
            code: CodeSection::default(),
            menu: PanelMenu::default(),
            scroll: ScrollHandle::new(),
            _saves_code: cx.on_release(|this, cx| this.save_code(cx)),
        }
    }

    pub fn site(&self) -> &str {
        &self.site
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn adjusting(&self) -> bool {
        self.adjusting
    }

    pub fn keeping(mut self, adjusting: bool) -> Self {
        self.adjusting = adjusting;
        self
    }

    pub fn zapping(&self) -> bool {
        self.zapping.is_some()
    }

    pub fn show_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            self.stop_zapping(cx);
        }
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.stop_zapping(cx);
        self.save_code(cx);
    }

    pub(crate) fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_menu(window, cx) {
            return;
        }
        if self.zapping() {
            self.stop_zapping(cx);
        } else if self.target.is_some() {
            self.show_whole_page(cx);
        } else {
            self.close(window, cx);
        }
    }

    pub fn place(
        &mut self,
        page: Rect,
        sidebar_trailing: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) {
        let x = if sidebar_trailing {
            page.x + INSET
        } else {
            (page.right() - INSET - WIDTH).max(page.x)
        };
        self.at = gpui::point(x, page.y + INSET);
        self.room = (page.h - INSET * 2.0).max(120.0);
        self.p = p;
        self.follow_stored_code(cx);
    }

    fn boost(&self) -> Boost {
        self.host
            .boosts()
            .get(&self.site)
            .cloned()
            .unwrap_or_default()
    }

    fn store(&self, boost: Option<Boost>, cx: &mut Context<Self>) {
        crate::boosts::store(self.host.as_ref(), &self.site, boost);
        cx.notify();
    }

    fn edit(&mut self, change: impl FnOnce(&mut Boost), cx: &mut Context<Self>) {
        let mut boost = self.boost();
        if !boost.enabled {
            return;
        }
        change(&mut boost);
        ardia_telemetry::counts::count("boost_panel_edits");
        self.store(Some(boost), cx);
    }

    fn toggle_off(&mut self, cx: &mut Context<Self>) {
        self.leave(cx);
        let mut boost = self.boost();
        boost.enabled = !boost.enabled;
        self.store(Some(boost), cx);
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        ardia_telemetry::counts::count("boost_panel_resets");
        self.stop_zapping(cx);
        self.code.forget_typing();
        self.target = None;
        self.store(None, cx);
    }

    pub(crate) fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        let emit = self.emit.clone();
        window.defer(cx, move |window, cx| {
            emit.send(Msg::Command(CLOSE.into()), window, cx);
        });
    }

    fn pick_pad(&mut self, at: Point<Pixels>, b: Bounds<Pixels>, cx: &mut Context<Self>) {
        let side = f32::from(b.size.width);
        if side <= 0.0 {
            return;
        }
        let x = f64::from(f32::from(at.x - b.left()) / side);
        let y = f64::from(f32::from(at.y - b.top()) / side);
        let tint = pad_tint(x, y).filter(|tint| tint.strength > CENTER_PULL);
        self.color_part(tint, cx);
    }

    fn color_part(&mut self, tint: Option<Tint>, cx: &mut Context<Self>) {
        let part = self.part;
        let layer = self.layer;
        match self.target.clone() {
            Some(target) => self.edit(
                |boost| {
                    boost.style_element(&target, |element| layer.shade_mut(element).tint = tint);
                },
                cx,
            ),
            None => self.edit(|boost| part.set_tint(boost, tint), cx),
        }
    }

    fn tint(&self, boost: &Boost) -> Option<Tint> {
        match &self.target {
            Some(target) => boost
                .element(target)
                .and_then(|element| self.layer.shade(element).tint),
            None => self.part.tint(boost),
        }
    }

    fn nudge_pad(&mut self, dx: f64, dy: f64, cx: &mut Context<Self>) {
        let (x, y) = pad_point(self.tint(&self.boost()));
        self.color_part(pad_tint(x + dx, y + dy), cx);
    }

    fn pick_font(&mut self, font: &str, cx: &mut Context<Self>) {
        self.edit(
            |boost| {
                boost.font = (boost.font.as_deref() != Some(font)).then(|| font.to_owned());
            },
            cx,
        );
    }

    fn fill(&self, active: bool) -> Surface {
        let p = &self.p;
        if active {
            Surface {
                rest: p.accent,
                hover: p.accent,
                pressed: p.accent,
                border: p.accent,
                corner: radius::control(),
            }
        } else {
            Surface {
                rest: p.control,
                hover: p.control_hover,
                pressed: p.control_pressed,
                border: p.control_border,
                corner: radius::control(),
            }
        }
    }

    fn pressable(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        surface: Surface,
        window: &mut Window,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<gpui::Div> {
        let id: SharedString = id.into();
        let focus = keyboard_focus(&id.clone().into(), true, window, cx);
        let ring = focus.is_focused(window);
        let accent = self.p.form_accent;
        let corner = surface.corner;
        let selector = id.clone();
        keyboard_only(
            div()
                .id(id)
                .debug_selector(move || selector.to_string())
                .a11y_button(label),
            &focus,
        )
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(corner))
        .bg(surface.rest)
        .border(px(1.0))
        .border_color(surface.border)
        .hover(move |style| style.bg(surface.hover))
        .active(move |style| style.bg(surface.pressed))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            press(this, window, cx);
        }))
        .when(ring, |this| this.child(self.focus_ring(corner, accent)))
    }

    fn focus_ring(&self, corner: f32, accent: Hsla) -> gpui::Div {
        div()
            .absolute()
            .inset(px(-1.0))
            .rounded(px(corner))
            .border(px(2.0))
            .border_color(accent)
            .child(self.revealer())
    }

    fn revealer(&self) -> impl IntoElement + use<> {
        let scroll = self.scroll.clone();
        canvas(
            move |item, window, _| {
                let view = scroll.bounds();
                if !window.last_input_was_keyboard() || view.size.height <= gpui::px(0.0) {
                    return;
                }
                let mut offset = scroll.offset();
                if item.top() < view.top() {
                    offset.y += view.top() - item.top();
                } else if item.bottom() > view.bottom() {
                    offset.y -= (item.bottom() - view.bottom()).min(item.top() - view.top());
                } else {
                    return;
                }
                offset.y = offset.y.max(-scroll.max_offset().y).min(gpui::px(0.0));
                if offset != scroll.offset() {
                    scroll.set_offset(offset);
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn clear_fill(&self) -> Surface {
        Surface {
            rest: gpui::transparent_black(),
            hover: self.p.control_hover,
            pressed: self.p.control_pressed,
            border: gpui::transparent_black(),
            corner: radius::control(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        id: &'static str,
        glyph: Icon,
        label: SharedString,
        surface: Surface,
        ink: (Hsla, Hsla),
        window: &mut Window,
        cx: &mut Context<Self>,
        press: Press,
    ) -> Stateful<gpui::Div> {
        self.pressable(id, label.clone(), surface, window, cx, press)
            .flex_none()
            .w_full()
            .h(px(ROW))
            .px(px(PAD))
            .gap(px(8.0))
            .justify_between()
            .text_size(px(type_size::body()))
            .child(div().min_w_0().truncate().text_color(ink.0).child(label))
            .child(icon(glyph, 14.0, ink.1))
    }

    #[allow(clippy::too_many_arguments)]
    fn round(
        &self,
        id: &'static str,
        glyph: Icon,
        label: &'static str,
        dim: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        press: Press,
    ) -> AnyElement {
        let surface = Surface {
            corner: 10.0,
            ..self.fill(false)
        };
        let ink = if dim {
            self.p.icon_disabled
        } else {
            self.p.text_secondary
        };
        self.pressable(id, label, surface, window, cx, press)
            .aria_disabled(dim)
            .flex_none()
            .size(px(20.0))
            .tooltip(tooltip(crate::i18n::t(label).into(), &self.p))
            .child(icon(glyph, 10.0, ink))
            .into_any_element()
    }

    fn header(&self, boost: &Boost, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let clear = self.clear_fill();
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(28.0))
            .child(self.round(
                "boost-close",
                Icon::XMark,
                "Close",
                false,
                window,
                cx,
                |this, window, cx| this.close(window, cx),
            ))
            .child(
                div().flex_1().min_w_0().flex().justify_center().child(
                    self.pressable(
                        "boost-site",
                        self.site.clone(),
                        clear,
                        window,
                        cx,
                        |this, window, cx| this.show_menu(window, cx),
                    )
                    .max_w_full()
                    .h(px(24.0))
                    .px(px(6.0))
                    .gap(px(4.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(type_size::body()))
                            .child(self.site.clone()),
                    )
                    .child(icon(Icon::ChevronDown, 9.0, p.text_secondary))
                    .child(self.menu.anchor(MenuPlace::Site)),
                ),
            )
            .child(self.round(
                "boost-reset",
                Icon::Reset,
                "Reset Boost",
                boost.is_plain(),
                window,
                cx,
                |this, _, cx| this.reset(cx),
            ))
            .into_any_element()
    }

    fn show_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let boost = self.boost();
        let choices = vec![
            PopUpChoice::new(
                if boost.enabled {
                    "Turn Off for This Site"
                } else {
                    "Turn On"
                },
                false,
                Vec::new(),
            ),
            PopUpChoice::new("Delete Boost", false, Vec::new())
                .separated(true)
                .enabled(!boost.is_plain()),
        ];
        self.offer(
            MenuPlace::Site,
            choices,
            window,
            cx,
            |this, index, window, cx| match index {
                0 => this.toggle_off(cx),
                _ => {
                    this.reset(cx);
                    this.close(window, cx);
                }
            },
        );
    }

    fn pad(&self, boost: &Boost, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let owner = cx.entity_id();
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let recorded = Rc::clone(&bounds);
        let moved = Rc::clone(&bounds);
        let focus = keyboard_focus(&"boost-pad".into(), true, window, cx);
        let ring = focus.is_focused(window) && window.last_input_was_keyboard();
        let tint = self.tint(boost);
        let (x, y) = pad_point(tint);
        let value = tint.map_or_else(
            || crate::i18n::t("None").to_owned(),
            |tint| {
                format!(
                    "{}° {}%",
                    tint.hue.round() as i32,
                    (tint.strength * 100.0).round() as i32
                )
            },
        );
        let lift = vec![
            shadow(gpui::black().opacity(0.32), 1.0, 3.0),
            shadow(gpui::black().opacity(0.16), 0.0, 1.0),
        ];
        let margin = (INNER - WHEEL) / 2.0;
        div()
            .id("boost-pad")
            .debug_selector(|| "boost-pad".into())
            .a11y(Role::Slider, crate::i18n::t("Color tint"))
            .aria_value(value)
            .track_focus(&focus)
            .relative()
            .flex_none()
            .w_full()
            .h(px(INNER))
            .rounded(px(radius::control()))
            .bg(p.control)
            .cursor_crosshair()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius::control()))
                    .border(px(if ring { 2.0 } else { 1.0 }))
                    .border_color(if ring { p.form_accent } else { p.hairline }),
            )
            .child(
                div()
                    .debug_selector(|| "boost-wheel".into())
                    .absolute()
                    .left(px(margin))
                    .top(px(margin))
                    .size(px(WHEEL))
                    .child(img(crate::color_wheel::image()).absolute().size_full())
                    .child(
                        canvas(move |b, _, _| recorded.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(
                        div()
                            .debug_selector(|| "boost-knob".into())
                            .absolute()
                            .left(px(x as f32 * WHEEL - KNOB / 2.0))
                            .top(px(y as f32 * WHEEL - KNOB / 2.0))
                            .size(px(KNOB))
                            .rounded_full()
                            .bg(hsla(pad_color(x, y, PAD_LIGHTNESS).to_rgba()))
                            .border(px(2.0))
                            .border_color(gpui::white())
                            .shadow(lift),
                    ),
            )
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                let step = if e.keystroke.modifiers.shift {
                    0.05
                } else {
                    0.01
                };
                match e.keystroke.key.as_str() {
                    "left" => this.nudge_pad(-step, 0.0, cx),
                    "right" => this.nudge_pad(step, 0.0, cx),
                    "up" => this.nudge_pad(0.0, -step, cx),
                    "down" => this.nudge_pad(0.0, step, cx),
                    "backspace" | "delete" => this.color_part(None, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.focus(&focus, cx);
                    this.pick_pad(e.position, bounds.get(), cx);
                }),
            )
            .on_drag(PadDrag(owner), |_, _, _, cx| cx.new(|_| EmptyDrag))
            .on_drag_move(cx.listener(move |this, e: &DragMoveEvent<PadDrag>, _, cx| {
                if e.drag(cx).0 == owner {
                    this.pick_pad(e.event.position, moved.get(), cx);
                }
            }))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn tool(
        &self,
        id: &'static str,
        glyph: Icon,
        label: &'static str,
        surface: Surface,
        ink: Hsla,
        window: &mut Window,
        cx: &mut Context<Self>,
        press: Press,
    ) -> Stateful<gpui::Div> {
        self.pressable(id, label, surface, window, cx, press)
            .flex_1()
            .h(px(44.0))
            .tooltip(tooltip(crate::i18n::t(label).into(), &self.p))
            .child(icon(glyph, 18.0, ink))
    }

    fn tools(&self, boost: &Boost, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let adjusted = boost.brightness != 100 || boost.contrast != 100 || boost.saturation != 100;
        let ink = |on: bool| if on { p.on_accent } else { p.icon };
        let adjust_fill = if self.adjusting && !adjusted {
            Surface {
                rest: p.control_pressed,
                hover: p.control_pressed,
                ..self.fill(false)
            }
        } else {
            self.fill(adjusted)
        };
        let dim = if boost.enabled { 1.0 } else { DIMMED };
        let adjust = self
            .tool(
                "boost-adjust",
                Icon::Sliders,
                "Adjust",
                adjust_fill,
                ink(adjusted),
                window,
                cx,
                |this, _, cx| {
                    this.adjusting = !this.adjusting;
                    cx.notify();
                },
            )
            .aria_expanded(self.adjusting);
        let adjust_reset = self.reset_mark(
            (boost.enabled && adjusted).then_some("boost-adjust-reset"),
            "Reset Adjustments",
            reset::ON_CORNER,
            window,
            cx,
            |this, _, cx| {
                this.edit(
                    |boost| {
                        boost.brightness = 100;
                        boost.contrast = 100;
                        boost.saturation = 100;
                    },
                    cx,
                );
            },
        );
        div()
            .flex_none()
            .flex()
            .gap(px(8.0))
            .child(
                self.tool(
                    "boost-dark",
                    if boost.dark {
                        Icon::LightbulbFill
                    } else {
                        Icon::Lightbulb
                    },
                    "Dark",
                    self.fill(boost.dark),
                    ink(boost.dark),
                    window,
                    cx,
                    |this, _, cx| this.edit(|boost| boost.dark = !boost.dark, cx),
                )
                .a11y_toggled(boost.dark)
                .opacity(dim),
            )
            .child(self.resettable(adjust, adjust_reset).flex_1().opacity(dim))
            .child(
                self.tool(
                    "boost-off",
                    Icon::Nosign,
                    if boost.enabled {
                        "Turn Off for This Site"
                    } else {
                        "Turn On"
                    },
                    self.fill(!boost.enabled),
                    ink(!boost.enabled),
                    window,
                    cx,
                    |this, _, cx| this.toggle_off(cx),
                )
                .a11y_toggled(!boost.enabled),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn slider(
        &self,
        id: &'static str,
        label: &'static str,
        value: u16,
        range: RangeInclusive<u16>,
        live: bool,
        set: impl Fn(&mut Boost, u16) + Copy + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let changed = live && value != 100;
        let reset = move |boost: &mut Boost| set(boost, 100);
        self.slider_with(id, label, value, range, changed, set, reset, window, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn slider_with(
        &self,
        id: &'static str,
        label: &'static str,
        value: u16,
        range: RangeInclusive<u16>,
        changed: bool,
        set: impl Fn(&mut Boost, u16) + 'static,
        back: impl Fn(&mut Boost) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reset = changed.then(|| {
            self.reset_button(
                format!("{id}-reset"),
                "Reset",
                window,
                cx,
                move |this, _, cx| {
                    this.edit(|boost| back(boost), cx);
                },
            )
        });
        let panel = cx.entity().downgrade();
        let least = *range.start();
        let span = f32::from(range.end() - least);
        let shown = format!("{value}%");
        div()
            .debug_selector(move || format!("{id}-row"))
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(24.0))
            .child(
                div()
                    .w(px(68.0))
                    .flex_none()
                    .text_color(self.p.text)
                    .child(crate::i18n::t(label)),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Slider::new(id, f32::from(value - least) / span, &self.p)
                        .steps(span as u32)
                        .keyboard(crate::i18n::t(label), shown.clone())
                        .on_change(move |v, _, cx: &mut App| {
                            let _ = panel.update(cx, |this, cx| {
                                let next = least + (v * span).round() as u16;
                                this.edit(|boost| set(boost, next), cx);
                            });
                        }),
                ),
            )
            .child(
                div()
                    .w(px(36.0))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .text_color(self.p.text_tertiary)
                    .child(shown),
            )
            .child(div().flex_none().size(px(reset::SIDE)).children(reset))
            .into_any_element()
    }

    fn adjust(&self, boost: &Boost, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        div()
            .debug_selector(|| "boost-adjust-section".into())
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(self.slider(
                "boost-brightness",
                "Brightness",
                boost.brightness,
                ADJUST_MIN..=ADJUST_MAX,
                boost.enabled,
                |boost, v| boost.brightness = v,
                window,
                cx,
            ))
            .child(self.slider(
                "boost-contrast",
                "Contrast",
                boost.contrast,
                ADJUST_MIN..=ADJUST_MAX,
                boost.enabled,
                |boost, v| boost.contrast = v,
                window,
                cx,
            ))
            .child(self.slider(
                "boost-saturation",
                "Saturation",
                boost.saturation,
                ADJUST_MIN..=ADJUST_MAX,
                boost.enabled,
                |boost, v| boost.saturation = v,
                window,
                cx,
            ))
            .into_any_element()
    }

    fn fonts(&self, boost: &Boost, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let mut rows = Vec::new();
        for (row, fonts) in FONTS.chunks(FONT_COLUMNS).enumerate() {
            let mut cells = Vec::new();
            for (column, (font, name)) in fonts.iter().enumerate() {
                let index = row * FONT_COLUMNS + column;
                let selected = boost.font.as_deref() == Some(*font);
                let surface = self.clear_fill();
                cells.push(
                    self.pressable(
                        format!("boost-font-{index}"),
                        *name,
                        surface,
                        window,
                        cx,
                        move |this, _, cx| this.pick_font(font, cx),
                    )
                    .a11y_toggled(selected)
                    .flex_1()
                    .h(px(FONT_CELL))
                    .tooltip(tooltip((*name).into(), &p))
                    .child(
                        div()
                            .font_family(sample_family(font))
                            .text_size(px(crate::primitives::tokens::type_size::large()))
                            .text_color(p.text)
                            .child("Aa"),
                    )
                    .when(selected, |this| {
                        this.child(
                            div()
                                .absolute()
                                .inset(px(-1.0))
                                .rounded(px(radius::control()))
                                .border(px(2.0))
                                .border_color(p.accent),
                        )
                    }),
                );
            }
            rows.push(div().flex().children(cells));
        }
        div()
            .id("boost-fonts")
            .debug_selector(|| "boost-fonts".into())
            .a11y(Role::Group, crate::i18n::t("Font"))
            .flex_none()
            .w_full()
            .p(px(FONT_INSET))
            .border(px(1.0))
            .border_color(p.control_border)
            .rounded(px(radius::control()))
            .bg(p.control)
            .flex()
            .flex_col()
            .children(rows)
            .into_any_element()
    }

    fn cycle(
        &self,
        id: &'static str,
        label: &'static str,
        value: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
        press: Press,
    ) -> AnyElement {
        let spoken = format!("{} {value}", crate::i18n::t(label));
        self.pressable(id, spoken, self.fill(false), window, cx, press)
            .flex_1()
            .h(px(40.0))
            .gap(px(5.0))
            .text_size(px(type_size::body()))
            .child(div().child(crate::i18n::t(label)))
            .child(div().text_color(self.p.text_secondary).child(value))
            .into_any_element()
    }

    fn text_row(&self, boost: &Boost, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let size = self.cycle(
            "boost-size",
            "Size",
            format!("{}%", boost.size).into(),
            window,
            cx,
            |this, _, cx| this.edit(|boost| boost.size = boost.next_size(), cx),
        );
        let size_reset = self.reset_mark(
            (boost.enabled && boost.size != 100).then_some("boost-size-reset"),
            "Reset Size",
            reset::ON_CORNER,
            window,
            cx,
            |this, _, cx| this.edit(|boost| boost.size = 100, cx),
        );
        let case = self.cycle(
            "boost-case",
            "Case",
            crate::i18n::t(case_label(boost.case)).into(),
            window,
            cx,
            |this, _, cx| this.edit(|boost| boost.case = boost.case.next(), cx),
        );
        let case_reset = self.reset_mark(
            (boost.enabled && boost.case != TextCase::None).then_some("boost-case-reset"),
            "Reset Case",
            reset::ON_CORNER,
            window,
            cx,
            |this, _, cx| this.edit(|boost| boost.case = TextCase::None, cx),
        );
        div()
            .flex_none()
            .flex()
            .gap(px(8.0))
            .child(self.resettable(size, size_reset).flex_1())
            .child(self.resettable(case, case_reset).flex_1())
            .into_any_element()
    }
}

impl Render for BoostPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let boost = self.boost();
        let dim = if boost.enabled { 1.0 } else { DIMMED };
        let whole = self.target.is_none();
        let header = self.header(&boost, window, cx);
        let bar = self.target_bar(&boost, window, cx);
        let parts = match &self.target {
            Some(target) => self.layer_tabs(target, &boost, window, cx),
            None => self.part_tabs(&boost, window, cx),
        };
        let pad = self.pad(&boost, window, cx);
        let shade = match &self.target {
            Some(target) => self.layer_sliders(target, &boost, window, cx),
            None => self.part_sliders(&boost, window, cx),
        };
        let tint_reset = self.reset_mark(
            (boost.enabled && self.tint(&boost).is_some()).then_some("boost-tint-reset"),
            "Reset Color",
            reset::INSIDE,
            window,
            cx,
            |this, _, cx| this.color_part(None, cx),
        );
        let font_reset = self.reset_mark(
            (boost.enabled && boost.font.is_some()).then_some("boost-font-reset"),
            "Reset Font",
            reset::ON_CORNER,
            window,
            cx,
            |this, _, cx| this.edit(|boost| boost.font = None, cx),
        );
        let tools = self.tools(&boost, window, cx);
        let adjust = self.adjusting.then(|| self.adjust(&boost, window, cx));
        let fonts = self.fonts(&boost, window, cx);
        let text = self.text_row(&boost, window, cx);
        let zap = self.zap_section(&boost, window, cx);
        let code = self.code_section(&boost, window, cx);
        let elements = self.element_section(&boost, window, cx);
        let looks = whole.then(|| self.look_section(&boost, window, cx));
        let menu = self.open_menu(window, cx);
        crate::content::web_slot::page_hole_shell(div().id("boost-panel"), radius::panel())
            .debug_selector(|| "boost-panel".into())
            .a11y(Role::Dialog, crate::i18n::t("Boost"))
            .track_focus(&self.focus)
            .occlude()
            .absolute()
            .left(px(self.at.x))
            .top(px(self.at.y))
            .w(px(WIDTH))
            .max_h(px(self.room))
            .pt(px(PAD))
            .rounded(px(radius::panel()))
            .bg(p.panel)
            .shadow(panel_shadows(&p))
            .border(px(1.0))
            .border_color(p.panel_border)
            .text_color(p.text)
            .text_size(px(type_size::small()))
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.escape(window, cx);
                } else if let Some(back) = sheet_tab_back(&e.keystroke) {
                    cx.stop_propagation();
                    if back {
                        window.focus_prev_in(&this.focus, cx);
                    } else {
                        window.focus_next_in(&this.focus, cx);
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus, cx);
                }),
            )
            .child(div().flex_none().px(px(PAD)).child(header))
            .child(
                div()
                    .id("boost-body")
                    .debug_selector(|| "boost-body".into())
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(PAD))
                    .flex()
                    .flex_col()
                    .gap(px(PAD))
                    .children(bar.map(|bar| div().flex_none().opacity(dim).child(bar)))
                    .children(looks.map(|looks| looks.opacity(dim)))
                    .child(div().flex_none().opacity(dim).child(parts))
                    .child(self.resettable(pad, tint_reset).flex_none().opacity(dim))
                    .children(shade.map(|rows| div().flex_none().opacity(dim).child(rows)))
                    .child(elements.opacity(dim))
                    .when(whole, |this| {
                        this.child(tools)
                            .children(adjust.map(|rows| div().flex_none().opacity(dim).child(rows)))
                            .child(self.resettable(fonts, font_reset).flex_none().opacity(dim))
                            .child(div().flex_none().opacity(dim).child(text))
                            .child(zap.opacity(dim))
                            .child(code)
                    }),
            )
            .children(menu)
    }
}
