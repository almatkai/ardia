use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ardia_state::TabId;
use ardia_state::tabs::Tab;
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Context, Corners, Entity, Hsla, InteractiveElement,
    IntoElement, MouseButton, MouseMoveEvent, ParentElement, Pixels, Render, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point, size,
};

use crate::HostCommand;
use crate::host::UiHost;
use crate::host_data::{HostLink, HostTopics};
use crate::media::mini_player::{now_ms, tabular_label};
use crate::media::session::{MediaAction, NowPlaying, Session, format_time};
use crate::media::visualizer::motion::{Smoothing, VisualizerFrame};
use crate::media::visualizer::palette::VisualizerPalette;
use crate::media::visualizer::spectrum::{BANDS, SpectrumChannel};
use crate::primitives::a11y::{Accessible, Role};
use crate::scale::px;
use crate::window::chrome::Chrome;

pub const SLOTS: usize = 200;
pub const MAX_TRACKS: usize = 12;
pub const WAVE_HEIGHT: f32 = 16.0;
pub const WAVE_GAP: f32 = 2.0;
pub const WAVE_ROW: f32 = WAVE_HEIGHT + WAVE_GAP;
pub const FLAT: f32 = 0.1;
const MAX_COLUMNS: usize = 240;
const LIVE_SPREAD: f32 = 0.03;
const FRESH: Duration = Duration::from_millis(300);
const BLEND: f32 = 0.35;
const LOW_BANDS: usize = 12;
const PEAK_FLOOR: f32 = 0.35;
const CONTRAST: f32 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrackKey(u64);

