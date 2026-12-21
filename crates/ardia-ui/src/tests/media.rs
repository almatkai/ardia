use ardia_state::model::TabPin;
use ardia_state::{Action, ProfileId, TabId};
use gpui::TestAppContext;

use super::support::leak;
use super::support::{InWindow, MacGlass};
use crate::media::session::{MediaAction, NowPlaying};
use crate::media::visualizer::sparks::CAPACITY;
use crate::media::visualizer::styles::{DOT_COLUMNS, MAX_STRIPS, SEGMENTS};
use crate::mock::HostCall;
use crate::tests::support::Browser;
use crate::{HostCommand, UiHost};

fn playing() -> NowPlaying {
    NowPlaying::sanitized(&serde_json::json!({
        "title": "A Song",
        "artist": "A Band",
        "playbackState": "playing",
        "position": 30.0,
        "duration": 240.0,
        "playbackRate": 1.0,
        "timestamp": crate::media::mini_player::now_ms(),
        "actions": ["play", "pause"],
        "controllable": true,
    }))
    .expect("a report")
}

fn visualizer_song(cx: &mut TestAppContext) -> (Browser, TabId) {
    let browser = Browser::open(cx);
    let front = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/visualizer");
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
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

#[gpui::test]
fn music_visualizer_is_empty_with_every_setting_off(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    let (browser, music) = visualizer_song(cx);
    let channel = browser.host.media_spectrum(&music).unwrap();
    let now = crate::sidebar::motion_clock::now();
    channel.set_running(true, now);
    channel.note(&serde_json::json!({"b": vec![220; 32]}), now);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-player").is_some());
    assert!(browser.bounds(cx, "music-visualizer-glow").is_none());
    assert!(browser.bounds(cx, "playing-tab-equalizer").is_none());
    assert!(browser.bounds(cx, "playing-tab-tint").is_none());
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("musicVisualizer", "glow"),
    );
    browser.redraw(cx);
    assert!(
        browser.bounds(cx, "music-visualizer-glow").is_some(),
        "the off-state assertion has a live positive control"
    );
}

#[gpui::test]
fn music_visualizer_frames_light_the_card_then_fade_and_stop(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    let (browser, music) = visualizer_song(cx);
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("musicVisualizer", "glow"),
    );
    browser.redraw(cx);
    assert!(browser.bounds(cx, "music-visualizer-glow").is_none());
    let channel = browser.host.media_spectrum(&music).unwrap();
    let now = crate::sidebar::motion_clock::now();
    channel.set_running(true, now);
    channel.note(&serde_json::json!({"b": vec![200; 32]}), now);
    browser.redraw(cx);
    let glow = browser.drawn(cx, "music-visualizer-glow");
    let card = browser.drawn(cx, "sidebar-player");
    assert!((glow.top() - card.top()).abs() < crate::scale::px(1.0));
    assert!((glow.size.width - card.size.width).abs() < crate::scale::px(1.0));
    crate::sidebar::motion_clock::advance(std::time::Duration::from_secs(2));
    browser.redraw(cx);
    for _ in 0..4 {
        cx.run_until_parked();
    }
    let before = browser.update(cx, |view, _, cx| view.pane_render_counts(cx));
    let host_revision = browser.host.signal().revision();
    channel.note(
        &serde_json::json!({"b": vec![120; 32]}),
        crate::sidebar::motion_clock::now(),
    );
    cx.run_until_parked();
    let after = browser.update(cx, |view, _, cx| view.pane_render_counts(cx));
    assert_eq!(
        after[0].1, before[0].1,
        "audio frames never rebuild tab-list parts"
    );
    assert_eq!(
        after[1..],
        before[1..],
        "audio frames never redraw the page or strip panes"
    );
    assert_eq!(
        browser.host.signal().revision(),
        host_revision,
        "only the per-tab visualizer signal changes"
    );
    channel.set_running(false, now);
    browser.redraw(cx);
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(200));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "music-visualizer-glow").is_some());
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(250));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "music-visualizer-glow").is_none());
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("sidebarMediaControls", false),
    );
    channel.set_running(true, crate::sidebar::motion_clock::now());
    channel.note(
        &serde_json::json!({"b": vec![200; 32]}),
        crate::sidebar::motion_clock::now(),
    );
    browser.redraw(cx);
    assert!(browser.bounds(cx, "music-visualizer-glow").is_none());
}

#[gpui::test]
fn music_visualizer_equalizer_replaces_only_the_unmuted_playing_speaker_when_enabled(
    cx: &mut TestAppContext,
) {
    let _clock = super::support::SteppedClock::start();
    let (browser, music) = visualizer_song(cx);
    let channel = browser.host.media_spectrum(&music).unwrap();
    let now = crate::sidebar::motion_clock::now();
    channel.set_running(true, now);
    channel.note(&serde_json::json!({"b": vec![180; 32]}), now);
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new()
            .set("playingTabEqualizer", true)
            .set("sidebarMediaControls", false),
    );
    browser.redraw(cx);
    assert!(browser.bounds(cx, "playing-tab-equalizer").is_some());
    assert!(browser.bounds(cx, "media-speaker-glyph").is_none());
    assert!(browser.bounds(cx, "playing-tab-tint").is_some());
    assert!(browser.bounds(cx, "sidebar-player").is_none());
    let bars = browser.drawn(cx, "playing-tab-equalizer");
    let mut visual = gpui::VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(bars.center(), None, gpui::Modifiers::none());
    visual.run_until_parked();
    browser.redraw(cx);
    assert!(
        browser.bounds(cx, "playing-tab-equalizer").is_none(),
        "the pointer on the row brings the mute icon back"
    );
    assert!(browser.bounds(cx, "media-speaker-glyph").is_some());
    let mut visual = gpui::VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(
        bars.center() + gpui::point(gpui::px(500.0), gpui::px(200.0)),
        None,
        gpui::Modifiers::none(),
    );
    visual.run_until_parked();
    browser.redraw(cx);
    assert!(browser.bounds(cx, "playing-tab-equalizer").is_some());
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("playingTabEqualizer", false),
    );
    browser.redraw(cx);
    assert!(browser.bounds(cx, "playing-tab-equalizer").is_none());
    assert!(browser.bounds(cx, "media-speaker-glyph").is_some());
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("playingTabEqualizer", true),
    );
    browser.act(
        cx,
        Action::SetMuted {
            tab: music,
            muted: true,
        },
    );
    browser.redraw(cx);
    assert!(
        browser.bounds(cx, "playing-tab-equalizer").is_none(),
        "mute retains its normal slash icon and control"
    );
}

#[gpui::test]
fn music_visualizer_reduce_motion_draws_a_static_tint(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    cx.update(|cx| cx.set_reduce_motion(true));
    let (browser, music) = visualizer_song(cx);
    let shadows = |window: &gpui::Window| {
        window
            .rendered_scene()
            .flatten_groups()
            .shadows
            .into_iter()
            .map(|shadow| (shadow.bounds, shadow.color, shadow.blur_radius))
            .collect::<Vec<_>>()
    };
    browser.redraw(cx);
    let unlit = browser.update(cx, |_, window, _| shadows(window)).len();
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("musicVisualizer", "glow"),
    );
    let channel = browser.host.media_spectrum(&music).unwrap();
    let now = crate::sidebar::motion_clock::now();
    channel.set_running(true, now);
    channel.note(&serde_json::json!({"b": vec![180; 32]}), now);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "music-visualizer-glow").is_some());
    let before = browser.update(cx, |_, window, _| shadows(window));
    assert_eq!(
        before.len(),
        unlit + 7,
        "the static tint is seven real painted lights"
    );
    crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(100));
    channel.note(
        &serde_json::json!({"b": vec![30; 32]}),
        crate::sidebar::motion_clock::now(),
    );
    browser.redraw(cx);
    assert_eq!(browser.update(cx, |_, window, _| shadows(window)), before);
    cx.update(|cx| cx.set_reduce_motion(false));
}

