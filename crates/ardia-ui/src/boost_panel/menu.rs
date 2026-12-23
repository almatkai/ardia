use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, Bounds, Context, FocusHandle, IntoElement, KeyDownEvent, Pixels, SharedString,
    Subscription, Window, anchored, canvas, deferred, div, point, prelude::*,
};

use super::BoostPanel;
use crate::primitives::controls::{MenuRow, popover, separator};
use crate::primitives::pop_up_menu::{PopUpChoice, show_native};
use crate::scale::px;

const WIDTH: f32 = 200.0;
const GAP: f32 = 4.0;
const MARGIN: f32 = 8.0;

type Picked = fn(&mut BoostPanel, usize, &mut Window, &mut Context<BoostPanel>);

#[derive(Clone, Copy)]
pub(super) enum MenuPlace {
    Site,
    Code,
}

#[derive(Default)]
pub(super) struct PanelMenu {
    site: Rc<Cell<Bounds<Pixels>>>,
    code: Rc<Cell<Bounds<Pixels>>>,
    open: Option<OpenMenu>,
}

struct OpenMenu {
    place: MenuPlace,
    choices: Vec<PopUpChoice>,
    active: Option<usize>,
    picked: Picked,
    focus: FocusHandle,
    _closes_unfocused: Subscription,
}

impl PanelMenu {
    fn bounds(&self, place: MenuPlace) -> &Rc<Cell<Bounds<Pixels>>> {
        match place {
            MenuPlace::Site => &self.site,
            MenuPlace::Code => &self.code,
        }
    }

    pub(super) fn anchor(&self, place: MenuPlace) -> impl IntoElement + use<> {
        let bounds = Rc::clone(self.bounds(place));
        canvas(move |at, _, _| bounds.set(at), |_, _, _, _| {})
            .absolute()
            .size_full()
    }
}

fn step(choices: &[PopUpChoice], active: Option<usize>, key: &str) -> Option<usize> {
    let enabled = |index: &usize| choices[*index].enabled;
    let count = choices.len();
    match key {
        "down" => (active.map_or(0, |at| at + 1)..count)
            .find(enabled)
            .or(active),
        "up" => (0..active.unwrap_or(count)).rev().find(enabled).or(active),
        "home" | "pageup" => (0..count).find(enabled),
        _ => (0..count).rev().find(enabled),
    }
}

impl BoostPanel {
    pub(super) fn offer(
        &mut self,
        place: MenuPlace,
        choices: Vec<PopUpChoice>,
        window: &mut Window,
        cx: &mut Context<Self>,
        picked: Picked,
    ) {
        let panel = cx.entity().downgrade();
        let host = Arc::clone(&self.host);
        let native = show_native(
            None,
            &host,
            &choices,
            window,
            cx,
            move |index, window, cx| {
                let _ = panel.update(cx, |this, cx| picked(this, index, window, cx));
            },
        );
        if native {
            return;
        }
        let focus = cx.focus_handle();
        let active = window
            .last_input_was_keyboard()
            .then(|| step(&choices, None, "home"))
            .flatten();
        self.menu.open = Some(OpenMenu {
            place,
            choices,
            active,
            picked,
            _closes_unfocused: cx.on_blur(&focus, window, |this, _, cx| {
                this.menu.open = None;
                cx.notify();
            }),
            focus: focus.clone(),
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let open = self.menu.open.take().is_some();
        if open {
            window.focus(&self.focus, cx);
            cx.notify();
        }
        open
    }

    fn pick_choice(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picked) = self
            .menu
            .open
            .as_ref()
            .filter(|menu| menu.choices.get(index).is_some_and(|choice| choice.enabled))
            .map(|menu| menu.picked)
        else {
            return;
        };
        self.close_menu(window, cx);
        picked(self, index, window, cx);
    }

    fn menu_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.menu.open else {
            return;
        };
        match event.keystroke.key.as_str() {
            "escape" => {
                self.close_menu(window, cx);
            }
            "enter" | "space" => {
                if let Some(index) = menu.active {
                    self.pick_choice(index, window, cx);
                }
            }
            key @ ("down" | "up" | "home" | "pageup" | "end" | "pagedown") => {
                menu.active = step(&menu.choices, menu.active, key);
                cx.notify();
            }
            "tab" => {}
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn open_menu(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.open.as_ref()?;
        let p = self.p;
        let at = self.menu.bounds(menu.place).get();
        let left = match menu.place {
            MenuPlace::Site => at.center().x - px(WIDTH / 2.0),
            MenuPlace::Code => at.right() - px(WIDTH),
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, choice) in menu.choices.iter().enumerate() {
            if choice.separator_before && index > 0 {
                rows.push(separator(&p).into_any_element());
            }
            rows.push(
                MenuRow::raw(
                    SharedString::from(format!("boost-menu-{index}")),
                    choice.title.clone(),
                    &p,
                )
                .disabled(!choice.enabled)
                .selected(menu.active == Some(index))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.pick_choice(index, window, cx);
                }))
                .into_any_element(),
            );
        }
        let whole = window.viewport_size();
        let cover = div()
            .id("boost-menu-dismiss")
            .occlude()
            .w(whole.width)
            .h(whole.height)
            .on_any_mouse_down(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.close_menu(window, cx);
            }));
        let shown = popover("boost-menu", p.glass, WIDTH, &p)
            .debug_selector(|| "boost-menu".into())
            .track_focus(&menu.focus)
            .on_key_down(cx.listener(Self::menu_key))
            .children(rows);
        Some(
            deferred(
                div()
                    .absolute()
                    .child(
                        anchored()
                            .position(point(Pixels::ZERO, Pixels::ZERO))
                            .child(cover),
                    )
                    .child(
                        anchored()
                            .position(point(left, at.bottom() + px(GAP)))
                            .snap_to_window_with_margin(px(MARGIN))
                            .child(shown),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}
