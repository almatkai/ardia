use std::time::Duration;

use ardia_state::boosts::{Boost, MAX_CODE_BYTES};
use gpui::{
    AnyElement, Context, Entity, Focusable, MouseButton, Subscription, Task, Window, div,
    prelude::*,
};

use super::{BoostPanel, MenuPlace, Surface};
use crate::primitives::controls::{Toggle, keyboard_focus, presses_focused_button};
use crate::primitives::icons::{Icon, icon};
use crate::primitives::pop_up_menu::PopUpChoice;
use crate::primitives::text_editing::Substitutions;
use crate::primitives::text_input::{InputEvent, InputStyle, TextInput, multiline_text_field};
use crate::primitives::tokens::{radius, type_size};
use crate::scale::px;

pub const SAVE_AFTER: Duration = Duration::from_millis(250);
const EDITOR: f32 = 160.0;
const LINE: f32 = 28.0;

#[derive(Default)]
pub(super) struct CodeSection {
    open: bool,
    script_open: bool,
    editors: Option<Editors>,
    typing: Option<Task<()>>,
}

struct Editors {
    css: Editor,
    js: Editor,
}

struct Editor {
    input: Entity<TextInput>,
    stored: Option<String>,
    _events: Subscription,
}

impl CodeSection {
    pub(super) fn forget_typing(&mut self) {
        self.typing = None;
        if let Some(editors) = &mut self.editors {
            for editor in [&mut editors.css, &mut editors.js] {
                editor.stored = None;
            }
        }
    }
}

impl Editor {
    fn new(
        placeholder: &'static str,
        label: &'static str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<BoostPanel>,
    ) -> Editor {
        let input = cx.new(|cx| {
            let mut input = TextInput::new(placeholder, cx)
                .labelled(label)
                .multiline()
                .max_len(MAX_CODE_BYTES);
            input.set_substitutions(
                Substitutions {
                    smart_insert: false,
                    ..Substitutions::default()
                },
                cx,
            );
            input.reset_text(text, cx);
            input
        });
        let events = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::Changed { .. } => this.code_typed(cx),
            InputEvent::Cancel => this.escape(window, cx),
            _ => {}
        });
        Editor {
            input,
            stored: Some(text.to_owned()),
            _events: events,
        }
    }

    fn follow(&mut self, stored: &str, style: InputStyle, cx: &mut Context<BoostPanel>) {
        let changed = self.stored.as_deref() != Some(stored);
        if changed {
            self.stored = Some(stored.to_owned());
        }
        self.input.update(cx, |input, cx| {
            input.set_style(style, cx);
            if changed && input.text() != stored {
                input.reset_text(stored, cx);
            }
        });
    }
}