impl TrackKey {
    pub fn of(tab: &TabId, now: &NowPlaying) -> TrackKey {
        let mut hasher = DefaultHasher::new();
        tab.as_str().hash(&mut hasher);
        now.title.hash(&mut hasher);
        now.artist.hash(&mut hasher);
        now.duration
            .map(|duration| (duration * 10.0).round() as i64)
            .hash(&mut hasher);
        TrackKey(hasher.finish())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TrackWave {
    levels: [f32; SLOTS],
    recorded: [bool; SLOTS],
    last: Option<Instant>,
}

impl Default for TrackWave {
    fn default() -> Self {
        TrackWave {
            levels: [0.0; SLOTS],
            recorded: [false; SLOTS],
            last: None,
        }
    }
}

impl TrackWave {
    pub fn slot(fraction: f32) -> usize {
        ((fraction.clamp(0.0, 1.0) * SLOTS as f32) as usize).min(SLOTS - 1)
    }

    pub fn record(&mut self, fraction: f32, level: f32, sample: Instant) -> bool {
        if !fraction.is_finite() || !level.is_finite() || self.last == Some(sample) {
            return false;
        }
        self.last = Some(sample);
        let slot = Self::slot(fraction);
        let level = level.clamp(0.0, 1.0);
        if self.recorded[slot] {
            self.levels[slot] += (level - self.levels[slot]) * BLEND;
        } else {
            self.levels[slot] = level;
            self.recorded[slot] = true;
        }
        true
    }

    pub fn level(&self, slot: usize) -> Option<f32> {
        self.recorded
            .get(slot)
            .copied()
            .unwrap_or(false)
            .then(|| self.levels[slot])
    }

    pub fn peak(&self) -> f32 {
        self.levels.iter().copied().fold(PEAK_FLOOR, f32::max)
    }

    pub fn recorded(&self) -> usize {
        self.recorded.iter().filter(|seen| **seen).count()
    }

    pub fn shape(&self, fraction: f32) -> Option<f32> {
        let slot = Self::slot(fraction);
        let centre = self.level(slot)?;
        let mut sum = centre * 2.0;
        let mut weight = 2.0;
        for side in [slot.checked_sub(1), Some(slot + 1)].into_iter().flatten() {
            if let Some(level) = self.level(side) {
                sum += level;
                weight += 1.0;
            }
        }
        Some(sum / weight)
    }
}

#[derive(Debug, Default)]
pub struct WaveBook {
    entries: Vec<(TrackKey, TrackWave)>,
}

impl WaveBook {
    pub fn wave(&mut self, key: TrackKey) -> &mut TrackWave {
        let last = self.entries.len().checked_sub(1);
        let at = match self.entries.iter().position(|(seen, _)| *seen == key) {
            Some(at) if Some(at) == last => at,
            Some(at) => {
                let entry = self.entries.remove(at);
                self.entries.push(entry);
                self.entries.len() - 1
            }
            None => {
                if self.entries.len() >= MAX_TRACKS {
                    self.entries.remove(0);
                }
                self.entries.push((key, TrackWave::default()));
                self.entries.len() - 1
            }
        };
        &mut self.entries[at].1
    }

    pub fn get(&self, key: TrackKey) -> Option<&TrackWave> {
        self.entries
            .iter()
            .find(|(seen, _)| *seen == key)
            .map(|(_, wave)| wave)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

thread_local! {
    static BOOK: RefCell<WaveBook> = RefCell::new(WaveBook::default());
}

pub fn with_book<R>(f: impl FnOnce(&mut WaveBook) -> R) -> R {
    BOOK.with(|book| f(&mut book.borrow_mut()))
}

pub fn loudness(bands: &[u8; BANDS]) -> f32 {
    let level = |slice: &[u8]| {
        slice.iter().map(|band| f32::from(*band)).sum::<f32>() / (slice.len() as f32 * 255.0)
    };
    (level(&bands[..LOW_BANDS]) * 1.25 + level(&bands[LOW_BANDS..]) * 0.6).min(1.0)
}

pub fn against_peak(level: f32, peak: f32) -> f32 {
    (level / peak).clamp(0.0, 1.0).powf(CONTRAST)
}

fn live_loudness(frame: &VisualizerFrame) -> f32 {
    let level = |slice: &[f32]| slice.iter().sum::<f32>() / slice.len() as f32;
    (level(&frame.bands[..LOW_BANDS]) * 1.25 + level(&frame.bands[LOW_BANDS..]) * 0.6).min(1.0)
}

pub fn shown(c: &Chrome, tab: &TabId, session: &Session) -> bool {
    c.state.settings.player_track_wave
        && !session.now.is_call(c.host.media_access(tab))
        && session
            .now
            .duration
            .is_some_and(|duration| duration.is_finite() && duration > 0.0)
}

pub fn fraction_at(bounds: gpui::Bounds<Pixels>, x: Pixels) -> f32 {
    let width = f32::from(bounds.size.width);
    if width <= 0.0 {
        return 0.0;
    }
    ((f32::from(x) - f32::from(bounds.origin.x)) / width).clamp(0.0, 1.0)
}

pub fn time_label(session: &Session) -> String {
    format!(
        "-{}",
        format_time(session.now.duration.unwrap_or(0.0) - session.now.position_at(now_ms()))
    )
}

#[derive(Clone, Debug, PartialEq)]
struct WaveOptions {
    tab: TabId,
    key: TrackKey,
    now: NowPlaying,
    palette: VisualizerPalette,
    unplayed: Hsla,
}

pub fn track_wave(c: &Chrome, key: &str, tab: &Tab, session: &Session) -> AnyElement {
    let channel = c.host.media_spectrum(&tab.id);
    TrackWaveSlot {
        id: SharedString::from(format!(
            "{key}:wave:{}:{}",
            tab.id.as_str(),
            channel.is_some()
        )),
        host: Arc::clone(c.host),
        channel,
        options: WaveOptions {
            tab: tab.id.clone(),
            key: TrackKey::of(&tab.id, &session.now),
            now: session.now.clone(),
            palette: crate::media::visualizer::palette_for(c, tab),
            unplayed: if c.p.dark {
                Hsla::white().opacity(0.22)
            } else {
                Hsla::black().opacity(0.16)
            },
        },
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct TrackWaveSlot {
    id: SharedString,
    host: Arc<dyn UiHost>,
    channel: Option<Arc<SpectrumChannel>>,
    options: WaveOptions,
}

impl RenderOnce for TrackWaveSlot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let options = self.options;
        let host = self.host;
        let channel = self.channel;
        let initial = options.clone();
        let view: Entity<TrackWaveView> = window.use_keyed_state(self.id, cx, move |window, cx| {
            let link = HostLink::new(
                channel.as_ref().map(|channel| &channel.signal),
                HostTopics::PAGE,
                window,
                cx,
                |_, _, window, cx| {
                    if window.is_visible() {
                        cx.notify();
                    }
                },
            );
            TrackWaveView {
                host,
                channel,
                options: initial,
                smoothing: Smoothing::default(),
                hover: None,
                bounds: Rc::new(Cell::new(gpui::Bounds::default())),
                _link: link,
            }
        });
        view.update(cx, |view, cx| {
            if view.options != options {
                view.options = options;
                cx.notify();
            }
        });
        div().relative().size_full().child(view)
    }
}

struct TrackWaveView {
    host: Arc<dyn UiHost>,
    channel: Option<Arc<SpectrumChannel>>,
    options: WaveOptions,
    smoothing: Smoothing,
    hover: Option<f32>,
    bounds: Rc<Cell<gpui::Bounds<Pixels>>>,
    _link: HostLink,
}

#[derive(Clone, Copy)]
struct Painted {
    wave: TrackWave,
    head: f32,
    frame: VisualizerFrame,
    live: bool,
    pulse: f32,
    palette: VisualizerPalette,
    unplayed: Hsla,
}

impl Render for TrackWaveView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = crate::sidebar::motion_clock::now_in(cx);
        let reduced = cx.reduce_motion();
        let spectrum = self
            .channel
            .as_ref()
            .map(|channel| channel.snapshot())
            .unwrap_or_default();
        let frame = self.smoothing.step(spectrum, now, reduced);
        let duration = self.options.now.duration.unwrap_or(0.0);
        let position = self.options.now.position_at(now_ms());
        let head = if duration > 0.0 {
            (position / duration) as f32
        } else {
            0.0
        }
        .clamp(0.0, 1.0);
        if self.options.now.is_playing()
            && spectrum.running
            && !spectrum.unavailable
            && let Some(at) = spectrum.received
            && now.saturating_duration_since(at) < FRESH
        {
            let level = loudness(&spectrum.bands);
            with_book(|book| book.wave(self.options.key).record(head, level, at));
        }
        if frame.moving && window.is_visible() {
            cx.on_next_frame(window, |_, window, cx| {
                if window.is_visible() {
                    cx.notify();
                }
            });
        }
        let live = !reduced && !frame.fallback && frame.opacity > 0.0;
        let painted = Painted {
            wave: with_book(|book| book.get(self.options.key).copied()).unwrap_or_default(),
            head,
            frame,
            live,
            pulse: if live {
                frame.at(0.05) * frame.opacity
            } else {
                0.0
            },
            palette: self.options.palette,
            unplayed: self.options.unplayed,
        };
        let recorded = Rc::clone(&self.bounds);
        let tab = self.options.tab.clone();
        let value = format!("{} / {}", format_time(position), format_time(duration));
        let tip = self.hover.map(|hover| {
            let width = f32::from(self.bounds.get().size.width);
            let x =
                (hover * width).clamp(16.0_f32.min(width / 2.0), (width - 16.0).max(width / 2.0));
            div()
                .absolute()
                .left(gpui::px(x))
                .bottom(px(WAVE_HEIGHT + 2.0))
                .w(px(0.0))
                .flex()
                .justify_center()
                .child(
                    div()
                        .debug_selector(|| "sidebar-player-wave-tip".into())
                        .flex_none()
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(5.0))
                        .bg(gpui::hsla(220.0 / 360.0, 0.37, 0.06, 0.85))
                        .child(tabular_label(
                            format_time(f64::from(hover) * duration),
                            10.0,
                            13.0,
                            Hsla::white(),
                        )),
                )
        });
        div()
            .id("track-wave")
            .debug_selector(|| "sidebar-player-wave".into())
            .a11y(Role::Slider, "Track position")
            .aria_value(value)
            .aria_numeric_value(position)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(duration)
            .absolute()
            .inset_0()
            .cursor_pointer()
            .child(
                canvas(
                    move |bounds, _, _| recorded.set(bounds),
                    move |bounds, _, window, _| {
                        if window.is_visible() {
                            paint_wave(&painted, bounds, window);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(tip)
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                let hover = Some(fraction_at(this.bounds.get(), event.position.x));
                if this.hover != hover {
                    this.hover = hover;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered && this.hover.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if matches!(event, ClickEvent::Keyboard(_)) || duration <= 0.0 {
                    return;
                }
                let fraction = fraction_at(this.bounds.get(), event.position().x);
                this.host.send(HostCommand::Media(
                    tab.clone(),
                    MediaAction::SeekTo(f64::from(fraction) * duration),
                ));
            }))
    }
}

fn paint_wave(painted: &Painted, bounds: gpui::Bounds<Pixels>, window: &mut Window) {
    let scale = window.scale_factor();
    let width = crate::scale::points(bounds.size.width);
    if width <= 0.0 {
        return;
    }
    let columns = (width.round() as usize).clamp(1, MAX_COLUMNS);
    let half_height = WAVE_HEIGHT / 2.0;
    let mid = bounds.center().y;
    let left = f32::from(bounds.left());
    let span = f32::from(bounds.size.width);
    let snap = |x: f32| (x * scale).round() / scale;
    let peak = painted.wave.peak();
    let live_level = if painted.live {
        against_peak(live_loudness(&painted.frame), peak)
    } else {
        0.0
    };
    let head = painted.head;
    for i in 0..columns {
        let p = (i as f32 + 0.5) / columns as f32;
        let base = painted
            .wave
            .shape(p)
            .map_or(FLAT, |level| against_peak(level, peak).max(FLAT));
        let level = if painted.live {
            let near = (-((head - p) / LIVE_SPREAD).powi(2)).exp() * painted.frame.opacity;
            base * (1.0 - near) + live_level.max(base * 0.6) * near
        } else {
            base
        };
        let half = px((level * half_height).max(1.0));
        let x0 = snap(left + span * i as f32 / columns as f32);
        let x1 = snap(left + span * (i + 1) as f32 / columns as f32);
        if x1 <= x0 {
            continue;
        }
        let color = if p <= head {
            painted
                .palette
                .at(0.55 + 0.4 * (p / head.max(0.01)))
                .opacity(0.95)
        } else {
            painted.unplayed
        };
        window.paint_quad(gpui::fill(
            gpui::Bounds::new(
                point(gpui::px(x0), mid - half),
                size(gpui::px(x1 - x0), half * 2.0),
            ),
            color,
        ));
    }
    let radius = (WAVE_HEIGHT * 0.16).max(2.2) * (1.0 + painted.pulse * 0.25);
    let centre = point(bounds.left() + bounds.size.width * head, mid);
    let glow = radius * 1.5;
    window.paint_drop_shadows(
        gpui::Bounds::new(
            centre - point(px(glow), px(glow)),
            size(px(glow * 2.0), px(glow * 2.0)),
        ),
        Corners::all(px(glow)),
        &[BoxShadow {
            color: painted.palette.at(1.0).opacity(0.55 + painted.pulse * 0.35),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(radius * 2.2),
            spread_radius: px(0.0),
            inset: false,
        }],
    );
    window.paint_quad(
        gpui::fill(
            gpui::Bounds::new(
                centre - point(px(radius), px(radius)),
                size(px(radius * 2.0), px(radius * 2.0)),
            ),
            Hsla::white(),
        )
        .corner_radii(px(radius)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> NowPlaying {
        NowPlaying {
            title: "A Song".into(),
            artist: "A Band".into(),
            duration: Some(240.0),
            ..NowPlaying::default()
        }
    }

    #[test]
    fn a_wave_records_only_the_positions_playback_passes() {
        let start = Instant::now();
        let mut wave = TrackWave::default();
        assert!(wave.record(0.25, 0.8, start));
        assert!(
            !wave.record(0.25, 0.1, start),
            "one sample is recorded once"
        );
        assert!(wave.record(0.252, 0.4, start + Duration::from_millis(33)));
        assert_eq!(wave.recorded(), 1);
        let slot = TrackWave::slot(0.25);
        assert_eq!(slot, 50);
        let level = wave.level(slot).expect("the played slot is recorded");
        assert!(level < 0.8 && level > 0.4);
        assert_eq!(wave.level(slot + 1), None);
        assert_eq!(wave.level(0), None);
        assert_eq!(wave.shape(0.75), None);
        assert!(wave.record(1.0, 2.0, start + Duration::from_millis(66)));
        assert_eq!(wave.level(SLOTS - 1), Some(1.0));
        assert!(!wave.record(f32::NAN, 0.5, start + Duration::from_millis(99)));
        assert_eq!(wave.recorded(), 2);
    }

    #[test]
    fn the_book_is_bounded_and_evicts_the_least_recently_played_track() {
        let mut book = WaveBook::default();
        let at = Instant::now();
        let tab = TabId::from("tab");
        let keys: Vec<TrackKey> = (0..MAX_TRACKS + 3)
            .map(|n| {
                TrackKey::of(
                    &tab,
                    &NowPlaying {
                        title: format!("Song {n}"),
                        ..now()
                    },
                )
            })
            .collect();
        book.wave(keys[0]).record(0.5, 0.5, at);
        for key in &keys[1..MAX_TRACKS] {
            book.wave(*key);
        }
        book.wave(keys[0]);
        for key in &keys[MAX_TRACKS..] {
            book.wave(*key);
        }
        assert_eq!(book.len(), MAX_TRACKS);
        assert!(book.get(keys[0]).is_some_and(|wave| wave.recorded() == 1));
        assert!(book.get(keys[1]).is_none());
        assert!(book.get(keys[3]).is_none());
        assert!(book.get(keys[4]).is_some());
    }

    #[test]
    fn a_track_is_keyed_by_its_tab_title_artist_and_length() {
        let tab = TabId::from("tab");
        let other = TabId::from("other");
        let base = TrackKey::of(&tab, &now());
        assert_eq!(base, TrackKey::of(&tab, &now()));
        assert_ne!(base, TrackKey::of(&other, &now()));
        for changed in [
            NowPlaying {
                title: "B".into(),
                ..now()
            },
            NowPlaying {
                artist: "B".into(),
                ..now()
            },
            NowPlaying {
                duration: Some(241.0),
                ..now()
            },
        ] {
            assert_ne!(base, TrackKey::of(&tab, &changed));
        }
        assert_eq!(
            base,
            TrackKey::of(
                &tab,
                &NowPlaying {
                    position: 90.0,
                    ..now()
                }
            )
        );
    }

    #[test]
    fn loudness_weights_bass_over_highs_and_stays_in_range() {
        let mut bass = [0; BANDS];
        bass[..LOW_BANDS].fill(200);
        let mut highs = [0; BANDS];
        highs[LOW_BANDS..].fill(200);
        assert!(loudness(&bass) > loudness(&highs));
        assert_eq!(loudness(&[0; BANDS]), 0.0);
        assert_eq!(loudness(&[255; BANDS]), 1.0);
    }

    #[test]
    fn a_quiet_verse_draws_much_lower_than_the_loudest_part_of_its_track() {
        let start = Instant::now();
        let mut wave = TrackWave::default();
        assert_eq!(wave.peak(), PEAK_FLOOR);
        wave.record(0.1, 0.6, start);
        wave.record(0.5, 0.9, start + Duration::from_millis(33));
        assert_eq!(wave.peak(), 0.9);
        assert_eq!(against_peak(0.9, wave.peak()), 1.0);
        let verse = against_peak(0.6, wave.peak());
        assert!(verse < 0.45 && verse > 0.25);
        assert!(against_peak(0.05, PEAK_FLOOR) < 0.05);
    }

    #[test]
    fn a_position_maps_linearly_across_the_wave() {
        let bounds = gpui::Bounds::new(
            point(gpui::px(100.0), gpui::px(0.0)),
            size(gpui::px(200.0), gpui::px(16.0)),
        );
        assert_eq!(fraction_at(bounds, gpui::px(150.0)), 0.25);
        assert_eq!(fraction_at(bounds, gpui::px(50.0)), 0.0);
        assert_eq!(fraction_at(bounds, gpui::px(400.0)), 1.0);
    }
}
