use ardia_state::settings::{
    SWIPE_CREATE_DISTANCE, SWIPE_CREATE_DISTANCE_RANGE, SWIPE_CREATE_SPEED,
    SWIPE_CREATE_SPEED_RANGE, Settings, SettingsPatch,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
};

use crate::look::Palette;
use crate::msg::Msg;
use crate::primitives::haptics::{Wall, wall};
use crate::primitives::tokens::{radius, space, type_size};
use crate::scale::px;
use crate::settings::panes::{patch, set};
use crate::sidebar::pager::{ALIGN_PULL, CreateTuning, PullRelease, PullTrace, pull_trace};
use crate::window::chrome::Chrome;

const WIDTH: f32 = 272.0;
const PULL_CHART: f32 = 76.0;
const SPEED_CHART: f32 = 34.0;
const BARS: usize = 64;
const DISTANCE_STEP: f64 = 0.05;
const SPEED_STEP: f64 = 0.25;
const EDGE: f32 = 12.0;

pub fn panel(c: &Chrome) -> Option<AnyElement> {
    let settings = &c.state.settings;
    if !settings.swipe_tuner {
        return None;
    }
    let tuning = CreateTuning::from_settings(settings);
    let trace = pull_trace();
    let p = c.p;
    Some(
        div()
            .id("pull-tuner")
            .debug_selector(|| "pull-tuner".into())
            .absolute()
            .right(px(EDGE))
            .bottom(px(EDGE))
            .w(px(WIDTH))
            .p(px(space::L))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .rounded(px(radius::PANEL))
            .bg(p.popover_fill)
            .border_1()
            .border_color(p.popover_border)
            .text_size(px(type_size::caption()))
            .text_color(p.text)
            .occlude()
            .child(header(c))
            .child(pull_chart(p, &trace, tuning))
            .child(speed_chart(p, &trace, tuning))
            .child(
                div()
                    .debug_selector(|| "pull-tuner-verdict".into())
                    .text_color(p.text_secondary)
                    .child(verdict(trace.release, tuning)),
            )
            .child(divider(p))
            .child(stepper(
                c,
                "distance",
                "Pull to create",
                format!("{:.0}% of sidebar", tuning.pull * 100.0),
                settings.swipe_create_distance,
                DISTANCE_STEP,
                SWIPE_CREATE_DISTANCE_RANGE,
                "swipeCreateDistance",
            ))
            .child(stepper(
                c,
                "speed",
                "Slowest let-go",
                format!("{:.2} widths/s", tuning.speed),
                settings.swipe_create_speed,
                SPEED_STEP,
                SWIPE_CREATE_SPEED_RANGE,
                "swipeCreateSpeed",
            ))
            .child(haptics_row(c, settings))
            .child(
                div()
                    .flex()
                    .gap(px(space::XS))
                    .child(button(c, "pull-tuner-reset", "Reset", None, reset()))
                    .child(div().flex_1())
                    .child(button(
                        c,
                        "pull-tuner-close",
                        "Hide",
                        None,
                        set("swipeTuner", false),
                    )),
            )
            .into_any_element(),
    )
}

fn reset() -> Msg {
    patch(
        SettingsPatch::new()
            .set(
                "swipeCreateDistance",
                serde_json::Value::from(SWIPE_CREATE_DISTANCE),
            )
            .set(
                "swipeCreateSpeed",
                serde_json::Value::from(SWIPE_CREATE_SPEED),
            ),
    )
}

fn header(c: &Chrome) -> impl IntoElement {
    div()
        .flex()
        .justify_between()
        .child(div().text_color(c.p.text).child("Swipe tuner"))
        .child(
            div()
                .text_color(c.p.text_tertiary)
                .child("past the last space"),
        )
}

fn divider(p: &Palette) -> impl IntoElement {
    div().h(px(1.0)).bg(p.divider)
}

fn bar_colour(p: &Palette, pull: f32, tuning: CreateTuning) -> Hsla {
    if pull >= tuning.pull {
        p.success
    } else if pull >= ALIGN_PULL {
        p.panel_text.warning_glyph
    } else {
        p.text_tertiary
    }
}

fn bucketed(
    trace: &PullTrace,
    read: impl Fn(&crate::sidebar::pager::PullSample) -> f32,
) -> Vec<f32> {
    let samples = &trace.samples;
    if samples.is_empty() {
        return Vec::new();
    }
    let count = samples.len().min(BARS);
    (0..count)
        .map(|bar| {
            let from = bar * samples.len() / count;
            let to = ((bar + 1) * samples.len() / count).max(from + 1);
            samples[from..to].iter().map(&read).fold(0.0, f32::max)
        })
        .collect()
}

fn chart(
    height: f32,
    top: f32,
    values: Vec<f32>,
    colour: impl Fn(f32) -> Hsla,
    lines: Vec<(f32, Hsla, &'static str)>,
    p: &Palette,
) -> impl IntoElement {
    let top = top.max(f32::EPSILON);
    let scaled = move |value: f32| (value / top).clamp(0.0, 1.0) * height;
    div()
        .relative()
        .h(px(height))
        .w_full()
        .rounded(px(radius::CONTROL))
        .bg(p.row_hover)
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(height))
                .flex()
                .items_end()
                .gap(px(1.0))
                .children(values.into_iter().map(|value| {
                    div()
                        .flex_1()
                        .h(px(scaled(value).max(1.0)))
                        .bg(colour(value))
                })),
        )
        .children(lines.into_iter().map(|(value, colour, label)| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(scaled(value)))
                .h(px(1.0))
                .bg(colour)
                .child(
                    div()
                        .absolute()
                        .right(px(space::XS))
                        .bottom(px(1.0))
                        .text_size(px(type_size::tiny()))
                        .text_color(colour)
                        .child(label),
                )
        }))
}

