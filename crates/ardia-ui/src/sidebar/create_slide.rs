use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{
    GLOW_ROOM, PAGE_SNAPSHOTS, TILES_TO_LIST, drag, folders, grid_height, model, page, page_active,
    pinned_shown, sidebar_inner_width, sidebar_top_gap, tile_grid, top_apps_fit,
};
use crate::scale::px;
use crate::window::chrome::Chrome;
use ardia_state::{BrowserState, ProfileId};
use ardia_theme::ProfileColor;
use ardia_theme::layout::sidebar;
use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, Render, WeakEntity, Window, div,
    prelude::*,
};

use crate::profiles::layer::PeopleLayer;
use crate::swipe_pager::{Phase, SwipePager, TRACKING_SCALE, Track, release_target};

#[derive(Default)]
struct WindowState {
    available: bool,
    slide: Option<Slide>,
    landing: Option<ProfileId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DraftLook {
    pub color: ProfileColor,
    pub preset: Option<usize>,
    pub theme: Option<Arc<ardia_theme::ProfileTheme>>,
}

impl From<ProfileColor> for DraftLook {
    fn from(color: ProfileColor) -> Self {
        Self {
            color,
            preset: None,
            theme: None,
        }
    }
}

impl DraftLook {
    pub fn theme(&self) -> Option<Arc<ardia_theme::ProfileTheme>> {
        self.theme.clone().or_else(|| {
            self.preset
                .map(|index| Arc::new(crate::theme_styler::preset_theme(index, self.color)))
        })
    }
}

struct Slide {
    original: ProfileId,
    person: bool,
    color: DraftLook,
    icon: Option<String>,
    committed: Option<ProfileId>,
    order: Vec<ProfileId>,
    color_from: Vec<(DraftLook, f32)>,
    color_motion: SwipePager,
    motion: SwipePager,
    closing: bool,
    destination: Option<ProfileId>,
    view: Entity<CreatePage>,
    owner: WeakEntity<PeopleLayer>,
    width: f32,
}

pub struct CreatePage {
    owner: WeakEntity<PeopleLayer>,
    window: String,
    _owner: gpui::Subscription,
}

impl Render for CreatePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = STATES.with_borrow(|states| {
            states
                .get(&self.window)
                .and_then(|s| s.slide.as_ref())
                .map_or(0.0, |s| s.width)
        });
        self.owner
            .update(cx, |layer, cx| layer.render_sidebar(width, window, cx))
            .unwrap_or_else(|_| div().into_any_element())
    }
}

#[derive(Clone)]
pub struct Frame {
    pub progress: f32,
    pub person: bool,
    pub colors: Vec<(DraftLook, f32)>,
    pub original: ProfileId,
    pub icon: Option<String>,
    pub committed: Option<ProfileId>,
    pub order: Vec<ProfileId>,
    pub view: Entity<CreatePage>,
}

crate::window::forget::window_state! {
    static STATES: HashMap<String, WindowState>;
}

pub fn available(window: &str, available: bool) {
    STATES.with_borrow_mut(|states| {
        let state = states.entry(window.to_owned()).or_default();
        state.available = available;
        if !available {
            state.slide = None;
        }
    });
}

pub fn open(
    window: &str,
    original: ProfileId,
    person: bool,
    color: ProfileColor,
    order: Vec<ProfileId>,
    cx: &mut Context<PeopleLayer>,
) {
    let can_open = STATES.with_borrow(|states| states.get(window).is_some_and(|s| s.available));
    if !can_open {
        return;
    }
    let owner = cx.entity().downgrade();
    let entity = cx.entity();
    let view = cx.new(|cx| CreatePage {
        owner: owner.clone(),
        window: window.to_owned(),
        _owner: cx.observe(&entity, |_, _, cx| cx.notify()),
    });
    let now = super::motion_clock::now();
    let from = STATES.with_borrow_mut(|states| {
        states
            .get_mut(window)
            .and_then(|s| s.slide.as_mut())
            .filter(|s| s.committed.is_none())
            .map_or(0.0, |s| s.motion.position(now).clamp(0.0, 1.0))
    });
    let mut motion = SwipePager::new(TRACKING_SCALE, from);
    if cx.reduce_motion() {
        motion.place(1.0);
    } else {
        motion.settle_to(1.0, 0.0, now);
    }
    STATES.with_borrow_mut(|states| {
        states.entry(window.to_owned()).or_default().slide = Some(Slide {
            original,
            person,
            color: color.into(),
            icon: None,
            committed: None,
            order,
            color_from: vec![(color.into(), 1.0)],
            color_motion: SwipePager::new(1.0, 1.0),
            motion,
            closing: false,
            destination: None,
            view,
            owner,
            width: 0.0,
        });
    });
}