const RISING_STYLES: [(&str, &str); 4] = [
    ("dots", "music-visualizer-dots"),
    ("breathing", "music-visualizer-breathing"),
    ("sparks", "music-visualizer-sparks"),
    ("beam", "music-visualizer-beam"),
];

#[derive(Clone, Debug, PartialEq)]
struct Lit {
    bounds: gpui::Bounds<gpui::ScaledPixels>,
    mask: gpui::Bounds<gpui::ScaledPixels>,
    background: gpui::Background,
    round: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Lights {
    quads: Vec<Lit>,
    shadows: Vec<(gpui::Bounds<gpui::ScaledPixels>, gpui::Hsla)>,
}

impl Lights {
    fn painted(browser: &Browser, cx: &mut TestAppContext) -> Self {
        browser.update(cx, |_, window, _| {
            let scene = window.rendered_scene().flatten_groups();
            Self {
                quads: scene
                    .quads
                    .into_iter()
                    .map(|quad| Lit {
                        bounds: quad.bounds,
                        mask: quad.content_mask.bounds,
                        background: quad.background,
                        round: quad.corner_radii.top_left.0 > 0.0,
                    })
                    .collect(),
                shadows: scene
                    .shadows
                    .into_iter()
                    .map(|shadow| (shadow.shape_bounds, shadow.color))
                    .collect(),
            }
        })
    }

    fn beyond(mut self, unlit: &Self) -> Self {
        self.quads.retain(|quad| !unlit.quads.contains(quad));
        self.shadows
            .retain(|shadow| !unlit.shadows.contains(shadow));
        self
    }

    fn len(&self) -> usize {
        self.quads.len() + self.shadows.len()
    }
}

struct Playback {
    browser: Browser,
    channel: std::sync::Arc<crate::media::visualizer::spectrum::SpectrumChannel>,
    unlit: Lights,
}

impl Playback {
    fn start(cx: &mut TestAppContext, style: &str) -> Self {
        let (browser, music) = visualizer_song(cx);
        let channel = browser.host.media_spectrum(&music).unwrap();
        for _ in 0..4 {
            crate::sidebar::motion_clock::advance(std::time::Duration::from_secs(1));
            browser.redraw(cx);
        }
        let unlit = Lights::painted(&browser, cx);
        browser.patch(
            cx,
            ardia_state::settings::SettingsPatch::new().set("musicVisualizer", style),
        );
        browser.redraw(cx);
        assert_eq!(
            Lights::painted(&browser, cx).beyond(&unlit).len(),
            0,
            "{style} is dark before any audio arrives"
        );
        channel.set_running(true, crate::sidebar::motion_clock::now());
        Self {
            browser,
            channel,
            unlit,
        }
    }

    fn hear(&self, cx: &mut TestAppContext, bands: &[u8; 32], millis: u64) -> Lights {
        for _ in 0..millis / 25 {
            crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(25));
            self.channel.note(
                &serde_json::json!({"b": bands.to_vec()}),
                crate::sidebar::motion_clock::now(),
            );
            self.browser.redraw(cx);
        }
        self.lights(cx)
    }

    fn lights(&self, cx: &mut TestAppContext) -> Lights {
        Lights::painted(&self.browser, cx).beyond(&self.unlit)
    }

    fn scale(&self, cx: &mut TestAppContext) -> f32 {
        self.browser
            .update(cx, |_, window, _| window.scale_factor())
    }
}

#[gpui::test]
fn music_visualizer_rising_styles_paint_in_the_sidebar_then_fade_and_stop(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    for (style, selector) in RISING_STYLES {
        let song = Playback::start(cx, style);
        let lit = song.hear(cx, &[200; 32], 300);
        assert!(lit.quads.len() > 14, "{style} paints {}", lit.quads.len());
        assert!(
            lit.len() <= MAX_STRIPS * SEGMENTS + 7 + 2 * CAPACITY,
            "{style} stays bounded at {}",
            lit.len()
        );
        assert!(song.browser.bounds(cx, selector).is_some());
        let scale = song.scale(cx);
        let card = song.browser.drawn(cx, "sidebar-player").scale(scale);
        let pages = song.browser.drawn(cx, "sidebar-pages").scale(scale);
        for quad in &lit.quads {
            let shown = quad.bounds.intersect(&quad.mask);
            assert!(
                shown.left() >= pages.left()
                    && shown.right() <= pages.right()
                    && shown.top() >= pages.top(),
                "{style} drew {shown:?} outside {pages:?}"
            );
        }
        assert!(
            lit.quads
                .iter()
                .any(|quad| quad.bounds.bottom() < card.top()),
            "{style} rises above the card"
        );
        let everything = Lights::painted(&song.browser, cx);
        let first = |found: &dyn Fn(&Lit) -> bool| everything.quads.iter().position(found).unwrap();
        let light = first(&|quad| *quad == lit.quads[0]);
        assert!(
            everything.quads[light..]
                .iter()
                .any(|quad| song.unlit.quads.contains(quad)),
            "{style} is painted before the content it sits behind"
        );
        song.channel
            .set_running(false, crate::sidebar::motion_clock::now());
        song.browser.redraw(cx);
        crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(200));
        song.browser.redraw(cx);
        assert!(song.lights(cx).len() > 0, "{style} is still fading");
        crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(250));
        song.browser.redraw(cx);
        assert!(song.browser.bounds(cx, selector).is_none());
        assert_eq!(song.lights(cx).len(), 0, "{style} stops after its fade");
    }
}

#[gpui::test]
fn music_visualizer_off_paints_nothing_where_every_rising_style_would(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    for (style, _) in RISING_STYLES {
        let song = Playback::start(cx, style);
        assert!(song.hear(cx, &[220; 32], 200).len() > 0);
        song.browser.patch(
            cx,
            ardia_state::settings::SettingsPatch::new().set("musicVisualizer", "off"),
        );
        assert_eq!(song.hear(cx, &[220; 32], 200).len(), 0);
    }
}

#[gpui::test]
fn music_visualizer_dots_fade_with_height_over_fourteen_columns(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    let song = Playback::start(cx, "dots");
    let lit = song.hear(cx, &[128; 32], 1000);
    let mut columns: std::collections::BTreeMap<i32, Vec<(f32, f32)>> = Default::default();
    for quad in &lit.quads {
        assert!(quad.round);
        columns
            .entry(quad.bounds.left().0 as i32)
            .or_default()
            .push((
                quad.bounds.top().0,
                quad.background.as_solid().expect("a flat dot").a,
            ));
    }
    assert_eq!(columns.len(), DOT_COLUMNS);
    for dots in columns.values_mut() {
        assert_eq!(dots.len(), 12);
        dots.sort_by(|a, b| b.0.total_cmp(&a.0));
        assert!((dots[0].1 - 0.85).abs() < 0.01);
        assert!(
            dots.windows(2).all(|pair| pair[1].1 < pair[0].1),
            "each dot is fainter than the one under it: {dots:?}"
        );
    }
    let quiet = song.hear(cx, &[26; 32], 400);
    let brightest = quiet
        .quads
        .iter()
        .min_by(|a, b| a.bounds.top().0.total_cmp(&b.bounds.top().0))
        .unwrap();
    let column = |quad: &Lit| quad.bounds.left();
    let under = quiet
        .quads
        .iter()
        .find(|quad| column(quad) == column(brightest) && *quad != brightest)
        .unwrap();
    assert!(
        brightest.background.as_solid().unwrap().l > under.background.as_solid().unwrap().l + 0.05,
        "a lighter peak dot hangs above the fallen column"
    );
}

