use super::pin_mirror::{Section, is_top_app_item, key_field, section_of, top_app_items};
use super::*;
use crate::ids::DEFAULT_PROFILE_ID;
use crate::people::{self, PersonMeta};
use crate::tabs::{is_blank_address, is_new_tab_url};

fn data_id_for(person: &str) -> String {
    if person.is_empty() {
        DEFAULT_PROFILE_ID.to_owned()
    } else {
        person.to_owned()
    }
}

impl Tx<'_> {
    pub(super) fn set_space_person(
        &mut self,
        window: &WindowId,
        space: &ProfileId,
        person: &str,
    ) -> Result<(), ActionError> {
        if !self.s.profiles.contains_key(space) || space.is_incognito() {
            return Err(ActionError::NoProfile(space.to_string()));
        }
        if !people::people(self.s)
            .iter()
            .any(|known| known.key == person)
        {
            return Err(ActionError::Invalid("there is no such profile"));
        }
        let current = self.shown_member(window, space);
        let target = match self.member_for(space, person) {
            Some(target) => target,
            None => self.add_space_member(&current, Some(person))?,
        };
        self.out.profile = Some(target.clone());
        if target == current {
            return Ok(());
        }
        self.bring_member_front(&current, &target, Some(window))
    }

    pub(super) fn create_person_in_space(
        &mut self,
        window: &WindowId,
        space: &ProfileId,
        name: &str,
    ) -> Result<(), ActionError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ActionError::Invalid("a profile needs a name"));
        }
        if !self.s.profiles.contains_key(space) || space.is_incognito() {
            return Err(ActionError::NoProfile(space.to_string()));
        }
        let current = self.shown_member(window, space);
        let target = self.add_space_member(&current, None)?;
        let key = self.s.profiles[&target].engine_profile();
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
        self.out.profile = Some(target.clone());
        self.bring_member_front(&current, &target, Some(window))
    }

    fn shown_member(&self, window: &WindowId, space: &ProfileId) -> ProfileId {
        let key = people::space_key(self.s, space);
        self.s
            .windows
            .get(window)
            .map(|w| w.profile_id.clone())
            .filter(|shown| people::space_key(self.s, shown) == key)
            .unwrap_or_else(|| people::front_of(self.s, space))
    }

    fn member_for(&self, space: &ProfileId, person: &str) -> Option<ProfileId> {
        people::members(self.s, space).into_iter().find(|member| {
            self.s
                .profiles
                .get(member)
                .is_some_and(|profile| profile.engine_profile() == person)
        })
    }

    fn add_space_member(
        &mut self,
        current: &ProfileId,
        person: Option<&str>,
    ) -> Result<ProfileId, ActionError> {
        let source = self
            .s
            .profiles
            .get(current)
            .cloned()
            .ok_or_else(|| ActionError::NoProfile(current.to_string()))?;
        let id = self.create_profile(
            &source.name,
            Some(source.color.preset()),
            source.icon.clone(),
            None,
        )?;
        if let Some(person) = person {
            let home = people::people(self.s)
                .into_iter()
                .find(|known| known.key == person)
                .and_then(|known| known.spaces.into_iter().find(|space| *space != id));
            match home {
                Some(home) => self.share_profile_data(&id, &home)?,
                None => {
                    let data_id = data_id_for(person);
                    let profiles = Arc::make_mut(&mut self.s.profiles);
                    if let Some(profile) = profiles.get_mut(&id).map(Arc::make_mut) {
                        profile.data_id = Some(data_id);
                    }
                }
            }
        }
        self.copy_space_look(current, &id, true);
        let profiles = Arc::make_mut(&mut self.s.profiles);
        if let Some(profile) = profiles.get_mut(&id).map(Arc::make_mut) {
            profile.space = Some(source.space_key().clone());
            profile.space_hidden = true;
        }
        self.out.changes.note(Topics::PROFILES, false);
        push_unique(&mut self.out.changes.profiles, &id);
        Ok(id)
    }

    pub(super) fn copy_space_look(&mut self, from: &ProfileId, to: &ProfileId, settings: bool) {
        let Some(src) = self.s.profiles.get(from).cloned() else {
            return;
        };
        let profiles = Arc::make_mut(&mut self.s.profiles);
        let Some(profile) = profiles.get_mut(to).map(Arc::make_mut) else {
            return;
        };
        profile.name.clone_from(&src.name);
        profile.color = src.color.clone();
        profile.icon.clone_from(&src.icon);
        profile.switcher_dot = src.switcher_dot;
        profile.theme.clone_from(&src.theme);
        profile.theme_cleared = src.theme_cleared;
        profile.preset_themes.clone_from(&src.preset_themes);
        profile.seen_theme.clone_from(&src.seen_theme);
        profile.seen_color.clone_from(&src.seen_color);
        if settings {
            profile.pinned_collapsed = src.pinned_collapsed;
            profile.sync_tabs = src.sync_tabs;
        }
        self.out.changes.note(Topics::PROFILES, false);
        push_unique(&mut self.out.changes.profiles, to);
    }

    pub(super) fn spread_space_look(&mut self, from: &ProfileId) -> Result<(), ActionError> {
        if !self.s.settings.space_look_follows_profile {
            return Ok(());
        }
        for sibling in people::siblings(self.s, from) {
            self.preserve_space_person(&sibling)?;
            self.copy_space_look(from, &sibling, true);
        }
        Ok(())
    }

    fn bring_member_front(
        &mut self,
        current: &ProfileId,
        target: &ProfileId,
        window: Option<&WindowId>,
    ) -> Result<(), ActionError> {
        if self.s.settings.space_look_follows_profile {
            self.copy_space_look(current, target, true);
        }
        if let Some(window) = window
            && (self.s.settings.space_tabs_follow_profile || !self.has_own_pages(target))
        {
            self.follow_space_tabs(window, current, target);
        }
        let members = people::members(self.s, target);
        let profiles = Arc::make_mut(&mut self.s.profiles);
        for member in &members {
            if let Some(profile) = profiles.get_mut(member).map(Arc::make_mut) {
                profile.space_hidden = member != target;
            }
        }
        self.out.changes.note(Topics::PROFILES, false);
        for member in &members {
            push_unique(&mut self.out.changes.profiles, member);
        }
        let mut order = self.s.profile_order.as_ref().clone();
        if let (Some(a), Some(b)) = (
            order.iter().position(|id| id == current),
            order.iter().position(|id| id == target),
        ) && b > a
        {
            order.swap(a, b);
            self.s.profile_order = Arc::new(order);
        }
        let showing: Vec<WindowId> = window
            .into_iter()
            .cloned()
            .chain(self.s.window_order.iter().cloned())
            .filter(|id| {
                self.s.windows.get(id).is_some_and(|w| {
                    w.kind != WindowKind::Incognito
                        && w.profile_id != *target
                        && members.contains(&w.profile_id)
                })
            })
            .fold(Vec::new(), |mut acc, id| {
                push_unique(&mut acc, &id);
                acc
            });
        for id in &showing {
            self.switch_profile(id, target)?;
        }
        if self.s.settings.default_profile_id == current.as_str() {
            Arc::make_mut(&mut self.s.settings).default_profile_id = target.to_string();
            self.out.changes.note(Topics::SETTINGS, false);
        }
        if self.s.last_profile_id.as_ref() == Some(current) {
            self.s.last_profile_id = Some(target.clone());
        }
        Ok(())
    }

    fn has_own_pages(&self, member: &ProfileId) -> bool {
        self.s.tabs.values().any(|t| {
            t.profile_id == *member && !is_new_tab_url(&t.url) && !is_blank_address(&t.url)
        })
    }

    fn follow_space_tabs(&mut self, window: &WindowId, from: &ProfileId, to: &ProfileId) {
        let Some(w) = self.s.windows.get(window).cloned() else {
            return;
        };
        if w.kind != WindowKind::Main {
            return;
        }
        let mut pinned = section_of(self.s, &w, from);
        pinned.items.retain(|item| !is_top_app_item(item));
        let own = section_of(self.s, &w, to);
        self.adopt_matching_pages(&pinned, &own);
        let mut wanted = pinned.clone();
        wanted.items.splice(0..0, top_app_items(&own));
        self.conform(window, to, &wanted);
        self.follow_list(window, from, to);
        let active = w
            .active_tab_ids
            .get(from)
            .and_then(|id| self.s.tabs.get(id))
            .map(|t| t.pin_key().to_owned());
        let Some(key) = active else {
            return;
        };
        let twin = self.s.windows.get(window).and_then(|w| {
            w.tab_ids
                .iter()
                .filter_map(|id| self.s.tabs.get(id))
                .find(|t| t.profile_id == *to && t.pin_key() == key)
                .map(|t| t.id.clone())
        });
        if let Some(twin) = twin
            && let Some(w) = self.window_mut(window)
        {
            w.active_tab_ids.insert(to.clone(), twin);
        }
    }

    pub(super) fn adopt_matching_pages(&mut self, spec: &Section, mine: &Section) {
        let have: HashSet<String> = mine
            .items
            .iter()
            .map(|i| i.tab.pin_key().to_owned())
            .collect();
        let mut taken: HashSet<TabId> = HashSet::new();
        for item in &spec.items {
            let key = item.tab.pin_key().to_owned();
            if have.contains(&key) {
                continue;
            }
            let candidates: Vec<&Arc<Tab>> = mine
                .items
                .iter()
                .map(|m| &m.tab)
                .filter(|m| {
                    !taken.contains(&m.id)
                        && !spec.items.iter().any(|s| s.tab.pin_key() == m.pin_key())
                        && same_page(&m.url, &item.tab.url)
                })
                .collect();
            let Some(found) = candidates
                .iter()
                .find(|m| m.page.has_page())
                .or_else(|| candidates.first())
                .map(|m| m.id.clone())
            else {
                continue;
            };
            taken.insert(found.clone());
            let _ = self.edit_tab(&found, Topics::TABS, false, |e| {
                e.pin_key = key_field(e.id.as_str(), &key);
            });
        }
    }

    pub(super) fn promote_space_sibling(&mut self, leaving: &ProfileId) -> Result<(), ActionError> {
        if !people::is_front(self.s, leaving) {
            return Ok(());
        }
        let Some(next) = people::siblings(self.s, leaving).into_iter().next() else {
            return Ok(());
        };
        self.bring_member_front(leaving, &next, None)
    }

    pub(super) fn delete_space(&mut self, space: &ProfileId) -> Result<(), ActionError> {
        if !self.s.profiles.contains_key(space) {
            return Err(ActionError::NoProfile(space.to_string()));
        }
        let members = people::members(self.s, space);
        if members.len() >= self.s.profiles.len() {
            return Err(ActionError::Invalid("the last profile can't be deleted"));
        }
        let front = people::front_of(self.s, space);
        for member in members.iter().filter(|member| **member != front) {
            self.delete_profile(member)?;
        }
        self.delete_profile(&front)
    }
}
