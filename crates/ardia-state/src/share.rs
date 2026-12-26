use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use ardia_theme::{ProfileColor, ProfileTheme};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::boosts::{Boost, ElementStyle, Shade, Tint, valid_site};
use crate::groups::{self, GroupColor, MAX_GROUP_DEPTH};
use crate::ids::{GroupId, ProfileId, WindowId};
use crate::saved_layout::{
    LayoutGroup, LayoutPin, LayoutTab, MAX_LAYOUT_GROUPS, MAX_LAYOUT_TABS, SavedLayout,
};
use crate::state::BrowserState;
use crate::tabs::single_line;

pub const VERSION: u64 = 1;
pub const EXTENSION: &str = "json";
pub const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_URL_BYTES: usize = 4096;
pub const MAX_TEXT_CHARS: usize = 200;
pub const MAX_ICON_BYTES: usize = 64;

const MARK: &str = "ardiaShare";
const KIND: &str = "kind";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    TooBig,
    NotShared,
    Newer,
    Damaged,
    Address,
    TooMany,
}

impl Refused {
    pub fn message(self) -> &'static str {
        match self {
            Refused::TooBig => "This file is too big to be a shared Boost, space or folder.",
            Refused::NotShared => "This file isn’t a shared Boost, space or folder.",
            Refused::Newer => "This file was made by a newer version. Update Ardia to open it.",
            Refused::Damaged => "This file is damaged or was changed. Nothing was added.",
            Refused::Address => {
                "This file holds an address that isn’t an ordinary web page. Nothing was added."
            }
            Refused::TooMany => "This file holds more tabs or folders than Ardia adds at once.",
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SharedTab {
    pub url: String,
    pub title: Option<String>,
    pub name: Option<String>,
    pub folder: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SharedFolder {
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<GroupColor>,
    pub parent: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SharedShelf {
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<ProfileColor>,
    pub theme: Option<Arc<ProfileTheme>>,
    pub folders: Vec<SharedFolder>,
    pub tabs: Vec<SharedTab>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shared {
    Boost { site: String, boost: Box<Boost> },
    Space(SharedShelf),
    Folder(SharedShelf),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TabRow {
    url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderRow {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShelfRow {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    theme: Option<Value>,
    folders: Vec<FolderRow>,
    tabs: Vec<TabRow>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BoostRow {
    site: String,
    boost: Value,
}

pub fn web_address(url: &str) -> Option<String> {
    let mut parsed = url::Url::parse(url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return None;
    }
    parsed.set_username("").ok()?;
    parsed.set_password(None).ok()?;
    let address = String::from(parsed);
    (address.len() <= MAX_URL_BYTES).then_some(address)
}

fn plain_address(url: &str) -> Result<String, Refused> {
    let parsed = url::Url::parse(url).map_err(|_| Refused::Address)?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(Refused::Address);
    }
    web_address(url).ok_or(Refused::Address)
}

fn cut(text: &str) -> String {
    let visible: String = single_line(text).chars().filter(|c| !hidden(*c)).collect();
    let short: String = visible.trim().chars().take(MAX_TEXT_CHARS).collect();
    short.trim_end().to_owned()
}

fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn text(value: &str) -> Result<String, Refused> {
    let clean = cut(value);
    if clean == value {
        Ok(clean)
    } else {
        Err(Refused::Damaged)
    }
}

fn some_text(value: Option<String>) -> Result<Option<String>, Refused> {
    value.map(|value| text(&value)).transpose()
}

fn plain_icon(icon: &str) -> bool {
    !icon.is_empty()
        && icon.len() <= MAX_ICON_BYTES
        && !icon.chars().any(|c| c.is_control() || c.is_whitespace())
        && !icon.contains(['/', '\\', '<'])
}

fn icon(value: Option<String>) -> Result<Option<String>, Refused> {
    match value {
        Some(icon) if !plain_icon(&icon) => Err(Refused::Damaged),
        icon => Ok(icon),
    }
}

fn without_photos(mut theme: ProfileTheme) -> ProfileTheme {
    for look in std::iter::once(&mut theme.look).chain(&mut theme.dark) {
        if let Some(art) = &mut look.art {
            art.photo = None;
        }
    }
    theme
}

fn envelope(kind: &str, body: Value) -> String {
    let mut file = Map::new();
    file.insert(MARK.into(), json!(VERSION));
    file.insert(KIND.into(), json!(kind));
    if let Value::Object(body) = body {
        file.extend(body);
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(file)).unwrap_or_default();
    text.push('\n');
    text
}

impl Shared {
    pub fn boost(site: &str, boost: &Boost) -> Shared {
        Shared::Boost {
            site: site.to_owned(),
            boost: Box::new(waiting(boost.clone())),
        }
    }

    pub fn space(state: &BrowserState, window: &WindowId, space: &ProfileId) -> Option<Shared> {
        let profile = state.profile(space.as_str())?;
        if space.is_incognito() {
            return None;
        }
        let layout = SavedLayout::of(state, window, Some(space))?;
        let (folders, tabs) = shelf_of(&layout, None);
        Some(Shared::Space(SharedShelf {
            name: cut(&profile.name),
            icon: profile.icon.clone().filter(|icon| plain_icon(icon)),
            color: Some(profile.color.preset()),
            theme: profile
                .theme
                .as_deref()
                .map(|theme| Arc::new(without_photos(theme.clone()))),
            folders,
            tabs,
        }))
    }

    pub fn folder(state: &BrowserState, folder: &GroupId) -> Option<Shared> {
        let group = state.groups.get(folder)?;
        if group.profile_id.is_incognito() {
            return None;
        }
        let kept: HashSet<GroupId> = groups::descendants(&state.groups, folder.as_str())
            .into_iter()
            .chain([folder.clone()])
            .collect();
        let layout = SavedLayout::of(state, &group.window_id, Some(&group.profile_id))?;
        let (folders, tabs) = shelf_of(&layout, Some(&kept));
        (!tabs.is_empty()).then(|| {
            Shared::Folder(SharedShelf {
                name: cut(&group.name),
                folders,
                tabs,
                ..SharedShelf::default()
            })
        })
    }

    pub fn name(&self) -> &str {
        match self {
            Shared::Boost { site, .. } => site,
            Shared::Space(shelf) | Shared::Folder(shelf) => &shelf.name,
        }
    }

    pub fn tabs(&self) -> &[SharedTab] {
        match self {
            Shared::Boost { .. } => &[],
            Shared::Space(shelf) | Shared::Folder(shelf) => &shelf.tabs,
        }
    }

    pub fn sites(&self) -> Vec<String> {
        if let Shared::Boost { site, .. } = self {
            return vec![site.clone()];
        }
        let mut seen = HashSet::new();
        self.tabs()
            .iter()
            .filter_map(|tab| {
                url::Url::parse(&tab.url)
                    .ok()?
                    .host_str()
                    .map(str::to_owned)
            })
            .filter(|host| seen.insert(host.clone()))
            .collect()
    }

    pub fn carries_css(&self) -> bool {
        matches!(self, Shared::Boost { boost, .. } if !boost.css.trim().is_empty())
    }

    pub fn carries_script(&self) -> bool {
        matches!(self, Shared::Boost { boost, .. } if !boost.js.trim().is_empty())
    }

    pub fn file_name(&self) -> String {
        let kind = match self {
            Shared::Boost { .. } => "Boost",
            Shared::Space(_) => "Space",
            Shared::Folder(_) => "Folder",
        };
        let name: String = self
            .name()
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '-'
                } else {
                    c
                }
            })
            .take(60)
            .collect();
        let name = name.trim().trim_matches('.').trim();
        if name.is_empty() {
            format!("{kind}.{EXTENSION}")
        } else {
            format!("{name} {kind}.{EXTENSION}")
        }
    }

    pub fn to_text(&self) -> String {
        match self {
            Shared::Boost { site, boost } => envelope(
                "boost",
                json!({ "site": site, "boost": serde_json::to_value(boost).unwrap_or_default() }),
            ),
            Shared::Space(shelf) => envelope("space", shelf.to_value()),
            Shared::Folder(shelf) => envelope("folder", shelf.to_value()),
        }
    }

    pub fn from_text(text: &str) -> Result<Shared, Refused> {
        if text.len() > MAX_FILE_BYTES {
            return Err(Refused::TooBig);
        }
        let Ok(Value::Object(mut file)) = serde_json::from_str(text) else {
            return Err(Refused::NotShared);
        };
        match file.remove(MARK).map(|version| version.as_u64()) {
            Some(Some(VERSION)) => {}
            Some(Some(version)) if version > VERSION => return Err(Refused::Newer),
            _ => return Err(Refused::NotShared),
        }
        let kind = file.remove(KIND);
        let body = Value::Object(file);
        match kind.as_ref().and_then(Value::as_str) {
            Some("boost") => {
                let row: BoostRow = strict(body)?;
                boost_from(row)
            }
            Some("space") => Ok(Shared::Space(SharedShelf::from_row(strict(body)?)?)),
            Some("folder") => {
                let shelf = SharedShelf::from_row(strict(body)?)?;
                let rooted = shelf
                    .folders
                    .iter()
                    .enumerate()
                    .all(|(at, folder)| (at == 0) == folder.parent.is_none());
                let whole = !shelf.tabs.is_empty()
                    && rooted
                    && shelf.tabs.iter().all(|tab| tab.folder.is_some())
                    && shelf.color.is_none()
                    && shelf.theme.is_none();
                if whole {
                    Ok(Shared::Folder(shelf))
                } else {
                    Err(Refused::Damaged)
                }
            }
            _ => Err(Refused::Damaged),
        }
    }
}

fn strict<T: serde::de::DeserializeOwned>(body: Value) -> Result<T, Refused> {
    serde_json::from_value(body).map_err(|_| Refused::Damaged)
}

fn waiting(boost: Boost) -> Boost {
    Boost {
        enabled: true,
        js_enabled: false,
        ..boost
    }
    .sanitized()
}

fn full_boost() -> Value {
    let shade = Shade {
        tint: Tint::new(1.0, 1.0),
        ..Shade::default()
    };
    serde_json::to_value(Boost {
        tint: Tint::new(1.0, 1.0),
        background: shade,
        text: shade,
        accents: shade,
        photos: shade,
        opacity: 50,
        font: Some("Font".into()),
        zaps: vec!["a".into()],
        elements: vec![ElementStyle {
            selector: "a".into(),
            background: shade,
            text: shade,
            opacity: Some(1),
        }],
        ..Boost::default()
    })
    .unwrap_or_default()
}

fn fits(known: &Value, given: &Value) -> bool {
    match (known, given) {
        (Value::Object(known), Value::Object(given)) => given
            .iter()
            .all(|(key, value)| known.get(key).is_some_and(|known| fits(known, value))),
        (Value::Array(known), Value::Array(given)) => known
            .first()
            .is_some_and(|known| given.iter().all(|value| fits(known, value))),
        (Value::Object(_) | Value::Array(_), given) => given.is_null(),
        (_, Value::Object(_) | Value::Array(_)) => false,
        _ => true,
    }
}

fn boost_from(row: BoostRow) -> Result<Shared, Refused> {
    if !valid_site(&row.site) {
        return Err(Refused::Address);
    }
    if !fits(&full_boost(), &row.boost) {
        return Err(Refused::Damaged);
    }
    let boost = Boost {
        enabled: true,
        js_enabled: false,
        ..strict::<Boost>(row.boost)?
    };
    if boost.is_plain() || boost != boost.clone().sanitized() {
        return Err(Refused::Damaged);
    }
    Ok(Shared::Boost {
        site: row.site,
        boost: Box::new(boost),
    })
}

fn shelf_of(
    layout: &SavedLayout,
    only: Option<&HashSet<GroupId>>,
) -> (Vec<SharedFolder>, Vec<SharedTab>) {
    let root = |mut at: usize| {
        while let Some(parent) = layout.groups[at].parent {
            at = parent;
        }
        at
    };
    let kept = |at: usize| match only {
        Some(only) => layout.groups[at]
            .id
            .as_ref()
            .is_some_and(|id| only.contains(id)),
        None => layout.groups[root(at)].pinned,
    };
    let mut places: HashMap<usize, usize> = HashMap::new();
    let mut folders = Vec::new();
    for (at, group) in layout.groups.iter().enumerate() {
        if !kept(at) {
            continue;
        }
        places.insert(at, folders.len());
        folders.push(SharedFolder {
            name: cut(&group.name),
            icon: group.icon.clone().filter(|icon| plain_icon(icon)),
            color: group.color,
            parent: group.parent.and_then(|parent| places.get(&parent).copied()),
        });
    }
    let tabs = layout
        .tabs
        .iter()
        .filter_map(|tab| {
            let folder = match tab.group {
                Some(group) => Some(*places.get(&group)?),
                None if only.is_none() && tab.pin == Some(LayoutPin::Row) => None,
                None => return None,
            };
            let home = tab.pinned_url.as_deref().unwrap_or(&tab.url);
            let named = |text: &str| Some(cut(text)).filter(|text| !text.is_empty());
            Some(SharedTab {
                url: web_address(home)?,
                title: named(&tab.title).filter(|_| home == tab.url),
                name: tab.custom_title.as_deref().and_then(named),
                folder,
            })
        })
        .take(MAX_LAYOUT_TABS)
        .collect();
    (folders, tabs)
}

impl SharedShelf {
    fn to_value(&self) -> Value {
        serde_json::to_value(ShelfRow {
            name: self.name.clone(),
            icon: self.icon.clone(),
            color: self.color.map(|color| color.key().to_owned()),
            theme: self.theme.as_deref().map(ProfileTheme::to_value),
            folders: self
                .folders
                .iter()
                .map(|folder| FolderRow {
                    name: folder.name.clone(),
                    icon: folder.icon.clone(),
                    color: folder.color.map(|color| color.key().to_owned()),
                    parent: folder.parent,
                })
                .collect(),
            tabs: self
                .tabs
                .iter()
                .map(|tab| TabRow {
                    url: tab.url.clone(),
                    title: tab.title.clone(),
                    name: tab.name.clone(),
                    folder: tab.folder,
                })
                .collect(),
        })
        .unwrap_or_default()
    }

    fn from_row(row: ShelfRow) -> Result<SharedShelf, Refused> {
        if row.tabs.len() > MAX_LAYOUT_TABS || row.folders.len() > MAX_LAYOUT_GROUPS {
            return Err(Refused::TooMany);
        }
        let color = row
            .color
            .map(|key| ProfileColor::from_key(&key).ok_or(Refused::Damaged))
            .transpose()?;
        let theme = row
            .theme
            .map(|theme| {
                ProfileTheme::sanitize(&theme)
                    .map(|theme| Arc::new(without_photos(theme)))
                    .ok_or(Refused::Damaged)
            })
            .transpose()?;
        let mut depths: Vec<usize> = Vec::with_capacity(row.folders.len());
        let mut folders = Vec::with_capacity(row.folders.len());
        for folder in row.folders {
            let depth = match folder.parent {
                Some(parent) => depths.get(parent).ok_or(Refused::Damaged)? + 1,
                None => 0,
            };
            if depth > MAX_GROUP_DEPTH {
                return Err(Refused::TooMany);
            }
            depths.push(depth);
            folders.push(SharedFolder {
                name: text(&folder.name)?,
                icon: icon(folder.icon)?,
                color: folder
                    .color
                    .map(|key| GroupColor::from_key(&key).ok_or(Refused::Damaged))
                    .transpose()?,
                parent: folder.parent,
            });
        }
        let tabs = row
            .tabs
            .into_iter()
            .map(|tab| {
                if tab.folder.is_some_and(|folder| folder >= folders.len()) {
                    return Err(Refused::Damaged);
                }
                Ok(SharedTab {
                    url: plain_address(&tab.url)?,
                    title: some_text(tab.title)?,
                    name: some_text(tab.name)?,
                    folder: tab.folder,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SharedShelf {
            name: text(&row.name)?,
            icon: icon(row.icon)?,
            color,
            theme,
            folders,
            tabs,
        })
    }

    pub fn layout(&self, space: &ProfileId) -> Option<SavedLayout> {
        (!self.tabs.is_empty()).then(|| SavedLayout {
            profile: Some(space.clone()),
            groups: self
                .folders
                .iter()
                .map(|folder| LayoutGroup {
                    name: folder.name.clone(),
                    icon: folder.icon.clone(),
                    color: folder.color,
                    parent: folder.parent,
                    pinned: true,
                    ..LayoutGroup::default()
                })
                .collect(),
            tabs: self
                .tabs
                .iter()
                .map(|tab| LayoutTab {
                    url: tab.url.clone(),
                    title: tab.title.clone().unwrap_or_default(),
                    custom_title: tab.name.clone(),
                    pinned_url: Some(tab.url.clone()),
                    pin: tab.folder.is_none().then_some(LayoutPin::Row),
                    group: tab.folder,
                    ..LayoutTab::default()
                })
                .collect(),
            ..SavedLayout::default()
        })
    }
}

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