#[gpui::test]
fn music_visualizer_light_stays_in_place_while_the_player_opens_over_it(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    let song = Playback::start(cx, "dots");
    let dots = |lights: Lights, top: f32| {
        lights
            .quads
            .into_iter()
            .filter(|quad| quad.round && quad.bounds.size.width.0 < 20.0)
            .map(|quad| (quad.bounds.left().0 as i32, quad.bounds.top().0 as i32))
            .filter(|(_, y)| (*y as f32) < top)
            .collect::<std::collections::BTreeSet<_>>()
    };
    let scale = song.scale(cx);
    let resting = dots(song.hear(cx, &[128; 32], 1000), f32::MAX);
    let card = song.browser.drawn(cx, "sidebar-player");
    let mut visual = gpui::VisualTestContext::from_window(song.browser.handle.into(), cx);
    visual.simulate_mouse_move(card.center(), None, gpui::Modifiers::none());
    visual.run_until_parked();
    let lights = song.hear(cx, &[128; 32], 1000);
    let open = song.browser.drawn(cx, "sidebar-player");
    let top = f32::from(open.top()) * scale;
    assert!(open.top() < card.top() - gpui::px(40.0), "the card is open");
    let behind = lights.quads.iter().filter(|quad| {
        let at = (quad.bounds.left().0 as i32, quad.bounds.top().0 as i32);
        quad.round && resting.contains(&at)
    });
    for quad in behind {
        let shown = quad.bounds.intersect(&quad.mask);
        assert!(
            shown.is_empty() || shown.bottom().0 <= top + 1.0,
            "a dot shows through the open card"
        );
    }
    let above = dots(lights, top - 20.0);
    assert!(!above.is_empty());
    assert!(above.is_subset(&resting), "opening the card moved the dots");
}

#[gpui::test]
fn music_visualizer_sparks_rise_from_highs_and_stay_under_the_cap(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    let song = Playback::start(cx, "sparks");
    let mut bass = [0; 32];
    bass[..12].fill(255);
    let quiet = song.hear(cx, &bass, 1000);
    let sparks = |lights: &Lights| lights.quads.iter().filter(|quad| quad.round).count();
    assert_eq!(sparks(&quiet), 0, "bass alone throws no sparks");
    let loud = song.hear(cx, &[255; 32], 5000);
    assert!(
        (40..=64).contains(&sparks(&loud)),
        "{} sparks",
        sparks(&loud)
    );
}

#[gpui::test]
fn music_visualizer_beam_light_moves_across_the_sidebar(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    let song = Playback::start(cx, "beam");
    let tallest = |lights: &Lights| {
        lights
            .quads
            .iter()
            .min_by(|a, b| a.bounds.top().0.total_cmp(&b.bounds.top().0))
            .unwrap()
            .bounds
    };
    let early = tallest(&song.hear(cx, &[150; 32], 500));
    let later = tallest(&song.hear(cx, &[150; 32], 2500));
    let scale = song.scale(cx);
    assert!(
        later.left().0 > early.left().0 + 30.0 * scale,
        "the beam went from {early:?} to {later:?}"
    );
}

#[gpui::test]
fn music_visualizer_rising_styles_breathe_gently_without_audio_access(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    for (style, _) in RISING_STYLES {
        let song = Playback::start(cx, style);
        let height = |lights: &Lights, floor: f32| {
            lights
                .quads
                .iter()
                .map(|quad| floor - quad.bounds.top().0)
                .fold(0.0, f32::max)
        };
        song.channel.note(
            &serde_json::json!({"unavailable": "protected-media"}),
            crate::sidebar::motion_clock::now(),
        );
        for _ in 0..40 {
            crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(25));
            song.browser.redraw(cx);
        }
        let lit = song.lights(cx);
        let scale = song.scale(cx);
        let floor = song
            .browser
            .drawn(cx, "sidebar-player")
            .scale(scale)
            .top()
            .0;
        let gentle = height(&lit, floor);
        assert!(gentle > 0.0 && gentle < 130.0 * scale, "{style}: {gentle}");
        if style == "sparks" {
            assert!(lit.quads.iter().all(|quad| !quad.round));
        }
        let loud = height(&song.hear(cx, &[230; 32], 400), floor);
        assert!(loud > gentle * 1.5, "{style}: {loud} against {gentle}");
    }
}

#[gpui::test]
fn music_visualizer_reduce_motion_keeps_every_rising_style_static(cx: &mut TestAppContext) {
    let _clock = super::support::SteppedClock::start();
    cx.update(|cx| cx.set_reduce_motion(true));
    for (style, selector) in RISING_STYLES {
        let song = Playback::start(cx, style);
        let first = song.hear(cx, &[180; 32], 25);
        assert!(song.browser.bounds(cx, selector).is_some());
        assert_eq!(first.quads.len(), 0, "{style} draws no moving light");
        assert_eq!(first.shadows.len(), 7, "{style} is the static card tint");
        assert_eq!(song.hear(cx, &[40; 32], 1000), first, "{style} never moves");
    }
    cx.update(|cx| cx.set_reduce_motion(false));
}

#[gpui::test]
fn leaving_a_playing_tab_shows_the_sidebar_player_and_going_back_ends_it(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.activate_tab(cx, &music);
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.redraw(cx);
    assert!(
        browser.bounds(cx, "sidebar-player").is_none(),
        "no player for the shown tab"
    );

    browser.activate_tab(cx, &first);
    browser.redraw(cx);
    assert!(
        browser.bounds(cx, "sidebar-player").is_some(),
        "the hidden playing tab gets a player"
    );

    browser.click(cx, "sidebar-player-row");
    assert_eq!(browser.active(), music, "the row goes back to the tab");
    browser.redraw(cx);
    assert!(
        browser.bounds(cx, "sidebar-player").is_none(),
        "going back ends the player"
    );
    assert!(
        !browser
            .host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::MediaAction { .. })),
        "going back never touches playback"
    );
}

#[gpui::test]
fn the_sidebar_player_has_room_above_it_with_new_tab_at_the_top(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("newTabButtonPosition", "top"),
    );
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    for n in 0..20 {
        browser.new_tab(cx, &format!("https://example.com/{n}"));
    }
    browser.activate_tab(cx, &music);
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.activate_tab(cx, &first);
    browser.redraw(cx);

    let list = browser.drawn(cx, "sidebar-list");
    let card = browser.drawn(cx, "sidebar-player");
    let gap = crate::scale::points(card.top() - list.bottom());
    assert!((gap - crate::media::sidebar_player::SLOT_PAD).abs() < 0.5);
}

#[gpui::test]
fn dismissing_the_player_hides_it_without_pausing(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.activate_tab(cx, &music);
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.activate_tab(cx, &first);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-player").is_some());

    browser.host.send(HostCommand::DismissPlayer(music.clone()));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-player").is_none());
    assert!(
        browser
            .host
            .media_session(&music)
            .is_some_and(|s| s.now.is_playing())
    );
    assert!(
        !browser
            .host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::MediaAction { .. })),
        "dismissing never pauses"
    );
}

