#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::sync::Weak;
use std::time::Duration;

use ardia_state::actions::Action;
use ardia_state::{BrowserState, TabId, WindowId};
use ardia_ui::host_data::HostTopics;
use ardia_ui::media::session::MediaBook;
use futures::channel::mpsc;
use futures::{FutureExt as _, StreamExt as _};
use serde_json::Value;

use super::visualizer::cdp::{self, Evaluation};
use crate::clock::Clock;
use crate::coordinator::AppCoordinator;
use crate::webkit::page;

const SITE_LIKE: &str = include_str!("site_like.js");
const WORLD: &str = "ardia-media-like";
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(2);
pub(super) const LOOK_AGAIN: [Duration; 3] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_secs(1),
];
pub(super) const SETTLE: [Duration; 7] = [
    Duration::from_millis(500),
    Duration::from_millis(1500),
    Duration::from_secs(1),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(2),
    Duration::from_secs(2),
];
const LOOKS_BEFORE_REFUSAL: usize = 2;
const DEADLINE: Duration = Duration::from_secs(3);
pub(super) const MOST_UNSUPPORTED: usize = 3;
const MOST_PINNED: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Look,
    Set(bool),
}

#[derive(Debug)]
enum Pressed {
    Took,
    Refused,
    Interrupted(Ask),
    Closed,
}

type Track = (String, String);

#[derive(Debug)]
struct LikeWatch {
    generation: u64,
    track: Track,
    asks: mpsc::UnboundedSender<Ask>,
}

#[derive(Debug)]
struct Shown {
    track: Track,
    liked: bool,
}

#[derive(Debug, Default)]
pub struct Likes {
    shown: HashMap<TabId, Shown>,
    watches: HashMap<TabId, LikeWatch>,
    generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Unasked,
    Failed,
    Unsupported,
    Unknown,
    Liked(bool),
}

impl Answer {
    fn read(value: Option<Value>) -> Answer {
        match value {
            Some(Value::Null) => Answer::Unsupported,
            Some(Value::Object(fields)) => match fields.get("liked") {
                Some(Value::Bool(liked)) => Answer::Liked(*liked),
                _ => Answer::Unknown,
            },
            _ => Answer::Failed,
        }
    }

    fn liked(self) -> Option<bool> {
        match self {
            Answer::Liked(liked) => Some(liked),
            _ => None,
        }
    }
}

pub(super) fn call(want: Option<bool>) -> String {
    let want = want.map_or("null", |want| if want { "true" } else { "false" });
    format!("({})({want})", SITE_LIKE.trim_end())
}

pub(crate) fn posting(want: Option<bool>) -> String {
    format!("post(\"result\", JSON.stringify({}))", call(want))
}

fn watched(
    book: &mut MediaBook,
    state: &BrowserState,
    visible: &HashSet<WindowId>,
) -> HashSet<TabId> {
    let mut wanted = HashSet::new();
    for window in state
        .windows
        .values()
        .filter(|w| w.kind.has_tabs() && visible.contains(&w.id))
    {
        wanted.extend(book.sidebar_player_tab(state, &window.id, &window.profile_id));
        let mut pinned: Vec<TabId> = book
            .sessions
            .keys()
            .filter(|id| {
                state
                    .tab(id.as_str())
                    .is_some_and(|tab| tab.window_id == window.id)
                    && book.shows_mini_player(state, id)
            })
            .cloned()
            .collect();
        pinned.sort();
        wanted.extend(pinned.into_iter().take(MOST_PINNED));
    }
    wanted.retain(|id| {
        state
            .tab(id.as_str())
            .is_some_and(|tab| super::can_report_media(tab))
    });
    wanted
}

struct LikePage {
    app: Weak<AppCoordinator>,
    tab: TabId,
    world: Option<i64>,
}

