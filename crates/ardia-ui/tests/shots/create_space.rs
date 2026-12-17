use super::*;

fn maybe_bounds(shot: &mut Shot, selector: &str) -> Option<gpui::Bounds<Pixels>> {
    shot.cx
        .update_window(shot.handle, |_, window, _| window.debug_bounds(selector))
        .expect("the window is open")
}

fn capture(shot: &mut Shot, name: &str, selectors: &[&str]) {
    let present: Vec<&str> = selectors
        .iter()
        .copied()
        .filter(|selector| maybe_bounds(shot, selector).is_some())
        .collect();
    save_around(shot, name, &present);
}

pub(super) fn shoot_the_player_under_the_create_space_form() {
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut shot = Shot::open(|host, window| {
            host.dispatch(Action::UpdateSettings {
                patch: SettingsPatch::new().set("appearance", mode),
                from_sync: false,
            });
            let first = host
                .store()
                .snapshot()
                .active_tab(window.as_str())
                .map(|t| t.id.clone())
                .expect("the first tab");
            let tab = host
                .store()
                .dispatch(Action::NewTab {
                    window: window.clone(),
                    tab: NewTab {
                        url: Some("https://music.example/album".into()),
                        ..NewTab::default()
                    },
                })
                .expect("a new tab")
                .tab
                .expect("its id");
            let report = ardia_ui::media::session::NowPlaying::sanitized(&serde_json::json!({
                "title": "Northern Lights",
                "artist": "The Quiet Hours",
                "playbackState": "playing",
                "position": 72.0,
                "duration": 241.0,
                "playbackRate": 1.0,
                "timestamp": ardia_ui::media::mini_player::now_ms(),
                "actions": ["play", "pause", "nexttrack", "previoustrack"],
                "controllable": true,
                "volume": 0.6,
            }));
            host.set_now_playing(&tab, report, ardia_ui::media::mini_player::now_ms());
            host.dispatch(Action::ActivateTab { tab: first });
        });
        shot.settle();
        let plus = bounds_of(&mut shot, "sidebar-create");
        click(&mut shot, plus.center(), 1);
        key(&mut shot, "down");
        key(&mut shot, "enter");
        shot.settle();
        capture(
            &mut shot,
            &format!("create-space-player-{mode}"),
            &["create-confirm", "create-cancel", "sidebar-player"],
        );
        if let Some(card) = maybe_bounds(&mut shot, "sidebar-player") {
            shot.pointer(card.center());
            shot.settle();
            capture(
                &mut shot,
                &format!("create-space-player-hover-{mode}"),
                &["create-confirm", "create-cancel", "sidebar-player"],
            );
        }
    }
}
