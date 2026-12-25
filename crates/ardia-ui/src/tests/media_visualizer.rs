use std::time::Duration;

use ardia_state::TabId;
use ardia_state::settings::SettingsPatch;
use gpui::{Bounds, Pixels, ScaledPixels, TestAppContext};

use super::support::{Browser, SteppedClock, leak};
use crate::UiHost;
use crate::media::session::{MediaAction, NowPlaying};
use crate::media::sidebar_player::ROW_HEIGHT;
use crate::media::track_wave::{self, TrackKey, WAVE_HEIGHT, WAVE_ROW};
use crate::media::visualizer::styles::{LAVA_DROPS, LAVA_LIGHTS, LAVA_REACH};
use crate::mock::HostCall;
use crate::scale::points;
use crate::sidebar::motion_clock;

const POSITION: f64 = 30.0;
const DURATION: f64 = 240.0;

fn song(duration: Option<f64>) -> NowPlaying {
    NowPlaying::sanitized(&serde_json::json!({
        "title": "A Song",
        "artist": "A Band",
        "playbackState": "playing",
        "position": POSITION,
        "duration": duration,
        "playbackRate": 1.0,
        "timestamp": crate::media::mini_player::now_ms(),
        "actions": ["play", "pause"],
        "controllable": true,
    }))
    .expect("a report")
}

fn playing_song(cx: &mut TestAppContext, duration: Option<f64>) -> (Browser, TabId) {
    let browser = Browser::open(cx);
    let front = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/visualizer");
    browser.host.set_now_playing(
        &music,
        Some(song(duration)),
        crate::media::mini_player::now_ms(),
    );
    browser.update_page(
        cx,
        &music,
        ardia_state::actions::PageUpdate {
            audible: Some(true),
            ..Default::default()
        },
    );
    browser.activate_tab(cx, &front);
    (browser, music)
}

fn feed(browser: &Browser, music: &TabId, level: u8) {
    let channel = browser
        .host
        .media_spectrum(music)
        .expect("the mock host has a spectrum channel");
    let now = motion_clock::now();
    channel.set_running(true, now);
    channel.note(&serde_json::json!({"b": vec![level; 32]}), now);
    let session = browser.host.media_session(music).expect("a session");
    track_wave::record(music, &session.now, &channel.snapshot());
}

fn set(browser: &Browser, cx: &mut TestAppContext, patch: SettingsPatch) {
    browser.patch(cx, patch);
    browser.redraw(cx);
}

fn shadows(browser: &Browser, cx: &mut TestAppContext) -> Vec<gpui::Shadow> {
    browser.update(cx, |_, window, _| {
        window
            .rendered_scene()
            .flatten_groups()
            .shadows
            .into_iter()
            .collect()
    })
}

fn quads_in(
    browser: &Browser,
    cx: &mut TestAppContext,
    area: Bounds<Pixels>,
) -> Vec<Bounds<ScaledPixels>> {
    browser.update(cx, |_, window, _| {
        let scale = window.scale_factor();
        let area = area.scale(scale);
        window
            .rendered_scene()
            .flatten_groups()
            .quads
            .into_iter()
            .map(|quad| quad.bounds)
            .filter(|bounds| {
                bounds.size.height.0 <= area.size.height.0 + 0.5
                    && bounds.size.width.0 <= area.size.width.0 / 4.0
                    && bounds.left().0 >= area.left().0 - 8.0 * scale
                    && bounds.right().0 <= area.right().0 + 8.0 * scale
                    && bounds.top().0 >= area.top().0 - 0.5
                    && bounds.bottom().0 <= area.bottom().0 + 0.5
            })
            .collect()
    })
}

fn column_at(columns: &[Bounds<ScaledPixels>], x: ScaledPixels) -> Bounds<ScaledPixels> {
    let distance = |bounds: &Bounds<ScaledPixels>| {
        (bounds.left().0 - x.0).max(x.0 - bounds.right().0).max(0.0)
    };
    *columns
        .iter()
        .min_by(|a, b| {
            distance(a)
                .total_cmp(&distance(b))
                .then(a.size.width.0.total_cmp(&b.size.width.0))
        })
        .expect("a waveform bar sits at that point")
}