impl LikePage {
    async fn ask(&mut self, want: Option<bool>) -> Answer {
        let Some(app) = self.app.upgrade() else {
            return Answer::Failed;
        };
        if page::has(&self.tab) {
            let reply = app.evaluate_page_within(&self.tab, &posting(want), DEADLINE);
            drop(app);
            return Answer::read(reply.await);
        }
        let (Some(engine), Some(engine_tab)) = (app.engine(), app.engine_tab(&self.tab)) else {
            return Answer::Unasked;
        };
        drop(app);
        for _ in 0..2 {
            if self.world.is_none() {
                self.world = cdp::open_world(engine.as_ref(), engine_tab, WORLD, DEADLINE).await;
            }
            let Some(world) = self.world else {
                return Answer::Unasked;
            };
            let expression = call(want);
            match cdp::evaluate(engine.as_ref(), engine_tab, world, &expression, DEADLINE).await {
                Evaluation::Value(value) => return Answer::read(Some(value)),
                Evaluation::Gone => self.world = None,
                Evaluation::Late | Evaluation::Failed => return Answer::Failed,
            }
        }
        Answer::Unasked
    }

    async fn press(
        &mut self,
        want: bool,
        asks: &mut mpsc::UnboundedReceiver<Ask>,
        clock: &Clock,
    ) -> Pressed {
        let mut answer = self.ask(Some(want)).await;
        for (looked, wait) in SETTLE.into_iter().enumerate() {
            let settle = clock.sleep("media-like", wait).fuse();
            futures::pin_mut!(settle);
            futures::select_biased! {
                next = asks.next() => return match next {
                    Some(next) => Pressed::Interrupted(newest(asks, next)),
                    None => Pressed::Closed,
                },
                _ = settle => {}
            }
            let unpressed = answer == Answer::Unasked;
            answer = self.ask(unpressed.then_some(want)).await;
            if unpressed {
                continue;
            }
            match answer.liked() {
                Some(liked) if liked == want => return Pressed::Took,
                Some(_) if looked + 1 >= LOOKS_BEFORE_REFUSAL => return Pressed::Refused,
                _ => {}
            }
        }
        Pressed::Refused
    }
}

fn newest(asks: &mut mpsc::UnboundedReceiver<Ask>, first: Ask) -> Ask {
    let mut newest = first;
    while let Some(Some(ask)) = asks.next().now_or_never() {
        if matches!(ask, Ask::Set(_)) || newest == Ask::Look {
            newest = ask;
        }
    }
    newest
}

impl AppCoordinator {
    pub(crate) fn media_liked_of(&self, tab: &TabId) -> Option<bool> {
        let bridge = self.bridge.lock();
        bridge.media.likes.shown.get(tab).map(|shown| shown.liked)
    }

    pub(crate) fn apply_likes(&self) {
        let state = self.store.snapshot();
        let (started, forgot) = {
            let mut bridge = self.bridge.lock();
            let media = &mut bridge.media;
            let wanted = watched(&mut media.book, &state, &media.visible_windows);
            media.likes.watches.retain(|tab, _| wanted.contains(tab));
            let mut started = Vec::new();
            let mut forgot = false;
            for tab in wanted {
                let Some(session) = media.book.session(&tab) else {
                    continue;
                };
                let track = (session.now.title.clone(), session.now.artist.clone());
                if let Some(watch) = media.likes.watches.get_mut(&tab) {
                    if watch.track != track {
                        watch.track = track;
                        let _ = watch.asks.unbounded_send(Ask::Look);
                    }
                    continue;
                }
                let another = |shown: &Shown| shown.track != track;
                if media.likes.shown.get(&tab).is_some_and(another) {
                    media.likes.shown.remove(&tab);
                    forgot = true;
                }
                let (asks, asked) = mpsc::unbounded();
                media.likes.generation += 1;
                let generation = media.likes.generation;
                media.likes.watches.insert(
                    tab.clone(),
                    LikeWatch {
                        generation,
                        track,
                        asks,
                    },
                );
                started.push((tab, generation, asked));
            }
            (started, forgot)
        };
        if forgot {
            self.signal.emit(HostTopics::PAGE);
        }
        for (tab, generation, asked) in started {
            self.watch_like(tab, generation, asked);
        }
    }

