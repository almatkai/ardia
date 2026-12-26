use std::io::Read as _;
use std::path::{Path, PathBuf};

use ardia_state::share::{MAX_FILE_BYTES, Refused, Shared};
use ardia_ui::share_sheet::{Opened, Saved};
use futures::channel::oneshot;

use crate::coordinator::AppCoordinator;
use crate::path_picker::{PathRequest, Picked, write_picked};

pub const TEST_PATH_ENV: &str = "ARDIA_TEST_SHARE_PATH";

pub fn read_shared(path: &Path) -> Result<Shared, String> {
    let unread = |problem: std::io::Error| {
        log::warn!("a shared file wasn't read: {problem}");
        "The file couldn’t be read.".to_owned()
    };
    let file = std::fs::File::open(path).map_err(unread)?;
    if !file.metadata().map_err(unread)?.is_file() {
        return Err(Refused::NotShared.to_string());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(unread)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(Refused::TooBig.to_string());
    }
    let text = String::from_utf8(bytes).map_err(|_| Refused::NotShared.to_string())?;
    Shared::from_text(&text).map_err(|refused| refused.to_string())
}

impl AppCoordinator {
    fn share_path(&self, request: PathRequest) -> oneshot::Receiver<Picked> {
        let given = std::env::var_os(TEST_PATH_ENV).filter(|_| self.config().background);
        match given {
            Some(path) => {
                let (answer, reply) = oneshot::channel();
                let _ = answer.send(Ok(Some(PathBuf::from(path))));
                reply
            }
            None => self.choose_path(request),
        }
    }

    pub(crate) fn save_shared_file(&self, name: &str, text: String) -> Saved {
        let picked = self.share_path(PathRequest::save(name));
        let (answer, reply) = oneshot::channel();
        self.spawn(async move {
            let saved = match picked.await {
                Ok(Ok(Some(path))) => write_picked(path, text).await.map(Some),
                Ok(Err(problem)) => Err(problem),
                _ => Ok(None),
            };
            let _ = answer.send(saved);
        });
        reply
    }

    pub(crate) fn open_shared_file(&self) -> Opened {
        let picked = self.share_path(PathRequest::open_file(&[ardia_state::share::EXTENSION]));
        let (answer, reply) = oneshot::channel();
        self.spawn(async move {
            let opened = match picked.await {
                Ok(Ok(Some(path))) => {
                    crate::counted::prepare_in_background(None, "ardia-share-read", move || {
                        read_shared(&path)
                    })
                    .await
                    .unwrap_or_else(|_| Err("The file couldn’t be read.".to_owned()))
                    .map(|shared| Some(Box::new(shared)))
                }
                Ok(Err(problem)) => Err(problem),
                _ => Ok(None),
            };
            let _ = answer.send(opened);
        });
        reply
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ardia_state::boosts::Boost;

    #[test]
    fn a_file_is_read_within_its_limits_and_problems_are_said_plainly() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("news.example Boost.json");
        let boost = Boost {
            dark: true,
            ..Boost::default()
        };
        let shared = Shared::boost("news.example", &boost);
        std::fs::write(&path, shared.to_text()).unwrap();
        assert_eq!(read_shared(&path), Ok(shared));
        std::fs::write(&path, vec![b' '; MAX_FILE_BYTES + 1]).unwrap();
        assert_eq!(read_shared(&path), Err(Refused::TooBig.to_string()));
        std::fs::write(&path, [0xFF, 0xFE, 0x00]).unwrap();
        assert_eq!(read_shared(&path), Err(Refused::NotShared.to_string()));
        assert!(read_shared(folder.path()).is_err(), "a folder isn't a file");
        let gone = read_shared(&folder.path().join("gone.json")).unwrap_err();
        assert!(
            !gone.contains("gone.json"),
            "no path in the message: {gone}"
        );
    }
}
