use std::sync::Arc;

use ardia_state::actions::PageUpdate;
use ardia_state::{Action, TabId};
use ardia_theme::page_palette::{PagePalette, extract};

use crate::coordinator::AppCoordinator;
use crate::tab_pictures::may_picture;

pub const WEBKIT_SCALE: f64 = 0.1;
pub const SAMPLE_SIDE: u32 = 160;

pub fn rgba_pixels(bytes: &[u8]) -> Option<image::RgbaImage> {
    #[cfg(target_os = "macos")]
    if let Some(mut bgra) =
        crate::tab_pictures::decode_thumbnail_bgra(bytes, crate::tab_pictures::PictureFit::Shrink)
    {
        for pixel in bgra.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        return Some(bgra);
    }
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    (image.width() > 0 && image.height() > 0)
        .then(|| image::imageops::thumbnail(&image, SAMPLE_SIDE, SAMPLE_SIDE))
}

pub fn palette_of(bytes: &[u8]) -> (Vec<ardia_theme::RgbaColor>, f64) {
    rgba_pixels(bytes).map_or_else(
        || (Vec::new(), 0.0),
        |image| extract(image.as_raw(), image.width(), image.height()),
    )
}

fn space_wants_page_colors(state: &ardia_state::BrowserState, tab: &TabId) -> bool {
    state
        .tab(tab.as_str())
        .is_some_and(|listed| state.page_colors(listed.window_id.as_str()).is_some())
}

impl AppCoordinator {
    pub(crate) fn sample_page_colors(&self, tab: &TabId) {
        let state = self.store.snapshot();
        if !space_wants_page_colors(&state, tab) || !may_picture(&state, tab) {
            return;
        }
        let Some(url) = state.tab(tab.as_str()).map(|listed| listed.url.clone()) else {
            return;
        };
        let me = self.weak();
        let taken = tab.clone();
        let done = move |bytes: Option<Vec<u8>>| {
            let Some(bytes) = bytes else {
                return;
            };
            let started = crate::counted::thread_under(
                "ardia-page-colors",
                crate::counted::token(),
                move || {
                    let (colors, colorful) = palette_of(&bytes);
                    if let Some(me) = me.upgrade() {
                        me.post(move |me| me.page_colors_found(taken, url, colors, colorful));
                    }
                },
            );
            if let Err(problem) = started {
                log::debug!("the page colors weren't read: {problem}");
            }
        };
        if crate::webkit::page::has(tab) {
            crate::webkit::page::picture(tab, WEBKIT_SCALE, Box::new(done));
            return;
        }
        let Some((engine, engine_tab)) = self.engine().zip(self.engine_tab(tab)) else {
            return;
        };
        self.spawn(async move {
            done(crate::tab_pictures::capture::capture(engine, engine_tab).await);
        });
    }

    fn page_colors_found(
        &self,
        tab: TabId,
        url: String,
        colors: Vec<ardia_theme::RgbaColor>,
        colorful: f64,
    ) {
        let state = self.store.snapshot();
        let Some(listed) = state.tab(tab.as_str()) else {
            return;
        };
        if listed.url != url || !may_picture(&state, &tab) {
            return;
        }
        if listed.live.page_palette.as_ref().is_some_and(|known| {
            known.url == url && known.colors == colors && known.colorful == colorful
        }) {
            return;
        }
        ardia_telemetry::counts::count("page_colors_sampled");
        self.dispatch_quietly(Action::UpdatePage {
            tab,
            update: PageUpdate {
                page_palette: Some(Some(Arc::new(PagePalette {
                    url,
                    colors,
                    colorful,
                }))),
                ..PageUpdate::default()
            },
        });
    }
}