#[gpui::test]
fn music_visualizer_lava_paints_only_when_selected_and_fades_after_frames_stop(
    cx: &mut TestAppContext,
) {
    let _clock = SteppedClock::start();
    let (browser, music) = playing_song(cx, Some(DURATION));
    feed(&browser, &music, 200);
    browser.redraw(cx);
    let unlit = shadows(&browser, cx);
    set(
        &browser,
        cx,
        SettingsPatch::new().set("musicVisualizer", "glow"),
    );
    assert!(browser.bounds(cx, "music-visualizer-glow").is_some());
    assert!(browser.bounds(cx, "music-visualizer-lava").is_none());
    set(
        &browser,
        cx,
        SettingsPatch::new().set("musicVisualizer", "lava"),
    );
    assert!(browser.bounds(cx, "music-visualizer-glow").is_none());
    let layer = browser.drawn(cx, "music-visualizer-lava");
    let card = browser.drawn(cx, "sidebar-player");
    assert!((layer.top() - card.top()).abs() < crate::scale::px(1.0));
    assert!((layer.size.width - card.size.width).abs() < crate::scale::px(1.0));
    let lit = shadows(&browser, cx);
    assert_eq!(
        lit.len(),
        unlit.len() + LAVA_LIGHTS,
        "lava is a bounded set of soft lights"
    );
    let (reach, inset) = browser.update(cx, |_, window, _| {
        let scale = window.scale_factor();
        (
            Bounds::new(
                gpui::point(card.left(), card.top() - crate::scale::px(LAVA_REACH)),
                gpui::size(
                    card.size.width,
                    card.size.height + crate::scale::px(LAVA_REACH),
                ),
            )
            .scale(scale),
            crate::scale::px(ardia_theme::layout::sidebar::INSET).scale(scale),
        )
    });
    let drops: Vec<_> = lit
        .iter()
        .filter(|shadow| {
            !unlit
                .iter()
                .any(|old| old.bounds == shadow.bounds && old.color == shadow.color)
        })
        .collect();
    assert_eq!(drops.len(), LAVA_LIGHTS);
    let card_top = browser.update(cx, |_, window, _| card.top().scale(window.scale_factor()));
    for shadow in &drops {
        let mask = shadow.content_mask.bounds;
        assert!(
            shadow.bounds.top() >= reach.top() - ScaledPixels(0.5),
            "drops stay within reach of the card"
        );
        assert!(
            shadow.bounds.center().y >= card_top
                || mask.top() < reach.top() - ScaledPixels(8.0)
                    && mask.left() < reach.left() - ScaledPixels(0.5)
                    && mask.right() > reach.right() + ScaledPixels(0.5),
            "no straight cut through a drop at the card's edges"
        );
        assert!(
            mask.left() >= reach.left() - inset - ScaledPixels(0.5)
                && mask.right() <= reach.right() + inset + ScaledPixels(0.5),
            "lava stays inside the sidebar"
        );
    }
    assert!(
        drops
            .iter()
            .filter(|shadow| shadow.bounds.center().y < card_top)
            .count()
            >= LAVA_DROPS,
        "drops rise above the card"
    );
    browser
        .host
        .media_spectrum(&music)
        .expect("channel")
        .set_running(false, motion_clock::now());
    browser.redraw(cx);
    motion_clock::advance(Duration::from_millis(200));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "music-visualizer-lava").is_some());
    motion_clock::advance(Duration::from_millis(250));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "music-visualizer-lava").is_none());
    assert_eq!(shadows(&browser, cx).len(), unlit.len());
}

#[gpui::test]
fn track_wave_shows_only_with_the_setting_and_a_known_duration(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let (browser, _music) = playing_song(cx, Some(DURATION));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-player-wave").is_none());
    assert!(browser.bounds(cx, "sidebar-player-time").is_none());
    assert!(browser.bounds(cx, "sidebar-player-left").is_some());
    let plain_card = browser.drawn(cx, "sidebar-player");
    let plain_list = browser.drawn(cx, "sidebar-list");
    set(
        &browser,
        cx,
        SettingsPatch::new().set("playerTrackWave", true),
    );
    let wave = browser.drawn(cx, "sidebar-player-wave");
    let time = browser.drawn(cx, "sidebar-player-time");
    let card = browser.drawn(cx, "sidebar-player");
    let list = browser.drawn(cx, "sidebar-list");
    assert!(
        browser.bounds(cx, "sidebar-player-left").is_none(),
        "the time moves into the title row"
    );
    assert!((points(wave.size.height) - WAVE_HEIGHT).abs() < 0.5);
    assert!(wave.top() > time.bottom() - crate::scale::px(1.0));
    assert!(wave.bottom() < card.bottom());
    assert!(card.contains(&wave.center()));
    assert!((time.right() - wave.right()).abs() < crate::scale::px(1.0));
    assert!(
        points(card.right() - wave.right()) < 10.0,
        "nothing beside a playing waveform holds it short of the card's edge"
    );
    assert!((points(plain_card.size.height) - ROW_HEIGHT).abs() < 0.5);
    assert!((points(card.size.height) - (ROW_HEIGHT + WAVE_ROW)).abs() < 0.5);
    assert!(
        (points(plain_list.bottom() - list.bottom()) - WAVE_ROW).abs() < 0.5,
        "the tab list makes room for exactly the waveform row"
    );
    set(
        &browser,
        cx,
        SettingsPatch::new().set("playerTrackWave", false),
    );
    assert!(browser.bounds(cx, "sidebar-player-wave").is_none());
    assert_eq!(browser.drawn(cx, "sidebar-player"), plain_card);
    assert_eq!(browser.drawn(cx, "sidebar-list"), plain_list);
}

