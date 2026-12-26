use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::persistence::documents::{DocRead, read_versioned, write_versioned};
use crate::persistence::{DataDir, PersistError};

pub mod zaps;

pub const DOCUMENT: &str = "boosts.json";
pub const VERSION: u64 = 1;
pub const MAX_SITES: usize = 4096;
pub const MAX_ZAPS: usize = 256;
pub const MAX_SELECTOR_BYTES: usize = 1024;
pub const MAX_CODE_BYTES: usize = 256 * 1024;
pub const MAX_FONT_BYTES: usize = 128;
pub const ADJUST_MIN: u16 = 50;
pub const ADJUST_MAX: u16 = 150;
pub const SATURATION_MAX: u16 = 200;
pub const OPACITY_MIN: u16 = 0;
pub const MAX_ELEMENTS: usize = 128;
pub const SIZES: [u16; 5] = [85, 100, 115, 130, 150];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextCase {
    #[default]
    None,
    Lowercase,
    Uppercase,
    Capitalize,
}

impl TextCase {
    pub fn next(self) -> TextCase {
        match self {
            TextCase::None => TextCase::Lowercase,
            TextCase::Lowercase => TextCase::Uppercase,
            TextCase::Uppercase => TextCase::Capitalize,
            TextCase::Capitalize => TextCase::None,
        }
    }

