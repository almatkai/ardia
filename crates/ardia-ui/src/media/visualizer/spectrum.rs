use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use ardia_state::TabId;
use parking_lot::Mutex;
use serde_json::Value;

use crate::host_data::{HostSignal, HostTopics};

pub const BANDS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spectrum {
    pub bands: [u8; BANDS],
    pub received: Option<Instant>,
    pub started: Option<Instant>,
    pub running: bool,
    pub unavailable: bool,
}

#[derive(Default)]
pub struct SpectrumChannel {
    state: Mutex<Spectrum>,
    pub signal: HostSignal,
}

impl std::fmt::Debug for SpectrumChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.snapshot().fmt(f)
    }
}

impl SpectrumChannel {
    pub fn snapshot(&self) -> Spectrum {
        *self.state.lock()
    }

    pub fn set_running(&self, running: bool, now: Instant) {
        let changed = {
            let mut state = self.state.lock();
            if state.running == running {
                false
            } else {
                *state = Spectrum {
                    running,
                    started: running.then_some(now),
                    ..Spectrum::default()
                };
                true
            }
        };
        if changed {
            self.signal.emit(HostTopics::PAGE);
        }
    }

    pub fn note(&self, value: &Value, now: Instant) -> bool {
        let unavailable = value
            .get("unavailable")
            .is_some_and(|value| value.as_bool() == Some(true) || value.as_str().is_some());
        let mut bands = [0; BANDS];
        if !unavailable {
            let Some(values) = value
                .get("b")
                .and_then(Value::as_array)
                .filter(|v| v.len() == BANDS)
            else {
                return false;
            };
            for (slot, value) in bands.iter_mut().zip(values) {
                let Some(value) = value.as_u64().and_then(|v| u8::try_from(v).ok()) else {
                    return false;
                };
                *slot = value;
            }
        }
        {
            let mut state = self.state.lock();
            if !state.running {
                return false;
            }
            state.bands = bands;
            state.received = Some(now);
            state.unavailable = unavailable;
        }
        self.signal.emit(HostTopics::PAGE);
        true
    }
}

#[derive(Debug, Default)]
pub struct SpectrumBook {
    channels: HashMap<TabId, Arc<SpectrumChannel>>,
}

impl SpectrumBook {
    pub fn channel(&mut self, tab: &TabId) -> Arc<SpectrumChannel> {
        Arc::clone(self.channels.entry(tab.clone()).or_default())
    }

    pub fn get(&self, tab: &TabId) -> Option<Arc<SpectrumChannel>> {
        self.channels.get(tab).cloned()
    }

    pub fn forget(&mut self, tab: &TabId, now: Instant) {
        if let Some(channel) = self.channels.remove(tab) {
            channel.set_running(false, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_refuses_unbounded_or_invalid_page_data_and_late_frames() {
        let channel = SpectrumChannel::default();
        let now = crate::sidebar::motion_clock::now();
        assert!(!channel.note(&serde_json::json!({"b": vec![1; 32]}), now));
        channel.set_running(true, now);
        for value in [
            serde_json::json!({"b": [1]}),
            serde_json::json!({"b": vec![256; 32]}),
            serde_json::json!({"b": vec![-1; 32]}),
        ] {
            assert!(!channel.note(&value, now));
        }
        assert!(channel.note(&serde_json::json!({"b": vec![255; 32]}), now));
        assert_eq!(channel.snapshot().bands, [255; BANDS]);
        assert!(channel.note(&serde_json::json!({"unavailable": "protected-media"}), now));
        assert!(channel.snapshot().unavailable);
        channel.set_running(false, now);
        assert!(!channel.note(&serde_json::json!({"b": vec![255; 32]}), now));
    }
}