#[gpui::test]
fn track_wave_hides_for_live_streams_and_keeps_todays_layout(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let (browser, _music) = playing_song(cx, None);
    browser.redraw(cx);
    let plain_card = browser.drawn(cx, "sidebar-player");
    let plain_list = browser.drawn(cx, "sidebar-list");
    set(
        &browser,
        cx,
        SettingsPatch::new().set("playerTrackWave", true),
    );
    assert!(browser.bounds(cx, "sidebar-player-wave").is_none());
    assert!(browser.bounds(cx, "sidebar-player-time").is_none());
    assert_eq!(browser.drawn(cx, "sidebar-player"), plain_card);
    assert_eq!(browser.drawn(cx, "sidebar-list"), plain_list);
    assert!((points(plain_card.size.height) - ROW_HEIGHT).abs() < 0.5);
}

#[gpui::test]
fn opening_the_card_leaves_one_seek_bar_and_keeps_recording_the_track(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let (browser, music) = playing_song(cx, Some(DURATION));
    browser.redraw(cx);
    let hover = |browser: &Browser, cx: &mut TestAppContext, at: gpui::Point<Pixels>| {
        let mut visual = browser.visual(cx);
        visual.simulate_mouse_move(at, None, gpui::Modifiers::none());
        visual.run_until_parked();
        for _ in 0..40 {
            motion_clock::advance(Duration::from_millis(16));
            browser.redraw(cx);
        }
    };
    let away = gpui::point(crate::scale::px(900.0), crate::scale::px(300.0));
    let inside = browser.drawn(cx, "sidebar-player").center();
    hover(&browser, cx, inside);
    let plain = browser.drawn(cx, "sidebar-player");
    hover(&browser, cx, away);
    set(
        &browser,
        cx,
        SettingsPatch::new().set("playerTrackWave", true),
    );
    let resting = browser.drawn(cx, "sidebar-player");
    assert!(browser.bounds(cx, "sidebar-player-wave").is_some());
    let inside = browser.drawn(cx, "sidebar-player-wave").center();
    hover(&browser, cx, inside);
    assert!(browser.bounds(cx, "sidebar-player-wave").is_none());
    assert!(browser.bounds(cx, "sidebar-player-time").is_none());
    assert_eq!(
        browser.drawn(cx, "sidebar-player"),
        plain,
        "an open card is the same with and without the waveform"
    );
    feed(&browser, &music, 200);
    browser.redraw(cx);
    let key = TrackKey::of(&music, &song(Some(DURATION)));
    assert!(track_wave::with_book(|book| book.get(key).is_some()));
    hover(&browser, cx, away);
    assert!(browser.bounds(cx, "sidebar-player-wave").is_some());
    assert!(browser.bounds(cx, "sidebar-player-time").is_some());
    assert_eq!(browser.drawn(cx, "sidebar-player"), resting);
}

#[gpui::test]
fn track_wave_records_only_played_positions_while_audio_arrives(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let (browser, music) = playing_song(cx, Some(DURATION));
    let key = TrackKey::of(&music, &song(Some(DURATION)));
    assert!(track_wave::with_book(|book| book.get(key).is_none()));
    feed(&browser, &music, 220);
    let played = track_wave::TrackWave::slot((POSITION / DURATION) as f32);
    let wave = track_wave::with_book(|book| book.get(key).copied()).expect("the track records");
    assert_eq!(wave.recorded(), 1);
    assert!(wave.level(played).is_some_and(|level| level > 0.5));
    motion_clock::advance(Duration::from_secs(3));
    feed(&browser, &music, 40);
    let wave = track_wave::with_book(|book| book.get(key).copied()).expect("the track records");
    let later = track_wave::TrackWave::slot(((POSITION + 3.0) / DURATION) as f32);
    assert!(later > played);
    assert_eq!(wave.recorded(), 2);
    assert!(wave.level(later).is_some_and(|level| level < 0.5));
    assert!((later + 1..track_wave::SLOTS).all(|slot| wave.level(slot).is_none()));
}

