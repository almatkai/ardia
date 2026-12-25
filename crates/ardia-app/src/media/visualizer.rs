pub(super) mod cdp;
mod detached;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ardia_state::settings::MusicVisualizer;
use ardia_state::{BrowserState, TabId, WindowId};
use ardia_ui::host::UiHost;
use ardia_ui::media::session::Session;
use ardia_ui::media::track_wave;
use ardia_ui::media::visualizer::spectrum::SpectrumChannel;
use futures::channel::oneshot;

use crate::coordinator::AppCoordinator;

const MOST_EQUALIZERS: usize = 4;
const MOST_RECORDED: usize = 4;

#[derive(Debug, Default)]
pub(crate) struct TapUse {
    drawn: AtomicBool,
    recorded: AtomicBool,
}

impl TapUse {
    fn set(&self, drawn: bool, recorded: bool) {
        self.drawn.store(drawn, Ordering::Relaxed);
        self.recorded.store(recorded, Ordering::Relaxed);
    }

    fn is_drawn(&self) -> bool {
        self.drawn.load(Ordering::Relaxed)
    }

    fn is_recorded(&self) -> bool {
        self.recorded.load(Ordering::Relaxed)
    }
}

#[derive(Debug)]
pub(crate) struct TapControl {
    generation: u64,
    cancel: Option<oneshot::Sender<()>>,
    usage: Arc<TapUse>,
}

impl AppCoordinator {
    pub(crate) fn note_visualizer_visibility(&self, window: &WindowId, visible: bool) {
        let changed = {
            let mut bridge = self.bridge.lock();
            if visible {
                bridge.media.visible_windows.insert(window.clone())
            } else {
                bridge.media.visible_windows.remove(window)
            }
        };
        if changed {
            self.post(|app| app.apply_page_media());
        }
    }

    pub(crate) fn spectrum_channel(&self, tab: &TabId) -> Option<Arc<SpectrumChannel>> {
        self.bridge.lock().media.spectrum.get(tab)
    }

    pub(crate) fn apply_spectrum(&self) {
        let state = self.store.snapshot();
        let enabled = state.settings.music_visualizer != MusicVisualizer::Off
            || state.settings.playing_tab_equalizer
            || state.settings.player_track_wave;
        let recorded = self.recorded_tracks(&state);
        let mut drawn = HashSet::new();
        {
            let mut bridge = self.bridge.lock();
            let media = &mut bridge.media;
            if enabled {
                media.book.prune(&state);
                for window in state
                    .windows
                    .values()
                    .filter(|w| w.kind.has_tabs() && media.visible_windows.contains(&w.id))
                {
                    let primary =
                        media
                            .book
                            .sidebar_player_tab(&state, &window.id, &window.profile_id);
                    let shown = state.settings.music_visualizer != MusicVisualizer::Off
                        || state.settings.player_track_wave;
                    let mut heard: Vec<TabId> = primary.filter(|_| shown).into_iter().collect();
                    if state.settings.playing_tab_equalizer {
                        let mut rows: Vec<(f64, TabId)> = media
                            .book
                            .sessions
                            .iter()
                            .filter(|(id, session)| {
                                session.now.is_playing()
                                    && state.tab(id.as_str()).is_some_and(|tab| {
                                        tab.window_id == window.id
                                            && (state.settings.playing_now_across_profiles
                                                || tab.profile_id == window.profile_id)
                                    })
                            })
                            .map(|(id, session)| (session.played_at, id.clone()))
                            .collect();
                        rows.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
                        heard.extend(rows.into_iter().take(MOST_EQUALIZERS).map(|(_, id)| id));
                    }
                    for tab in heard {
                        if state
                            .tab(tab.as_str())
                            .is_some_and(|tab| super::can_report_media(tab))
                            && media.book.session(&tab).is_some_and(|s| s.now.is_playing())
                        {
                            drawn.insert(tab);
                        }
                    }
                }
            }
        }
        let previous: Vec<TabId> = self
            .bridge
            .lock()
            .media
            .spectrum_taps
            .keys()
            .cloned()
            .collect();
        for tab in previous {
            if !drawn.contains(&tab) && !recorded.contains(&tab) {
                self.stop_spectrum(&tab);
            }
        }
        for tab in drawn.union(&recorded) {
            self.start_spectrum(tab, drawn.contains(tab), recorded.contains(tab));
        }
    }