#[gpui::test]
fn a_tab_left_paused_gets_no_player(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.activate_tab(cx, &music);
    let now = crate::media::mini_player::now_ms();
    browser.host.set_now_playing(&music, Some(playing()), now);
    let mut paused = playing();
    paused.playback = crate::media::session::Playback::Paused;
    browser.host.set_now_playing(&music, Some(paused), now);
    browser.activate_tab(cx, &first);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-player").is_none());
}

fn ready(state: &str, controllable: bool) -> NowPlaying {
    NowPlaying::sanitized(&serde_json::json!({
        "title": "Preloaded clip",
        "playbackState": state,
        "position": 0.0,
        "duration": 138.0,
        "playbackRate": 1.0,
        "timestamp": crate::media::mini_player::now_ms(),
        "actions": ["play", "pause"],
        "controllable": controllable,
    }))
    .expect("a report")
}

#[gpui::test]
fn a_pinned_tabs_hover_card_shows_the_player_only_once_its_media_has_played(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let clip = browser.new_tab(cx, "https://video.example.com/clip");
    browser.set_pin(cx, &clip, Some(TabPin::TILE));
    let now = crate::media::mini_player::now_ms();
    browser
        .host
        .set_now_playing(&clip, Some(ready("paused", true)), now);
    assert!(
        !browser.host.shows_mini_player(&clip),
        "a preloaded clip is no player"
    );
    assert!(browser.host.hover_player_waits_for_playback(&clip));
    browser
        .host
        .set_now_playing(&clip, Some(ready("playing", true)), now + 1.0);
    assert!(browser.host.shows_mini_player(&clip));
    assert!(!browser.host.hover_player_waits_for_playback(&clip));
    browser
        .host
        .set_now_playing(&clip, Some(ready("paused", true)), now + 2.0);
    assert!(
        browser.host.shows_mini_player(&clip),
        "paused after playing keeps its controls"
    );
    browser.host.set_now_playing(&clip, None, now + 3.0);
    browser
        .host
        .set_now_playing(&clip, Some(ready("playing", false)), now + 4.0);
    browser
        .host
        .set_now_playing(&clip, Some(ready("paused", true)), now + 5.0);
    assert!(
        !browser.host.shows_mini_player(&clip),
        "a sound that was never controllable is no playback"
    );
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("sidebarMediaControls", false),
    );
    assert!(!browser.host.hover_player_waits_for_playback(&clip));
}

#[gpui::test]
fn only_pinned_tabs_with_media_controls_get_the_mini_player(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    assert!(!browser.host.shows_mini_player(&music));
    browser.set_pin(cx, &music, Some(TabPin::TILE));
    assert!(browser.host.shows_mini_player(&music));
    browser
        .host
        .send(HostCommand::Media(music.clone(), MediaAction::Toggle));
    assert!(browser.host.calls().contains(&HostCall::MediaAction {
        tab: music,
        action: MediaAction::Toggle,
    }));
}

fn display_request() -> crate::media::share::DisplayRequest {
    crate::media::share::DisplayRequest {
        id: "req-1".into(),
        origin: "https://meet.example".into(),
        frame_origin: "https://meet.example".into(),
        audio: Some(crate::media::share::AudioOffer {
            tab: true,
            screen: false,
            window: None,
        }),
        controller: false,
    }
}

#[gpui::test]
fn a_page_asking_to_share_shows_the_picker_and_cancel_refuses(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.host.set_display_request(&tab, display_request());
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-picker").is_some());
    browser.click(cx, "share-cancel");
    assert!(browser.host.calls().contains(&HostCall::AnswerDisplay {
        tab,
        source: None,
        audio: false,
    }));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-picker").is_none());
}

#[gpui::test]
fn a_shared_tab_shows_the_share_bar_until_dismissed(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    let capturer = browser.new_tab(cx, "https://meet.example/room");
    browser.activate_tab(cx, &tab);
    let share = crate::media::share::TabShare {
        id: 1,
        switchable: true,
        captured: tab.clone(),
        origin: "https://meet.example".into(),
        dismissed: Default::default(),
    };
    browser.host.set_share_bar(&tab, &capturer, share.clone());
    for _ in 0..3 {
        browser.redraw(cx);
    }
    assert!(browser.bounds(cx, "share-bar").is_some());
    browser
        .host
        .screen_share_command(crate::host::ScreenShareCommand::DismissBar {
            capturer: capturer.clone(),
            share,
            tab: tab.clone(),
        });
    browser.redraw(cx);
    std::thread::sleep(std::time::Duration::from_millis(200));
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-bar").is_none());
    assert!(
        badge_on(&browser, cx, &tab),
        "dismissing the bar keeps the share going"
    );
    assert!(badge_on(&browser, cx, &capturer));
}

#[gpui::test]
fn a_capture_badge_hides_the_peek_mark_it_would_share_a_corner_with(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let shared = browser.active();
    let capturer = browser.new_tab(cx, "https://meet.example/room");
    let mark: &'static str = Box::leak(format!("peek-mark:{}", capturer.as_str()).into_boxed_str());
    browser.open_peek(cx, "https://peek.example/page", Some(capturer.clone()));
    assert!(browser.bounds(cx, mark).is_some());
    share_into(&browser, cx, &shared, &capturer);
    assert!(badge_on(&browser, cx, &capturer));
    assert!(browser.bounds(cx, mark).is_none());
}

#[gpui::test]
fn a_capture_badge_hides_the_engine_mark_it_would_share_a_corner_with(cx: &mut TestAppContext) {
    let browser = Browser::open_with(cx, |host| host.set_webkit(true, false, false));
    let shared = browser.active();
    let capturer = browser.new_tab(cx, "https://app.example/call");
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set(
            "websiteEngines",
            serde_json::json!({ "https://app.example": "webkit" }),
        ),
    );
    browser.redraw(cx);
    assert!(browser.bounds(cx, "engine-mark:safari").is_some());
    share_into(&browser, cx, &shared, &capturer);
    assert!(badge_on(&browser, cx, &capturer));
    assert!(browser.bounds(cx, "engine-mark:safari").is_none());
}

fn share_into(
    browser: &Browser,
    cx: &mut TestAppContext,
    shared: &ardia_state::TabId,
    capturer: &ardia_state::TabId,
) {
    browser.host.set_share_bar(
        shared,
        capturer,
        crate::media::share::TabShare {
            id: 1,
            switchable: true,
            captured: shared.clone(),
            origin: "https://meet.example".into(),
            dismissed: Default::default(),
        },
    );
    for _ in 0..3 {
        browser.redraw(cx);
    }
}

fn badge_on(browser: &Browser, cx: &mut TestAppContext, tab: &ardia_state::TabId) -> bool {
    let selector: &'static str =
        Box::leak(format!("capture-badge:{}", tab.as_str()).into_boxed_str());
    browser.bounds(cx, selector).is_some()
}

#[gpui::test]
fn the_shared_tab_and_the_tab_sharing_it_carry_the_screen_share_badge_in_the_sidebar(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let shared = browser.active();
    let capturer = browser.new_tab(cx, "https://meet.example/room");
    let bystander = browser.new_tab(cx, "https://news.example/");
    browser.activate_tab(cx, &shared);
    share_into(&browser, cx, &shared, &capturer);
    assert!(badge_on(&browser, cx, &shared));
    assert!(badge_on(&browser, cx, &capturer));
    assert!(!badge_on(&browser, cx, &bystander));
}

