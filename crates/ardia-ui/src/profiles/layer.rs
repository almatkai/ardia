use std::rc::Rc;
use std::sync::Arc;

use ardia_state::{Action, ProfileId, ProfilePatch, WindowId};
use ardia_theme::ProfileColor;
use ardia_theme::tokens::{space, swatch};
use gpui::{
    AnyElement, Context, Entity, IntoElement, MouseButton, ParentElement, Render, SharedString,
    Styled, Subscription, Window, deferred, div, prelude::*,
};

use crate::host::UiHost;
use crate::icon_picker::{
    Anchor, IconPickerEvent, IconPickerView, PickerAction, PickerSetup, Room, near_anchor,
    tokens as picker,
};
use crate::look::{Look, Palette};
use crate::primitives::controls::{ButtonKind, PushButton, profile_swatch, text_field};
use crate::primitives::sheets::{dialog_actions, dialog_title};
use crate::primitives::text_input::{InputEvent, TextInput, focus_input};
use crate::primitives::tokens::SheetSize;
use crate::profiles::create::{self, CreateForm, SUBTITLE, TITLE, chosen_name, selected_group};
use crate::profiles::create_page;
use crate::profiles::{PROFILE_SYMBOLS, unused_profile_color};
use crate::scale::px;

mod filter;

