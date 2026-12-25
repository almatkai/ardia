use std::path::PathBuf;
use std::sync::Arc;

use ardia_state::actions::ProfilePatch;
use ardia_state::share::{Shared, SharedShelf};
use ardia_state::windows::{ToastKind, WindowKind};
use ardia_state::{Action, GroupId, ProfileId, WindowId};
use gpui::{
    AnyElement, AsyncApp, Context, FocusHandle, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, prelude::*,
};

use crate::host::UiHost;
use crate::look::{Look, Palette};
use crate::pages::library::{summary, tabs_text};
use crate::primitives::controls::{ButtonKind, PushButton};
use crate::primitives::sheets::{Dialog, dialog_actions, dialog_title};
use crate::primitives::tokens::{SheetSize, space, type_size};
use crate::scale::px;

pub const COMMAND: &str = "share-file";
pub const SITES_SHOWN: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareMsg {
    Boost(String),
    Space(ProfileId),
    Folder(GroupId),
    Open,
}

impl ShareMsg {
    pub fn command(&self) -> SharedString {
        let rest = match self {
            ShareMsg::Boost(site) => format!("boost:{site}"),
            ShareMsg::Space(space) => format!("space:{space}"),
            ShareMsg::Folder(folder) => format!("folder:{folder}"),
            ShareMsg::Open => "open".to_owned(),
        };
        format!("{COMMAND}:{rest}").into()
    }

