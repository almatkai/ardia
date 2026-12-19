use super::*;
use std::sync::Arc;

use ardia_theme::page_palette::PagePalette;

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
    Arc::make_mut(&mut state.settings).page_color_theme = true;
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
            colors: Vec::new(),
        }));
    });
    assert!(wanted(&state, &window).is_none());
    edit_tab(&mut state, &window, |tab| {
        tab.url = "https://example.com/next".into()
    });
    assert!(wanted(&state, &window).is_some());
}

#[test]
fn nothing_is_sampled_while_loading_or_with_the_setting_off() {
    let (mut state, window) = state_on("https://example.com/");
    edit_tab(&mut state, &window, |tab| tab.live.loading = true);
    assert!(wanted(&state, &window).is_none());
    edit_tab(&mut state, &window, |tab| tab.live.loading = false);
    Arc::make_mut(&mut state.settings).page_color_theme = false;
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
fn a_page_colors_the_window_only_with_the_setting_on() {
    let (mut state, window) = state_on("https://example.com/");
    edit_tab(&mut state, &window, |tab| {
        tab.live.page_palette = Some(Arc::new(PagePalette {
            url: "https://example.com/".into(),
            colors: vec![ardia_theme::RgbaColor::new(0.9, 0.1, 0.1, 1.0)],
        }));
    });
    let colored = state.theme(&window, true, false);
    Arc::make_mut(&mut state.settings).page_color_theme = false;
    let own = state.theme(&window, true, false);
    assert_ne!(colored.custom, own.custom);
    assert!(state.page_palette(&window).is_none());
}
