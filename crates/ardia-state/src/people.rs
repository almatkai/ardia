use crate::profiles::{ColorChoice, Profile};
use crate::{BrowserState, ProfileId};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
    pub color: ColorChoice,
    pub spaces: Vec<ProfileId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonMeta {
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<ColorChoice>,
}

pub fn people(state: &BrowserState) -> Vec<Person> {
    let mut grouped: IndexMap<String, Person> = IndexMap::new();
    for id in state.profile_order.iter() {
        let Some(space) = state.profiles.get(id) else {
            continue;
        };
        let key = space.engine_profile();
        let meta = state.settings.people.get(&key);
        let person = grouped.entry(key.clone()).or_insert_with(|| {
            let (name, icon, color) = match meta {
                Some(meta) => (
                    meta.name.clone(),
                    meta.icon.clone(),
                    meta.color.clone().unwrap_or_else(|| space.color.clone()),
                ),
                None => unnamed_person(state, &key, space),
            };
            Person {
                key,
                name,
                icon,
                color,
                spaces: Vec::new(),
            }
        });
        if !person.spaces.contains(id) {
            person.spaces.push(id.clone());
        }
    }
    grouped.into_values().collect()
}

pub const DEFAULT_PERSON_NAME: &str = "Personal";

fn unnamed_person(
    state: &BrowserState,
    key: &str,
    first: &Profile,
) -> (String, Option<String>, ColorChoice) {
    if key.is_empty() {
        return (DEFAULT_PERSON_NAME.to_owned(), None, ColorChoice::default());
    }
    let origin = state
        .profiles
        .get(&ProfileId::new(key))
        .map_or(first, |p| p.as_ref());
    (
        origin.name.clone(),
        origin.icon.clone(),
        origin.color.clone(),
    )
}

pub fn names_person(state: &BrowserState, person: &Person, space: &ProfileId) -> bool {
    if person.key.is_empty() {
        return false;
    }
    let origin = ProfileId::new(person.key.as_str());
    if state.profiles.contains_key(&origin) {
        origin == *space
    } else {
        person.spaces.first() == Some(space)
    }
}

pub fn space_key(state: &BrowserState, id: &ProfileId) -> ProfileId {
    state
        .profiles
        .get(id)
        .map_or_else(|| id.clone(), |profile| profile.space_key().clone())
}

pub fn members(state: &BrowserState, id: &ProfileId) -> Vec<ProfileId> {
    let key = space_key(state, id);
    state
        .profile_order
        .iter()
        .filter(|member| {
            state
                .profiles
                .get(*member)
                .is_some_and(|profile| *profile.space_key() == key)
        })
        .cloned()
        .collect()
}

pub fn siblings(state: &BrowserState, id: &ProfileId) -> Vec<ProfileId> {
    members(state, id)
        .into_iter()
        .filter(|member| member != id)
        .collect()
}

fn fronts(state: &BrowserState) -> HashMap<ProfileId, ProfileId> {
    let mut picked: HashMap<ProfileId, (ProfileId, bool)> = HashMap::new();
    for id in state.profile_order.iter() {
        let Some(profile) = state.profiles.get(id) else {
            continue;
        };
        let shown = !profile.space_hidden;
        match picked.get_mut(profile.space_key()) {
            Some(entry) => {
                if shown && !entry.1 {
                    *entry = (id.clone(), true);
                }
            }
            None => {
                picked.insert(profile.space_key().clone(), (id.clone(), shown));
            }
        }
    }
    picked
        .into_iter()
        .map(|(key, (front, _))| (key, front))
        .collect()
}

pub fn front_of(state: &BrowserState, id: &ProfileId) -> ProfileId {
    let key = space_key(state, id);
    fronts(state).remove(&key).unwrap_or_else(|| id.clone())
}

pub fn is_front(state: &BrowserState, id: &ProfileId) -> bool {
    front_of(state, id) == *id
}

pub fn spaces(state: &BrowserState) -> Vec<ProfileId> {
    let fronts = fronts(state);
    state
        .profile_order
        .iter()
        .filter(|id| {
            state
                .profiles
                .get(*id)
                .is_some_and(|profile| fronts.get(profile.space_key()) == Some(*id))
        })
        .cloned()
        .collect()
}

pub fn space_order(state: &BrowserState, current: &ProfileId) -> Vec<ProfileId> {
    let resolved = if current.is_incognito() {
        current.incognito_original()
    } else {
        current.clone()
    };
    let Some(profile) = state.profiles.get(&resolved) else {
        return vec![current.clone()];
    };
    let key = profile.space_key().clone();
    let mut order = spaces(state);
    if !current.is_incognito() {
        for id in order.iter_mut() {
            if state
                .profiles
                .get(id)
                .is_some_and(|front| *front.space_key() == key)
            {
                *id = current.clone();
            }
        }
    }
    order
}

pub fn person_name(state: &BrowserState, space: &ProfileId) -> Option<String> {
    person_of(state, space).map(|person| person.name)
}

pub fn person_of(state: &BrowserState, space: &ProfileId) -> Option<Person> {
    let original;
    let space = if space.is_incognito() {
        original = space.incognito_original();
        &original
    } else {
        space
    };
    let key = state.profiles.get(space)?.engine_profile();
    people(state).into_iter().find(|person| person.key == key)
}
