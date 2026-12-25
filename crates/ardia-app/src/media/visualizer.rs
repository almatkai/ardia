pub(super) mod cdp;
mod detached;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::sync::Arc;

use ardia_state::settings::MusicVisualizer;
use ardia_state::{TabId, WindowId};
use ardia_ui::media::visualizer::spectrum::SpectrumChannel;
use futures::channel::oneshot;

use crate::coordinator::AppCoordinator;

const MOST_EQUALIZERS: usize = 4;

#[derive(Debug)]
pub(crate) struct TapControl {
    generation: u64,
    cancel: Option<oneshot::Sender<()>>,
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
        let mut wanted = HashSet::new();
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
                            wanted.insert(tab);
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
            if !wanted.contains(&tab) {
                self.stop_spectrum(&tab);
            }
        }
        for tab in wanted {
            self.start_spectrum(&tab);
        }
    }

    fn start_spectrum(&self, tab: &TabId) {
        let (Some(engine), Some(engine_tab)) = (self.engine(), self.engine_tab(tab)) else {
            return;
        };
        let (cancel, canceled) = oneshot::channel();
        let (generation, channel) = {
            let mut bridge = self.bridge.lock();
            let media = &mut bridge.media;
            if media.spectrum_taps.contains_key(tab) {
                return;
            }
            media.spectrum_generation += 1;
            let generation = media.spectrum_generation;
            media.spectrum_taps.insert(
                tab.clone(),
                TapControl {
                    generation,
                    cancel: Some(cancel),
                },
            );
            (generation, media.spectrum.channel(tab))
        };
        channel.set_running(true, ardia_ui::sidebar::motion_clock::now());
        let tab = tab.clone();
        let me = self.weak();
        let clock = self.clock();
        self.spawn(async move {
            cdp::run(engine.as_ref(), engine_tab, &channel, clock, canceled).await;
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