pub fn active(window: &str) -> bool {
    STATES.with_borrow(|states| states.get(window).is_some_and(|s| s.slide.is_some()))
}

pub fn filling_in(window: &str) -> bool {
    STATES.with_borrow(|states| {
        states
            .get(window)
            .and_then(|s| s.slide.as_ref())
            .is_some_and(|s| !s.closing && s.committed.is_none())
    })
}

pub fn engaged(window: &str) -> bool {
    STATES.with_borrow(|states| {
        states
            .get(window)
            .and_then(|s| s.slide.as_ref())
            .is_some_and(|s| s.motion.engaged())
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swiped {
    pub moved: bool,
    pub detent: bool,
}

pub fn swipe(
    window: &str,
    phase: Phase,
    (dx, dy): (f32, f32),
    width: f32,
    now: Instant,
    event_time: Option<Duration>,
) -> Swiped {
    STATES.with_borrow_mut(|states| {
        let Some(slide) = states
            .get_mut(window)
            .and_then(|s| s.slide.as_mut())
            .filter(|s| s.committed.is_none() && width > 0.0)
        else {
            return Swiped::default();
        };
        let before = slide.motion.position(now);
        let rest = if slide.closing { 0.0 } else { 1.0 };
        match phase {
            Phase::Prepare => slide.motion.prepare(now),
            Phase::Started | Phase::Moved => {
                if phase == Phase::Started {
                    slide.motion.begin(0.0, 1.0, now, event_time);
                }
                if slide.motion.step(dx, dy, width, now, event_time) == Track::Rejected {
                    slide.motion.abandon(rest, now);
                }
            }
            Phase::Ended | Phase::Cancelled => {
                if let Some(release) = slide.motion.end(dx, dy, width, rest, now) {
                    let target = if phase == Phase::Cancelled {
                        rest
                    } else {
                        release_target(release.position, release.velocity, 1, 2) as f32
                    };
                    slide.motion.land(target, release, width, now);
                    slide.closing = target < 0.5;
                    if !slide.closing {
                        slide.destination = None;
                    }
                }
            }
        }
        let after = slide.motion.last_position();
        Swiped {
            moved: slide.motion.moving(),
            detent: slide.motion.decided() && (before < 0.5) != (after < 0.5),
        }
    })
}

pub fn leave(window: &str, shown: &ProfileId, order: Vec<ProfileId>, still: bool) -> bool {
    if !cancel(window, Some(shown.clone()), still) {
        return false;
    }
    STATES.with_borrow_mut(|states| {
        states
            .get_mut(window)
            .and_then(|s| s.slide.as_mut())
            .filter(|s| s.committed.is_none())
            .map(|slide| slide.order = order)
            .is_some()
    })
}

pub fn edit(window: &str, color: DraftLook, icon: Option<String>) {
    STATES.with_borrow_mut(|states| {
        if let Some(slide) = states.get_mut(window).and_then(|s| s.slide.as_mut()) {
            slide.icon = icon;
            if color.theme.is_some() && slide.color.theme.is_some() {
                slide.color = color;
                slide.color_from.clear();
                slide.color_motion.place(1.0);
            } else if slide.color != color {
                slide.color_from = slide.colors();
                slide.color = color;
                slide.color_motion.place(0.0);
                slide
                    .color_motion
                    .settle_to(1.0, 0.0, super::motion_clock::now());
            }
        }
    });
}

pub fn cancel(window: &str, destination: Option<ProfileId>, still: bool) -> bool {
    STATES.with_borrow_mut(|states| {
        let Some(slide) = states.get_mut(window).and_then(|s| s.slide.as_mut()) else {
            return false;
        };
        slide.motion.position(super::motion_clock::now());
        if slide.committed.is_some() {
            return true;
        }
        slide.closing = true;
        slide.destination = destination;
        slide.motion.drop_gesture();
        slide.motion.let_go();
        if still {
            slide.motion.place(0.0);
        } else {
            slide.motion.settle_to(0.0, 0.0, super::motion_clock::now());
        }
        true
    })
}

pub fn frame(window: &str, width: f32) -> Option<Frame> {
    STATES.with_borrow_mut(|states| {
        let slide = states.get_mut(window)?.slide.as_mut()?;
        slide.width = width;
        Some(Frame {
            progress: slide
                .motion
                .position(super::motion_clock::now())
                .clamp(0.0, 1.0),
            person: slide.person,
            icon: slide.icon.clone(),
            committed: slide.committed.clone(),
            order: slide.order.clone(),
            colors: slide.colors(),
            original: slide
                .destination
                .clone()
                .unwrap_or_else(|| slide.original.clone()),
            view: slide.view.clone(),
        })
    })
}

pub fn step(window: &str, cx: &mut gpui::App) -> bool {
    let ended = STATES.with_borrow_mut(|states| {
        let state = states.get_mut(window)?;
        let slide = state.slide.as_mut()?;
        slide.motion.position(super::motion_clock::now());
        slide.color_motion.position(super::motion_clock::now());
        if cx.reduce_motion() && !slide.motion.engaged() {
            slide.motion.place(if slide.closing { 0.0 } else { 1.0 });
            slide.color_motion.place(1.0);
        }
        ((slide.closing || (slide.committed.is_some() && !slide.color_motion.moving()))
            && !slide.motion.moving())
        .then(|| state.slide.take())
        .flatten()
    });
    if let Some(slide) = ended.filter(|slide| slide.committed.is_none()) {
        let _ = slide
            .owner
            .update(cx, |layer, cx| layer.finish_sidebar(slide.destination, cx));
    }
    STATES.with_borrow(|states| {
        states
            .get(window)
            .and_then(|s| s.slide.as_ref())
            .is_some_and(|s| s.motion.moving() || s.color_motion.moving())
    })
}

pub fn draft_state(state: &BrowserState, window: &str, look: impl Into<DraftLook>) -> BrowserState {
    let look = look.into();
    let mut draft = state.clone();
    if let Some(id) = state.window(window).map(|w| &w.profile_id) {
        let profiles = Arc::make_mut(&mut draft.profiles);
        if let Some(profile) = profiles.get_mut(id) {
            let profile = Arc::make_mut(profile);
            profile.color = ardia_state::profiles::ColorChoice::Preset(look.color);
            if let Some(theme) = look.theme() {
                profile.theme = Some(theme);
            }
        }
    }
    draft
}

pub fn land(window: &str, profile: &ProfileId, index: usize) {
    STATES.with_borrow_mut(|states| {
        states.entry(window.to_owned()).or_default().landing = Some(profile.clone())
    });
    super::pager::with_pager(window, |pager| {
        pager.sync(profile, Some(index), super::motion_clock::now());
    });
}

pub fn take_landing(window: &str, profile: &ProfileId) -> bool {
    STATES.with_borrow_mut(|states| {
        states
            .get_mut(window)
            .and_then(|s| s.landing.take())
            .as_ref()
            == Some(profile)
    })
}

impl Slide {
    fn colors(&mut self) -> Vec<(DraftLook, f32)> {
        let progress = self
            .color_motion
            .position(super::motion_clock::now())
            .clamp(0.0, 1.0);
        let mut colors: Vec<_> = self
            .color_from
            .iter()
            .filter(|(_, weight)| weight * (1.0 - progress) > 0.0001)
            .map(|(color, weight)| (color.clone(), weight * (1.0 - progress)))
            .collect();
        colors.push((self.color.clone(), progress));
        colors
    }
}

pub fn commit(window: &str, profile: &ProfileId) {
    STATES.with_borrow_mut(|states| {
        if let Some(slide) = states.get_mut(window).and_then(|s| s.slide.as_mut()) {
            slide.committed = Some(profile.clone());
            slide.closing = false;
            slide.motion.position(super::motion_clock::now());
            slide.motion.drop_gesture();
            slide.motion.let_go();
            slide.motion.settle_to(1.0, 0.0, super::motion_clock::now());
        }
    });
}

pub(super) fn pages(c: &Chrome, draft: Frame, page_height: f32) -> AnyElement {
    let sections = model::shared_sections_for(c.state, c.window.id.as_str(), Some(&draft.original));
    let look = c.look.of_profile(c.state, &draft.original);
    let c = &Chrome {
        drag_source: Default::default(),
        sections: &sections,
        look: look.ink(),
        p: &look.ink().p,
        active: page_active(c, &draft.original),
        ..*c
    };
    let incoming = if let Some(profile) = &draft.committed {
        let sections = model::shared_sections_for(c.state, c.window.id.as_str(), Some(profile));
        let look = c.look.of_profile(c.state, profile);
        let chrome = Chrome {
            drag_source: Default::default(),
            sections: &sections,
            look: look.ink(),
            p: &look.ink().p,
            active: page_active(c, profile),
            ..*c
        };
        page(&chrome, profile, page_height, !draft.person)
    } else {
        draft.view.clone().into_any_element()
    };
    let width = c.layout.sidebar_width;
    let cells = folders::cell_count(&c.sections.tiles);
    let docked = super::docked_for(&format!("{}:{}", c.window.id, draft.original));
    let player = crate::media::sidebar_player::player_height(c, &draft.original, docked);
    let anchored = !draft.person && pinned_shown() && top_apps_fit(c, cells, page_height - player);
    let top = sidebar_top_gap(c);
    let reserved = if anchored {
        grid_height(
            cells,
            sidebar_inner_width(c),
            c.state.settings.balanced_top_apps,
        ) + TILES_TO_LIST
    } else {
        0.0
    };
    let card_profile = draft.committed.as_ref().unwrap_or(&draft.original);
    let card_docked = match &draft.committed {
        Some(profile) => super::docked_for(&format!("{}:{profile}", c.window.id)),
        None => docked,
    };
    crate::media::sidebar_player::step_still_motion(c, card_profile);
    let form_player_room = draft.committed.is_none().then(|| {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .children(crate::media::sidebar_player::sidebar_player(
                c,
                &draft.original,
                docked,
            ))
            .when(docked && player > 0.0, |this| {
                this.child(div().flex_none().h(px(super::docked_footer())))
            })
    });
    PAGE_SNAPSHOTS
        .with(|m| crate::window::forget::forget_in(&mut *m.borrow_mut(), c.window.id.as_str()));
    div()
        .id("sidebar-pages")
        .debug_selector(|| "sidebar-pages".into())
        .flex_1()
        .min_h_0()
        .relative()
        .mx(px(-sidebar::INSET))
        .mt(px(-GLOW_ROOM))
        .overflow_hidden()
        .child(
            div()
                .id("create-outgoing")
                .debug_selector(|| "create-outgoing".into())
                .absolute()
                .top(px(GLOW_ROOM))
                .bottom_0()
                .left(px(-draft.progress * width))
                .w(px(width))
                .px(px(sidebar::INSET))
                .child(page(c, &draft.original, page_height, anchored)),
        )
        .child(
            div()
                .id("create-incoming")
                .debug_selector(|| "create-incoming".into())
                .absolute()
                .top(px(GLOW_ROOM
                    + if draft.committed.is_some() {
                        0.0
                    } else {
                        top + reserved
                    }))
                .bottom_0()
                .left(px((1.0 - draft.progress) * width))
                .w(px(width))
                .px(px(sidebar::INSET))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .child(div().absolute().inset_0().child(incoming)),
                )
                .children(form_player_room),
        )
        .when(anchored, |this| {
            this.child(
                div()
                    .absolute()
                    .top(px(GLOW_ROOM + top))
                    .left(px(sidebar::INSET))
                    .child(tile_grid(
                        c,
                        &draft.original,
                        sidebar_inner_width(c),
                        drag::GridPlace::Fixed,
                    )),
            )
        })
        .children(crate::media::sidebar_player::create_card(
            c,
            card_profile,
            card_docked,
        ))
        .into_any_element()
}

pub fn backdrop(
    state: &BrowserState,
    window_id: &str,
    window: &Window,
    active: bool,
    frame: [f32; 4],
    host: &dyn crate::UiHost,
) -> Option<(gpui::BackdropLayerSpec, gpui::BackdropGradients)> {
    let draft = self::frame(window_id, state.sidebar_width(None))?;
    let [width, height, x, y] = frame;
    let viewport = window.viewport_size();
    let viewport = [f32::from(viewport.width), f32::from(viewport.height)];
    let own = crate::window::profile_pager::neighbour_backdrop(
        state,
        window_id,
        &draft.original,
        window,
        active,
        frame,
        host,
    )?;
    let mut target = own.clone();
    let mut total = 0.0;
    for (color, weight) in draft.colors {
        if weight <= 0.0 {
            continue;
        }
        let state = draft_state(state, window_id, color);
        let look = crate::look::Look::new(&state, window_id, window.appearance());
        let next = (
            look.backdrop_in(active, [width, height], [x, y]),
            look.backdrop_gradients(window, host),
        );
        total += weight;
        target = crate::window::backdrop::blend_looks(
            (&target.0, &target.1),
            (&next.0, &next.1),
            weight / total,
            viewport,
            window.composites_visual_effects(),
        );
    }
    let (spec, gradients) = crate::window::backdrop::blend_looks(
        (&own.0, &own.1),
        (&target.0, &target.1),
        draft.progress,
        viewport,
        window.composites_visual_effects(),
    );
    Some((spec, gradients))
}
