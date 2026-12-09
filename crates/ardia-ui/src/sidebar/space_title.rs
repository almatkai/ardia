use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::tooltip;
use crate::scale::px;
use crate::sidebar::{header, row_look};
use crate::window::chrome::Chrome;
use ardia_state::ProfileId;
use ardia_state::windows::WindowKind;
use ardia_theme::layout::sidebar;
use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*,
};

pub const TITLE_GAP: f32 = sidebar::DIA_ROW_TITLE_GAP;

pub fn wanted(
    address_in_sidebar: bool,
    incognito: bool,
    quiet: bool,
    profile_hidden: bool,
) -> bool {
    address_in_sidebar && !incognito && !quiet && !profile_hidden
}

pub fn shown(c: &Chrome) -> bool {
    wanted(
        c.layout.sidebar_shows_address(),
        c.window.kind == WindowKind::Incognito,
        header::minimal_parts_hidden(c),
        ardia_theme::theme_look::hides("profile"),
    )
}

pub fn space_title(c: &Chrome, profile: &ProfileId) -> Option<AnyElement> {
    if !shown(c) {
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
    fn the_space_name_shows_under_favorites_once_the_address_moves_into_the_sidebar() {
        assert!(wanted(true, false, false, false));
        assert!(!wanted(false, false, false, false));
    }

    #[test]
    fn the_space_name_stays_hidden_for_incognito_minimalism_or_a_hidden_profile() {
        assert!(!wanted(true, true, false, false));
        assert!(!wanted(true, false, true, false));
        assert!(!wanted(true, false, false, true));
    }
}