#[gpui::test]
fn a_pinned_tile_being_shared_carries_the_screen_share_badge(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let shared = browser.new_tab(cx, "https://docs.example/");
    browser.set_pin(cx, &shared, Some(TabPin::TILE));
    let capturer = browser.new_tab(cx, "https://meet.example/room");
    share_into(&browser, cx, &shared, &capturer);
    assert!(badge_on(&browser, cx, &shared));
}

#[gpui::test]
fn the_share_bar_says_who_sees_what_on_one_line(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    let capturer = browser.new_tab(cx, "https://meet.example/room");
    browser.activate_tab(cx, &tab);
    share_into(&browser, cx, &tab, &capturer);
    std::thread::sleep(std::time::Duration::from_millis(200));
    browser.redraw(cx);
    let bar = browser.drawn(cx, "share-bar");
    let label = browser.drawn(cx, "share-bar-label");
    assert!(
        label.size.height < gpui::px(24.),
        "the label wraps onto several lines: {label:?}"
    );
    assert!(
        label.top() >= bar.top() && label.bottom() <= bar.bottom(),
        "{label:?} spills out of {bar:?}"
    );
}

#[gpui::test]
fn escape_refuses_the_share_request(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.host.set_display_request(&tab, display_request());
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-picker").is_some());
    browser.keys(cx, "escape");
    assert!(browser.host.calls().contains(&HostCall::AnswerDisplay {
        tab,
        source: None,
        audio: false,
    }));
}

#[gpui::test]
fn enter_shares_this_tab_which_is_picked_first(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.update_page(
        cx,
        &tab,
        ardia_state::PageUpdate {
            url: Some("https://example.com/docs/start".into()),
            ..Default::default()
        },
    );
    browser.host.set_display_request(&tab, display_request());
    browser.redraw(cx);
    browser.keys(cx, "enter");
    assert!(
        browser
            .host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::ShareTabWith { shared, .. } if *shared == tab))
    );
}

#[gpui::test]
fn a_webkit_page_asking_to_share_is_offered_no_tabs(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.update_page(
        cx,
        &tab,
        ardia_state::PageUpdate {
            url: Some("https://example.com/docs/start".into()),
            ..Default::default()
        },
    );
    browser.act(
        cx,
        Action::SetEngine {
            tab: tab.clone(),
            engine: Some(ardia_state::model::PageEngine::Webkit),
        },
    );
    browser.host.set_display_request(&tab, display_request());
    browser.redraw(cx);
    browser.keys(cx, "enter");
    assert!(
        !browser
            .host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::ShareTabWith { .. }))
    );
}

#[gpui::test]
fn the_share_picker_offers_no_webkit_tab_to_share(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let asking = browser.active();
    let chromium = browser.new_tab(cx, "https://docs.example/notes");
    let webkit = browser.new_tab(cx, "https://video.example/watch");
    for tab in [&asking, &chromium, &webkit] {
        browser.update_page(
            cx,
            tab,
            ardia_state::PageUpdate {
                url: Some(
                    browser
                        .state()
                        .tab(tab.as_str())
                        .map(|t| t.url.clone())
                        .filter(|url| url.starts_with("https:"))
                        .unwrap_or_else(|| "https://meet.example/room".into()),
                ),
                ..Default::default()
            },
        );
    }
    browser.act(
        cx,
        Action::SetEngine {
            tab: webkit.clone(),
            engine: Some(ardia_state::model::PageEngine::Webkit),
        },
    );
    browser.activate_tab(cx, &asking);
    browser.host.set_display_request(&asking, display_request());
    browser.redraw(cx);
    let card = |tab: &TabId| -> &'static str {
        Box::leak(format!("share-card:tab:{tab}").into_boxed_str())
    };
    assert!(browser.bounds(cx, "share-picker").is_some());
    assert!(browser.bounds(cx, card(&asking)).is_some());
    assert!(browser.bounds(cx, card(&chromium)).is_some());
    assert!(
        browser.bounds(cx, card(&webkit)).is_none(),
        "a tab whose page is in WebKit can't be captured, so it gets no card"
    );
}

fn click_share_segment(browser: &Browser, cx: &mut TestAppContext, index: usize) {
    let strip = browser.drawn(cx, "share-segments");
    let third = strip.size.width / 3.0;
    let point = gpui::point(
        strip.origin.x + third * (index as f32 + 0.5),
        strip.center().y,
    );
    browser.click_at(cx, point);
}

#[gpui::test]
fn native_display_picker_offers_window_and_screen_cards_without_screen_recording(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.host.set_native_display_picker(true);
    let mut request = display_request();
    request.audio = Some(crate::media::share::AudioOffer {
        tab: true,
        screen: true,
        window: Some("application".into()),
    });
    browser.host.set_display_request(&tab, request.clone());
    browser.redraw(cx);

    click_share_segment(&browser, cx, 1);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-card:window:pick").is_some());
    assert!(browser.bounds(cx, "share-open-settings").is_none());
    assert_eq!(browser.host.display_sources_calls(), 0);
    assert_eq!(browser.host.display_thumbnails_calls(), 0);
    browser.keys(cx, "enter");
    assert!(browser.host.calls().contains(&HostCall::AnswerDisplay {
        tab: tab.clone(),
        source: Some(crate::media::share::NATIVE_WINDOW_PICK.into()),
        audio: false,
    }));

    request.id = "req-2".into();
    browser.host.set_display_request(&tab, request);
    browser.redraw(cx);
    click_share_segment(&browser, cx, 2);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-card:screen:pick").is_some());
    assert!(browser.bounds(cx, "share-open-settings").is_none());
    assert_eq!(browser.host.display_sources_calls(), 0);
    assert_eq!(browser.host.display_thumbnails_calls(), 0);
    browser.keys(cx, "enter");
    assert!(browser.host.calls().contains(&HostCall::AnswerDisplay {
        tab,
        source: Some(crate::media::share::NATIVE_SCREEN_PICK.into()),
        audio: false,
    }));
}

#[gpui::test]
fn without_native_display_picker_windows_and_screen_show_permission_notice(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    browser.host.set_native_display_picker(false);
    browser.host.set_display_request(&tab, display_request());
    browser.redraw(cx);

    click_share_segment(&browser, cx, 1);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-open-settings").is_some());
    assert!(browser.bounds(cx, "share-card:window:pick").is_none());

    click_share_segment(&browser, cx, 2);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "share-open-settings").is_some());
    assert!(browser.bounds(cx, "share-card:screen:pick").is_none());
}