use filter::FilterSheet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfilePlace {
    Sidebar,
    Settings,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PeopleMsg {
    CreateProfile,
    CreatePerson,
    CreatePersonIn(ProfileId),
    CreateSpace(String),
    CreateFirstSpace {
        then_tour: Option<TourAfter>,
    },
    CreateProfileMovingTabs(Vec<ardia_state::TabId>),
    Rename(ProfileId),
    RenamePerson(String),
    DeleteSpace(ProfileId),
    OpenIconPicker {
        profile: ProfileId,
        place: ProfilePlace,
    },
    OpenPersonIconPicker(String),
    AnchorAt(Option<Anchor>),
    RenameLiveFolder(String),
    FilterLiveFolder(String),
    OpenLiveIconPicker(String),
}

enum CreateKind {
    Legacy,
    Person,
    PersonIn(ProfileId),
    Space(String),
    FirstSpace(ProfileId),
}

impl CreateKind {
    fn page(&self) -> create_page::PageKind {
        match self {
            CreateKind::Space(_) => create_page::PageKind::Space,
            CreateKind::FirstSpace(_) => create_page::PageKind::FirstSpace,
            CreateKind::Legacy | CreateKind::Person | CreateKind::PersonIn(_) => {
                create_page::PageKind::Person
            }
        }
    }
}

struct CreateSheet {
    kind: CreateKind,
    input: Entity<TextInput>,
    form: CreateForm,
    moving: Vec<ardia_state::TabId>,
    person_expanded: bool,
    _input: Subscription,
    _typing: Option<Subscription>,
}

struct RenameSheet {
    profile: ProfileId,
    person: Option<String>,
    live_folder: Option<String>,
    input: Entity<TextInput>,
    _input: Subscription,
}

struct Picker {
    profile: ProfileId,
    live_folder: Option<String>,
    form: bool,
    view: Entity<IconPickerView>,
    _events: Subscription,
}

pub struct PeopleLayer {
    host: Arc<dyn UiHost>,
    window_id: WindowId,
    anchor: Option<Anchor>,
    create: Option<CreateSheet>,
    rename: Option<RenameSheet>,
    filter: Option<FilterSheet>,
    picker: Option<Picker>,
    opener: Option<gpui::FocusHandle>,
    tour_after_first_space: Option<TourAfter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TourAfter(pub Option<String>);

#[derive(Default)]
pub struct FirstSpaceRequest(Option<(WindowId, Option<TourAfter>)>);

impl gpui::Global for FirstSpaceRequest {}

#[derive(Default)]
struct FirstSpaceLookedUp;

impl gpui::Global for FirstSpaceLookedUp {}

pub fn first_space_still_waits(host: &dyn UiHost, window: &WindowId, cx: &mut gpui::App) -> bool {
    let state = host.store().snapshot();
    let main = state
        .window(window.as_str())
        .is_some_and(|window| window.kind == ardia_state::windows::WindowKind::Main);
    if !main || cx.has_global::<FirstSpaceLookedUp>() {
        return false;
    }
    cx.set_global(FirstSpaceLookedUp);
    host.first_space_pending() && first_space_starter(&state).is_some()
}

pub fn request_first_space(window: WindowId, then_tour: Option<TourAfter>, cx: &mut gpui::App) {
    cx.set_global(FirstSpaceLookedUp);
    cx.set_global(FirstSpaceRequest(Some((window, then_tour))));
}

pub fn take_first_space_request(
    window: &WindowId,
    cx: &mut gpui::App,
) -> Option<Option<TourAfter>> {
    let pending = cx.try_global::<FirstSpaceRequest>()?.0.as_ref()?;
    if &pending.0 != window {
        return None;
    }
    cx.global_mut::<FirstSpaceRequest>()
        .0
        .take()
        .map(|(_, then_tour)| then_tour)
}

pub fn first_space_starter(state: &ardia_state::BrowserState) -> Option<ProfileId> {
    let [only] = state.profile_order.as_slice() else {
        return None;
    };
    let profile = state.profile(only.as_str())?;
    let starter = ardia_state::profiles::Profile::default_profile();
    (profile.name == starter.name && profile.icon.is_none()).then(|| only.clone())
}

pub fn picker_actions(place: ProfilePlace, current: Option<&str>) -> Vec<PickerAction> {
    vec![PickerAction {
        title: SharedString::new_static("No Icon"),
        icon: Some(match place {
            ProfilePlace::Sidebar => "circle.fill",
            ProfilePlace::Settings => "textformat",
        }),
        primary: current.is_none(),
        choice: None,
    }]
}

impl PeopleLayer {
    pub fn new(host: Arc<dyn UiHost>, window_id: WindowId) -> Self {
        PeopleLayer {
            host,
            window_id,
            anchor: None,
            create: None,
            rename: None,
            filter: None,
            picker: None,
            opener: None,
            tour_after_first_space: None,
        }
    }

    fn requires_first_space(&self) -> bool {
        self.create
            .as_ref()
            .is_some_and(|sheet| !sheet.kind.page().cancellable())
    }

    fn remember_opener(&mut self, window: &Window, cx: &gpui::App) {
        if self.opener.is_none() {
            self.opener = window
                .focused(cx)
                .filter(|focused| focused.is_rendered(window));
        }
    }

    pub fn is_open(&self) -> bool {
        self.create.is_some()
            || self.rename.is_some()
            || self.filter.is_some()
            || self.picker.is_some()
    }

    pub fn creating(&self) -> bool {
        self.create.is_some()
    }

    pub fn renaming(&self) -> Option<&ProfileId> {
        self.rename.as_ref().map(|r| &r.profile)
    }

    #[cfg(test)]
    pub(crate) fn active_input(&self) -> Option<&Entity<TextInput>> {
        self.create
            .as_ref()
            .map(|sheet| &sheet.input)
            .or_else(|| self.rename.as_ref().map(|sheet| &sheet.input))
            .or_else(|| self.filter.as_ref().map(|sheet| &sheet.input))
    }

    pub fn picking_for(&self) -> Option<&ProfileId> {
        self.picker.as_ref().map(|p| &p.profile)
    }

    fn look(&self, window: &Window) -> Look {
        let state = self.host.store().snapshot();
        Look::new(&state, self.window_id.as_str(), window.appearance())
    }

    pub fn handle(&mut self, msg: PeopleMsg, window: &mut Window, cx: &mut Context<Self>) {
        match msg {
            PeopleMsg::CreateProfile => self.open_create(Vec::new(), window, cx),
            PeopleMsg::CreatePerson => self.open_named(CreateKind::Person, window, cx),
            PeopleMsg::CreatePersonIn(space) => {
                self.open_named(CreateKind::PersonIn(space), window, cx)
            }
            PeopleMsg::CreateSpace(person) => {
                self.open_named(CreateKind::Space(person), window, cx)
            }
            PeopleMsg::CreateFirstSpace { then_tour } => {
                self.open_first_space(then_tour, window, cx)
            }
            PeopleMsg::CreateProfileMovingTabs(tabs) => self.open_create(tabs, window, cx),
            PeopleMsg::Rename(profile) => self.open_rename(profile, window, cx),
            PeopleMsg::RenamePerson(key) => {
                let person = ardia_state::people::people(&self.host.store().snapshot())
                    .into_iter()
                    .find(|person| person.key == key);
                if let Some(person) = person {
                    self.open_rename(person.spaces[0].clone(), window, cx);
                    if let Some(sheet) = self.rename.as_mut() {
                        sheet.person = Some(key);
                        sheet
                            .input
                            .update(cx, |input, cx| input.set_text(person.name, true, cx));
                    }
                }
            }
            PeopleMsg::DeleteSpace(space) => self.delete_space(space, window, cx),
            PeopleMsg::OpenIconPicker { profile, place } => {
                self.open_picker(profile, place, window, cx)
            }
            PeopleMsg::OpenPersonIconPicker(key) => self.open_person_picker(key, window, cx),
            PeopleMsg::AnchorAt(anchor) => self.anchor = anchor,
            PeopleMsg::RenameLiveFolder(folder) => self.open_live_rename(folder, window, cx),
            PeopleMsg::FilterLiveFolder(folder) => self.open_live_filter(folder, window, cx),
            PeopleMsg::OpenLiveIconPicker(folder) => self.open_live_picker(folder, window, cx),
        }
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.requires_first_space() {
            self.picker = None;
            cx.notify();
            return;
        }
        if crate::sidebar::create_slide::cancel(self.window_id.as_str(), None, cx.reduce_motion()) {
            self.picker = None;
            cx.notify();
            return;
        }
        self.create = None;
        self.rename = None;
        self.filter = None;
        self.picker = None;
        cx.notify();
    }

    pub(crate) fn finish_sidebar(
        &mut self,
        destination: Option<ProfileId>,
        cx: &mut Context<Self>,
    ) {
        self.create = None;
        self.picker = None;
        if let Some(profile) = destination {
            let state = self.host.store().snapshot();
            let order = ardia_state::people::space_order(&state, &profile);
            let index = order.iter().position(|id| *id == profile).unwrap_or(0);
            crate::sidebar::create_slide::land(self.window_id.as_str(), &profile, index);
            self.host.dispatch(Action::SwitchProfile {
                window: self.window_id.clone(),
                profile,
            });
        }
        cx.notify();
    }

    pub(crate) fn render_sidebar(
        &mut self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(sheet) = self.create.as_ref() else {
            return div().into_any_element();
        };
        let kind = sheet.kind.page();
        let state = self.host.store().snapshot();
        let draft = crate::sidebar::create_slide::draft_state(
            &state,
            self.window_id.as_str(),
            sheet.form.draft(),
        );
        let look = Look::new(&draft, self.window_id.as_str(), window.appearance());
        let p = &look.ink().p;
        sheet.input.update(cx, |input, cx| {
            input.set_style(crate::primitives::text_input::InputStyle::palette(p), cx)
        });
        create_page::render(
            kind,
            &sheet.form,
            sheet.person_expanded,
            &sheet.input,
            self.host.as_ref(),
            &state,
            self.window_id.as_str(),
            width,
            p,
            true,
            cx,
        )
    }

    fn open_create(
        &mut self,
        moving: Vec<ardia_state::TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.host.store().snapshot();
        let p = self.look(window).p;
        let input = cx.new(|cx| TextInput::new("Profile name", cx));
        input.update(cx, |input, cx| {
            input.set_style(crate::primitives::text_input::InputStyle::palette(&p), cx)
        });
        let subscription =
            cx.subscribe_in(&input, window, |layer, _, event, window, cx| match event {
                InputEvent::Submit(_) => layer.submit_create(window, cx),
                InputEvent::Cancel => layer.close(cx),
                _ => {}
            });
        self.remember_opener(window, cx);
        focus_input(&input, window, cx);
        let current = state
            .window(self.window_id.as_str())
            .map(|w| w.profile_id.clone())
            .or_else(|| Some(ProfileId::from(state.settings.default_profile_id.clone())));
        self.create = Some(CreateSheet {
            kind: CreateKind::Legacy,
            input,
            form: CreateForm {
                color: unused_profile_color(&state),
                share: false,
                share_with: current,
                icon: None,
                person: None,
                preset: None,
                theme: None,
            },
            moving,
            person_expanded: false,
            _input: subscription,
            _typing: None,
        });
    }

    fn open_named(&mut self, kind: CreateKind, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.host.store().snapshot();
        if state.window(self.window_id.as_str()).map_or(
            self.window_id.as_str() != crate::settings::SETTINGS_PEOPLE_WINDOW,
            |window| window.kind == ardia_state::windows::WindowKind::Incognito,
        ) {
            return;
        }
        if crate::sidebar::create_slide::filling_in(self.window_id.as_str())
            && let Some(sheet) = self.create.as_ref()
            && std::mem::discriminant(&sheet.kind) == std::mem::discriminant(&kind)
        {
            focus_input(&sheet.input, window, cx);
            return;
        }
        self.open_create(Vec::new(), window, cx);
        if let Some(sheet) = self.create.as_mut() {
            let page = kind.page();
            let person = match &kind {
                CreateKind::Space(person) => Some(person.clone()),
                _ => None,
            };
            sheet.form.person =
                person.or_else(|| create_page::default_person(&state, self.window_id.as_str()));
            if let CreateKind::FirstSpace(starter) = &kind
                && let Some(profile) = state.profile(starter.as_str())
                && let ardia_state::profiles::ColorChoice::Preset(color) = &profile.color
            {
                sheet.form.color = *color;
            }
            let placeholder = create_page::copy(page).placeholder;
            sheet
                .input
                .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
            sheet.kind = kind;
        }
        if let Some(sheet) = self.create.as_mut() {
            sheet._typing = Some(cx.observe(&sheet.input, |_, _, cx| cx.notify()));
        }
        if let Some(sheet) = &self.create
            && let Some(browser) = state.window(self.window_id.as_str())
        {
            crate::sidebar::create_slide::open(
                self.window_id.as_str(),
                browser.profile_id.clone(),
                matches!(sheet.kind, CreateKind::Person | CreateKind::PersonIn(_)),
                !sheet.kind.page().cancellable(),
                sheet.form.color,
                ardia_state::people::space_order(&state, &browser.profile_id),
                cx,
            );
        }
    }

    fn open_first_space(
        &mut self,
        then_tour: Option<TourAfter>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.host.store().snapshot();
        let Some(starter) = first_space_starter(&state) else {
            self.host.save_first_space_pending(false);
            if let Some(TourAfter(keys)) = then_tour {
                crate::onboarding::tour::start(self.window_id.clone(), keys, cx);
            }
            return;
        };
        self.tour_after_first_space = then_tour;
        self.open_named(CreateKind::FirstSpace(starter), window, cx);
    }

    fn submit_first_space(
        &mut self,
        sheet: CreateSheet,
        starter: ProfileId,
        typed: &str,
        cx: &mut Context<Self>,
    ) {
        let name = typed.trim();
        if name.is_empty() {
            self.create = Some(sheet);
            cx.notify();
            return;
        }
        ardia_telemetry::counts::count("first_spaces_created");
        self.host.save_first_space_pending(false);
        self.host.dispatch(Action::UpdateProfile {
            profile: starter.clone(),
            patch: ProfilePatch {
                name: Some(name.to_owned()),
                color: Some(sheet.form.color),
                icon: Some(sheet.form.icon.clone()),
                theme: sheet.form.draft().theme().map(Some),
                ..ProfilePatch::default()
            },
        });
        if crate::sidebar::create_slide::active(self.window_id.as_str()) {
            crate::sidebar::create_slide::commit(self.window_id.as_str(), &starter);
            crate::sidebar::create_slide::land(self.window_id.as_str(), &starter, 0);
        }
        self.picker = None;
        if let Some(TourAfter(keys)) = self.tour_after_first_space.take() {
            crate::onboarding::tour::start(self.window_id.clone(), keys, cx);
        }
        cx.notify();
    }

    fn delete_space(&mut self, space: ProfileId, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.host.store().snapshot();
        let shared = ardia_state::people::person_of(&state, &space)
            .is_some_and(|person| person.spaces.len() > 1);
        let Some(found) = state.profile(space.as_str()).filter(|_| shared) else {
            return;
        };
        let answer = self.host.confirm_attached(
            window,
            cx,
            crate::host::Confirmation {
                title: crate::i18n::tf("Delete “{name}”?", &[("name", &found.name)]),
                message: crate::i18n::t(
                    "This deletes this space and its tabs. The profile's logins and Favorites stay.",
                )
                .to_owned(),
                confirm: crate::i18n::t("Delete Space").to_owned(),
                destructive: true,
            },
        );
        let host = Arc::clone(&self.host);
        cx.spawn(async move |_, _| {
            if answer.await.unwrap_or(false) {
                let state = host.store().snapshot();
                if ardia_state::people::person_of(&state, &space)
                    .is_some_and(|person| person.spaces.len() > 1)
                {
                    host.dispatch(Action::DeleteProfile { profile: space });
                }
            }
        })
        .detach();
    }

    pub fn toggle_person_chooser(&mut self, cx: &mut Context<Self>) {
        if let Some(sheet) = self.create.as_mut() {
            sheet.person_expanded = !sheet.person_expanded;
            cx.notify();
        }
    }

    pub fn select_person(&mut self, person: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.create.as_mut() {
            sheet.form.person = Some(person);
            sheet.person_expanded = false;
            focus_input(&sheet.input, window, cx);
            cx.notify();
        }
    }

    pub fn edit_form(&mut self, edit: impl FnOnce(&mut CreateForm), cx: &mut Context<Self>) {
        if let Some(sheet) = self.create.as_mut() {
            edit(&mut sheet.form);
            crate::sidebar::create_slide::edit(
                self.window_id.as_str(),
                sheet.form.draft(),
                sheet.form.icon.clone(),
            );
            cx.notify();
        }
    }

    pub fn customize_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.create.as_ref() else {
            return;
        };
        let state = self.host.store().snapshot();
        let Some(profile) = state
            .window(self.window_id.as_str())
            .map(|w| w.profile_id.clone())
        else {
            return;
        };
        let Some(mut target) = crate::settings::theme_section::ThemeTarget::from_state(
            &state,
            &profile,
            crate::look::system_dark(window.appearance()),
        ) else {
            return;
        };
        let typed = sheet.input.read(cx).text().trim().to_owned();
        target.name = if typed.is_empty() {
            crate::i18n::t("New Space").to_string()
        } else {
            typed
        };
        target.preset = sheet.form.color;
        target.original = ardia_theme::ProfileTheme::starting(sheet.form.color.spec().swatch);
        target.stored = sheet.form.draft().theme();
        let layer = cx.entity().downgrade();
        let sink: crate::theme_styler::DraftSink = Rc::new(move |theme, _, cx| {
            let _ = layer.update(cx, |layer, cx| {
                layer.edit_form(
                    |form| {
                        form.theme = theme.map(Arc::new);
                        form.preset = None;
                    },
                    cx,
                )
            });
        });
        let window_id = self.window_id.clone();
        cx.defer(move |cx| crate::theme_styler::open_draft(&window_id, target, sink, cx));
    }

    pub fn open_form_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.create.as_ref().map(|sheet| sheet.form.icon.clone()) else {
            return;
        };
        let p = self.look(window).p;
        let viewport = window.viewport_size();
        let room = Room {
            width: crate::scale::points(viewport.width),
            height: crate::scale::points(viewport.height),
        };
        let actions = picker_actions(ProfilePlace::Sidebar, current.as_deref());
        let place_at = near_anchor(self.anchor.take(), picker::height(true), room);
        let host = Arc::clone(&self.host);
        let view = cx.new(|cx| {
            IconPickerView::new(
                host,
                PickerSetup {
                    current,
                    symbols: PROFILE_SYMBOLS,
                    actions,
                    place: place_at,
                    p,
                },
                window,
                cx,
            )
        });
        let events = cx.subscribe(&view, |layer, _, event, cx| {
            if let IconPickerEvent::Choose(icon) = event {
                let icon = icon.clone();
                layer.edit_form(|form| form.icon = icon, cx);
            }
            layer.picker = None;
            cx.notify();
        });
        self.picker = Some(Picker {
            profile: ProfileId::default_profile(),
            live_folder: None,
            form: true,
            view,
            _events: events,
        });
    }

    pub fn set_share(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(sheet) = self.create.as_mut() {
            sheet.form.share = on;
            cx.notify();
        }
    }

    pub fn submit_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.create.take() else {
            return;
        };
        let typed = sheet.input.read(cx).text().to_owned();
        if let CreateKind::FirstSpace(starter) = &sheet.kind {
            let starter = starter.clone();
            self.submit_first_space(sheet, starter, &typed, cx);
            return;
        }
        let state = self.host.store().snapshot();
        let action = match &sheet.kind {
            CreateKind::Legacy => Action::CreateProfile {
                name: chosen_name(&typed, state.profile_order.len()),
                color: Some(sheet.form.color),
                icon: None,
            },
            CreateKind::Person | CreateKind::PersonIn(_) | CreateKind::Space(_)
                if typed.trim().is_empty() =>
            {
                self.create = Some(sheet);
                return;
            }
            CreateKind::FirstSpace(_) => {
                self.create = Some(sheet);
                return;
            }
            CreateKind::Person => Action::CreatePerson {
                name: typed.trim().to_owned(),
            },
            CreateKind::PersonIn(space) => Action::CreatePersonInSpace {
                window: self.window_id.clone(),
                space: space.clone(),
                name: typed.trim().to_owned(),
            },
            CreateKind::Space(_) => {
                let owner = sheet.form.person.as_ref().filter(|key| {
                    ardia_state::people::people(&state)
                        .iter()
                        .any(|person| &person.key == *key)
                });
                let Some(person) = owner.cloned() else {
                    self.create = Some(sheet);
                    return;
                };
                Action::CreateSpace {
                    person,
                    name: typed.trim().to_owned(),
                }
            }
        };
        let on_page = crate::sidebar::create_slide::active(self.window_id.as_str());
        self.host.dispatch(action);
        let after = self.host.store().snapshot();
        if let Some(created) = after
            .profile_order
            .iter()
            .find(|id| !state.profile_order.contains(id))
            .cloned()
        {
            if !matches!(sheet.kind, CreateKind::Legacy | CreateKind::PersonIn(_)) {
                self.host.dispatch(Action::UpdateProfile {
                    profile: created.clone(),
                    patch: ProfilePatch {
                        color: Some(sheet.form.color),
                        icon: matches!(sheet.kind, CreateKind::Space(_))
                            .then(|| sheet.form.icon.clone()),
                        theme: sheet.form.draft().theme().map(Some),
                        ..ProfilePatch::default()
                    },
                });
            }
            if matches!(sheet.kind, CreateKind::Person | CreateKind::PersonIn(_))
                && let Some(person) = ardia_state::people::person_of(&after, &created)
            {
                self.host.dispatch(Action::UpdatePerson {
                    person: person.key,
                    name: None,
                    icon: Some(sheet.form.icon.clone()),
                    color: Some(ardia_state::profiles::ColorChoice::Preset(sheet.form.color)),
                });
            }
            if matches!(sheet.kind, CreateKind::Legacy) && sheet.form.share {
                let groups = create::groups(&state);
                if let Some(with) = selected_group(&groups, sheet.form.share_with.as_ref())
                    .and_then(|g| g.profile_ids.first().cloned())
                {
                    self.host.dispatch(Action::ShareProfileData {
                        profile: created.clone(),
                        with,
                    });
                }
            }
            if !sheet.moving.is_empty() {
                self.host.dispatch(Action::MoveTabsToProfile {
                    tabs: sheet.moving,
                    profile: created,
                    before: None,
                    background: false,
                });
            } else if after.window(self.window_id.as_str()).is_some() {
                if on_page {
                    crate::sidebar::create_slide::commit(self.window_id.as_str(), &created);
                    let order = ardia_state::people::space_order(&after, &created);
                    let index = order.iter().position(|id| *id == created).unwrap_or(0);
                    crate::sidebar::create_slide::land(self.window_id.as_str(), &created, index);
                }
                self.host.dispatch(Action::SwitchProfile {
                    window: self.window_id.clone(),
                    profile: created,
                });
            }
        }
        let _ = window;
        cx.notify();
    }

    fn open_rename(&mut self, profile: ProfileId, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.host.store().snapshot();
        let Some(found) = state.profile(profile.as_str()) else {
            return;
        };
        let p = self.look(window).p;
        let name = found.name.clone();
        let input = cx.new(|cx| TextInput::new("Profile name", cx));
        input.update(cx, |input, cx| {
            input.set_style(crate::primitives::text_input::InputStyle::palette(&p), cx);
            input.set_text(name, true, cx);
        });
        let subscription = cx.subscribe_in(&input, window, |layer, _, event, _, cx| match event {
            InputEvent::Submit(_) => layer.submit_rename(cx),
            InputEvent::Cancel => layer.close(cx),
            _ => {}
        });
        self.remember_opener(window, cx);
        focus_input(&input, window, cx);
        self.rename = Some(RenameSheet {
            profile,
            person: None,
            live_folder: None,
            input,
            _input: subscription,
        });
    }

    pub fn submit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.rename.take() else {
            return;
        };
        let name = sheet.input.read(cx).text().trim().to_owned();
        if let Some(folder) = sheet.live_folder {
            if !name.is_empty() {
                self.host
                    .live_command(ardia_state::live::LiveCommand::Rename { folder, name });
            }
            cx.notify();
            return;
        }
        if let Some(person) = sheet.person {
            if !name.is_empty() {
                self.host.dispatch(Action::UpdatePerson {
                    person,
                    name: Some(name),
                    icon: None,
                    color: None,
                });
            }
            cx.notify();
            return;
        }
        let state = self.host.store().snapshot();
        let changed = state
            .profile(sheet.profile.as_str())
            .is_some_and(|p| !name.is_empty() && p.name != name);
        if changed {
            self.host.dispatch(Action::UpdateProfile {
                profile: sheet.profile,
                patch: ProfilePatch {
                    name: Some(name),
                    ..ProfilePatch::default()
                },
            });
        }
        cx.notify();
    }

    fn open_picker(
        &mut self,
        profile: ProfileId,
        place: ProfilePlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.host.store().snapshot();
        let Some(found) = state.profile(profile.as_str()) else {
            return;
        };
        let current = found.icon.clone();
        self.show_picker(profile, None, current, place, window, cx);
    }

    fn open_person_picker(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.host.store().snapshot();
        let Some(person) = ardia_state::people::people(&state)
            .into_iter()
            .find(|person| person.key == key)
        else {
            return;
        };
        let Some(first) = person.spaces.first().cloned() else {
            return;
        };
        self.show_picker(
            first,
            Some(key),
            person.icon,
            ProfilePlace::Settings,
            window,
            cx,
        );
    }

    fn show_picker(
        &mut self,
        profile: ProfileId,
        person: Option<String>,
        current: Option<String>,
        place: ProfilePlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let p = self.look(window).p;
        let viewport = window.viewport_size();
        let room = Room {
            width: crate::scale::points(viewport.width),
            height: crate::scale::points(viewport.height),
        };
        let height = picker::height(true);
        let place_at = near_anchor(self.anchor.take(), height, room);
        let actions = picker_actions(place, current.as_deref());
        let host = Arc::clone(&self.host);
        let view = cx.new(|cx| {
            IconPickerView::new(
                host,
                PickerSetup {
                    current,
                    symbols: PROFILE_SYMBOLS,
                    actions,
                    place: place_at,
                    p,
                },
                window,
                cx,
            )
        });
        let chosen_for = profile.clone();
        let events = cx.subscribe(&view, move |layer, _, event, cx| match event {
            IconPickerEvent::Choose(icon) => match &person {
                Some(person) => layer.choose_person_icon(person, icon.clone(), cx),
                None => layer.choose_icon(&chosen_for, icon.clone(), cx),
            },
            IconPickerEvent::Close => {
                layer.picker = None;
                cx.notify();
            }
        });
        self.picker = Some(Picker {
            profile,
            live_folder: None,
            form: false,
            view,
            _events: events,
        });
    }

    fn open_live_rename(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .host
            .live()
            .and_then(|l| l.folders.get(&folder).map(|f| f.name.clone()))
        else {
            return;
        };
        let p = self.look(window).p;
        let input = cx.new(|cx| TextInput::new("Live folder name", cx));
        input.update(cx, |input, cx| {
            input.set_style(crate::primitives::text_input::InputStyle::palette(&p), cx);
            input.set_text(name, true, cx);
        });
        let subscription = cx.subscribe_in(&input, window, |layer, _, event, _, cx| match event {
            InputEvent::Submit(_) => layer.submit_rename(cx),
            InputEvent::Cancel => layer.close(cx),
            _ => {}
        });
        self.remember_opener(window, cx);
        focus_input(&input, window, cx);
        self.rename = Some(RenameSheet {
            profile: ProfileId::default_profile(),
            person: None,
            live_folder: Some(folder),
            input,
            _input: subscription,
        });
    }

    fn open_live_picker(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self
            .host
            .live()
            .and_then(|l| l.folders.get(&folder).map(|f| f.icon.clone()))
        else {
            return;
        };
        let p = self.look(window).p;
        let viewport = window.viewport_size();
        let room = Room {
            width: crate::scale::points(viewport.width),
            height: crate::scale::points(viewport.height),
        };
        let actions = crate::sidebar::icon_picker::actions(false, current.as_deref());
        let place_at = near_anchor(
            self.anchor.take(),
            picker::height(!actions.is_empty()),
            room,
        );
        let host = Arc::clone(&self.host);
        let view = cx.new(|cx| {
            IconPickerView::new(
                host,
                PickerSetup {
                    current,
                    symbols: crate::sidebar::icon_picker::SIDEBAR_SYMBOLS,
                    actions,
                    place: place_at,
                    p,
                },
                window,
                cx,
            )
        });
        let target = folder.clone();
        let events = cx.subscribe(&view, move |layer, _, event, cx| match event {
            IconPickerEvent::Choose(icon) => {
                layer
                    .host
                    .live_command(ardia_state::live::LiveCommand::SetIcon {
                        folder: target.clone(),
                        icon: icon.clone(),
                    });
                layer.picker = None;
                cx.notify();
            }
            IconPickerEvent::Close => {
                layer.picker = None;
                cx.notify();
            }
        });
        self.picker = Some(Picker {
            profile: ProfileId::default_profile(),
            live_folder: Some(folder),
            form: false,
            view,
            _events: events,
        });
    }

    fn choose_person_icon(&mut self, person: &str, icon: Option<String>, cx: &mut Context<Self>) {
        self.host.dispatch(Action::UpdatePerson {
            person: person.to_owned(),
            name: None,
            icon: Some(icon),
            color: None,
        });
        self.picker = None;
        cx.notify();
    }

    pub fn choose_icon(
        &mut self,
        profile: &ProfileId,
        icon: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.host.dispatch(Action::UpdateProfile {
            profile: profile.clone(),
            patch: ProfilePatch {
                icon: Some(icon),
                ..ProfilePatch::default()
            },
        });
        self.picker = None;
        cx.notify();
    }

    fn render_create(
        &self,
        sheet: &CreateSheet,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !matches!(sheet.kind, CreateKind::Legacy) {
            let kind = sheet.kind.page();
            let state = self.host.store().snapshot();
            let sidebar = state.sidebar_width(None);
            return create_page::render(
                kind,
                &sheet.form,
                sheet.person_expanded,
                &sheet.input,
                self.host.as_ref(),
                &state,
                self.window_id.as_str(),
                sidebar,
                p,
                false,
                cx,
            );
        }
        let form = sheet.form.clone();
        let swatches = div().flex().flex_wrap().gap(px(swatch::GAP)).children(
            ProfileColor::ALL.into_iter().map(|color| {
                let id = format!("create-color:{}", color.key());
                profile_swatch(id, color, form.color == color)
                    .debug_selector(move || format!("create-color:{}", color.key()))
                    .on_click(cx.listener(move |layer, _, _, cx| {
                        if let Some(sheet) = layer.create.as_mut() {
                            sheet.form.color = color;
                            cx.notify();
                        }
                    }))
            }),
        );
        sheet_frame(
            "create-profile",
            p,
            cx,
            vec![
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XL))
                    .child(dialog_title(TITLE, Some(SUBTITLE.into()), None, p))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::L))
                            .child(text_field(&sheet.input, p, false))
                            .child(swatches),
                    )
                    .into_any_element(),
                actions(
                    p,
                    ("create-cancel", "Cancel"),
                    ("create-confirm", "Create Profile"),
                    cx.listener(|layer, _, _, cx| layer.close(cx)),
                    cx.listener(|layer, _, window, cx| layer.submit_create(window, cx)),
                ),
            ],
        )
    }

    fn render_rename(
        &self,
        sheet: &RenameSheet,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        sheet_frame(
            "rename-profile",
            p,
            cx,
            vec![
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::L))
                    .child(dialog_title(
                        if sheet.live_folder.is_some() {
                            "Rename Live Folder"
                        } else if sheet.person.is_some() {
                            "Rename Profile"
                        } else {
                            "Rename Space"
                        },
                        None,
                        None,
                        p,
                    ))
                    .child(text_field(&sheet.input, p, false))
                    .into_any_element(),
                actions(
                    p,
                    ("rename-cancel", "Cancel"),
                    ("rename-confirm", "Rename"),
                    cx.listener(|layer, _, _, cx| layer.close(cx)),
                    cx.listener(|layer, _, _, cx| layer.submit_rename(cx)),
                ),
            ],
        )
    }
}

