use crate::profiles::ColorChoice;
use crate::{BrowserState, ProfileId};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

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
        let person = grouped.entry(key.clone()).or_insert_with(|| Person {
            key,
            name: meta.map_or_else(|| space.name.clone(), |meta| meta.name.clone()),
            icon: meta.map_or_else(|| space.icon.clone(), |meta| meta.icon.clone()),
            color: meta
                .and_then(|meta| meta.color.clone())
                .unwrap_or_else(|| space.color.clone()),
            spaces: Vec::new(),
        });
        if !person.spaces.contains(id) {
            person.spaces.push(id.clone());
        }
    }
    grouped.into_values().collect()
}

pub fn space_order(state: &BrowserState, current: &ProfileId) -> Vec<ProfileId> {
    person_of(state, current).map_or_else(|| vec![current.clone()], |person| person.spaces)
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