    pub(crate) fn stop_like(&self, tab: &TabId) {
        let shown = {
            let mut bridge = self.bridge.lock();
            bridge.media.likes.watches.remove(tab);
            bridge.media.likes.shown.remove(tab).is_some()
        };
        if shown {
            self.signal.emit(HostTopics::PAGE);
        }
    }

    pub(crate) fn toggle_media_like(&self, tab: &TabId) {
        {
            let mut bridge = self.bridge.lock();
            let likes = &mut bridge.media.likes;
            let (Some(shown), Some(watch)) = (likes.shown.get_mut(tab), likes.watches.get(tab))
            else {
                return;
            };
            shown.liked = !shown.liked;
            let _ = watch.asks.unbounded_send(Ask::Set(shown.liked));
        }
        ardia_telemetry::counts::count("media_likes_pressed");
        self.signal.emit(HostTopics::PAGE);
    }

    fn note_like(&self, tab: &TabId, generation: u64, liked: Option<bool>) -> bool {
        let changed = {
            let mut bridge = self.bridge.lock();
            let likes = &mut bridge.media.likes;
            let Some(watch) = likes
                .watches
                .get(tab)
                .filter(|w| w.generation == generation)
            else {
                return false;
            };
            let track = watch.track.clone();
            let before = match liked {
                Some(liked) => likes.shown.insert(tab.clone(), Shown { track, liked }),
                None => likes.shown.remove(tab),
            };
            before.map(|shown| shown.liked) != liked
        };
        if changed {
            self.signal.emit(HostTopics::PAGE);
        }
        true
    }

    fn show_page_that_kept_its_like(&self, tab: &TabId) {
        ardia_telemetry::counts::count("media_likes_left_to_page");
        self.dispatch_quietly(Action::ActivateTab { tab: tab.clone() });
    }

    fn watch_like(&self, tab: TabId, generation: u64, mut asks: mpsc::UnboundedReceiver<Ask>) {
        let app = self.weak();
        let clock = self.clock();
        self.spawn(async move {
            let mut page = LikePage {
                app: app.clone(),
                tab: tab.clone(),
                world: None,
            };
            let mut unsupported = 0;
            let mut misses = 0;
            let mut pending = Some(Ask::Look);
            loop {
                let ask = match pending.take() {
                    Some(ask) => ask,
                    None if unsupported >= MOST_UNSUPPORTED => match asks.next().await {
                        Some(ask) => {
                            unsupported = 0;
                            ask
                        }
                        None => return,
                    },
                    None => {
                        let wait = match misses {
                            0 => LOOK_EVERY,
                            _ => *LOOK_AGAIN.get(misses - 1).unwrap_or(&LOOK_EVERY),
                        };
                        let look = clock.sleep("media-like", wait).fuse();
                        futures::pin_mut!(look);
                        futures::select_biased! {
                            ask = asks.next() => match ask {
                                Some(ask) => ask,
                                None => return,
                            },
                            _ = look => Ask::Look,
                        }
                    }
                };
                let (liked, refused) = match newest(&mut asks, ask) {
                    Ask::Look => {
                        let answer = page.ask(None).await;
                        unsupported = match answer {
                            Answer::Unsupported => unsupported + 1,
                            _ => 0,
                        };
                        misses = match answer {
                            Answer::Liked(_) | Answer::Unsupported => 0,
                            _ => misses + 1,
                        };
                        if matches!(answer, Answer::Unasked | Answer::Failed) {
                            continue;
                        }
                        (answer.liked(), false)
                    }
                    Ask::Set(want) => match page.press(want, &mut asks, &clock).await {
                        Pressed::Took => (Some(want), false),
                        Pressed::Refused => (Some(!want), true),
                        Pressed::Interrupted(next) => {
                            pending = Some(next);
                            continue;
                        }
                        Pressed::Closed => return,
                    },
                };
                if let Some(Some(next)) = asks.next().now_or_never() {
                    pending = Some(newest(&mut asks, next));
                    continue;
                }
                let Some(app) = app.upgrade() else {
                    return;
                };
                if !app.note_like(&tab, generation, liked) {
                    return;
                }
                if refused {
                    app.show_page_that_kept_its_like(&tab);
                }
            }
        });
    }
}
