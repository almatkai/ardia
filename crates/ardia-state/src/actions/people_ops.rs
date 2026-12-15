use super::*;
use crate::people::{Person, PersonMeta, people};

impl Tx<'_> {
    pub(super) fn share_space_favorites(
        &mut self,
        spaces: &[ProfileId],
    ) -> Result<(), ActionError> {
        for space in spaces {
            self.update_profile(
                space,
                ProfilePatch {
                    share_top_apps: Some(true),
                    ..ProfilePatch::default()
                },
            )?;
        }
        Ok(())
    }

    pub(super) fn share_people_favorites_at_load(&mut self) {
        self.share_space_copies_favorites();
        if self.s.settings.people_favorites_shared {
            return;
        }
        for person in people(self.s).into_iter().filter(|p| p.spaces.len() > 1) {
            let _ = self.share_space_favorites(&person.spaces);
        }
        Arc::make_mut(&mut self.s.settings).people_favorites_shared = true;
        self.out.changes.note(Topics::SETTINGS, false);
    }

    fn share_space_copies_favorites(&mut self) {
        let mut unshared: Vec<ProfileId> = Vec::new();
        for copy in self.s.profiles.values() {
            if copy.space.is_none() || copy.share_top_apps {
                continue;
            }
            let data = copy.engine_profile();
            let same: Vec<ProfileId> = self
                .s
                .profile_order
                .iter()
                .filter(|id| {
                    self.s
                        .profiles
                        .get(*id)
                        .is_some_and(|p| p.engine_profile() == data && !p.share_top_apps)
                })
                .cloned()
                .collect();
            if same.len() > 1 {
                for id in same {
                    push_unique(&mut unshared, &id);
                }
            }
        }
        let _ = self.share_space_favorites(&unshared);
    }

    fn require_person(&self, key: &str) -> Result<Person, ActionError> {
        people(self.s)
            .into_iter()
            .find(|person| person.key == key)
            .ok_or(ActionError::Invalid("there is no such profile"))
    }

    pub(super) fn create_person(&mut self, name: &str) -> Result<(), ActionError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ActionError::Invalid("a profile needs a name"));
        }
        let id = self.create_profile("Space", None, None, None)?;
        let key = self.s.profiles[&id].engine_profile();
        let mut meta = self.s.settings.people.clone();
        meta.insert(
            key,
            PersonMeta {
                name: name.to_owned(),
                icon: None,
                color: None,
            },
        );
        self.update_settings(&SettingsPatch::new().set("people", meta), false);
        Ok(())
    }

    pub(super) fn create_space(&mut self, person: &str, name: &str) -> Result<(), ActionError> {
        let person = self.require_person(person)?;
        let last = person
            .spaces
            .last()
            .ok_or(ActionError::Invalid("a profile needs a space"))?;
        let id = self.create_profile(name, None, None, None)?;
        self.share_profile_data(&id, last)?;
        let mut order = self.s.profile_order.as_ref().clone();
        order.retain(|space| *space != id);
        let index = order
            .iter()
            .position(|space| space == last)
            .ok_or(ActionError::Invalid(
                "a space is missing from the profile order",
            ))?;
        order.insert(index + 1, id);
        self.reorder_profiles(order)
    }

    pub(super) fn update_person(
        &mut self,
        person: &str,
        name: Option<String>,
        icon: Option<Option<String>>,
        color: Option<ColorChoice>,
    ) -> Result<(), ActionError> {
        let current = self.require_person(person)?;
        let name = name.map(|name| name.trim().to_owned());
        if name.as_ref().is_some_and(String::is_empty) {
            return Err(ActionError::Invalid("a profile needs a name"));
        }
        let mut meta = self.s.settings.people.clone();
        let entry = meta.entry(person.to_owned()).or_insert(PersonMeta {
            name: current.name,
            icon: current.icon,
            color: Some(current.color),
        });
        if let Some(name) = name {
            entry.name = name;
        }
        if let Some(icon) = icon {
            entry.icon = icon;
        }
        if let Some(color) = color {
            entry.color = Some(color);
        }
        self.update_settings(&SettingsPatch::new().set("people", meta), false);
        Ok(())
    }

    pub(super) fn preserve_space_person(&mut self, space: &ProfileId) -> Result<(), ActionError> {
        if let Some(person) = people(self.s).into_iter().find(|person| {
            crate::people::names_person(self.s, person, space)
                && !self.s.settings.people.contains_key(&person.key)
        }) {
            self.update_person(&person.key, None, None, None)?;
        }
        Ok(())
    }

    pub(super) fn delete_person(&mut self, person: &str) -> Result<(), ActionError> {
        let person = self.require_person(person)?;
        if person.spaces.len() == self.s.profiles.len() {
            return Err(ActionError::Invalid("the last profile can't be deleted"));
        }
        for space in &person.spaces {
            self.delete_profile(space)?;
        }
        Ok(())
    }

    pub(super) fn prune_people(&mut self) {
        let mut meta = self.s.settings.people.clone();
        meta.retain(|key, _| {
            self.s
                .profiles
                .values()
                .any(|space| space.engine_profile() == *key)
        });
        if meta != self.s.settings.people {
            self.update_settings(&SettingsPatch::new().set("people", meta), false);
        }
    }
}
