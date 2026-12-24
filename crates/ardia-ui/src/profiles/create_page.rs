use ardia_state::model::SidebarSide;
use ardia_state::people::{people, person_of};
use ardia_state::profiles::ColorChoice;
use ardia_state::{BrowserState, ProfileId};
use ardia_theme::ProfileColor;
use ardia_theme::tokens::{radius, space};
use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, SharedString, Styled, div,
    img, prelude::*,
};

use crate::host::UiHost;
use crate::look::Palette;
use crate::primitives::a11y::{Accessible, Role};
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::text_input::TextInput;
use crate::primitives::tokens::{line_height, type_size};
use crate::profiles::create::{self, CreateForm};
use crate::profiles::layer::PeopleLayer;
use crate::scale::px;

pub const PAGE_MIN_WIDTH: f32 = 272.0;
pub const PAGE_MAX_WIDTH: f32 = 340.0;
pub const PREVIEW_SIZE: f32 = 22.0;
pub const CHOICE_SIZE: f32 = 30.0;
pub const CHOICE_GAP: f32 = 4.0;
pub const PERSON_ROW: f32 = 30.0;
pub const PERSON_BADGE: f32 = 18.0;
pub const PRESET_COLUMNS: usize = 4;
pub const PRESET_GAP: f32 = 6.0;
pub const PRESET_RING: f32 = 2.0;
pub const PRESET_ASPECT: f32 = 0.62;

thread_local! {
    static PRESET_TILES: std::cell::RefCell<Vec<std::sync::Arc<gpui::Image>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn preset_tiles() -> Vec<std::sync::Arc<gpui::Image>> {
    PRESET_TILES.with_borrow_mut(|tiles| {
        if tiles.is_empty() {
            *tiles = (0..crate::theme_styler::PRESETS)
                .map(|index| {
                    crate::theme_mesh::image(crate::theme_mesh::raster(
                        &crate::theme_styler::preset(index),
                        [160.0, 160.0 * PRESET_ASPECT],
                    ))
                })
                .collect();
        }
        tiles.clone()
    })
}

pub const SPACE_ICONS: [&str; 15] = [
    "💼", "🏠", "🎨", "📚", "🎮", "🎧", "✈️", "🧪", "💡", "🛒", "🌿", "🍳", "🏃", "⭐", "🔥",
];
pub const PERSON_ICONS: [&str; 15] = [
    "😎", "🦊", "🐻", "🐼", "🐱", "🐶", "🦁", "🐸", "🐙", "🦄", "🤖", "👾", "🌙", "⚡", "☕",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Space,
    FirstSpace,
    Person,
}

impl PageKind {
    pub fn cancellable(self) -> bool {
        self != PageKind::FirstSpace
    }
}

pub struct Copy {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub placeholder: &'static str,
    pub confirm: &'static str,
}

pub fn copy(kind: PageKind) -> Copy {
    match kind {
        PageKind::Space => Copy {
            title: "Create a Space",
            subtitle: "Shares this profile's logins and Favorites.",
            placeholder: "Space name",
            confirm: "Create Space",
        },
        PageKind::FirstSpace => Copy {
            title: "Create Your First Space",
            subtitle: "Spaces keep your tabs apart. Name the one you start in, and add more anytime.",
            placeholder: "Space name",
            confirm: "Create Space",
        },
        PageKind::Person => Copy {
            title: "Create a Profile",
            subtitle: "A separate person, with their own logins and Favorites.",
            placeholder: "Profile name",
            confirm: "Create Profile",
        },
    }
}

pub fn icons(kind: PageKind) -> &'static [&'static str] {
    match kind {
        PageKind::Space | PageKind::FirstSpace => &SPACE_ICONS,
        PageKind::Person => &PERSON_ICONS,
    }
}

pub fn page_width(sidebar: f32) -> f32 {
    sidebar.clamp(PAGE_MIN_WIDTH, PAGE_MAX_WIDTH)
}

pub fn default_person(state: &BrowserState, window: &str) -> Option<String> {
    state
        .window(window)
        .and_then(|w| person_of(state, &w.profile_id))
        .or_else(|| people(state).into_iter().next())
        .map(|person| person.key)
}