fn scratch_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ardia-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn drop_paths(cx: &mut TestAppContext, paths: &[std::path::PathBuf]) -> Vec<String> {
    let browser = Browser::open(cx);
    let mut visual = gpui::VisualTestContext::from_window(browser.handle.into(), cx);
    let at = gpui::point(gpui::px(600.), gpui::px(400.));
    let paths = gpui::ExternalPaths(paths.iter().cloned().collect());
    visual.simulate_event(gpui::FileDropEvent::Entered {
        position: at,
        paths,
    });
    visual.simulate_event(gpui::FileDropEvent::Pending { position: at });
    visual.simulate_event(gpui::FileDropEvent::Submit { position: at });
    visual.run_until_parked();
    browser
        .host
        .calls()
        .iter()
        .filter_map(|call| match call {
            HostCall::InstallCrx { path, .. } => Some(path.clone()),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn a_crx_dropped_on_the_window_installs_it(cx: &mut TestAppContext) {
    let crx = scratch_dir("crx-drop").join("blocker.crx");
    std::fs::write(&crx, b"Cr24").unwrap();
    assert_eq!(
        drop_paths(cx, std::slice::from_ref(&crx)),
        vec![crx.to_string_lossy().into_owned()]
    );
}

#[gpui::test]
fn a_drop_installs_nothing_unless_every_file_is_a_crx_on_disk(cx: &mut TestAppContext) {
    let root = scratch_dir("crx-refused");
    let crx = root.join("blocker.crx");
    std::fs::write(&crx, b"Cr24").unwrap();
    let page = root.join("page.html");
    std::fs::write(&page, b"<p>").unwrap();
    let folder = root.join("folder.crx");
    std::fs::create_dir(&folder).unwrap();
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut refused: Vec<Vec<std::path::PathBuf>> = vec![
        vec![crx, page],
        vec![root.join("missing.crx")],
        vec![folder],
        vec![std::path::PathBuf::from("relative.crx")],
        vec![],
    ];
    #[cfg(unix)]
    let socket = root.join("socket.crx");
    #[cfg(unix)]
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    #[cfg(unix)]
    refused.push(vec![socket]);
    for paths in refused {
        assert!(
            drop_paths(cx, &paths).is_empty(),
            "{paths:?} installed something"
        );
    }
}

#[gpui::test]
fn the_sidebar_players_glass_shadow_is_not_cut_at_the_card(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    gpui::VisualTestContext::from_window(browser.handle.into(), cx).composite_mac_glass(true);
    crate::look::note_liquid_glass_available(true);
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("interfaceStyle", "glass"),
    );
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.activate_tab(cx, &music);
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.activate_tab(cx, &first);
    browser.redraw(cx);
    let card = browser.drawn(cx, "sidebar-player");
    cx.in_window(browser.handle.into(), |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let scene = window.rendered_scene();
        let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
        let around: Vec<_> = scene
            .shadows
            .iter()
            .filter(|shadow| {
                !shadow.inset.as_bool()
                    && near(
                        shadow.shape_bounds.origin.x.0 / scale,
                        f32::from(card.origin.x),
                    )
                    && near(
                        shadow.shape_bounds.size.width.0 / scale,
                        f32::from(card.size.width),
                    )
                    && near(
                        shadow.shape_bounds.origin.y.0 / scale,
                        f32::from(card.origin.y),
                    )
            })
            .collect();
        assert!(!around.is_empty(), "the player's glass casts a shadow");
        for shadow in around {
            let mask = shadow.content_mask.bounds;
            let shape = shadow.shape_bounds;
            let ends = |b: gpui::Bounds<gpui::ScaledPixels>| {
                (
                    b.origin.x.0 + b.size.width.0,
                    b.origin.y.0 + b.size.height.0,
                )
            };
            let (mask_right, mask_bottom) = ends(mask);
            let (shape_right, shape_bottom) = ends(shape);
            assert!(
                mask.origin.x.0 < shape.origin.x.0
                    && mask.origin.y.0 < shape.origin.y.0
                    && mask_right > shape_right
                    && mask_bottom > shape_bottom,
                "the shadow is masked to the card itself: mask {mask:?}, card {shape:?}"
            );
        }
    });
}

#[gpui::test]
fn the_sidebar_players_close_button_sits_concentric_in_the_cards_corner(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.activate_tab(cx, &music);
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.activate_tab(cx, &first);
    browser.redraw(cx);
    let card = browser.drawn(cx, "sidebar-player");
    let close = browser.drawn(cx, "sidebar-player-close");
    let top = f32::from(close.origin.y - card.origin.y);
    let right = f32::from((card.origin.x + card.size.width) - (close.origin.x + close.size.width));
    let slot = browser.drawn(cx, "sidebar-player-close-slot");
    assert!(
        close.origin.x >= slot.origin.x,
        "the close button stays inside its slot, clear of the title: {close:?} in {slot:?}"
    );
    let want = crate::media::sidebar_player::close_corner_inset();
    assert!(
        (top - want).abs() < 0.5 && (right - want).abs() < 0.5,
        "close button insets: top {top}, right {right}, want {want} on both"
    );
}

fn meet_call() -> NowPlaying {
    NowPlaying::sanitized(&serde_json::json!({
        "title": "Meet - abc-defg-hij",
        "playbackState": "playing",
        "position": 0.0,
        "duration": null,
        "playbackRate": 1.0,
        "timestamp": crate::media::mini_player::now_ms(),
        "hasVideo": true,
        "actions": [],
        "controllable": true,
    }))
    .expect("a report")
}

fn on_a_call(browser: &Browser, tab: &ardia_state::TabId) {
    browser.host.set_media_access(
        tab,
        crate::host_data::MediaCapture {
            camera: true,
            microphone: true,
            screen: false,
        },
    );
}

#[gpui::test]
fn a_call_card_trades_pause_and_skips_for_the_tabs_mute(cx: &mut TestAppContext) {
    let sharing = super::page_chrome_counts::sharing_on("call-card");
    let browser = Browser::open(cx);
    let first = browser.active();
    let meet = browser.new_tab(cx, "https://meet.google.com/abc-defg-hij");
    browser.activate_tab(cx, &meet);
    on_a_call(&browser, &meet);
    browser.host.set_now_playing(
        &meet,
        Some(meet_call()),
        crate::media::mini_player::now_ms(),
    );
    browser.activate_tab(cx, &first);
    browser.redraw(cx);
    assert!(browser.bounds(cx, "sidebar-player").is_some());
    let profile = browser.profile();
    let key = format!("sidebar-player:{}:{}", browser.window, profile);
    for gone in ["back", "ahead", "play:true", "play:false"] {
        assert!(
            browser.bounds(cx, leak(format!("{key}:{gone}"))).is_none(),
            "a call has no {gone} button"
        );
    }
    browser.click(cx, leak(format!("{key}:call-mute")));
    let state = browser.state();
    let tab = state.tab(meet.as_str()).expect("the call's tab");
    assert!(
        ardia_state::mute::silenced(&state, tab),
        "the call card's button mutes the tab"
    );
    assert!(
        !browser
            .host
            .calls()
            .iter()
            .any(|call| matches!(call, HostCall::MediaAction { .. })),
        "the call is never paused or skipped"
    );
    let taken = super::page_chrome_counts::taken(&sharing);
    assert_eq!(taken("media_card_call_mutes"), 1);
}

#[gpui::test]
fn a_live_stream_sharing_the_screen_keeps_its_playback_controls(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let first = browser.active();
    let radio = browser.new_tab(cx, "https://radio.example.com/live");
    browser.activate_tab(cx, &radio);
    browser.host.set_media_access(
        &radio,
        crate::host_data::MediaCapture {
            camera: false,
            microphone: false,
            screen: true,
        },
    );
    let mut stream = meet_call();
    stream.actions = vec!["play".into(), "pause".into()];
    browser
        .host
        .set_now_playing(&radio, Some(stream), crate::media::mini_player::now_ms());
    browser.activate_tab(cx, &first);
    browser.redraw(cx);
    let profile = browser.profile();
    let key = format!("sidebar-player:{}:{}", browser.window, profile);
    for kept in ["play:true", "play:false", "back", "ahead"] {
        assert!(
            browser.bounds(cx, leak(format!("{key}:{kept}"))).is_some(),
            "a live stream keeps its {kept} button"
        );
    }
    assert!(
        browser
            .bounds(cx, leak(format!("{key}:call-mute")))
            .is_none()
    );
}

#[gpui::test]
fn a_pinned_calls_hover_player_shows_mute_not_pause_or_skips(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let meet = browser.new_tab(cx, "https://meet.google.com/abc-defg-hij");
    browser.new_tab(cx, "https://example.org/");
    browser.set_pin(cx, &meet, Some(TabPin::TILE));
    on_a_call(&browser, &meet);
    browser.host.set_now_playing(
        &meet,
        Some(meet_call()),
        crate::media::mini_player::now_ms(),
    );
    browser.settle_rows(cx);
    let tile = browser.drawn(cx, leak(format!("tile:{}", meet.as_str())));
    let mut visual = gpui::VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(tile.center(), None, gpui::Modifiers::none());
    visual.run_until_parked();
    visual.simulate_mouse_move(
        tile.center() + gpui::point(gpui::px(2.), gpui::px(0.)),
        None,
        gpui::Modifiers::none(),
    );
    let mut waited = 0;
    while visual.debug_bounds("mini-player").is_none() {
        visual
            .executor()
            .advance_clock(std::time::Duration::from_millis(10));
        visual.run_until_parked();
        waited += 10;
        assert!(
            waited < 3000,
            "the hover player shows once the pointer rests"
        );
    }
    let key = format!("mini:{}:{}", browser.window, meet);
    assert!(
        visual
            .debug_bounds(leak(format!("{key}:call-mute")))
            .is_some(),
        "the call's hover player offers the tab's mute"
    );
    for gone in ["back", "play", "ahead"] {
        assert!(
            visual.debug_bounds(leak(format!("{key}:{gone}"))).is_none(),
            "a call's hover player has no {gone} button"
        );
    }
}

fn card_glass(browser: &Browser, cx: &mut TestAppContext) -> Vec<u64> {
    cx.in_window(browser.handle.into(), |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let radius = ardia_theme::tokens::radius::panel() * scale;
        window
            .rendered_scene()
            .liquid_glass_regions
            .iter()
            .filter(|region| {
                (region.corner_radius.0 - radius).abs() < 0.5
                    && (region.alpha - crate::primitives::glass::CONTROL_GLASS_STRENGTH).abs()
                        < 1e-3
                    && (region.bounds.size.height.0 / scale
                        - crate::media::sidebar_player::ROW_HEIGHT)
                        .abs()
                        < 0.5
            })
            .map(|region| region.id)
            .collect()
    })
}