    fn recorded_tracks(&self, state: &BrowserState) -> HashSet<TabId> {
        if !state.settings.player_track_wave || !state.settings.sidebar_media_controls {
            return HashSet::new();
        }
        let mut playing: Vec<(TabId, Session)> = {
            let bridge = self.bridge.lock();
            let book = &bridge.media.book;
            book.sessions
                .iter()
                .filter(|(id, session)| {
                    session.now.is_playing()
                        && track_wave::has_length(&session.now)
                        && book.has_player(id)
                        && state
                            .tab(id.as_str())
                            .is_some_and(|tab| super::can_report_media(tab))
                })
                .map(|(id, session)| (id.clone(), session.clone()))
                .collect()
        };
        playing.retain(|(id, session)| !session.now.is_call(self.media_access(id)));
        playing
            .sort_by(|(a, x), (b, y)| y.played_at.total_cmp(&x.played_at).then_with(|| a.cmp(b)));
        playing
            .into_iter()
            .take(MOST_RECORDED)
            .map(|(id, _)| id)
            .collect()
    }

    fn record_track_wave(&self, tab: &TabId, channel: &SpectrumChannel) {
        if let Some(session) = self.media_session_of(tab) {
            track_wave::record(tab, &session.now, &channel.snapshot());
        }
    }

    fn start_spectrum(&self, tab: &TabId, drawn: bool, recorded: bool) {
        let (Some(engine), Some(engine_tab)) = (self.engine(), self.engine_tab(tab)) else {
            return;
        };
        let (cancel, canceled) = oneshot::channel();
        let (generation, channel, usage) = {
            let mut bridge = self.bridge.lock();
            let media = &mut bridge.media;
            if let Some(tap) = media.spectrum_taps.get(tab) {
                tap.usage.set(drawn, recorded);
                return;
            }
            media.spectrum_generation += 1;
            let generation = media.spectrum_generation;
            let usage = Arc::new(TapUse::default());
            usage.set(drawn, recorded);
            media.spectrum_taps.insert(
                tab.clone(),
                TapControl {
                    generation,
                    cancel: Some(cancel),
                    usage: usage.clone(),
                },
            );
            (generation, media.spectrum.channel(tab), usage)
        };
        channel.set_running(true, ardia_ui::sidebar::motion_clock::now());
        let tab = tab.clone();
        let me = self.weak();
        let clock = self.clock();
        self.spawn(async move {
            let heard = || {
                if usage.is_recorded()
                    && let Some(me) = me.upgrade()
                {
                    me.record_track_wave(&tab, &channel);
                }
            };
            let pace = || {
                if usage.is_drawn() {
                    cdp::POLL_EVERY
                } else {
                    cdp::RECORD_EVERY
                }
            };
            cdp::run(
                engine.as_ref(),
                engine_tab,
                &channel,
                clock,
                canceled,
                pace,
                heard,
            )
            .await;
            if let Some(me) = me.upgrade() {
                me.finish_spectrum(&tab, generation);
            }
        });
        ardia_telemetry::counts::count("music_visualizer_taps");
    }

    fn finish_spectrum(&self, tab: &TabId, generation: u64) {
        let current = {
            let mut bridge = self.bridge.lock();
            let current = bridge
                .media
                .spectrum_taps
                .get(tab)
                .is_some_and(|tap| tap.generation == generation);
            if current {
                bridge.media.spectrum_taps.remove(tab);
            }
            current
        };
        if current && !self.is_shutting_down() {
            self.apply_spectrum();
        }
    }

    pub(crate) fn stop_spectrum(&self, tab: &TabId) {
        let (cancel, channel) = {
            let mut bridge = self.bridge.lock();
            let cancel = bridge
                .media
                .spectrum_taps
                .get_mut(tab)
                .and_then(|tap| tap.cancel.take());
            (cancel, bridge.media.spectrum.get(tab))
        };
        if let Some(cancel) = cancel {
            let _ = cancel.send(());
        }
        if let Some(channel) = channel {
            channel.set_running(false, ardia_ui::sidebar::motion_clock::now());
        }
    }
}