    fn css(self) -> Option<&'static str> {
        match self {
            TextCase::None => None,
            TextCase::Lowercase => Some("lowercase"),
            TextCase::Uppercase => Some("uppercase"),
            TextCase::Capitalize => Some("capitalize"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    Soft,
    Night,
    Paper,
}

impl Look {
    fn background(self) -> Option<Tint> {
        match self {
            Look::Soft => None,
            Look::Night => Tint::new(235.0, 0.35),
            Look::Paper => Tint::new(42.0, 0.3),
        }
    }

    fn accents(self) -> Option<Tint> {
        match self {
            Look::Night => Tint::new(250.0, 0.8),
            Look::Soft | Look::Paper => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tint {
    pub hue: f64,
    pub strength: f64,
}

impl Tint {
    pub fn new(hue: f64, strength: f64) -> Option<Tint> {
        if !hue.is_finite() || !strength.is_finite() || strength < 0.005 {
            return None;
        }
        Some(Tint {
            hue: hue.rem_euclid(360.0),
            strength: strength.min(1.0),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shade {
    pub tint: Option<Tint>,
    pub light: u16,
    pub saturation: u16,
}

impl Default for Shade {
    fn default() -> Shade {
        Shade {
            tint: None,
            light: 100,
            saturation: 100,
        }
    }
}

impl Shade {
    pub fn is_plain(&self) -> bool {
        *self == Shade::default()
    }

    fn sanitized(self) -> Shade {
        Shade {
            tint: self
                .tint
                .and_then(|tint| Tint::new(tint.hue, tint.strength)),
            light: self.light.clamp(ADJUST_MIN, ADJUST_MAX),
            saturation: self.saturation.min(SATURATION_MAX),
        }
    }

    fn changed(self) -> Option<Shade> {
        Some(self.sanitized()).filter(|shade| !shade.is_plain())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ElementStyle {
    pub selector: String,
    #[serde(skip_serializing_if = "Shade::is_plain")]
    pub background: Shade,
    #[serde(skip_serializing_if = "Shade::is_plain")]
    pub text: Shade,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<u16>,
}

impl ElementStyle {
    pub fn new(selector: &str) -> ElementStyle {
        ElementStyle {
            selector: selector.to_owned(),
            ..ElementStyle::default()
        }
    }

    pub fn is_plain(&self) -> bool {
        self.background.tint.is_none() && self.text.tint.is_none() && self.opacity.is_none()
    }

    fn sanitized(self) -> ElementStyle {
        let colored = |shade: Shade| {
            let shade = shade.sanitized();
            if shade.tint.is_some() {
                shade
            } else {
                Shade::default()
            }
        };
        ElementStyle {
            background: colored(self.background),
            text: colored(self.text),
            opacity: self.opacity.map(|opacity| opacity.min(100)),
            selector: self.selector,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Paint {
    pub tint: Option<Tint>,
    pub dark: bool,
    pub background: Option<Shade>,
    pub text: Option<Shade>,
    pub accents: Option<Shade>,
    pub photos: Option<Shade>,
    pub opacity: Option<u16>,
    pub elements: Vec<ElementStyle>,
    pub look: Option<Look>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Boost {
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    pub tint: Option<Tint>,
    #[serde(skip_serializing_if = "Shade::is_plain")]
    pub background: Shade,
    #[serde(skip_serializing_if = "Shade::is_plain")]
    pub text: Shade,
    #[serde(skip_serializing_if = "Shade::is_plain")]
    pub accents: Shade,
    #[serde(skip_serializing_if = "Shade::is_plain")]
    pub photos: Shade,
    #[serde(skip_serializing_if = "is_solid")]
    pub opacity: u16,
    pub dark: bool,
    pub brightness: u16,
    pub contrast: u16,
    pub saturation: u16,
    pub font: Option<String>,
    pub size: u16,
    pub case: TextCase,
    pub zaps: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<ElementStyle>,
    pub css: String,
    pub js: String,
    pub js_enabled: bool,
}

impl Default for Boost {
    fn default() -> Boost {
        Boost {
            enabled: true,
            look: None,
            tint: None,
            background: Shade::default(),
            text: Shade::default(),
            accents: Shade::default(),
            photos: Shade::default(),
            opacity: 100,
            dark: false,
            brightness: 100,
            contrast: 100,
            saturation: 100,
            font: None,
            size: 100,
            case: TextCase::None,
            zaps: Vec::new(),
            elements: Vec::new(),
            css: String::new(),
            js: String::new(),
            js_enabled: false,
        }
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes the field by reference"
)]
fn is_solid(opacity: &u16) -> bool {
    *opacity == 100
}

pub fn safe_selector(selector: &str) -> bool {
    !selector.trim().is_empty()
        && selector.len() <= MAX_SELECTOR_BYTES
        && !selector
            .chars()
            .any(|c| c.is_control() || matches!(c, '{' | '}' | ';' | '@' | '<'))
        && !selector.contains("/*")
        && closes_what_it_opens(selector)
}

fn closes_what_it_opens(selector: &str) -> bool {
    let mut open = Vec::new();
    let mut quote = None;
    let mut chars = selector.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if chars.next().is_none() {
                return false;
            }
            continue;
        }
        match (quote, c) {
            (Some(mark), c) if c == mark => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => open.push(')'),
            (None, '[') => open.push(']'),
            (None, ')' | ']') if open.pop() != Some(c) => return false,
            _ => {}
        }
    }
    quote.is_none() && open.is_empty()
}

fn font_list(font: &str) -> String {
    let name = match font {
        "system-ui" => return "system-ui".into(),
        "ui-serif" => return "ui-serif,\"New York\",Georgia,serif".into(),
        "ui-monospace" => return "ui-monospace,\"SF Mono\",Menlo,monospace".into(),
        name => name,
    };
    let quoted: String = name
        .chars()
        .filter(|c| !c.is_control())
        .flat_map(|c| {
            let escape = matches!(c, '"' | '\\').then_some('\\');
            escape.into_iter().chain([c])
        })
        .collect();
    format!("\"{quoted}\",system-ui")
}

impl Boost {
    pub fn is_plain(&self) -> bool {
        *self == Boost::default()
    }

    pub fn sanitized(mut self) -> Boost {
        self.tint = self
            .tint
            .and_then(|tint| Tint::new(tint.hue, tint.strength));
        for shade in [
            &mut self.background,
            &mut self.text,
            &mut self.accents,
            &mut self.photos,
        ] {
            *shade = shade.sanitized();
        }
        self.opacity = self.opacity.clamp(OPACITY_MIN, 100);
        for percent in [
            &mut self.brightness,
            &mut self.contrast,
            &mut self.saturation,
        ] {
            *percent = (*percent).clamp(ADJUST_MIN, ADJUST_MAX);
        }
        if !SIZES.contains(&self.size) {
            self.size = 100;
        }
        self.font = self.font.filter(|font| {
            !font.trim().is_empty()
                && font.len() <= MAX_FONT_BYTES
                && !font.chars().any(char::is_control)
        });
        let mut zaps: Vec<String> = Vec::new();
        for zap in std::mem::take(&mut self.zaps) {
            if safe_selector(&zap) && !zaps.contains(&zap) && zaps.len() < MAX_ZAPS {
                zaps.push(zap);
            }
        }
        self.zaps = zaps;
        let mut elements: Vec<ElementStyle> = Vec::new();
        for element in std::mem::take(&mut self.elements) {
            let element = element.sanitized();
            let known = elements
                .iter()
                .any(|other| other.selector == element.selector);
            if !element.is_plain()
                && !known
                && safe_selector(&element.selector)
                && elements.len() < MAX_ELEMENTS
            {
                elements.push(element);
            }
        }
        self.elements = elements;
        for code in [&mut self.css, &mut self.js] {
            if code.len() > MAX_CODE_BYTES {
                code.clear();
            }
        }
        self
    }

    pub fn zap(&mut self, selector: &str) -> bool {
        let room = self.zaps.len() < MAX_ZAPS && !self.zaps.iter().any(|known| known == selector);
        let added = room && safe_selector(selector);
        if added {
            self.zaps.push(selector.to_owned());
        }
        added
    }

    pub fn restore(&mut self, selector: &str) -> bool {
        let before = self.zaps.len();
        self.zaps.retain(|known| known != selector);
        before != self.zaps.len()
    }

    pub fn element(&self, selector: &str) -> Option<&ElementStyle> {
        self.elements
            .iter()
            .find(|element| element.selector == selector)
    }

    pub fn has_room_for_element(&self) -> bool {
        self.elements.len() < MAX_ELEMENTS
    }

    pub fn style_element(&mut self, selector: &str, change: impl FnOnce(&mut ElementStyle)) {
        let at = self
            .elements
            .iter()
            .position(|element| element.selector == selector);
        let mut element = at.map_or_else(
            || ElementStyle::new(selector),
            |at| self.elements[at].clone(),
        );
        change(&mut element);
        let element = element.sanitized();
        match at {
            Some(at) if element.is_plain() => {
                self.elements.remove(at);
            }
            Some(at) => self.elements[at] = element,
            None if !element.is_plain()
                && safe_selector(selector)
                && self.has_room_for_element() =>
            {
                self.elements.push(element);
            }
            None => {}
        }
    }

    pub fn next_size(&self) -> u16 {
        let at = SIZES.iter().position(|size| *size == self.size);
        SIZES[at.map_or(1, |at| (at + 1) % SIZES.len())]
    }

    fn filter(&self) -> Option<String> {
        let mut parts = Vec::new();
        for (name, percent) in [
            ("brightness", self.brightness),
            ("contrast", self.contrast),
            ("saturate", self.saturation),
        ] {
            if percent != 100 {
                parts.push(format!("{name}({percent}%)"));
            }
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    pub fn css_text(&self) -> String {
        if !self.enabled {
            return String::new();
        }
        let boost = self.clone().sanitized();
        let mut rules = Vec::new();
        if let Some(filter) = boost.filter() {
            rules.push(format!("html{{filter:{filter} !important}}"));
        }
        if let Some(font) = &boost.font {
            rules.push(format!(
                "body, body *:not(code):not(pre):not(kbd):not(samp):not([class*=\"icon\"]):not([class*=\"Icon\"]){{font-family:{} !important}}",
                font_list(font)
            ));
        }
        if boost.size != 100 {
            rules.push(format!("html{{font-size:{}% !important}}", boost.size));
        }
        if let Some(case) = boost.case.css() {
            rules.push(format!("body{{text-transform:{case} !important}}"));
        }
        if !boost.zaps.is_empty() {
            rules.push(format!(
                "{}{{display:none !important}}",
                boost.zaps.join(",")
            ));
        }
        let css = boost.css.trim();
        if !css.is_empty() {
            rules.push(css.to_owned());
        }
        rules.join("\n")
    }

    fn toned(&self, shade: Shade, look: Option<Tint>) -> Option<Shade> {
        let look = look.filter(|_| self.tint.is_none());
        Shade {
            tint: shade.tint.or(look),
            ..shade
        }
        .changed()
    }

    pub fn paint(&self) -> Option<Paint> {
        let paint = Paint {
            tint: self
                .tint
                .and_then(|tint| Tint::new(tint.hue, tint.strength)),
            dark: self.dark || self.look == Some(Look::Night),
            background: self.toned(self.background, self.look.and_then(Look::background)),
            text: self.text.changed(),
            accents: self.toned(self.accents, self.look.and_then(Look::accents)),
            photos: self.photos.changed(),
            opacity: Some(self.opacity.clamp(OPACITY_MIN, 100)).filter(|opacity| *opacity < 100),
            elements: self.clone().sanitized().elements,
            look: self.look,
        };
        Some(paint).filter(|paint| self.enabled && *paint != Paint::default())
    }

    pub fn script_text(&self) -> Option<&str> {
        (self.enabled
            && self.js_enabled
            && !self.js.trim().is_empty()
            && self.js.len() <= MAX_CODE_BYTES)
            .then_some(self.js.as_str())
    }

    pub fn is_active(&self) -> bool {
        self.enabled
            && (self.paint().is_some()
                || !self.css_text().is_empty()
                || self.script_text().is_some())
    }
}

pub fn site_of(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed
        .host_str()?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if !valid_host(host) {
        return None;
    }
    Some(match parsed.port().filter(|_| single_host(host)) {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    })
}

fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn single_host(host: &str) -> bool {
    host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok()
}

fn split_site(site: &str) -> (&str, Option<u16>) {
    match site.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok()),
        None => (site, None),
    }
}

pub fn valid_site(site: &str) -> bool {
    let (host, port) = split_site(site);
    let scheme_url = match port {
        Some(port) => format!("http://{host}:{port}/"),
        None => format!("http://{site}/"),
    };
    site_of(&scheme_url).as_deref() == Some(site)
}

pub fn matches_for(site: &str) -> Vec<String> {
    let (host, port) = split_site(site);
    if single_host(host) {
        return match port {
            Some(port) => vec![
                format!("http://{host}:{port}/*"),
                format!("https://{host}:{port}/*"),
            ],
            None => vec![
                format!("http://{host}:80/*"),
                format!("https://{host}:443/*"),
            ],
        };
    }
    vec![
        format!("https://{host}/*"),
        format!("https://*.{host}/*"),
        format!("http://{host}/*"),
        format!("http://*.{host}/*"),
    ]
}

pub fn covers(site: &str, url: &str) -> bool {
    let Some(shown) = site_of(url) else {
        return false;
    };
    shown == site
        || !single_host(split_site(site).0)
            && shown
                .strip_suffix(site)
                .is_some_and(|rest| rest.ends_with('.'))
}

fn slug(site: &str) -> String {
    let hash = site.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    let name: String = site
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(45)
        .collect();
    format!("{name}-{hash:08x}")
}

pub fn style_id(site: &str) -> String {
    format!("boost-s-{}", slug(site))
}

pub fn paint_id(site: &str) -> String {
    format!("boost-p-{}", slug(site))
}

pub fn script_id(site: &str) -> String {
    format!("boost-j-{}", slug(site))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Boosts {
    sites: IndexMap<String, Boost>,
}

impl Boosts {
    pub fn get(&self, site: &str) -> Option<&Boost> {
        self.sites.get(site)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Boost)> {
        self.sites
            .iter()
            .map(|(site, boost)| (site.as_str(), boost))
    }

    pub fn site_for(&self, url: &str) -> Option<String> {
        let shown = site_of(url)?;
        Some(
            self.sites
                .keys()
                .filter(|site| covers(site, url))
                .max_by_key(|site| site.len())
                .cloned()
                .unwrap_or(shown),
        )
    }

    pub fn see_through_on(&self, url: &str) -> bool {
        self.sites.iter().any(|(site, boost)| {
            covers(site, url) && boost.paint().is_some_and(|paint| paint.opacity.is_some())
        })
    }

    pub fn active_on(&self, url: &str) -> bool {
        self.sites
            .iter()
            .any(|(site, boost)| covers(site, url) && boost.is_active())
    }

    pub fn set(&mut self, site: &str, boost: Option<Boost>) -> bool {
        let boost = boost.map(Boost::sanitized).filter(|b| !b.is_plain());
        match boost {
            Some(boost) => {
                let full = self.sites.len() >= MAX_SITES && !self.sites.contains_key(site);
                if full || !valid_site(site) || self.sites.get(site) == Some(&boost) {
                    return false;
                }
                self.sites.insert(site.to_owned(), boost);
                true
            }
            None => self.sites.shift_remove(site).is_some(),
        }
    }

    pub fn from_value(doc: &Map<String, Value>) -> Boosts {
        let mut boosts = Boosts::default();
        let listed = doc.get("sites").and_then(Value::as_object);
        for (site, value) in listed.into_iter().flatten() {
            if let Ok(boost) = serde_json::from_value::<Boost>(value.clone()) {
                boosts.set(site, Some(boost));
            }
        }
        boosts
    }

    pub fn to_value(&self) -> Value {
        json!({ "sites": self.sites })
    }

    pub fn load(dir: &DataDir) -> Boosts {
        match read_versioned(dir, DOCUMENT, "version", VERSION) {
            DocRead::Usable { doc, .. } => Boosts::from_value(&doc),
            _ => Boosts::default(),
        }
    }

    pub fn save(&self, dir: &DataDir) -> Result<bool, PersistError> {
        write_versioned(dir, DOCUMENT, "version", VERSION, self.to_value())
    }
}

#[cfg(test)]
#[path = "boosts_tests.rs"]
mod tests;