fn swipe_step(
    at: gpui::Point<gpui::Pixels>,
    dx: f32,
    phase: gpui::ScrollPhase,
) -> gpui::ScrollEvent {
    gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(dx), gpui::px(0.))),
        gesture_phase: phase,
        ..gpui::ScrollEvent::default()
    }
}

#[gpui::test]
fn the_shared_cards_glass_stays_one_native_view_through_a_space_swipe(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    gpui::VisualTestContext::from_window(browser.handle.into(), cx).composite_mac_glass(true);
    crate::look::note_liquid_glass_available(true);
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new()
            .set("interfaceStyle", "glass")
            .set("playingNowAcrossProfiles", true),
    );
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.activate_tab(cx, &music);
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.activate_tab(cx, &first);
    browser.create_profile(cx, "Work", Some(ardia_theme::ProfileColor::Green));
    super::support::share_spaces(&browser.host);
    crate::sidebar::motion_clock::step_by_hand();
    browser.redraw(cx);
    browser.settle_rows(cx);
    let window = browser.window.as_str().to_owned();
    let position = || {
        crate::sidebar::pager::with_pager(&window, |pager| {
            pager.position(crate::sidebar::motion_clock::now())
        })
    };
    let resting = card_glass(&browser, cx);
    assert_eq!(resting.len(), 1, "one card glass at rest: {resting:?}");
    let id = resting[0];
    assert!(position().abs() < 1e-3);

    let sidebar = browser.drawn(cx, "sidebar");
    let at = sidebar.center();
    let mut visual = gpui::VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_mouse_move(at, None, gpui::Modifiers::none());
    visual.simulate_event(swipe_step(at, 0.0, gpui::ScrollPhase::Began));
    let mut seen = Vec::new();
    for _ in 0..400 {
        crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(8));
        let mut visual = gpui::VisualTestContext::from_window(browser.handle.into(), cx);
        visual.simulate_event(swipe_step(at, -4.0, gpui::ScrollPhase::Changed));
        visual.run_until_parked();
        let now = position();
        let glass = card_glass(&browser, cx);
        assert_eq!(
            glass,
            vec![id],
            "the card keeps one native glass view at position {now}"
        );
        seen.push(now);
        if now >= 1.0 {
            break;
        }
    }
    assert!(
        seen.iter().any(|p| (0.45..0.5).contains(p))
            && seen.iter().any(|p| (0.5..0.55).contains(p)),
        "the swipe is filmed on both sides of the handover: {seen:?}"
    );
    assert!(seen.last().is_some_and(|p| *p >= 0.95), "{seen:?}");

    let mut visual = gpui::VisualTestContext::from_window(browser.handle.into(), cx);
    visual.simulate_event(swipe_step(at, 0.0, gpui::ScrollPhase::Ended));
    visual.run_until_parked();
    for _ in 0..90 {
        crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(16));
        let glass = card_glass(&browser, cx);
        assert_eq!(
            glass,
            vec![id],
            "the card keeps its glass as the page settles"
        );
    }
    crate::sidebar::motion_clock::run_freely();
    assert_ne!(
        browser
            .state()
            .window(browser.window.as_str())
            .expect("window")
            .profile_id,
        browser.state().profile_order[0],
        "the swipe lands on the next space"
    );
}

fn card_and_room(
    browser: &Browser,
    cx: &mut TestAppContext,
) -> (gpui::Bounds<gpui::Pixels>, gpui::Bounds<gpui::Pixels>) {
    let card = browser.drawn(cx, "sidebar-player");
    let room = browser.drawn(cx, "sidebar-player-room");
    (card, room)
}

fn assert_card_on_room(
    card: gpui::Bounds<gpui::Pixels>,
    room: gpui::Bounds<gpui::Pixels>,
    when: &str,
) {
    let near = |a: gpui::Pixels, b: gpui::Pixels| (f32::from(a) - f32::from(b)).abs() < 0.5;
    assert!(
        near(card.top(), room.top()) && near(card.bottom(), room.bottom()),
        "{when}: the card {card:?} sits on its room {room:?}"
    );
}

#[gpui::test]
fn moving_new_tab_to_the_top_moves_the_docked_shared_card_on_that_same_frame(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new()
            .set("playingNowAcrossProfiles", true)
            .set("newTabButtonPosition", "bottom"),
    );
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    for n in 0..30 {
        browser.new_tab(cx, &format!("https://example.com/{n}"));
    }
    browser.activate_tab(cx, &music);
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.activate_tab(cx, &first);
    browser.create_profile(cx, "Work", Some(ardia_theme::ProfileColor::Green));
    browser.redraw(cx);
    browser.settle_rows(cx);
    browser.redraw(cx);
    let (card, room) = card_and_room(&browser, cx);
    let new_tab = browser.drawn(cx, "new-tab-row");
    assert!(
        new_tab.top() >= card.bottom(),
        "the new tab row is docked under the card: {new_tab:?} under {card:?}"
    );
    assert_card_on_room(card, room, "docked at the bottom");

    browser.patch(
        cx,
        ardia_state::settings::SettingsPatch::new().set("newTabButtonPosition", "top"),
    );
    let (moved, room) = card_and_room(&browser, cx);
    assert!(
        moved.top() > card.top(),
        "the card drops into the room the new tab row left: {moved:?} from {card:?}"
    );
    assert_card_on_room(
        moved,
        room,
        "the first frame after New Tab moves to the top",
    );
}

