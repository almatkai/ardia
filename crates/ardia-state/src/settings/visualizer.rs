use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use super::{MusicVisualizer, MusicVisualizerColors, Settings, SettingsPatch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualizerKnob {
    Height,
    Brightness,
    Sensitivity,
    Detail,
    Speed,
}

impl VisualizerKnob {
    pub const ALL: [VisualizerKnob; 5] = [
        VisualizerKnob::Height,
        VisualizerKnob::Brightness,
        VisualizerKnob::Sensitivity,
        VisualizerKnob::Detail,
        VisualizerKnob::Speed,
    ];

    pub const fn range(self) -> (f64, f64) {
        match self {
            VisualizerKnob::Height => (0.2, 2.0),
            VisualizerKnob::Brightness => (0.2, 1.6),
            VisualizerKnob::Sensitivity | VisualizerKnob::Detail => (0.4, 1.6),
            VisualizerKnob::Speed => (0.2, 3.0),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualizerTuning {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sensitivity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<MusicVisualizerColors>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl VisualizerTuning {
    pub const FROM: &str = "#3d7bff";
    pub const TO: &str = "#ff5fa8";

    const fn slot(&self, knob: VisualizerKnob) -> Option<f64> {
        match knob {
            VisualizerKnob::Height => self.height,
            VisualizerKnob::Brightness => self.brightness,
            VisualizerKnob::Sensitivity => self.sensitivity,
            VisualizerKnob::Detail => self.detail,
            VisualizerKnob::Speed => self.speed,
        }
    }

    pub fn get(&self, knob: VisualizerKnob) -> f64 {
        self.slot(knob).unwrap_or(1.0)
    }

    pub fn set(&mut self, knob: VisualizerKnob, value: f64) {
        let (low, high) = knob.range();
        let value = (value.clamp(low, high) * 100.0).round() / 100.0;
        let value = (value != 1.0).then_some(value);
        match knob {
            VisualizerKnob::Height => self.height = value,
            VisualizerKnob::Brightness => self.brightness = value,
            VisualizerKnob::Sensitivity => self.sensitivity = value,
            VisualizerKnob::Detail => self.detail = value,
            VisualizerKnob::Speed => self.speed = value,
        }
    }

    pub fn ends(&self) -> (&str, &str) {
        (
            self.from.as_deref().unwrap_or(Self::FROM),
            self.to.as_deref().unwrap_or(Self::TO),
        )
    }

    fn valid(&self) -> bool {
        VisualizerKnob::ALL.into_iter().all(|knob| {
            let (low, high) = knob.range();
            self.slot(knob)
                .is_none_or(|value| (low..=high).contains(&value))
        }) && [&self.from, &self.to]
            .into_iter()
            .flatten()
            .all(|hex| hex_color(hex))
    }
}

fn hex_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(super) fn tunings(all: &IndexMap<String, VisualizerTuning>) -> bool {
    all.values().all(VisualizerTuning::valid)
}

impl Settings {
    pub fn visualizer_tuning(&self, style: MusicVisualizer) -> VisualizerTuning {
        self.music_visualizer_tuning
            .get(style.key())
            .cloned()
            .unwrap_or_default()
    }

    pub fn visualizer_colors(&self, style: MusicVisualizer) -> MusicVisualizerColors {
        self.visualizer_tuning(style)
            .colors
            .unwrap_or(self.music_visualizer_colors)
    }

    pub fn tune_visualizer(
        &self,
        style: MusicVisualizer,
        change: impl FnOnce(&mut VisualizerTuning),
    ) -> SettingsPatch {
        let mut all = self.music_visualizer_tuning.clone();
        let mut tuning = self.visualizer_tuning(style);
        change(&mut tuning);
        if tuning == VisualizerTuning::default() {
            all.shift_remove(style.key());
        } else {
            all.insert(style.key().to_owned(), tuning);
        }
        SettingsPatch::new().set("musicVisualizerTuning", all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_style_keeps_its_own_tuning_and_defaults_leave_no_trace() {
        let mut settings = Settings::default();
        let dots = settings.tune_visualizer(MusicVisualizer::Dots, |tuning| {
            tuning.set(VisualizerKnob::Height, 0.5);
            tuning.colors = Some(MusicVisualizerColors::Custom);
        });
        assert_eq!(
            dots.0[0].1,
            json!({"dots": {"height": 0.5, "colors": "custom"}})
        );
        settings.music_visualizer_tuning = serde_json::from_value(dots.0[0].1.clone()).unwrap();
        let tuned = settings.visualizer_tuning(MusicVisualizer::Dots);
        assert_eq!(tuned.get(VisualizerKnob::Height), 0.5);
        assert_eq!(tuned.get(VisualizerKnob::Speed), 1.0);
        assert_eq!(
            settings.visualizer_colors(MusicVisualizer::Dots),
            MusicVisualizerColors::Custom
        );
        assert_eq!(
            settings.visualizer_colors(MusicVisualizer::Lava),
            MusicVisualizerColors::Space
        );
        let back = settings.tune_visualizer(MusicVisualizer::Dots, |tuning| {
            tuning.set(VisualizerKnob::Height, 1.001);
            tuning.colors = None;
        });
        assert_eq!(back.0[0].1, json!({}));
    }

    #[test]
    fn tuning_out_of_range_or_with_a_bad_colour_is_refused() {
        let reads = |value: serde_json::Value| {
            serde_json::from_value::<IndexMap<String, VisualizerTuning>>(value)
                .is_ok_and(|all| tunings(&all))
        };
        assert!(reads(json!({"beam": {"speed": 3.0, "from": "#00ff88"}})));
        assert!(!reads(json!({"beam": {"speed": 9.0}})));
        assert!(!reads(json!({"beam": {"to": "red"}})));
        assert!(!reads(json!({"beam": {"to": "#ffé1"}})));
        let mut tuning = VisualizerTuning::default();
        for knob in VisualizerKnob::ALL {
            tuning.set(knob, 100.0);
        }
        assert!(tuning.valid());
    }
}