#[gpui::test]
fn a_paused_waveform_keeps_its_playing_layout_and_leaves_play_to_the_open_card(
    cx: &mut TestAppContext,
) {
    let _clock = SteppedClock::start();
    let (browser, music) = playing_song(cx, Some(DURATION));
    set(
        &browser,
        cx,
        SettingsPatch::new().set("playerTrackWave", true),
    );
    let playing = browser.drawn(cx, "sidebar-player-wave");
    let running = browser.drawn(cx, "sidebar-player-time");
    let mut paused = song(Some(DURATION));
    paused.playback = crate::media::session::Playback::Paused;
    browser
        .host
        .set_now_playing(&music, Some(paused), crate::media::mini_player::now_ms());
    browser.redraw(cx);
    let card = browser.drawn(cx, "sidebar-player");
    let time = browser.drawn(cx, "sidebar-player-time");
    let wave = browser.drawn(cx, "sidebar-player-wave");
    assert_eq!(wave, playing);
    assert_eq!(time.right(), running.right());
    let key = format!("sidebar-player:{}:{}", browser.window, browser.profile());
    let small = leak(format!("{key}:play:false"));
    assert!(
        browser.bounds(cx, small).is_none(),
        "no play button beside a paused waveform"
    );
    let mut visual = browser.visual(cx);
    visual.simulate_mouse_move(card.center(), None, gpui::Modifiers::none());
    visual.run_until_parked();
    for _ in 0..40 {
        motion_clock::advance(Duration::from_millis(16));
        browser.redraw(cx);
        assert!(browser.bounds(cx, small).is_none());
    }
    browser.click(cx, leak(format!("{key}:play:true")));
    let toggled = HostCall::MediaAction {
        tab: music,
        action: MediaAction::Toggle,
    };
    assert!(
        browser.host.calls().contains(&toggled),
        "the open card still plays the track"
    );
}

fn wave_columns(
    browser: &Browser,
    cx: &mut TestAppContext,
) -> (Bounds<Pixels>, Vec<Bounds<ScaledPixels>>, f32) {
    let wave = browser.drawn(cx, "sidebar-player-wave");
    let columns = quads_in(browser, cx, wave);
    let scale = browser.update(cx, |_, window, _| window.scale_factor());
    (wave, columns, scale)
}

fn near_head_height(browser: &Browser, cx: &mut TestAppContext) -> f32 {
    let (wave, columns, scale) = wave_columns(browser, cx);
    let near = wave.left() + wave.size.width * ((POSITION / DURATION) as f32 - 0.025);
    column_at(&columns, ScaledPixels(f32::from(near) * scale))
        .size
        .height
        .0
        / scale
        / crate::scale::current()
}

fn playhead_side(browser: &Browser, cx: &mut TestAppContext) -> f32 {
    let (wave, columns, scale) = wave_columns(browser, cx);
    let head = ScaledPixels(
        f32::from(wave.left() + wave.size.width * (POSITION / DURATION) as f32) * scale,
    );
    columns
        .iter()
        .filter(|bounds| {
            bounds.left() <= head
                && bounds.right() >= head
                && (bounds.size.width.0 - bounds.size.height.0).abs() < 0.5
                && bounds.size.width.0 > 3.0 * scale
        })
        .map(|bounds| bounds.size.width.0 / scale / crate::scale::current())
        .next()
        .expect("the playhead dot is drawn")
}

#[gpui::test]
fn track_wave_mixes_live_audio_near_the_playhead_and_pulses_with_bass(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    let (browser, music) = playing_song(cx, Some(DURATION));
    set(
        &browser,
        cx,
        SettingsPatch::new().set("playerTrackWave", true),
    );
    let quiet = near_head_height(&browser, cx);
    let resting = playhead_side(&browser, cx);
    assert!(quiet <= 2.0 + 0.1, "unrecorded track is a flat baseline");
    for _ in 0..8 {
        feed(&browser, &music, 230);
        browser.redraw(cx);
        motion_clock::advance(Duration::from_millis(16));
    }
    feed(&browser, &music, 230);
    browser.redraw(cx);
    assert!(near_head_height(&browser, cx) > WAVE_HEIGHT * 0.25);
    let pulsing = playhead_side(&browser, cx);
    assert!(pulsing > resting + 0.5, "the playhead swells with bass");
}

#[gpui::test]
fn track_wave_with_reduce_motion_still_draws_without_pulse_or_live_region(cx: &mut TestAppContext) {
    let _clock = SteppedClock::start();
    cx.update(|cx| cx.set_reduce_motion(true));
    let (browser, music) = playing_song(cx, Some(DURATION));
    set(
        &browser,
        cx,
        SettingsPatch::new().set("playerTrackWave", true),
    );
    let resting = playhead_side(&browser, cx);
    for _ in 0..8 {
        feed(&browser, &music, 230);
        browser.redraw(cx);
        motion_clock::advance(Duration::from_millis(16));
    }
    feed(&browser, &music, 230);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-player-wave").is_some());
    assert!(near_head_height(&browser, cx) <= 2.0 + 0.1);
    assert_eq!(playhead_side(&browser, cx), resting, "no pulse");
    cx.update(|cx| cx.set_reduce_motion(false));
}
