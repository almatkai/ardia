use ardia_state::{BrowserState, ProfileId};
use ardia_theme::ProfileColor;
use gpui::{
    AnyElement, Hsla, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, rgba,
};

use crate::primitives::theme_bridge::hsla;
use crate::profiles::{DataGroup, data_groups, profile_names, tokens};
use crate::scale::px;

pub const SWATCH_SIZE: f32 = 20.0;
pub const SWATCH_INSET: f32 = 2.0;
pub const SWATCH_RING: f32 = 2.0;
pub const STACK_DOT: f32 = 12.0;
pub const TITLE: &str = "Create a Profile";
pub const SUBTITLE: &str =
    "Profiles separate your logins, cookies, passwords, extensions, history and bookmarks.";

#[derive(Clone, Debug, PartialEq)]
pub struct CreateForm {
    pub color: ProfileColor,
    pub share: bool,
    pub share_with: Option<ProfileId>,
    pub icon: Option<String>,
    pub person: Option<String>,
    pub preset: Option<usize>,
    pub theme: Option<std::sync::Arc<ardia_theme::ProfileTheme>>,
}

impl CreateForm {
    pub fn draft(&self) -> crate::sidebar::create_slide::DraftLook {
        crate::sidebar::create_slide::DraftLook {
            color: self.color,
            preset: self.preset,
            theme: self.theme.clone(),
        }
    }
}

pub fn share_title(single: bool) -> &'static str {
    if single {
        "Share data with current profile"
    } else {
        "Share data with another profile"
    }
}

pub fn share_description(single: bool) -> &'static str {
    if single {
        "This profile will share your cookies, logins, passwords, extensions, bookmarks and history with your current profile. Tabs stay separate."
    } else {
        "This profile will share your cookies, logins, passwords, extensions, bookmarks and history with another profile you choose. Tabs stay separate."
    }
}

pub fn chosen_name(typed: &str, profile_count: usize) -> String {
    let name = typed.trim();
    if name.is_empty() {
        format!("Profile {}", profile_count + 1)
    } else {
        name.to_owned()
    }
}

pub fn selected_group<'a>(
    groups: &'a [DataGroup],
    share_with: Option<&ProfileId>,
) -> Option<&'a DataGroup> {
    share_with
        .and_then(|id| groups.iter().find(|g| g.profile_ids.contains(id)))
        .or_else(|| groups.first())
}

pub fn swatch(color: ProfileColor, selected: bool) -> gpui::Div {
    swatch_of(hsla(color.spec().swatch), selected)
}

pub fn swatch_of(fill: Hsla, selected: bool) -> gpui::Div {
    div()
        .size(px(SWATCH_SIZE))
        .rounded_full()
        .p(px(SWATCH_INSET))
        .border(px(SWATCH_RING))
        .border_color(if selected { fill } else { fill.opacity(0.0) })
        .child(div().size_full().rounded_full().bg(fill))
}

pub fn color_stack(colors: &[Hsla], dark: bool) -> AnyElement {
    let shown = &colors[..colors.len().min(4)];
    let ring: Hsla = rgba(if dark {
        tokens::STACK_RING_DARK
    } else {
        tokens::STACK_RING_LIGHT
    })
    .into();
    div()
        .flex_none()
        .flex()
        .w(px(
            STACK_DOT + shown.len().saturating_sub(1) as f32 * STACK_DOT * 0.6
        ))
        .children(shown.iter().enumerate().map(|(i, color)| {
            div()
                .flex_none()
                .size(px(STACK_DOT))
                .rounded_full()
                .bg(*color)
                .border(px(1.))
                .border_color(ring)
                .when(i > 0, |this| this.ml(px(-STACK_DOT * 0.4)))
        }))
        .into_any_element()
}

pub fn group_swatches(state: &BrowserState, group: &DataGroup) -> Vec<Hsla> {
    group
        .profile_ids
        .iter()
        .map(|id| {
            state.profile(id.as_str()).map_or_else(
                || rgba(tokens::UNKNOWN_SWATCH).into(),
                |profile| hsla(profile.color.preset().spec().swatch),
            )
        })
        .collect()
}

pub fn group_label(state: &BrowserState, group: &DataGroup) -> SharedString {
    let names: Vec<String> = group
        .profile_ids
        .iter()
        .filter_map(|id| state.profile(id.as_str()).map(|p| p.name.clone()))
        .collect();
    SharedString::from(profile_names(&names))
}

pub fn groups(state: &BrowserState) -> Vec<DataGroup> {
    data_groups(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fall_back_like_the_store() {
        assert_eq!(chosen_name("  Work ", 2), "Work");
        assert_eq!(chosen_name("   ", 2), "Profile 3");
    }

    #[test]
    fn share_copy_depends_on_group_count() {
        assert_eq!(share_title(true), "Share data with current profile");
        assert!(share_description(false).contains("another profile you choose"));
    }

    #[test]
    fn selected_group_defaults_to_the_first() {
        let groups = vec![
            DataGroup {
                data_id: "a".into(),
                profile_ids: vec![ProfileId::new("a")],
            },
            DataGroup {
                data_id: "b".into(),
                profile_ids: vec![ProfileId::new("b"), ProfileId::new("c")],
            },
        ];
        assert_eq!(
            selected_group(&groups, Some(&ProfileId::new("c"))).map(|g| g.data_id.as_str()),
            Some("b")
        );
        assert_eq!(
            selected_group(&groups, None).map(|g| g.data_id.as_str()),
            Some("a")
        );
    }
}