fn pull_chart(p: &Palette, trace: &PullTrace, tuning: CreateTuning) -> impl IntoElement {
    let values = bucketed(trace, |sample| sample.pull);
    let peak = values.iter().copied().fold(0.0, f32::max);
    let top = (tuning.pull * 1.35).max(peak * 1.05);
    chart(
        PULL_CHART,
        top,
        values,
        move |pull| bar_colour(p, pull, tuning),
        vec![
            (ALIGN_PULL, p.panel_text.warning_glyph, "tap"),
            (tuning.pull, p.success, "create"),
        ],
        p,
    )
}

fn speed_chart(p: &Palette, trace: &PullTrace, tuning: CreateTuning) -> impl IntoElement {
    let values = bucketed(trace, |sample| sample.speed);
    let peak = values.iter().copied().fold(0.0, f32::max);
    let top = (tuning.speed * 2.0).max(peak * 1.05);
    let limit = tuning.speed;
    chart(
        SPEED_CHART,
        top,
        values,
        move |speed| {
            if speed > limit {
                p.text_tertiary
            } else {
                p.accent
            }
        },
        vec![(tuning.speed, p.accent, "speed")],
        p,
    )
}

fn verdict(release: Option<PullRelease>, tuning: CreateTuning) -> SharedString {
    let Some(release) = release else {
        return "Pull past the last space to graph it.".into();
    };
    let head = format!(
        "Let go at {:.0}%, {:.2} widths/s",
        release.pull * 100.0,
        release.speed
    );
    let result = if release.created {
        "made a space".to_owned()
    } else if release.pull < tuning.pull {
        format!("too short (needs {:.0}%)", tuning.pull * 100.0)
    } else {
        format!("too fast (needs ≤ {:.2})", tuning.speed)
    };
    format!("{head}: {result}").into()
}

fn stepped(value: f64, step: f64, range: (f64, f64)) -> f64 {
    ((value / step).round() * step).clamp(range.0, range.1)
}

#[allow(clippy::too_many_arguments)]
fn stepper(
    c: &Chrome,
    id: &'static str,
    label: &'static str,
    shown: String,
    value: f64,
    step: f64,
    range: (f64, f64),
    key: &'static str,
) -> impl IntoElement {
    let less = stepped(value - step, step, range);
    let more = stepped(value + step, step, range);
    div()
        .flex()
        .items_center()
        .gap(px(space::XS))
        .child(div().flex_1().text_color(c.p.text_secondary).child(label))
        .child(button(
            c,
            format!("pull-tuner-{id}-less"),
            "−",
            Some(less < value),
            set(key, less),
        ))
        .child(
            div()
                .debug_selector(move || format!("pull-tuner-{id}"))
                .min_w(px(92.0))
                .flex()
                .justify_center()
                .child(shown),
        )
        .child(button(
            c,
            format!("pull-tuner-{id}-more"),
            "+",
            Some(more > value),
            set(key, more),
        ))
}

fn haptics_row(c: &Chrome, settings: &Settings) -> impl IntoElement {
    let on = settings.swipe_wall_haptics;
    div()
        .flex()
        .items_center()
        .gap(px(space::XS))
        .child(
            div()
                .flex_1()
                .text_color(c.p.text_secondary)
                .child("Trackpad haptics"),
        )
        .child(button(
            c,
            "pull-tuner-haptics",
            if on { "On" } else { "Off" },
            None,
            set("swipeWallHaptics", !on),
        ))
        .child(feel(c, "pull-tuner-feel-tap", "Tap", Wall::Tap))
        .child(feel(c, "pull-tuner-feel-break", "Break", Wall::Break))
}

fn feel(c: &Chrome, id: &'static str, label: &'static str, kind: Wall) -> impl IntoElement {
    pill(c, id).on_click(move |_, _, _| wall(kind)).child(label)
}

fn pill(c: &Chrome, id: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    let id: SharedString = id.into();
    let selector = id.clone();
    let hover = c.p.menu_hover;
    let pressed = c.p.popover_row_pressed;
    div()
        .id(id)
        .debug_selector(move || selector.to_string())
        .px(px(space::M))
        .py(px(space::XXS))
        .rounded(px(radius::CONTROL))
        .bg(c.p.row_hover)
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(pressed))
}

fn button(
    c: &Chrome,
    id: impl Into<SharedString>,
    label: &'static str,
    enabled: Option<bool>,
    msg: Msg,
) -> impl IntoElement {
    let enabled = enabled.unwrap_or(true);
    let emit = c.emit.clone();
    pill(c, id)
        .when(!enabled, |pill| pill.opacity(0.4))
        .when(enabled, |pill| {
            pill.on_click(move |_, window, cx| emit.send(msg.clone(), window, cx))
        })
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stay_on_the_grid_and_inside_the_range() {
        assert!((stepped(0.7 + 0.05, 0.05, (0.2, 1.5)) - 0.75).abs() < 1e-9);
        assert!((stepped(0.2 - 0.05, 0.05, (0.2, 1.5)) - 0.2).abs() < 1e-9);
        assert!((stepped(10.25, 0.25, (0.25, 10.0)) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn the_verdict_names_what_stopped_a_new_space() {
        let tuning = CreateTuning::default();
        let short = PullRelease {
            pull: 0.3,
            speed: 0.0,
            created: false,
        };
        assert!(verdict(Some(short), tuning).contains("too short"));
        let fast = PullRelease {
            pull: 0.9,
            speed: 4.0,
            created: false,
        };
        assert!(verdict(Some(fast), tuning).contains("too fast"));
        let made = PullRelease {
            pull: 0.9,
            speed: 0.2,
            created: true,
        };
        assert!(verdict(Some(made), tuning).contains("made a space"));
    }
}
