use std::time::Duration;

use crate::scale::px;
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, App, ElementId, IntoElement, MouseButton,
    ParentElement, SharedString, Styled, Window, div, prelude::*,
};

use crate::host::{PendingUpdate, UpdateStage};
use crate::primitives::a11y::Accessible;
use crate::primitives::controls::{progress_ring, tooltip};
use crate::primitives::icons::{Icon, icon};
use crate::settings::updates::{format_update_bytes, format_update_transfer};
use crate::sidebar::footer_corner;
use crate::sidebar::header::{DOWNLOADS_GLYPH, DOWNLOADS_SIZE, downloads_button_shown};
use crate::window::caption_buttons::CaptionInk;
use crate::window::chrome::Chrome;
use crate::window::place_at::PlaceAt;

pub const HEIGHT: f32 = DOWNLOADS_SIZE;
pub const GAP: f32 = ardia_theme::tokens::space::XS;
pub const APPEAR: Duration = ardia_theme::motion::duration::SLOW;

const DOWNLOAD_FILL_SHARE: f32 = 0.85;
const RING: f32 = 21.0;
const RING_TRACK: f32 = 0.2;
const DOT: f32 = 7.0;
const DOT_INSET: f32 = 7.0;

pub fn width(c: &Chrome) -> f32 {
    pending(c).map_or(0.0, |_| DOWNLOADS_SIZE)
}

pub fn slot(c: &Chrome) -> f32 {
    pending(c).map_or(0.0, |_| DOWNLOADS_SIZE + GAP)
}

pub fn pending(c: &Chrome) -> Option<PendingUpdate> {
    c.host.pending_update()
}

fn stage_fraction(update: &PendingUpdate) -> f32 {
    let fraction = match update.stage {
        UpdateStage::Downloading { .. } => {
            update.progress().map_or(0.0, |p| p * DOWNLOAD_FILL_SHARE)
        }
        UpdateStage::Extracting { progress } => {
            DOWNLOAD_FILL_SHARE
                + progress.unwrap_or(0.0).clamp(0.0, 1.0) * (1.0 - DOWNLOAD_FILL_SHARE)
        }
        UpdateStage::Ready => 1.0,
        UpdateStage::Available => 0.0,
    };
    fraction.clamp(0.0, 1.0)
}

pub fn tip(update: &PendingUpdate) -> String {
    match update.stage {
        UpdateStage::Downloading {
            received,
            total: Some(total),
        } if total > 0 => {
            let pct = (update.progress().unwrap_or(0.0) * 100.0).round() as u8;
            let transfer = format_update_transfer(received, total, "/");
            format!(
                "Downloading {} {} ({pct}% · {transfer})",
                crate::i18n::brand(),
                update.version
            )
        }
        UpdateStage::Downloading { received, .. } if received > 0 => {
            format!(
                "Downloading {} {} ({})",
                crate::i18n::brand(),
                update.version,
                format_update_bytes(received)
            )
        }
        UpdateStage::Downloading { .. } => {
            format!("Downloading {} {}…", crate::i18n::brand(), update.version)
        }
        UpdateStage::Extracting {
            progress: Some(progress),
        } => {
            let pct = (progress.clamp(0.0, 1.0) * 100.0).round() as u8;
            format!(
                "Preparing {} {} ({pct}%)",
                crate::i18n::brand(),
                update.version
            )
        }
        UpdateStage::Extracting { progress: None } => {
            format!("Preparing {} {}…", crate::i18n::brand(), update.version)
        }
        UpdateStage::Ready => format!("Relaunch to update to {}", update.version),
        UpdateStage::Available if update.downloaded => {
            format!("Relaunch to update to {}", update.version)
        }
        UpdateStage::Available => format!("Update to {}", update.version),
    }
}

