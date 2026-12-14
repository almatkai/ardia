use crate::msg::{MenuTarget, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::icons::{Icon, icon};
use crate::scale::px;
use crate::sidebar::{header, row_look};
use crate::window::chrome::Chrome;
use ardia_state::people::person_of;
use ardia_state::windows::WindowKind;
use ardia_state::{Action, ProfileId, ProfilePatch};
use ardia_theme::layout::sidebar;
use ardia_theme::tokens::radius;
use gpui::{
    AnyElement, FontWeight, IntoElement, MouseButton, ParentElement, SharedString, Styled, div,
    prelude::*, relative,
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

pub const TITLE_GROUP: &str = "sidebar-space-title";
pub const MORE_SIZE: f32 = 24.0;
pub const MORE_GLYPH: f32 = 14.0;
pub const LEAD_GLYPH: f32 = 12.0;
pub const OWNER_NAME_MIN_SIDEBAR: f32 = 240.0;

pub fn space_title(c: &Chrome, profile: &ProfileId) -> Option<AnyElement> {
    if !shown(c, profile) {
        return None;
    }
    let owner = person_of(c.state, profile)?;
    let space = c.state.profile(profile.as_str())?;
    let name = space.name.trim();
    if name.is_empty() {
        return None;
    }
    let p = *c.p;
    let name = SharedString::from(name.to_owned());
    let height = sidebar::row_height();
    let lead = row_look::icon_size(c);
    let foldable = !c.sections.pinned.is_empty();
    let folded = foldable && crate::sidebar::clear_divider::pinned_collapsed(c, profile);
    let open = matches!(&c.ui.menu, Some((MenuTarget::Space(id), _)) if id == profile);
    let menu_at = |id: ProfileId, emit: crate::msg::Emit| {
        move |position, window: &mut gpui::Window, cx: &mut gpui::App| {
            emit.send(
                Msg::Menu(Some((MenuTarget::Space(id.clone()), position))),
                window,
                cx,
            )
        }
    };
    let right_click = menu_at(profile.clone(), c.emit.clone());
    let more_click = menu_at(profile.clone(), c.emit.clone());
    let badge = crate::profiles::space_mark(c.host.as_ref(), space, lead + 4.0);
    let leading = div()
        .id("sidebar-space-fold")
        .debug_selector(|| "sidebar-space-fold".into())
        .relative()
        .flex_none()
        .size(px(lead))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .when(foldable, |this| {
                    this.group_hover(TITLE_GROUP, |style| style.opacity(0.))
                })
                .child(badge),
        )
        .when(foldable, |this| {
            let emit = c.emit.clone();
            let id = profile.clone();
            this.a11y_raw(
                Role::Button,
                crate::i18n::t(if folded {
                    "Show Pinned Tabs"
                } else {
                    "Hide Pinned Tabs"
                }),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(0.)
                    .group_hover(TITLE_GROUP, |style| style.opacity(1.))
                    .child(icon(
                        if folded {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        },
                        LEAD_GLYPH,
                        p.text_secondary,
                    )),
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                emit.send(
                    Msg::Store(Action::UpdateProfile {
                        profile: id.clone(),
                        patch: ProfilePatch {
                            pinned_collapsed: Some(!folded),
                            ..ProfilePatch::default()
                        },
                    }),
                    window,
                    cx,
                )
            })
        });
    let more = div()
        .id("sidebar-space-more")
        .debug_selector(|| "sidebar-space-more".into())
        .a11y(Role::Button, crate::i18n::t("Space Options"))
        .flex_none()
        .size(px(MORE_SIZE))
        .rounded(px(radius::control()))
        .flex()
        .items_center()
        .justify_center()
        .when(!open, |this| {
            this.opacity(0.)
                .group_hover(TITLE_GROUP, |style| style.opacity(1.))
        })
        .when(open, |this| this.bg(p.toolbar_pressed))
        .hover(move |style| style.bg(p.toolbar_hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event, window, cx| more_click(event.position(), window, cx))
        .child(icon(Icon::Ellipsis, MORE_GLYPH, p.text_secondary));
    let space_label = crate::i18n::t("Space");
    let profile_label = crate::i18n::t("Profile");
    let switch = c.emit.clone();
    let roomy = c.layout.sidebar_width >= OWNER_NAME_MIN_SIDEBAR;
    let description = SharedString::from(format!(
        "{space_label} {name} · {profile_label} {}",
        owner.name
    ));
    Some(
        div()
            .id(SharedString::from(format!("sidebar-space-title:{profile}")))
            .debug_selector(|| "sidebar-space-title".into())
            .group(TITLE_GROUP)
            .a11y_raw(Role::Heading, description.clone())
            .tooltip(crate::primitives::controls::tooltip_raw(description, c.p))
            .flex_none()
            .h(px(height))
            .pl(px(sidebar::ROW_CONTENT_LEFT))
            .pr(px(sidebar::ROW_TRAILING))
            .rounded(px(sidebar::row_radius(height)))
            .bg(p.tab_hover.opacity(0.5))
            .hover(move |style| style.bg(p.tab_hover))
            .flex()
            .items_center()
            .gap(px(TITLE_GAP))
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                right_click(event.position, window, cx)
            })
            .child(leading)
            .child(
                div()
                    .debug_selector(|| "sidebar-space-name".into())
                    .flex_1()
                    .min_w(px(40.0))
                    .truncate()
                    .text_size(px(row_look::title_size(c)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(name),
            )
            .child(
                div()
                    .id("sidebar-space-owner")
                    .debug_selector(|| "sidebar-owner-name".into())
                    .a11y_raw(Role::Button, format!("{profile_label} {}", owner.name))
                    .flex_none()
                    .max_w(relative(0.35))
                    .min_w_0()
                    .h(px(20.0))
                    .px(px(4.0))
                    .rounded(px(radius::control()))
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.row_hover))
                    .child(icon(Icon::Person, LEAD_GLYPH - 1.0, p.text_tertiary))
                    .when(roomy, |this| {
                        this.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(row_look::title_size(c) - 1.0))
                                .text_color(p.text_secondary)
                                .child(owner.name.clone()),
                        )
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |event, window, cx| {
                        switch.send(
                            Msg::Menu(Some((MenuTarget::Profile, event.position()))),
                            window,
                            cx,
                        );
                    }),
            )
            .child(more)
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
