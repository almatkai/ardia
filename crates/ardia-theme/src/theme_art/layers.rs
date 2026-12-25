use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhotoFilter {
    #[default]
    Tint,
    Multiply,
    Screen,
    Overlay,
    Color,
}

impl PhotoFilter {
    pub const ALL: [Self; 5] = [
        Self::Tint,
        Self::Multiply,
        Self::Screen,
        Self::Overlay,
        Self::Color,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Tint => "tint",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Color => "color",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|filter| filter.key() == key)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PatternKind {
    #[default]
    Dots,
    Grid,
    Lines,
    Diagonal,
    Crosshatch,
    Checks,
    Waves,
    Triangles,
    Hexagons,
    Plus,
}

impl PatternKind {
    pub const ALL: [Self; 10] = [
        Self::Dots,
        Self::Grid,
        Self::Lines,
        Self::Diagonal,
        Self::Crosshatch,
        Self::Checks,
        Self::Waves,
        Self::Triangles,
        Self::Hexagons,
        Self::Plus,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Dots => "dots",
            Self::Grid => "grid",
            Self::Lines => "lines",
            Self::Diagonal => "diagonal",
            Self::Crosshatch => "crosshatch",
            Self::Checks => "checks",
            Self::Waves => "waves",
            Self::Triangles => "triangles",
            Self::Hexagons => "hexagons",
            Self::Plus => "plus",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PatternInk {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemePhoto {
    pub file: String,
    pub opacity: f64,
    pub filter: f64,
    pub filter_mode: PhotoFilter,
}

impl Default for ThemePhoto {
    fn default() -> Self {
        Self {
            file: String::new(),
            opacity: 100.0,
            filter: 35.0,
            filter_mode: PhotoFilter::Tint,
        }
    }
}

impl ThemePhoto {
    pub fn valid_file(file: &str) -> bool {
        (1..=96).contains(&file.len())
            && file
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
            && [".jpg", ".jpeg", ".png"]
                .iter()
                .any(|suffix| file.ends_with(suffix))
    }

    pub(super) fn sanitize(value: &Value) -> Option<Self> {
        let file = value.get("file")?.as_str()?;
        if !Self::valid_file(file) {
            return None;
        }
        let defaults = Self::default();
        Some(Self {
            file: file.to_owned(),
            opacity: number(&value["opacity"], defaults.opacity, 0.0, 100.0),
            filter: number(&value["filter"], defaults.filter, 0.0, 100.0),
            filter_mode: value["filterMode"]
                .as_str()
                .and_then(PhotoFilter::from_key)
                .unwrap_or_default(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemePattern {
    pub kind: PatternKind,
    pub opacity: f64,
    pub scale: f64,
    pub ink: PatternInk,
}

impl Default for ThemePattern {
    fn default() -> Self {
        Self {
            kind: PatternKind::Dots,
            opacity: 20.0,
            scale: 100.0,
            ink: PatternInk::Light,
        }
    }
}

impl ThemePattern {
    pub(super) fn sanitize(value: &Value) -> Option<Self> {
        let defaults = Self::default();
        Some(Self {
            kind: PatternKind::from_key(value.get("kind")?.as_str()?)?,
            opacity: number(&value["opacity"], defaults.opacity, 0.0, 100.0),
            scale: number(&value["scale"], defaults.scale, 50.0, 200.0),
            ink: if value["ink"] == "dark" {
                PatternInk::Dark
            } else {
                PatternInk::Light
            },
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeEffects {
    pub blur: f64,
    pub brightness: f64,
    pub saturation: f64,
}

impl Default for ThemeEffects {
    fn default() -> Self {
        Self {
            blur: 0.0,
            brightness: 0.0,
            saturation: 100.0,
        }
    }
}

impl ThemeEffects {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    pub fn tone_is_plain(&self) -> bool {
        self.brightness == 0.0 && self.saturation == 100.0
    }

    pub fn toned(&self, color: [f64; 3]) -> [f64; 3] {
        if self.tone_is_plain() {
            return color;
        }
        let [r, g, b] = color;
        let grey = 0.3 * r + 0.59 * g + 0.11 * b;
        color.map(|v| {
            (grey + (v - grey) * self.saturation / 100.0 + self.brightness / 100.0).clamp(0.0, 1.0)
        })
    }

    pub(super) fn sanitize(value: Option<&Value>, legacy_blur: Option<f64>) -> Self {
        let defaults = Self::default();
        let Some(value) = value else {
            return Self {
                blur: legacy_blur
                    .filter(|v| v.is_finite())
                    .map_or(0.0, |v| v.clamp(0.0, 40.0)),
                ..defaults
            };
        };
        Self {
            blur: number(&value["blur"], defaults.blur, 0.0, 40.0),
            brightness: number(&value["brightness"], defaults.brightness, -50.0, 50.0),
            saturation: number(&value["saturation"], defaults.saturation, 0.0, 200.0),
        }
    }
}

fn number(value: &Value, fallback: f64, min: f64, max: f64) -> f64 {
    value
        .as_f64()
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
        .clamp(min, max)
}