pub fn appear_level(delta: f32) -> f32 {
    let t = delta.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn preparing_tooltip(
    c: &Chrome,
    update: &PendingUpdate,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let show_tip = tooltip(SharedString::from(tip(update)), c.p);
    let prepare = (crate::platform::Platform::current().is_mac() && update.downloaded)
        .then(|| c.host.clone());
    move |window, cx| {
        if let Some(host) = &prepare {
            host.update_command(crate::host::UpdateCommand::PrepareInstall);
        }
        show_tip(window, cx)
    }
}

pub fn update_button(c: &Chrome) -> Option<AnyElement> {
    appearing(c, |button| button)
}

pub fn footer_button(c: &Chrome) -> Option<AnyElement> {
    let takes_corner = !downloads_button_shown(c);
    appearing(c, |button| {
        let own = ardia_theme::tokens::radius::toolbar();
        let themed = own != ardia_theme::tokens::radius::TOOLBAR;
        button.when(takes_corner, |button| {
            button
                .rounded(px(footer_corner::footer_corner_radius(c, own, themed)))
                .when(footer_corner::in_window_corner(c), |button| {
                    button.continuous_corners()
                })
        })
    })
}

fn appearing(
    c: &Chrome,
    shape: impl FnOnce(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>,
) -> Option<AnyElement> {
    let update = pending(c)?;
    let key = SharedString::from(format!("update-button-appear:{}", update.version));
    let ink = CaptionInk {
        icon: c.p.downloads_tint,
        ..CaptionInk::of_palette(c.p)
    };
    Some(
        shape(button(c, update, ink))
            .with_animation(
                ElementId::Name(key),
                Animation::new(APPEAR),
                |button, delta| {
                    let level = appear_level(delta);
                    if level < 1.0 {
                        button.opacity(level)
                    } else {
                        button
                    }
                },
            )
            .into_any_element(),
    )
}

pub fn update_button_shown(c: &Chrome, ink: CaptionInk, shown: f32) -> Option<AnyElement> {
    let update = pending(c)?;
    Some(
        button(c, update, ink)
            .when(shown < 1.0, |button| button.opacity(shown.max(0.0)))
            .into_any_element(),
    )
}

fn button(c: &Chrome, update: PendingUpdate, ink: CaptionInk) -> gpui::Stateful<gpui::Div> {
    let accent = c.p.form_accent;
    let host = c.host.clone();
    div()
        .id("update-button")
        .debug_selector(|| "update-button".into())
        .a11y_button(tip(&update))
        .flex_none()
        .relative()
        .size(px(DOWNLOADS_SIZE))
        .rounded(px(ardia_theme::tokens::radius::toolbar()))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(ink.hover))
        .active(move |style| style.bg(ink.pressed))
        .child(icon(Icon::ArrowUpCircle, DOWNLOADS_GLYPH, ink.icon))
        .map(|this| {
            if update.in_progress() {
                this.child(
                    div()
                        .debug_selector(|| "update-button-progress".into())
                        .centred_overlay()
                        .child(progress_ring(
                            RING,
                            stage_fraction(&update),
                            ink.icon.opacity(RING_TRACK),
                            accent,
                        )),
                )
            } else {
                this.child(
                    div()
                        .debug_selector(|| "update-button-dot".into())
                        .absolute()
                        .top(px(DOT_INSET))
                        .right(px(DOT_INSET))
                        .size(px(DOT))
                        .rounded(px(DOT / 2.0))
                        .bg(accent),
                )
            }
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, _| {
            host.update_command(crate::host::UpdateCommand::Install);
        })
        .tooltip(preparing_tooltip(c, &update))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_says_what_a_click_does() {
        let ready = PendingUpdate::ready("0.2.51 Nightly 2");
        assert_eq!(tip(&ready), "Relaunch to update to 0.2.51 Nightly 2");
        let found = PendingUpdate::available("0.2.51 Nightly 2");
        assert_eq!(tip(&found), "Update to 0.2.51 Nightly 2");
        let downloading = PendingUpdate::downloading("0.2.53", 38_400_000, Some(91_200_000));
        assert_eq!(
            tip(&downloading),
            "Downloading Ardia 0.2.53 (42% · 38.4 / 91.2 MB)"
        );
        let unknown = PendingUpdate::downloading("0.2.53", 0, None);
        assert_eq!(tip(&unknown), "Downloading Ardia 0.2.53…");
        let extracting = PendingUpdate::extracting("0.2.53", Some(0.65));
        assert_eq!(tip(&extracting), "Preparing Ardia 0.2.53 (65%)");
    }

    #[test]
    fn the_ring_follows_the_whole_update_from_download_to_ready() {
        let at = |update: PendingUpdate| stage_fraction(&update);
        assert_eq!(at(PendingUpdate::downloading("0.2.53", 0, None)), 0.0);
        assert_eq!(at(PendingUpdate::extracting("0.2.53", None)), 0.85);
        assert_eq!(at(PendingUpdate::ready("0.2.53")), 1.0);
    }

    #[test]
    fn the_button_fades_in_once_with_no_overshoot() {
        let levels: Vec<f32> = (0..=20).map(|i| appear_level(i as f32 / 20.0)).collect();
        assert_eq!(levels.first(), Some(&0.0));
        assert_eq!(levels.last(), Some(&1.0));
        assert!(levels.windows(2).all(|w| w[1] >= w[0]));
        assert!(levels.iter().all(|level| (0.0..=1.0).contains(level)));
        assert_eq!(appear_level(7.0), 1.0);
    }
}
