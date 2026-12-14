use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::tooltip;
use crate::scale::px;
use crate::sidebar::{header, row_look};
use crate::window::chrome::Chrome;
use ardia_state::ProfileId;
use ardia_state::people::person_of;
use ardia_state::windows::WindowKind;
use ardia_theme::layout::sidebar;
use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*,
};

pub const TITLE_GAP: f32 = sidebar::DIA_ROW_TITLE_GAP;

pub fn wanted(space_count: usize, incognito: bool, quiet: bool, profile_hidden: bool) -> bool {
    space_count >= 2 && !incognito && !quiet && !profile_hidden
}

pub fn shown(c: &Chrome, profile: &ProfileId) -> bool {
    wanted(
        person_of(c.state, profile).map_or(0, |_| c.state.profile_order.len()),
        c.window.kind == WindowKind::Incognito,
        header::minimal_parts_hidden(c),
        ardia_theme::theme_look::hides("profile"),
    )
}

pub fn space_title(c: &Chrome, profile: &ProfileId) -> Option<AnyElement> {
    if !shown(c, profile) {
        return None;
    }
    let space = c.state.profile(profile.as_str())?;
    let name = space.name.trim();
    if name.is_empty() {
        return None;
    }
    let name = SharedString::from(name.to_owned());
    Some(
        div()
            .id(SharedString::from(format!("sidebar-space-title:{profile}")))
            .debug_selector(|| "sidebar-space-title".into())
            .a11y(Role::Heading, name.clone())
            .tooltip(tooltip(name.clone(), c.p))
            .flex_none()
            .h(px(sidebar::row_height()))
            .pl(px(sidebar::ROW_CONTENT_LEFT))
            .pr(px(sidebar::ROW_TRAILING))
            .flex()
            .items_center()
            .gap(px(TITLE_GAP))
            .child(crate::profiles::profile_badge(
                c.host.as_ref(),
                space,
                row_look::icon_size(c),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(row_look::title_size(c)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.p.profile_name)
                    .child(name),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::wanted;

    #[test]
    fn the_space_name_shows_once_the_browser_has_more_than_one_space() {
        assert!(!wanted(0, false, false, false));
        assert!(!wanted(1, false, false, false));
        assert!(wanted(2, false, false, false));
        assert!(wanted(3, false, false, false));
    }

    #[test]
    fn the_space_name_stays_hidden_for_incognito_minimalism_or_a_hidden_profile() {
        assert!(!wanted(2, true, false, false));
        assert!(!wanted(2, false, true, false));
        assert!(!wanted(2, false, false, true));
    }
}
