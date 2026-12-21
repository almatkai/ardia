use super::*;
use std::sync::Arc;

use ardia_state::windows::WindowKind;
use ardia_theme::ProfileTheme;
use ardia_theme::page_palette::{PageColors, PagePalette};

fn set_page_colors(state: &mut BrowserState, window: &str, tuning: Option<PageColors>) {
    let profile = state.window(window).expect("the window").profile_id.clone();
    let listed = Arc::make_mut(&mut state.profiles)
        .get_mut(&profile)
        .expect("the space");
    let listed = Arc::make_mut(listed);
    let mut theme =
        listed.theme.as_deref().cloned().unwrap_or_else(|| {
            ProfileTheme::starting(ardia_theme::RgbaColor::new(0.5, 0.2, 0.8, 1.0))
        });
    theme.page_colors = tuning;
    listed.theme = Some(Arc::new(theme));
}

fn state_on(url: &str) -> (BrowserState, String) {
    let mut state = crate::mock::fresh_state();
    let ids = ardia_state::ids::IdGen::with_launch("colors");
    let window = state
        .apply(
            ardia_state::actions::Action::OpenWindow {
                kind: WindowKind::Main,
                profile: None,
                url: Some(url.into()),
                frame: None,
            },
            1,
            &ids,
        )
        .expect("opens")
        .window
        .expect("a window")
        .to_string();
    set_page_colors(&mut state, &window, Some(PageColors::default()));
    let tab = state.active_tab(&window).expect("an active tab").id.clone();
    let tabs = Arc::make_mut(&mut state.tabs);
    let listed = Arc::make_mut(tabs.get_mut(&tab).expect("the tab"));
    listed.url = url.to_owned();
    listed.live.loading = false;
    (state, window)
}

fn edit_tab(
    state: &mut BrowserState,
    window: &str,
    edit: impl FnOnce(&mut ardia_state::tabs::Tab),
) {
    let tab = state.active_tab(window).expect("an active tab").id.clone();
    let tabs = Arc::make_mut(&mut state.tabs);
    edit(Arc::make_mut(tabs.get_mut(&tab).expect("the tab")));
}

#[test]
fn a_loaded_page_is_sampled_once_per_address() {
    let (mut state, window) = state_on("https://example.com/");
    assert!(wanted(&state, &window).is_some());
    edit_tab(&mut state, &window, |tab| {
        tab.live.page_palette = Some(Arc::new(PagePalette {
            url: "https://example.com/".into(),
            sample: ardia_theme::page_palette::PageSample::default(),
        }));
    });
    assert!(wanted(&state, &window).is_none());
    edit_tab(&mut state, &window, |tab| {
        tab.url = "https://example.com/next".into()
    });
    assert!(wanted(&state, &window).is_some());
}

#[test]
fn nothing_is_sampled_while_loading_or_in_a_space_that_keeps_its_colors() {
    let (mut state, window) = state_on("https://example.com/");
    edit_tab(&mut state, &window, |tab| tab.live.loading = true);
    assert!(wanted(&state, &window).is_none());
    edit_tab(&mut state, &window, |tab| tab.live.loading = false);
    set_page_colors(&mut state, &window, None);
    assert!(wanted(&state, &window).is_none());
}

#[test]
fn the_same_page_settles_once_until_it_changes() {
    let (mut state, window) = state_on("https://example.com/");
    forget(&window);
    let (first, _) = settle_target(&state, &window).expect("a new page settles");
    assert!(settle_target(&state, &window).is_none());
    assert!(settle_current(&window, first));
    edit_tab(&mut state, &window, |tab| {
        tab.url = "https://example.org/".into()
    });
    let (second, _) = settle_target(&state, &window).expect("a new address settles");
    assert!(!settle_current(&window, first));
    assert!(settle_current(&window, second));
    forget(&window);
}

#[test]
fn turning_page_colours_on_reads_the_page_already_open() {
    let (mut state, window) = state_on("https://example.com/");
    set_page_colors(&mut state, &window, None);
    forget(&window);
    assert!(settle_target(&state, &window).is_none());
    set_page_colors(&mut state, &window, Some(PageColors::default()));
    let (_, tab) = settle_target(&state, &window).expect("the open page is read");
    assert_eq!(Some(&tab), state.active_tab(&window).map(|tab| &tab.id));
    forget(&window);
}

#[test]
fn a_page_colors_the_window_only_when_its_space_asks_for_it() {
    let (mut state, window) = state_on("https://example.com/");
    edit_tab(&mut state, &window, |tab| {
        tab.live.page_palette = Some(Arc::new(PagePalette {
            url: "https://example.com/".into(),
            sample: ardia_theme::page_palette::PageSample {
                swatches: vec![ardia_theme::page_palette::Swatch {
                    color: ardia_theme::RgbaColor::new(0.9, 0.1, 0.1, 1.0),
                    share: 0.3,
                    chroma: 0.8,
                }],
                colorful: 0.3,
                tone: None,
            },
        }));
    });
    let colored = state.theme(&window, true, false);
    set_page_colors(&mut state, &window, None);
    let own = state.theme(&window, true, false);
    assert_ne!(colored.custom, own.custom);
    assert!(state.page_palette(&window).is_none());
}
