use std::sync::Arc;

use ardia_state::ids::IdGen;
use ardia_state::persistence::session::{LoadOptions, SessionData, session_from_doc};
use ardia_state::windows::WindowKind;
use ardia_state::{Action, BrowserState, BrowserStore, ProfilePatch};
use ardia_theme::theme_art::ThemeArt;

#[test]
fn mesh_art_survives_persistence_and_the_page_frame_stays_global() {
    let store = BrowserStore::in_memory(
        BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
        IdGen::with_launch("art-session"),
    );
    let window = store
        .dispatch(Action::OpenWindow {
            kind: WindowKind::Main,
            profile: None,
            url: None,
            frame: None,
        })
        .unwrap()
        .window
        .unwrap();
    let state = store.snapshot();
    let profile = state.window(window.as_str()).unwrap().profile_id.clone();
    let global = state.page_frame_inset_in(window.as_str(), false);
    let mut theme =
        ardia_theme::ProfileTheme::starting(ardia_theme::ProfileColor::Green.spec().swatch);
    let mut art = ThemeArt::seeded(&theme.look, 1.5);
    art.transparency = 23.0;
    art.hardness = 94.0;
    theme.look.stops = art.classic_stops();
    theme.look.art = Some(art);
    store
        .dispatch(Action::UpdateProfile {
            profile: profile.clone(),
            patch: ProfilePatch {
                theme: Some(Some(Arc::new(theme.clone()))),
                ..Default::default()
            },
        })
        .unwrap();
    let state = store.snapshot();
    assert_eq!(state.page_frame_inset_in(window.as_str(), false), global);
    let raw = state.to_session_value().as_object().unwrap().clone();
    let (session, dropped) = session_from_doc(raw, LoadOptions::default());
    assert_eq!(dropped, 0);
    let restored = BrowserState::from_session(session, 1);
    assert_eq!(
        restored.profile(profile.as_str()).unwrap().theme.as_deref(),
        Some(&theme)
    );
    assert_eq!(restored.page_frame_inset_in(window.as_str(), false), global);
}
