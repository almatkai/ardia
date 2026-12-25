use std::path::{Path, PathBuf};

use ardia_engine::{EngineProfileId, EngineResult};

use crate::coordinator::AppCoordinator;

const EASEL: &str = "easel";

pub fn bundled_in(resources: &Path, name: &str) -> Option<PathBuf> {
    let path = resources.join("Extensions").join(name);
    path.join("manifest.json").is_file().then_some(path)
}

pub fn bundled(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    bundled_in(&dir.join("Resources"), name)
        .or_else(|| bundled_in(&dir.parent()?.join("Resources"), name))
}

impl AppCoordinator {
    pub(crate) fn load_easels(&self, profile: EngineProfileId) {
        let Some(path) = bundled(EASEL) else {
            log::info!("[easels] this build has no easel page");
            return;
        };
        let Some(engine) = self.engine() else {
            return;
        };
        let mut reply = engine.load_component_extension(profile, &path.to_string_lossy());
        match reply.try_take() {
            Some(answer) => check(answer),
            None => self.spawn(async move { check(reply.await) }),
        }
    }
}

fn check(answer: EngineResult<Option<String>>) {
    match answer {
        Ok(Some(id)) if id == ardia_state::easels::EXTENSION_ID => {}
        other => log::warn!("[easels] the easel page didn't load ({other:?})"),
    }
}