#[test]
fn a_share_cards_double_click_never_spans_two_pickers() {
    let mut chain = crate::click_chain::Chain::default();
    let window = gpui::WindowId::from(1);
    let first = crate::media::share::share_card_chain("request-1", "tab:shared");
    let second = crate::media::share::share_card_chain("request-2", "tab:shared");
    assert_eq!(chain.count(1, window, &first, 1), 1);
    assert_eq!(chain.count(2, window, &second, 2), 1);
}

#[gpui::test]
fn the_share_bar_offers_share_this_tab_instead_only_for_a_switchable_share(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let tab = browser.active();
    let capturer = browser.new_tab(cx, "https://meet.example/room");
    let shared = browser.new_tab(cx, "https://docs.example/");
    browser.activate_tab(cx, &tab);
    for switchable in [true, false] {
        browser.host.set_share_bar(
            &tab,
            &capturer,
            crate::media::share::TabShare {
                id: 1,
                switchable,
                captured: shared.clone(),
                origin: "https://meet.example".into(),
                dismissed: Default::default(),
            },
        );
        for _ in 0..3 {
            browser.redraw(cx);
        }
        assert!(browser.bounds(cx, "share-bar").is_some());
        assert_eq!(browser.bounds(cx, "share-instead").is_some(), switchable);
    }
}

fn create_space_over_playing_music(cx: &mut TestAppContext, across_spaces: bool) {
    let _clock = super::support::SteppedClock::start();
    let browser = Browser::open(cx);
    gpui::VisualTestContext::from_window(browser.handle.into(), cx).composite_mac_glass(true);
    crate::look::note_liquid_glass_available(true);
    browser.act(
        cx,
        Action::UpdateSettings {
            patch: ardia_state::settings::SettingsPatch::new()
                .set("interfaceStyle", "glass")
                .set("playingNowAcrossProfiles", across_spaces),
            from_sync: false,
        },
    );
    let first = browser.active();
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.act(cx, Action::ActivateTab { tab: music.clone() });
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.act(cx, Action::ActivateTab { tab: first });
    if across_spaces {
        browser.act(
            cx,
            Action::CreateProfile {
                name: "Work".into(),
                color: Some(ardia_theme::ProfileColor::Green),
                icon: None,
            },
        );
        super::support::share_spaces(&browser.host);
    }
    browser.redraw(cx);
    browser.settle_rows(cx);
    let resting = browser.bounds(cx, "sidebar-player").expect("the player");
    let person =
        ardia_state::people::person_of(&browser.state(), &super::support::profile_of(&browser))
            .expect("a person")
            .key;
    super::support::send_and_park(
        &browser,
        cx,
        crate::msg::Msg::People(crate::profiles::layer::PeopleMsg::CreateSpace(person)),
    );
    let mut frames = 0;
    while crate::sidebar::create_slide::frame(
        browser.window.as_str(),
        browser.state().sidebar_width(None),
    )
    .is_some_and(|draft| draft.progress < 1.0)
    {
        crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(16));
        browser.redraw(cx);
        assert_eq!(
            browser.bounds(cx, "sidebar-player"),
            None,
            "the player hides from the first frame of the slide"
        );
        assert!(
            glass_over(&browser, cx, resting).is_empty(),
            "no glass is left where the player was on frame {frames}"
        );
        frames += 1;
        assert!(frames < 200, "the create slide settles");
    }
    let pages = browser.bounds(cx, "sidebar-pages").expect("the pages");
    let cancel = browser
        .bounds(cx, "create-cancel")
        .expect("the cancel button");
    assert!(
        f32::from(pages.bottom() - cancel.bottom()) < 1.0,
        "the buttons sit at the bottom of the form: {cancel:?} in {pages:?}"
    );
    browser.keys(cx, "escape");
    for _ in 0..80 {
        crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(16));
        browser.redraw(cx);
    }
    assert!(!crate::sidebar::create_slide::active(
        browser.window.as_str()
    ));
    assert_eq!(
        browser.bounds(cx, "sidebar-player"),
        Some(resting),
        "the player comes back in its place after Cancel"
    );
}

fn glass_over(
    browser: &Browser,
    cx: &mut TestAppContext,
    area: gpui::Bounds<gpui::Pixels>,
) -> Vec<u64> {
    use gpui::AppContext as _;
    cx.update_window(browser.handle.into(), |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .liquid_glass_regions
            .iter()
            .filter(|region| {
                let top = region.bounds.origin.y.0 / scale;
                let bottom = top + region.bounds.size.height.0 / scale;
                top < f32::from(area.bottom()) && bottom > f32::from(area.top())
            })
            .map(|region| region.id)
            .collect()
    })
    .expect("open")
}

#[gpui::test]
fn creating_a_space_hides_a_spaces_player_without_a_trace(cx: &mut TestAppContext) {
    create_space_over_playing_music(cx, false);
}

#[gpui::test]
fn creating_a_space_hides_the_shared_player_without_a_trace(cx: &mut TestAppContext) {
    create_space_over_playing_music(cx, true);
}

#[test]
fn the_player_follows_every_space_by_default() {
    assert!(ardia_state::settings::Settings::default().playing_now_across_profiles);
}

fn switch_space(cx: &mut TestAppContext, browser: &Browser, profile: &ProfileId) {
    browser.act(
        cx,
        Action::SwitchProfile {
            window: browser.window.clone(),
            profile: profile.clone(),
        },
    );
    for _ in 0..40 {
        crate::sidebar::motion_clock::advance(std::time::Duration::from_millis(20));
        browser.redraw(cx);
    }
}

fn player_stays_across_spaces(cx: &mut TestAppContext, new_person: bool) {
    let _clock = super::support::SteppedClock::start();
    let browser = Browser::open(cx);
    let first = browser.active();
    let home = super::support::profile_of(&browser);
    let music = browser.new_tab(cx, "https://music.example.com/play");
    browser.act(cx, Action::ActivateTab { tab: music.clone() });
    browser
        .host
        .set_now_playing(&music, Some(playing()), crate::media::mini_player::now_ms());
    browser.act(cx, Action::ActivateTab { tab: first });
    if new_person {
        browser.act(
            cx,
            Action::CreateProfile {
                name: "Work".into(),
                color: Some(ardia_theme::ProfileColor::Green),
                icon: None,
            },
        );
    } else {
        let person = ardia_state::people::person_of(&browser.state(), &home)
            .unwrap()
            .key;
        browser.act(
            cx,
            Action::CreateSpace {
                person,
                name: "Second".into(),
            },
        );
    }
    browser.redraw(cx);
    browser.settle_rows(cx);
    let other = browser
        .state()
        .profile_order
        .iter()
        .find(|p| **p != home)
        .cloned()
        .unwrap();
    switch_space(cx, &browser, &other);
    assert!(browser.bounds(cx, "sidebar-player").is_some());
    switch_space(cx, &browser, &home);
    assert!(browser.bounds(cx, "sidebar-player").is_some());
    switch_space(cx, &browser, &other);
    assert!(browser.bounds(cx, "sidebar-player").is_some());
}

#[gpui::test]
fn the_player_stays_when_switching_to_another_space(cx: &mut TestAppContext) {
    player_stays_across_spaces(cx, false);
}

#[gpui::test]
fn the_player_stays_when_switching_to_another_persons_space(cx: &mut TestAppContext) {
    player_stays_across_spaces(cx, true);
}