    pub fn of(command: &str) -> Option<ShareMsg> {
        let rest = command.strip_prefix(COMMAND)?.strip_prefix(':')?;
        if rest == "open" {
            return Some(ShareMsg::Open);
        }
        let (kind, id) = rest.split_once(':')?;
        Some(match kind {
            "boost" => ShareMsg::Boost(id.to_owned()),
            "space" => ShareMsg::Space(ProfileId::new(id)),
            "folder" => ShareMsg::Folder(GroupId::new(id)),
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Shown {
    Ask(Box<Shared>),
    Problem(String),
}

pub struct ShareLayer {
    host: Arc<dyn UiHost>,
    window_id: WindowId,
    shown: Option<Shown>,
    opener: Option<FocusHandle>,
    focus: FocusHandle,
}

pub fn title(shared: &Shared) -> String {
    let named = [("name", shared.name())];
    match shared {
        Shared::Boost { .. } => crate::i18n::tf("Add a Boost for {name}?", &named),
        Shared::Space(_) => crate::i18n::tf("Add the space “{name}”?", &named),
        Shared::Folder(_) => crate::i18n::tf("Add the folder “{name}”?", &named),
    }
}

fn folders_text(count: usize) -> String {
    if count == 1 {
        crate::i18n::t("1 folder").to_owned()
    } else {
        crate::i18n::tf("{count} folders", &[("count", &count.to_string())])
    }
}

pub fn lines(shared: &Shared) -> Vec<String> {
    let mut lines = match shared {
        Shared::Boost { boost, .. } => vec![crate::i18n::tf(
            "Changes on this site: {parts}",
            &[("parts", &summary(boost))],
        )],
        Shared::Space(shelf) | Shared::Folder(shelf) => {
            let mut inside = tabs_text(shelf.tabs.len());
            let itself = usize::from(matches!(shared, Shared::Folder(_)));
            let folders = shelf.folders.len().saturating_sub(itself);
            if folders > 0 {
                inside = format!("{inside}, {}", folders_text(folders));
            }
            vec![inside]
        }
    };
    if shared.carries_css() {
        lines.push(
            crate::i18n::t(
                "It carries its own CSS, which can load pictures and fonts from other sites. Add it only if you trust whoever sent it.",
            )
            .to_owned(),
        );
    }
    if shared.carries_script() {
        lines.push(
            crate::i18n::t(
                "It carries JavaScript. The script stays off until you turn it on in the Boost.",
            )
            .to_owned(),
        );
    }
    if !matches!(shared, Shared::Boost { .. }) {
        let sites = shared.sites();
        if !sites.is_empty() {
            let mut listed = sites
                .iter()
                .take(SITES_SHOWN)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            if sites.len() > SITES_SHOWN {
                let more = (sites.len() - SITES_SHOWN).to_string();
                listed = crate::i18n::tf(
                    "{sites} and {count} more",
                    &[("sites", &listed), ("count", &more)],
                );
            }
            lines.push(crate::i18n::tf("Sites: {sites}", &[("sites", &listed)]));
        }
    }
    lines
}

fn problem_text(problem: &str) -> String {
    crate::i18n::text(problem).to_string()
}

fn add_shelf(host: &Arc<dyn UiHost>, window: &WindowId, space: &ProfileId, shelf: &SharedShelf) {
    if let Some(layout) = shelf.layout(space) {
        host.dispatch(Action::RestoreLayout {
            window: window.clone(),
            layout: Box::new(layout),
            close_others: false,
        });
    }
}

fn add_space(host: &Arc<dyn UiHost>, window: &WindowId, shelf: &SharedShelf) -> bool {
    let before = host.store().snapshot();
    let Some(person) = before
        .window(window.as_str())
        .and_then(|shown| ardia_state::people::person_of(&before, &shown.profile_id))
    else {
        return false;
    };
    let name = if shelf.name.is_empty() {
        crate::i18n::t("Shared space").to_owned()
    } else {
        shelf.name.clone()
    };
    host.dispatch(Action::CreateSpace {
        person: person.key,
        name,
    });
    let after = host.store().snapshot();
    let Some(space) = after
        .profile_order
        .iter()
        .find(|id| !before.profiles.contains_key(*id))
        .cloned()
    else {
        return false;
    };
    host.dispatch(Action::UpdateProfile {
        profile: space.clone(),
        patch: ProfilePatch {
            color: shelf.color,
            icon: Some(shelf.icon.clone()),
            theme: shelf.theme.clone().map(Some),
            ..ProfilePatch::default()
        },
    });
    add_shelf(host, window, &space, shelf);
    host.dispatch(Action::SwitchProfile {
        window: window.clone(),
        profile: space,
    });
    true
}

impl ShareLayer {
    pub fn new(host: Arc<dyn UiHost>, window_id: WindowId, cx: &mut Context<Self>) -> Self {
        ShareLayer {
            host,
            window_id,
            shown: None,
            opener: None,
            focus: cx.focus_handle(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.shown.is_some()
    }

    pub fn handle(&mut self, msg: ShareMsg, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.host.store().snapshot();
        let private = state
            .window(self.window_id.as_str())
            .is_none_or(|shown| shown.kind != WindowKind::Main);
        if private {
            return;
        }
        let shared = match msg {
            ShareMsg::Open => {
                self.open(window, cx);
                return;
            }
            ShareMsg::Boost(site) => self
                .host
                .boosts()
                .get(&site)
                .map(|boost| Shared::boost(&site, boost)),
            ShareMsg::Space(space) => Shared::space(&state, &self.window_id, &space),
            ShareMsg::Folder(folder) => Shared::folder(&state, &folder),
        };
        match shared {
            Some(shared) => self.save(&shared, cx),
            None => self.say("There is nothing in here to share", ToastKind::Info),
        }
    }

    fn say(&self, message: &str, kind: ToastKind) {
        self.host.dispatch(Action::PushToast {
            window: self.window_id.clone(),
            toast: crate::popovers::toast::toast(
                problem_text(message),
                kind,
                None,
                crate::sidebar::motion_clock::now_ms(),
            ),
        });
    }

    fn save(&self, shared: &Shared, cx: &mut Context<Self>) {
        let saved = self.host.save_shared(shared.file_name(), shared.to_text());
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let answer = saved.await;
            let _ = this.update(cx, |this, _| match answer {
                Ok(Ok(Some(path))) => {
                    ardia_telemetry::counts::count("share_files_saved");
                    this.say(&saved_text(&path), ToastKind::Info);
                }
                Ok(Err(problem)) => {
                    log::warn!("a shared file wasn't saved: {problem}");
                    this.say("The file couldn’t be saved", ToastKind::Error);
                }
                _ => {}
            });
        })
        .detach();
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opened = self.host.open_shared();
        cx.spawn_in(window, async move |this, cx| {
            let answer = opened.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let shown = match answer {
                    Ok(Ok(Some(shared))) => this.asked(*shared),
                    Ok(Err(problem)) => Shown::Problem(problem),
                    _ => return,
                };
                this.opener = window.focused(cx);
                window.focus(&this.focus, cx);
                this.shown = Some(shown);
                cx.notify();
            });
        })
        .detach();
    }

    fn asked(&self, shared: Shared) -> Shown {
        match &shared {
            Shared::Boost { site, .. } if self.host.boosts().get(site).is_some() => {
                Shown::Problem(crate::i18n::tf(
                    "You already have a Boost for {name}. Remove it first to add this one.",
                    &[("name", site)],
                ))
            }
            _ => Shown::Ask(Box::new(shared)),
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = None;
        if let Some(opener) = self.opener.take() {
            window.focus(&opener, cx);
        }
        cx.notify();
    }

    pub fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Shown::Ask(shared)) = self.shown.take() else {
            return;
        };
        let added = match shared.as_ref() {
            Shared::Boost { site, boost } => {
                let free = self.host.boosts().get(site).is_none();
                if free {
                    crate::boosts::store(
                        self.host.as_ref(),
                        site,
                        Some(ardia_state::boosts::Boost {
                            js_enabled: false,
                            ..boost.as_ref().clone()
                        }),
                    );
                }
                free
            }
            Shared::Space(shelf) => add_space(&self.host, &self.window_id, shelf),
            Shared::Folder(shelf) => {
                let state = self.host.store().snapshot();
                state.window(self.window_id.as_str()).is_some_and(|shown| {
                    add_shelf(&self.host, &self.window_id, &shown.profile_id, shelf);
                    true
                })
            }
        };
        if added {
            ardia_telemetry::counts::count("share_files_added");
            let named = [("name", shared.name())];
            self.say(&crate::i18n::tf("Added {name}", &named), ToastKind::Info);
        }
        self.close(window, cx);
    }

    fn sheet(&self, shown: &Shown, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let layer = cx.entity().downgrade();
        let (heading, lines, asks) = match shown {
            Shown::Ask(shared) => (title(shared), lines(shared), true),
            Shown::Problem(problem) => (
                crate::i18n::t("This file can’t be added").to_owned(),
                vec![problem_text(problem)],
                false,
            ),
        };
        let button = |id: &'static str, label: &'static str, kind: ButtonKind| {
            PushButton::new(id, label, p).selector(id).kind(kind)
        };
        let mut buttons = vec![
            button(
                "share-cancel",
                if asks { "Cancel" } else { "OK" },
                if asks {
                    ButtonKind::Plain
                } else {
                    ButtonKind::Primary
                },
            )
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element(),
        ];
        if asks {
            buttons.push(
                button("share-add", "Add", ButtonKind::Primary)
                    .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))
                    .into_any_element(),
            );
        }
        let facts = div()
            .debug_selector(|| "share-facts".into())
            .flex()
            .flex_col()
            .gap(px(space::M))
            .text_size(px(type_size::body()))
            .text_color(p.text_secondary)
            .children(lines.into_iter().map(|line| div().child(line)));
        Dialog::sheet(SharedString::new_static("share-sheet"), SheetSize::S, p)
            .selector("share-sheet")
            .on_dismiss(move |window, cx| {
                let _ = layer.update(cx, |layer, cx| layer.close(window, cx));
            })
            .children(vec![
                div()
                    .track_focus(&self.focus)
                    .flex()
                    .flex_col()
                    .gap(px(space::L))
                    .child(dialog_title(heading, None, None, p))
                    .child(facts)
                    .into_any_element(),
                dialog_actions(None, None, buttons, p).into_any_element(),
            ])
            .into_any_element()
    }
}

fn saved_text(path: &std::path::Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    crate::i18n::tf("Saved {name}", &[("name", &name)])
}

impl Render for ShareLayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shown) = self.shown.clone() else {
            return div().into_any_element();
        };
        let state = self.host.store().snapshot();
        let p = Look::new(&state, self.window_id.as_str(), window.appearance()).p;
        self.sheet(&shown, &p, cx)
    }
}

pub type Saved = futures::channel::oneshot::Receiver<Result<Option<PathBuf>, String>>;
pub type Opened = futures::channel::oneshot::Receiver<Result<Option<Box<Shared>>, String>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_command_names_one_thing() {
        for msg in [
            ShareMsg::Open,
            ShareMsg::Boost("localhost:3000".into()),
            ShareMsg::Space(ProfileId::new("p-1")),
            ShareMsg::Folder(GroupId::new("g-1")),
        ] {
            assert_eq!(ShareMsg::of(&msg.command()), Some(msg));
        }
        for other in [
            "share-file",
            "share-file:",
            "share-file:boost",
            "share-filex:open",
        ] {
            assert_eq!(ShareMsg::of(other), None, "{other}");
        }
    }
}