impl BoostPanel {
    fn toggle_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.code.open = !self.code.open;
        if self.code.open && self.code.editors.is_none() {
            let boost = self.boost();
            self.code.editors = Some(Editors {
                css: Editor::new("CSS", "Custom CSS", &boost.css, window, cx),
                js: Editor::new("JavaScript", "Custom JavaScript", &boost.js, window, cx),
            });
        }
        cx.notify();
    }

    fn code_typed(&mut self, cx: &mut Context<Self>) {
        self.code.typing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let _ = this.update(cx, |this, cx| {
                this.save_code(cx);
                cx.notify();
            });
        }));
    }

    pub(super) fn save_code(&mut self, cx: &gpui::App) {
        if self.code.typing.take().is_none() {
            return;
        }
        let Some(editors) = &mut self.code.editors else {
            return;
        };
        let [css, js] = [&mut editors.css, &mut editors.js].map(|editor| {
            let typed = editor.input.read(cx).text().to_owned();
            editor.stored = Some(typed.clone());
            typed
        });
        let mut boost = self.boost();
        if boost.css == css && boost.js == js {
            return;
        }
        boost.css = css;
        boost.js = js;
        ardia_telemetry::counts::count("boost_code_edits");
        crate::boosts::store(self.host.as_ref(), &self.site, Some(boost));
    }

    pub(super) fn follow_stored_code(&mut self, cx: &mut Context<Self>) {
        if self.code.typing.is_some() {
            return;
        }
        let boosts = self.host.boosts();
        let stored = boosts.get(&self.site);
        let Some(editors) = &mut self.code.editors else {
            return;
        };
        let style = InputStyle {
            placeholder: self.p.text_tertiary,
            font_size: type_size::small(),
            ..InputStyle::palette(&self.p)
        };
        let css = stored.map_or("", |boost| boost.css.as_str());
        let js = stored.map_or("", |boost| boost.js.as_str());
        editors.css.follow(css, style, cx);
        editors.js.follow(js, style, cx);
    }

    fn toggle_script(&mut self, cx: &mut Context<Self>) {
        self.save_code(cx);
        let mut boost = self.boost();
        boost.js_enabled = !boost.js_enabled;
        self.store(Some(boost), cx);
    }

    fn show_code_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_code(cx);
        let boost = self.boost();
        let choices = vec![
            PopUpChoice::new("Clear CSS", false, Vec::new()).enabled(!boost.css.is_empty()),
            PopUpChoice::new("Clear JavaScript", false, Vec::new()).enabled(!boost.js.is_empty()),
        ];
        self.offer(
            MenuPlace::Code,
            choices,
            window,
            cx,
            |this, index, _, cx| {
                this.save_code(cx);
                let mut boost = this.boost();
                if index == 0 {
                    boost.css.clear();
                } else {
                    boost.js.clear();
                    boost.js_enabled = false;
                }
                this.store(Some(boost), cx);
            },
        );
    }

    pub(super) fn code_section(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = self.p;
        let open = self.code.open;
        let surface = if open {
            Surface {
                rest: p.control_pressed,
                hover: p.control_pressed,
                ..self.fill(false)
            }
        } else {
            self.fill(false)
        };
        let button = self
            .row(
                "boost-code",
                Icon::Braces,
                crate::i18n::t("Code").into(),
                surface,
                (p.text, p.icon),
                window,
                cx,
                |this, window, cx| this.toggle_code(window, cx),
            )
            .aria_expanded(open);
        let written = !boost.css.is_empty() || !boost.js.is_empty();
        let reset = self.reset_mark(
            written.then_some("boost-code-reset"),
            "Clear Code",
            super::reset::ON_CORNER,
            window,
            cx,
            |this, window, cx| this.show_code_reset(window, cx),
        );
        let editors = self.code.editors.as_ref().filter(|_| open);
        let css = editors.map(|editors| self.editor("boost-css", &editors.css, window, cx));
        let script = editors.map(|editors| {
            let shown = self.code.script_open;
            let heading = self.script_heading(window, cx);
            let body = shown.then(|| {
                [
                    self.script_switch(boost, window, cx),
                    self.editor("boost-js", &editors.js, window, cx),
                ]
            });
            (heading, body)
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                self.resettable(button, reset)
                    .flex_none()
                    .child(self.menu.anchor(MenuPlace::Code)),
            )
            .children(css)
            .when_some(script, |this, (heading, body)| {
                this.child(heading).children(body.into_iter().flatten())
            })
    }

    fn script_heading(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.code.script_open;
        let p = self.p;
        self.pressable(
            "boost-script",
            "JavaScript",
            self.clear_fill(),
            window,
            cx,
            |this, _, cx| {
                this.code.script_open = !this.code.script_open;
                cx.notify();
            },
        )
        .aria_expanded(open)
        .flex_none()
        .w_full()
        .h(px(LINE))
        .px(px(4.0))
        .gap(px(6.0))
        .justify_start()
        .child(icon(
            if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            },
            9.0,
            p.text_secondary,
        ))
        .child(div().text_color(p.text_secondary).child("JavaScript"))
        .into_any_element()
    }

    fn script_switch(
        &self,
        boost: &Boost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = keyboard_focus(&"boost-run-js".into(), true, window, cx);
        let ring = focus.is_focused(window);
        let panel = cx.entity().downgrade();
        div()
            .id("boost-run-js")
            .track_focus(&focus)
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .h(px(LINE))
            .px(px(4.0))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if presses_focused_button(&event.keystroke) {
                    cx.stop_propagation();
                    this.toggle_script(cx);
                }
            }))
            .child(
                div()
                    .text_color(self.p.text)
                    .child(crate::i18n::t("Run JavaScript")),
            )
            .child(
                div().debug_selector(|| "boost-js-switch".into()).child(
                    Toggle::new("boost-js-toggle", boost.js_enabled, &self.p)
                        .panel()
                        .tab_stop(false)
                        .label("Run JavaScript")
                        .on_toggle(move |_, _, cx| {
                            let _ = panel.update(cx, |this, cx| this.toggle_script(cx));
                        }),
                ),
            )
            .when(ring, |this| {
                this.child(self.focus_ring(radius::control(), self.p.form_accent))
            })
            .into_any_element()
    }

    fn editor(
        &self,
        id: &'static str,
        editor: &Editor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = editor.input.focus_handle(cx);
        let focused = focus.is_focused(window);
        multiline_text_field(&editor.input, &self.p, false)
            .debug_selector(move || id.into())
            .relative()
            .flex_none()
            .w_full()
            .h(px(EDITOR))
            .font_family(crate::look::mono_font())
            .text_size(px(type_size::small()))
            .when(focused, |this| {
                this.border_color(self.p.form_accent).child(self.revealer())
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
            })
            .into_any_element()
    }
}
