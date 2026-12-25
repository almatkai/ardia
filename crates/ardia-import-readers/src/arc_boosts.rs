use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ardia_state::boosts::{Boost, MAX_CODE_BYTES, SIZES, TextCase, Tint, safe_selector, site_of};
use serde_json::Value;

use super::leveldb::{Reader, values_under};

const CACHE: &str = "firestore/Arc/bcny-arc-server/main";
const BOOST_KEYS: &[u8] = b"\x85remote_document\x00\x01\xBEboosts\x00\x01\xBE";
const DOCUMENT: u64 = 2;
const DOCUMENT_FIELDS: u64 = 2;
const ENTRY_KEY: u64 = 1;
const ENTRY_VALUE: u64 = 2;
const BOOLEAN: u64 = 1;
const STRING: u64 = 17;
const BRIGHTNESS_SPAN: f64 = 50.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ArcBoost {
    pub site: String,
    pub boost: Boost,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArcBoosts {
    pub boosts: Vec<ArcBoost>,
    pub skipped: usize,
}

enum Wire<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

fn fields(message: &[u8]) -> Vec<(u64, Wire<'_>)> {
    let mut rest = Reader(message);
    let mut out = Vec::new();
    while let Some(tag) = rest.varint() {
        let wire = match tag & 7 {
            0 => rest.varint().map(Wire::Number),
            1 => rest.take(8).map(Wire::Bytes),
            2 => rest.sized().map(Wire::Bytes),
            5 => rest.take(4).map(Wire::Bytes),
            _ => None,
        };
        let Some(wire) = wire else {
            break;
        };
        out.push((tag >> 3, wire));
    }
    out
}

fn nested(message: &[u8], number: u64) -> impl Iterator<Item = &[u8]> {
    fields(message)
        .into_iter()
        .filter_map(move |(found, wire)| match wire {
            Wire::Bytes(bytes) if found == number => Some(bytes),
            _ => None,
        })
}

fn text_of(value: &[u8]) -> Option<String> {
    fields(value)
        .into_iter()
        .find_map(|(number, wire)| match (number, wire) {
            (STRING, Wire::Bytes(text)) => std::str::from_utf8(text).ok().map(str::to_owned),
            (BOOLEAN, Wire::Number(on)) => Some((on != 0).to_string()),
            _ => None,
        })
}

fn document(value: &[u8]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for document in nested(value, DOCUMENT) {
        for entry in nested(document, DOCUMENT_FIELDS) {
            let key = nested(entry, ENTRY_KEY)
                .next()
                .and_then(|key| std::str::from_utf8(key).ok());
            let value = nested(entry, ENTRY_VALUE).next().and_then(text_of);
            if let (Some(key), Some(value)) = (key, value) {
                out.insert(key.to_owned(), value);
            }
        }
    }
    out
}

fn site(pattern: &str) -> Option<String> {
    let host = pattern.trim();
    let host = host.strip_prefix("*.").unwrap_or(host);
    if host.contains(['*', '/', '?', '#', '@']) {
        return None;
    }
    site_of(&format!("https://{host}/"))
}

fn nearest_size(level: f64) -> u16 {
    if !level.is_finite() || level <= 0.0 {
        return 100;
    }
    SIZES
        .into_iter()
        .min_by(|a, b| {
            (f64::from(*a) - level)
                .abs()
                .total_cmp(&(f64::from(*b) - level).abs())
        })
        .unwrap_or(100)
}

fn code(data: &Value, key: &str) -> String {
    data.get(key)
        .and_then(Value::as_str)
        .filter(|code| code.len() <= MAX_CODE_BYTES)
        .map(|code| code.trim().to_owned())
        .unwrap_or_default()
}

fn boost_of(data: &Value) -> Boost {
    let mut boost = Boost {
        css: code(data, "css"),
        js: code(data, "js"),
        ..Boost::default()
    };
    if let Some(zaps) = data.get("zaps").and_then(Value::as_array) {
        for selector in zaps.iter().filter_map(Value::as_str).map(str::trim) {
            if safe_selector(selector) {
                boost.zap(selector);
            }
        }
    }
    boost.font = data
        .pointer("/font/family")
        .and_then(Value::as_str)
        .map(|font| font.trim().to_owned())
        .filter(|font| !font.is_empty());
    boost.case = match data.get("textTransform").and_then(Value::as_str) {
        Some("uppercase") => TextCase::Uppercase,
        Some("lowercase") => TextCase::Lowercase,
        Some("capitalize") => TextCase::Capitalize,
        _ => TextCase::None,
    };
    boost.size = data
        .pointer("/textZoom/level")
        .and_then(Value::as_f64)
        .map_or(100, nearest_size);
    if let Some(colors) = data.pointer("/colorScheme/colorWheelDriven/_0") {
        let number = |path: &str| colors.pointer(path).and_then(Value::as_f64);
        boost.tint = number("/primaryHueDegrees")
            .zip(number("/primarySaturation"))
            .and_then(|(hue, strength)| Tint::new(hue, strength));
        boost.dark = colors.get("invertLightness").and_then(Value::as_bool) == Some(true);
        if let Some(shift) = number("/advancedSettings/lightnessShift").filter(|v| v.is_finite()) {
            boost.brightness = (100.0 + shift.clamp(-1.0, 1.0) * BRIGHTNESS_SPAN).round() as u16;
        }
    }
    boost.sanitized()
}

fn join_code(first: &mut String, second: &str) {
    if second.is_empty() || first.len() + second.len() + 1 > MAX_CODE_BYTES {
        return;
    }
    if !first.is_empty() {
        first.push('\n');
    }
    first.push_str(second);
}

fn merge(kept: &mut Boost, older: &Boost) {
    kept.tint = kept.tint.or(older.tint);
    kept.dark |= older.dark;
    kept.font = kept.font.take().or_else(|| older.font.clone());
    if kept.case == TextCase::None {
        kept.case = older.case;
    }
    if kept.size == 100 {
        kept.size = older.size;
    }
    if kept.brightness == 100 {
        kept.brightness = older.brightness;
    }
    for selector in &older.zaps {
        kept.zap(selector);
    }
    join_code(&mut kept.css, &older.css);
    join_code(&mut kept.js, &older.js);
}

pub fn cache_of(arc_folder: &Path) -> Option<PathBuf> {
    Some(arc_folder.parent()?.join(CACHE))
}

pub fn load(arc_folder: &Path) -> ArcBoosts {
    let Some(cache) = cache_of(arc_folder) else {
        return ArcBoosts::default();
    };
    let mut documents: Vec<HashMap<String, String>> = values_under(&cache, BOOST_KEYS)
        .iter()
        .map(|(_, value)| document(value))
        .collect();
    let on = |document: &HashMap<String, String>| {
        document.get("isActive").map(String::as_str) != Some("false")
    };
    documents.sort_by(|a, b| {
        on(b)
            .cmp(&on(a))
            .then_with(|| b.get("lastModified").cmp(&a.get("lastModified")))
    });
    let mut out = ArcBoosts::default();
    for document in &documents {
        let Some(data) = document
            .get("data")
            .and_then(|data| serde_json::from_str::<Value>(data).ok())
            .filter(Value::is_object)
        else {
            continue;
        };
        let mut boost = boost_of(&data);
        if boost.is_plain() {
            continue;
        }
        let Some(site) = document.get("hostPattern").and_then(|host| site(host)) else {
            out.skipped += 1;
            continue;
        };
        boost.enabled = on(document);
        match out.boosts.iter_mut().find(|known| known.site == site) {
            Some(known) if known.boost.enabled == boost.enabled => merge(&mut known.boost, &boost),
            Some(_) => out.skipped += 1,
            None => out.boosts.push(ArcBoost { site, boost }),
        }
    }
    out
}

#[cfg(any(test, feature = "test-hooks"))]
pub mod samples {
    use super::*;

    pub(crate) fn varint(mut value: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while value >= 0x80 {
            out.push((value & 0x7F) as u8 | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
        out
    }

    pub(crate) fn sized(bytes: &[u8]) -> Vec<u8> {
        [varint(bytes.len()), bytes.to_vec()].concat()
    }

    fn field(number: u64, bytes: &[u8]) -> Vec<u8> {
        [varint(((number << 3) | 2) as usize), sized(bytes)].concat()
    }

    pub fn log(boosts: &[&[(&str, &str)]]) -> Vec<u8> {
        let mut batch = 1_u64.to_le_bytes().to_vec();
        batch.extend((boosts.len() as u32).to_le_bytes());
        for (at, boost) in boosts.iter().enumerate() {
            let body: Vec<u8> = boost
                .iter()
                .flat_map(|(key, value)| {
                    let entry = [
                        field(ENTRY_KEY, key.as_bytes()),
                        field(ENTRY_VALUE, &field(STRING, value.as_bytes())),
                    ]
                    .concat();
                    field(DOCUMENT_FIELDS, &entry)
                })
                .collect();
            batch.push(1);
            batch.extend(sized(
                &[BOOST_KEYS, format!("boost-{at}").as_bytes()].concat(),
            ));
            batch.extend(sized(&field(DOCUMENT, &body)));
        }
        assert!(batch.len() < 32_000, "one log block holds the sample");
        let mut out = vec![0; 4];
        out.extend((batch.len() as u16).to_le_bytes());
        out.push(1);
        out.extend(batch);
        out
    }

    pub fn write(arc_folder: &Path, boosts: &[&[(&str, &str)]]) {
        let cache = cache_of(arc_folder).unwrap();
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("000003.log"), log(boosts)).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(boosts: &[&[(&str, &str)]]) -> ArcBoosts {
        let home = tempfile::tempdir().unwrap();
        let arc = home.path().join("Arc");
        std::fs::create_dir_all(&arc).unwrap();
        samples::write(&arc, boosts);
        load(&arc)
    }

    #[test]
    fn a_boost_keeps_its_look_zaps_and_code() {
        let data = r##"{
            "zaps": ["#promo", ".ad > div", "", "a{}"],
            "css": "body { margin: 0 }",
            "js": "document.title = 'Notes';",
            "font": {"family": "Georgia"},
            "textTransform": "uppercase",
            "textZoom": {"level": 125},
            "colorScheme": {"colorWheelDriven": {"_0": {
                "primaryHueDegrees": 450, "primarySaturation": 0.5, "invertLightness": true,
                "advancedSettings": {"lightnessShift": 0.2}
            }}}
        }"##;
        let found = read(&[&[
            ("hostPattern", "*.www.Example.com"),
            ("isActive", "true"),
            ("title", "Matte"),
            ("data", data),
        ]]);
        assert_eq!((found.boosts.len(), found.skipped), (1, 0));
        assert_eq!(found.boosts[0].site, "example.com");
        let boost = &found.boosts[0].boost;
        assert!(boost.enabled && boost.dark);
        assert_eq!(boost.zaps, ["#promo", ".ad > div"]);
        assert_eq!(boost.css, "body { margin: 0 }");
        assert_eq!(boost.js, "document.title = 'Notes';");
        assert!(!boost.js_enabled, "a script waits until it's turned on");
        assert_eq!(boost.font.as_deref(), Some("Georgia"));
        assert_eq!((boost.case, boost.size), (TextCase::Uppercase, 130));
        assert_eq!(boost.tint, Tint::new(90.0, 0.5));
        assert_eq!(boost.brightness, 110);
    }

    #[test]
    fn boosts_for_one_site_join_and_the_ones_in_use_win() {
        let found = read(&[
            &[
                ("hostPattern", "a.example"),
                ("isActive", "false"),
                ("lastModified", "2026-12-01T00:00:00Z"),
                ("data", r#"{"css": "off {}"}"#),
            ],
            &[
                ("hostPattern", "a.example"),
                ("isActive", "true"),
                ("lastModified", "2026-01-01T00:00:00Z"),
                (
                    "data",
                    r#"{"css": "older {}", "zaps": [".old"], "font": {"family": "Arial"}}"#,
                ),
            ],
            &[
                ("hostPattern", "a.example"),
                ("isActive", "true"),
                ("lastModified", "2026-06-01T00:00:00Z"),
                (
                    "data",
                    r#"{"css": "newer {}", "font": {"family": "Georgia"}}"#,
                ),
            ],
            &[
                ("hostPattern", "off.example"),
                ("isActive", "false"),
                ("data", r#"{"zaps": [".x"]}"#),
            ],
        ]);
        assert_eq!(found.skipped, 1);
        assert_eq!(
            found
                .boosts
                .iter()
                .map(|b| b.site.as_str())
                .collect::<Vec<_>>(),
            ["a.example", "off.example"]
        );
        let joined = &found.boosts[0].boost;
        assert_eq!(joined.css, "newer {}\nolder {}");
        assert_eq!(joined.font.as_deref(), Some("Georgia"));
        assert_eq!(joined.zaps, [".old"]);
        assert!(!found.boosts[1].boost.enabled);
    }

    #[test]
    fn empty_unreadable_and_everywhere_boosts_stay_behind() {
        let found = read(&[
            &[("hostPattern", "plain.example"), ("data", "{}")],
            &[("hostPattern", "broken.example"), ("data", "{")],
            &[("hostPattern", "nodata.example")],
            &[("hostPattern", "*"), ("data", r#"{"css": "b {}"}"#)],
            &[
                ("hostPattern", "a.example/path"),
                ("data", r#"{"css": "b {}"}"#),
            ],
        ]);
        assert_eq!(found.boosts, []);
        assert_eq!(found.skipped, 2);
        assert_eq!(load(Path::new("/nowhere/Arc")), ArcBoosts::default());
    }
}
