use crate::msg::{MenuTarget, Msg};
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::icons::{Icon, icon};
use crate::scale::px;
use crate::sidebar::{header, row_look};
use crate::window::chrome::Chrome;
use ardia_state::people::{people, person_of, spaces};
use ardia_state::windows::WindowKind;
use ardia_state::{Action, ProfileId, ProfilePatch};
use ardia_theme::layout::sidebar;
use ardia_theme::tokens::radius;
use gpui::{
    AnyElement, FontWeight, IntoElement, MouseButton, ParentElement, SharedString, Styled, div,
    prelude::*,
};

pub const TITLE_GAP: f32 = sidebar::DIA_ROW_TITLE_GAP;

pub fn title_to_rows() -> f32 {
    sidebar::pinned_to_list()
}

pub fn wanted(space_count: usize, incognito: bool, quiet: bool, profile_hidden: bool) -> bool {
    space_count >= 1 && !incognito && !quiet && !profile_hidden
}

pub fn shown(c: &Chrome, profile: &ProfileId) -> bool {
    wanted(
        person_of(c.state, profile).map_or(0, |_| spaces(c.state).len().max(people(c.state).len())),
        c.window.kind == WindowKind::Incognito,
        header::minimal_parts_hidden(c),
        ardia_theme::theme_look::hides("profile"),
    )
}

pub const TITLE_GROUP: &str = "sidebar-space-title";
pub const MORE_SIZE: f32 = 24.0;
pub const MORE_GLYPH: f32 = 14.0;
pub const LEAD_GLYPH: f32 = 12.0;
pub const PERSON_GAP: f32 = 4.0;
pub const PERSON_PAD: f32 = 4.0;
pub const PERSON_SHRINK: f32 = 1000.0;

fn person_label(
    c: &Chrome,
    profile: &ProfileId,
    space: &str,
    owner: &ardia_state::people::Person,
) -> AnyElement {
    let p = *c.p;
    let size = row_look::title_size(c) - 1.0;
    let open = matches!(&c.ui.menu, Some((MenuTarget::SpacePerson(id), _)) if id == profile);
    let symbol = crate::icon_picker::symbols::icon_symbol(owner.icon.as_deref());
    let emoji = owner
        .icon
        .as_deref()
        .filter(|_| symbol.is_none())
        .filter(|icon| !icon.trim().is_empty())
        .map(|icon| SharedString::from(icon.to_owned()));
    let glyph = match (symbol, emoji) {
        (Some(symbol), _) => Some((
            size,
            crate::primitives::icons::symbol_icon(
                symbol.to_owned(),
                Icon::Person,
                size,
                p.text_secondary,
            )
            .into_any_element(),
        )),
        (None, Some(emoji)) => Some((
            sidebar::ROW_FAVICON,
            div()
                .debug_selector(|| "sidebar-space-person-emoji".into())
                .flex_none()
                .text_size(px(sidebar::ROW_FAVICON - 2.0))
                .line_height(px(sidebar::ROW_FAVICON))
                .child(emoji)
                .into_any_element(),
        )),
        (None, None) => c.state.profiles.get(profile).map(|space| {
            let mut badge = space.as_ref().clone();
            badge.name = owner.name.clone();
            badge.icon = None;
            badge.color = owner.color.clone();
            (
                sidebar::ROW_FAVICON,
                div()
                    .debug_selector(|| "sidebar-space-person-letter".into())
                    .flex_none()
                    .child(crate::profiles::profile_badge(
                        c.host.as_ref(),
                        &badge,
                        sidebar::ROW_FAVICON,
                    ))
                    .into_any_element(),
            )
        }),
    };
    let glyph_width = glyph.as_ref().map_or(size, |(width, _)| *width);
    let label = SharedString::from(crate::i18n::tf("Profile for {name}", &[("name", space)]));
    let emit = c.emit.clone();
    let id = profile.clone();
    div()
        .id("sidebar-space-person")
        .debug_selector(|| "sidebar-space-person".into())
        .a11y_raw(Role::Button, label.clone())
        .tooltip(crate::primitives::controls::tooltip_raw(label, c.p))
        .tab_index(0)
        .flex_none()
        .flex_shrink(PERSON_SHRINK)
        .min_w(px(glyph_width + PERSON_PAD * 2.0))
        .h(px(20.0))
        .px(px(PERSON_PAD))
        .rounded(px(radius::control()))
        .flex()
        .items_center()
        .gap(px(PERSON_GAP))
        .cursor_pointer()
        .when(open, |this| this.bg(p.toolbar_pressed))
        .hover(move |style| style.bg(p.row_hover))
        .children(glyph.map(|(_, glyph)| glyph))
        .when(people(c.state).len() >= 2, |this| {
            this.child(
                div()
                    .debug_selector(|| "sidebar-space-person-name".into())
                    .min_w_0()
                    .truncate()
                    .text_size(px(size))
                    .text_color(p.text_secondary)
                    .child(owner.name.clone()),
            )
        })
        .on_key_down(|event: &gpui::KeyDownEvent, _, cx| {
            if crate::primitives::controls::presses_focused_button(&event.keystroke) {
                cx.stop_propagation();
            }
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event, window, cx| {
            emit.send(
                Msg::Menu(Some((
                    MenuTarget::SpacePerson(id.clone()),
                    event.position(),
                ))),
                window,
                cx,
            );
        })
        .into_any_element()
}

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
    let foldable =
        !c.sections.pinned.is_empty() || crate::sidebar::live_folders::has_folders(c, profile);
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
    let badge = crate::profiles::space_mark(c.host.as_ref(), space, lead);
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
                    crate::sidebar::clear_divider::FOLD_TITLES.1
                } else {
                    crate::sidebar::clear_divider::FOLD_TITLES.0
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
    let person = person_label(c, profile, &name, &owner);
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
                    .flex_auto()
                    .min_w(px(40.0))
                    .truncate()
                    .text_size(px(row_look::title_size(c)))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(name),
            )
            .child(person)
            .child(more)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::wanted;

    #[test]
    fn the_space_name_shows_from_the_first_space() {
        assert!(!wanted(0, false, false, false));
        assert!(wanted(1, false, false, false));
        assert!(wanted(2, false, false, false));
        assert!(wanted(3, false, false, false));
    }

    #[test]
    fn the_space_name_stays_hidden_for_incognito_minimalism_or_a_hidden_profile() {
        assert!(!wanted(1, true, false, false));
        assert!(!wanted(1, false, true, false));
        assert!(!wanted(1, false, false, true));
    }
}