fn preview(
    host: &dyn UiHost,
    state: &BrowserState,
    seed: Option<&ProfileId>,
    name: &str,
    form: &CreateForm,
    size: f32,
) -> Option<AnyElement> {
    let seed = seed
        .and_then(|id| state.profile(id.as_str()))
        .or_else(|| state.profiles.values().next())?;
    let mut badge = seed.as_ref().clone();
    badge.name = if name.trim().is_empty() {
        "?".to_owned()
    } else {
        name.trim().to_owned()
    };
    badge.icon = form.icon.clone();
    badge.color = ColorChoice::Preset(form.color);
    Some(crate::profiles::profile_badge(host, &badge, size))
}

fn label(text: &'static str, p: &Palette) -> AnyElement {
    div()
        .text_size(px(type_size::small()))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_secondary)
        .child(crate::i18n::t(text))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    kind: PageKind,
    form: &CreateForm,
    person_expanded: bool,
    input: &Entity<TextInput>,
    host: &dyn UiHost,
    state: &BrowserState,
    window_id: &str,
    sidebar_width: f32,
    p: &Palette,
    embedded: bool,
    cx: &mut Context<PeopleLayer>,
) -> AnyElement {
    let words = copy(kind);
    let typed = input.read(cx).text().to_owned();
    let seed = state.window(window_id).map(|w| w.profile_id.clone());
    let right = state.settings.sidebar_side == SidebarSide::Right;
    let inner = if embedded {
        sidebar_width - 2.0 * ardia_theme::layout::sidebar::INSET
    } else {
        page_width(sidebar_width) - 2.0 * space::XL
    };
    let columns = (inner / (CHOICE_SIZE + CHOICE_GAP)).floor().max(1.0) as usize;
    let cell = inner / columns as f32;

    let name_row = div()
        .flex_none()
        .h(px(ardia_theme::layout::sidebar::row_height()))
        .rounded(px(radius::control()))
        .bg(p.field)
        .border(px(1.))
        .border_color(p.field_border)
        .px(px(space::S))
        .flex()
        .items_center()
        .gap(px(space::S))
        .children(preview(
            host,
            state,
            seed.as_ref(),
            &typed,
            form,
            PREVIEW_SIZE,
        ))
        .child(div().flex_1().min_w_0().child(input.clone()));

    let chosen = form.icon.clone();
    let icon_grid = div()
        .flex_none()
        .flex()
        .flex_wrap()
        .children(icons(kind).iter().map(|emoji| {
            let emoji = *emoji;
            let on = chosen.as_deref() == Some(emoji);
            div()
                .id(SharedString::from(format!("create-icon:{emoji}")))
                .debug_selector(move || format!("create-icon:{emoji}"))
                .a11y_raw(Role::Button, SharedString::from(emoji))
                .w(px(cell))
                .h(px(CHOICE_SIZE))
                .rounded(px(radius::control()))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(type_size::large()))
                .cursor_pointer()
                .when(on, |this| {
                    this.bg(p.row_selected)
                        .border(px(1.))
                        .border_color(p.field_border)
                })
                .when(!on, |this| this.hover(|s| s.bg(p.row_hover)))
                .child(emoji)
                .on_click(cx.listener(move |layer, _, _, cx| {
                    layer.edit_form(
                        |form| {
                            form.icon = if form.icon.as_deref() == Some(emoji) {
                                None
                            } else {
                                Some(emoji.to_owned())
                            }
                        },
                        cx,
                    )
                }))
        }))
        .child(
            div()
                .id("create-icon-more")
                .debug_selector(|| "create-icon-more".into())
                .a11y_raw(Role::Button, crate::i18n::t("More Icons"))
                .w(px(cell))
                .h(px(CHOICE_SIZE))
                .rounded(px(radius::control()))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(type_size::small()))
                .text_color(p.text_secondary)
                .cursor_pointer()
                .hover(|s| s.bg(p.row_hover))
                .child(crate::primitives::icons::icon(
                    crate::primitives::icons::Icon::Ellipsis,
                    16.,
                    p.text_secondary,
                ))
                .on_click(cx.listener(|layer, _, window, cx| layer.open_form_picker(window, cx))),
        );

    let owners = (kind == PageKind::Space).then(|| people(state));
    let selected = owners.as_ref().and_then(|list| {
        list.iter()
            .find(|person| form.person.as_ref() == Some(&person.key))
    });
    let person_list = owners.as_ref().map(|list| {
        let title = crate::i18n::t("Profile");
        let selected_name = selected.map_or(title, |person| person.name.as_str());
        let badge = |person: &ardia_state::people::Person| {
            let mut badge = state
                .profile(person.spaces.first()?.as_str())?
                .as_ref()
                .clone();
            badge.name = person.name.clone();
            badge.icon = person.icon.clone();
            badge.color = person.color.clone();
            Some(crate::profiles::profile_badge(host, &badge, PERSON_BADGE))
        };
        let row = || {
            div()
                .flex_none()
                .h(px(PERSON_ROW))
                .px(px(space::S))
                .rounded(px(radius::control()))
                .flex()
                .items_center()
                .gap(px(space::S))
                .cursor_pointer()
        };
        let name = |value: &str| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(type_size::body()))
                .text_color(p.text)
                .child(value.to_owned())
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(label("Profile", p))
            .child(
                row()
                    .id("create-person-selector")
                    .debug_selector(|| "create-person-selector".into())
                    .a11y_raw(Role::Button, format!("{title} {selected_name}"))
                    .tab_index(0)
                    .bg(p.field)
                    .border(px(1.))
                    .border_color(p.field_border)
                    .hover(|s| s.bg(p.row_hover))
                    .children(selected.and_then(badge))
                    .child(name(selected_name))
                    .child(crate::primitives::icons::icon(
                        if person_expanded {
                            crate::primitives::icons::Icon::ChevronUp
                        } else {
                            crate::primitives::icons::Icon::ChevronDown
                        },
                        12.,
                        p.text_secondary,
                    ))
                    .on_click(cx.listener(|layer, _, _, cx| layer.toggle_person_chooser(cx))),
            )
            .when(person_expanded, |this| {
                this.children(list.iter().map(|person| {
                    let on = form.person.as_ref() == Some(&person.key);
                    let key = person.key.clone();
                    row()
                        .id(SharedString::from(format!("create-person:{key}")))
                        .debug_selector({
                            let key = key.clone();
                            move || format!("create-person:{key}")
                        })
                        .a11y_raw(Role::Button, person.name.clone())
                        .a11y_toggled(on)
                        .tab_index(0)
                        .when(on, |this| this.bg(p.row_selected))
                        .when(!on, |this| this.hover(|s| s.bg(p.row_hover)))
                        .children(badge(person))
                        .child(name(&person.name))
                        .when(on, |this| {
                            this.child(crate::primitives::icons::icon(
                                crate::primitives::icons::Icon::Check,
                                12.,
                                p.text_secondary,
                            ))
                        })
                        .on_click(cx.listener(move |layer, _, window, cx| {
                            layer.select_person(key.clone(), window, cx)
                        }))
                }))
            })
    });

    let color = form.color;
    let custom = form.theme.is_some();
    let chosen = form.preset.filter(|_| !custom);
    let tile_width =
        ((inner - PRESET_GAP * (PRESET_COLUMNS as f32 - 1.0)) / PRESET_COLUMNS as f32).floor();
    let preset_grid = div().flex().flex_wrap().gap(px(PRESET_GAP)).children(
        preset_tiles()
            .into_iter()
            .enumerate()
            .map(|(index, image)| {
                let selected = chosen == Some(index);
                div()
                    .id(SharedString::from(format!("create-preset:{index}")))
                    .debug_selector(move || format!("create-preset:{index}"))
                    .a11y(
                        Role::Button,
                        format!("{} {}", crate::i18n::t("Preset"), index + 1),
                    )
                    .w(px(tile_width))
                    .h(px((tile_width * PRESET_ASPECT).round()))
                    .p(px(PRESET_RING))
                    .rounded(px(radius::control() + PRESET_RING))
                    .border(px(PRESET_RING))
                    .border_color(if selected {
                        p.text
                    } else {
                        p.text.opacity(0.0)
                    })
                    .cursor_pointer()
                    .child(
                        div()
                            .size_full()
                            .rounded(px(radius::control() - 1.0))
                            .overflow_hidden()
                            .border(px(1.))
                            .border_color(p.hairline)
                            .child(img(image).size_full().object_fit(gpui::ObjectFit::Cover)),
                    )
                    .on_click(cx.listener(move |layer, _, _, cx| {
                        layer.edit_form(
                            |form| {
                                form.preset = Some(index);
                                form.theme = None;
                            },
                            cx,
                        )
                    }))
            }),
    );
    let swatches = div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(space::S))
        .child(label("Theme", p))
        .child(preset_grid)
        .child(
            div()
                .flex()
                .flex_wrap()
                .children(ProfileColor::ALL.into_iter().map(|choice| {
                    div()
                        .w(px(cell))
                        .h(px(CHOICE_SIZE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(create::swatch(
                            choice,
                            !custom && chosen.is_none() && color == choice,
                        ))
                        .id(SharedString::from(format!("create-color:{}", choice.key())))
                        .debug_selector(move || format!("create-color:{}", choice.key()))
                        .cursor_pointer()
                        .on_click(cx.listener(move |layer, _, _, cx| {
                            layer.edit_form(
                                |form| {
                                    form.color = choice;
                                    form.preset = None;
                                    form.theme = None;
                                },
                                cx,
                            )
                        }))
                })),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .debug_selector(|| "create-customize-theme".into())
                .child(
                    PushButton::new("create-customize-theme", "Customize Theme…", p)
                        .icon(crate::primitives::icons::Icon::Sliders)
                        .height(ardia_theme::layout::sidebar::row_height())
                        .corner(radius::control())
                        .on_click(
                            cx.listener(|layer, _, window, cx| layer.customize_theme(window, cx)),
                        ),
                ),
        );

    let buttons = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(space::S))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .debug_selector(|| "create-confirm".into())
                .child(
                    PushButton::new("create-confirm", words.confirm, p)
                        .kind(ButtonKind::Primary)
                        .height(ardia_theme::layout::sidebar::row_height())
                        .corner(radius::control())
                        .disabled(
                            typed.trim().is_empty()
                                || (kind == PageKind::Space && selected.is_none()),
                        )
                        .on_click(
                            cx.listener(|layer, _, window, cx| layer.submit_create(window, cx)),
                        ),
                ),
        )
        .when(kind.cancellable(), |this| {
            this.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .debug_selector(|| "create-cancel".into())
                    .child(
                        PushButton::new("create-cancel", "Cancel", p)
                            .height(ardia_theme::layout::sidebar::row_height())
                            .corner(radius::control())
                            .on_click(cx.listener(|layer, _, _, cx| layer.close(cx))),
                    ),
            )
        });

    let page = div()
        .id("create-page")
        .debug_selector(|| "create-profile".into())
        .a11y(Role::Dialog, crate::i18n::t(words.title))
        .when(embedded, |this| this.size_full())
        .when(!embedded, |this| {
            this.absolute()
                .top_0()
                .bottom_0()
                .when(right, |this| this.right_0())
                .when(!right, |this| this.left_0())
                .w(px(page_width(sidebar_width)))
                .bg(p.panel)
                .border_color(p.panel_border)
                .when(right, |this| this.border_l(px(1.)))
                .when(!right, |this| this.border_r(px(1.)))
                .px(px(space::XL))
                .pt(px(44.))
                .pb(px(space::XL))
        })
        .occlude()
        .on_click(|_, _, cx| cx.stop_propagation())
        .on_action(
            cx.listener(|layer, _: &crate::keybindings::Dismiss, _, cx| {
                layer.close(cx);
                cx.stop_propagation();
            }),
        )
        .flex()
        .flex_col()
        .gap(px(space::S))
        .child(
            div()
                .id("create-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(space::L))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::S))
                        .child(
                            div()
                                .text_size(px(type_size::body()))
                                .line_height(px(line_height::title()))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(crate::i18n::t(words.title)),
                        )
                        .child(
                            div()
                                .text_size(px(type_size::small()))
                                .line_height(px(line_height::body()))
                                .text_color(p.text_secondary)
                                .child(crate::i18n::t(words.subtitle)),
                        ),
                )
                .children(person_list)
                .child(name_row)
                .child(icon_grid)
                .child(swatches),
        )
        .child(buttons);

    if embedded {
        return page.into_any_element();
    }

    div()
        .id("create-page-scrim")
        .absolute()
        .inset_0()
        .bg(p.scrim)
        .occlude()
        .child(crate::content::web_slot::page_cover())
        .on_click(cx.listener(|layer, _, _, cx| layer.close(cx)))
        .child(page)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_takes_the_sidebar_width_within_bounds() {
        assert_eq!(page_width(200.0), PAGE_MIN_WIDTH);
        assert_eq!(page_width(300.0), 300.0);
        assert_eq!(page_width(600.0), PAGE_MAX_WIDTH);
    }

    #[test]
    fn spaces_and_profiles_offer_different_icons() {
        assert_ne!(icons(PageKind::Space), icons(PageKind::Person));
        assert_eq!(copy(PageKind::Space).confirm, "Create Space");
        assert_eq!(copy(PageKind::Person).confirm, "Create Profile");
        assert_eq!(icons(PageKind::FirstSpace), icons(PageKind::Space));
        assert!(!PageKind::FirstSpace.cancellable());
        assert!(PageKind::Space.cancellable() && PageKind::Person.cancellable());
    }
}