fn actions(
    p: &Palette,
    cancel: (&'static str, &'static str),
    confirm: (&'static str, &'static str),
    on_cancel: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    on_confirm: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    dialog_actions(
        None,
        None,
        [
            PushButton::new(cancel.0, cancel.1, p)
                .selector(cancel.0)
                .on_click(on_cancel)
                .into_any_element(),
            PushButton::new(confirm.0, confirm.1, p)
                .selector(confirm.0)
                .kind(ButtonKind::Primary)
                .on_click(on_confirm)
                .into_any_element(),
        ],
        p,
    )
    .into_any_element()
}

fn sheet_frame(
    id: &'static str,
    p: &Palette,
    cx: &mut Context<PeopleLayer>,
    body: Vec<AnyElement>,
) -> AnyElement {
    let layer = cx.entity().downgrade();
    crate::primitives::sheets::Dialog::sheet(
        SharedString::from(format!("{id}-sheet")),
        SheetSize::S,
        p,
    )
    .selector(id)
    .on_dismiss(move |_, cx| {
        let _ = layer.update(cx, |layer, cx| layer.close(cx));
    })
    .children(body)
    .into_any_element()
}

impl Render for PeopleLayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_open() {
            if let Some(opener) = self.opener.take() {
                window.defer(cx, move |window, cx| {
                    let lost = window
                        .focused(cx)
                        .is_none_or(|focused| !focused.is_rendered(window));
                    if lost && opener.is_rendered(window) {
                        window.focus(&opener, cx);
                    }
                });
            }
            return div().into_any_element();
        }
        let state = self.host.store().snapshot();
        if let Some(picker) = &self.picker
            && picker.live_folder.is_none()
            && !picker.form
            && state.profile(picker.profile.as_str()).is_none()
        {
            self.picker = None;
        }
        if let Some(rename) = &self.rename
            && rename.live_folder.is_none()
            && state.profile(rename.profile.as_str()).is_none()
        {
            self.rename = None;
        }
        let p = self.look(window).p;
        if let Some(sheet) = &self.create
            && !crate::sidebar::create_slide::active(self.window_id.as_str())
        {
            sheet.input.update(cx, |input, cx| {
                input.set_style(crate::primitives::text_input::InputStyle::palette(&p), cx)
            });
        }
        if let Some(sheet) = &self.rename {
            sheet.input.update(cx, |input, cx| {
                input.set_style(crate::primitives::text_input::InputStyle::palette(&p), cx)
            });
        }
        if let Some(picker) = &self.picker {
            picker.view.update(cx, |view, cx| view.set_palette(p, cx));
        }
        let create = self
            .create
            .as_ref()
            .filter(|_| !crate::sidebar::create_slide::active(self.window_id.as_str()))
            .map(|sheet| self.render_create(sheet, &p, cx));
        let rename = self
            .rename
            .as_ref()
            .map(|sheet| self.render_rename(sheet, &p, cx));
        let filter = self.render_filter(&p, cx);
        let picker = self.picker.as_ref().map(|picker| {
            div()
                .id("icon-picker-layer")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|layer, _, _, cx| {
                        layer.picker = None;
                        cx.notify();
                    }),
                )
                .child(picker.view.clone())
        });
        deferred(
            div()
                .id("people-layer")
                .absolute()
                .inset_0()
                .children(create)
                .children(rename)
                .children(filter)
                .children(picker),
        )
        .with_priority(3)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_icon_action_matches_place() {
        let sidebar = picker_actions(ProfilePlace::Sidebar, None);
        assert_eq!(sidebar[0].icon, Some("circle.fill"));
        assert!(sidebar[0].primary);
        let settings = picker_actions(ProfilePlace::Settings, Some("🏠"));
        assert_eq!(settings[0].icon, Some("textformat"));
        assert!(!settings[0].primary);
        assert_eq!(settings[0].choice, None);
    }
}
