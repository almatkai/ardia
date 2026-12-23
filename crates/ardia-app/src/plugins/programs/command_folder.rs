#[cfg(not(windows))]
use std::path::PathBuf;

use super::{Places, Program};

#[cfg(windows)]
pub use imp::{conceal, expose};

#[cfg(not(windows))]
pub fn expose(
    _plugin: &str,
    _version: &str,
    _programs: &[Program],
    _linked: &[String],
    _places: &Places,
) -> Result<Option<PathBuf>, String> {
    Ok(None)
}

#[cfg(not(windows))]
pub fn conceal(_plugin: &str, _places: &Places) {}

#[cfg(any(windows, test))]
pub mod entries {
    const SEPARATOR: char = ';';

    fn plain(entry: &str) -> String {
        entry
            .trim()
            .trim_matches('"')
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    }

    pub fn fits(folder: &str) -> bool {
        !folder.is_empty() && !folder.contains([SEPARATOR, '"', '%', '\0', '\r', '\n'])
    }

    pub fn with(listed: &str, folder: &str) -> Option<String> {
        let wanted = plain(folder);
        if listed.split(SEPARATOR).any(|entry| plain(entry) == wanted) {
            return None;
        }
        let kept = listed.trim_end_matches(SEPARATOR);
        Some(if kept.is_empty() {
            folder.to_owned()
        } else {
            format!("{kept}{SEPARATOR}{folder}")
        })
    }

    pub fn without_inside(listed: &str, folder: &str) -> Option<String> {
        let folder = plain(folder);
        let beneath = format!("{folder}\\");
        let gone = |entry: &str| {
            let entry = plain(entry);
            entry == folder || entry.starts_with(&beneath)
        };
        if !listed.split(SEPARATOR).any(gone) {
            return None;
        }
        Some(
            listed
                .split(SEPARATOR)
                .filter(|entry| !gone(entry))
                .collect::<Vec<_>>()
                .join(";"),
        )
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::super::{CURRENT, is_real_folder, plugin_lock, pointer};
    use super::{Places, Program, junction, user_path};
    use crate::plugins::os_fs::strip_verbatim_str;

    const LIVE: &str = ".live";

    fn shown(path: &Path) -> PathBuf {
        PathBuf::from(strip_verbatim_str(&path.to_string_lossy()))
    }

    pub fn expose(
        plugin: &str,
        version: &str,
        programs: &[Program],
        linked: &[String],
        places: &Places,
    ) -> Result<Option<PathBuf>, String> {
        let linked: Vec<&Program> = programs
            .iter()
            .filter(|program| linked.contains(&program.name))
            .collect();
        if linked.is_empty() {
            return Ok(None);
        }
        let Some(_held) = plugin_lock(places, plugin) else {
            return Err("its program folder couldn't be locked".into());
        };
        let store = places.plugin_store(plugin);
        let target = store.join(version);
        if pointer::read(&store, CURRENT).as_deref() != Some(version) || !is_real_folder(&target) {
            return Err("its programs changed while they were put on PATH".into());
        }
        let live = store.join(LIVE);
        junction::point(&live, &target)
            .map_err(|error| format!("{} couldn't be made: {error}", shown(&live).display()))?;
        let folders: BTreeSet<PathBuf> = linked
            .iter()
            .filter_map(|program| live.join(&program.path).parent().map(shown))
            .map(|folder| PathBuf::from(folder.to_string_lossy().replace('/', "\\")))
            .collect();
        if places.user_path {
            for folder in &folders {
                user_path::add(&folder.to_string_lossy())?;
            }
        }
        Ok(folders.into_iter().next())
    }

    pub fn conceal(plugin: &str, places: &Places) {
        let live = places.plugin_store(plugin).join(LIVE);
        if places.user_path
            && let Err(problem) = user_path::remove_inside(&shown(&live).to_string_lossy())
        {
            log::warn!(target: "ardia_app::plugins", "a removed plugin's folder stays on PATH: {problem}");
        }
        junction::remove(&live);
    }
}

#[cfg(windows)]
pub(super) mod junction {
    use std::fs::OpenOptions;
    use std::io::{Error, ErrorKind, Result};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;

    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    use crate::plugins::os_fs::{is_reparse, strip_verbatim_str, unique_tag};

    const SET_REPARSE_POINT: u32 = 0x0009_00A4;
    const MOUNT_POINT_TAG: u32 = 0xA000_0003;
    const HEADER: usize = 8;
    const NAMES: usize = 8;

    fn is_link(path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|meta| is_reparse(&meta))
    }

    fn reparse_data(target: &Path) -> Result<Vec<u8>> {
        let printed = strip_verbatim_str(&target.to_string_lossy());
        let print: Vec<u16> = std::ffi::OsStr::new(&printed).encode_wide().collect();
        let substitute: Vec<u16> = std::ffi::OsStr::new(&format!(r"\??\{printed}"))
            .encode_wide()
            .collect();
        let too_long = || Error::new(ErrorKind::InvalidInput, "its path is too long");
        let bytes = |units: usize| u16::try_from(units * 2).map_err(|_| too_long());
        let data = NAMES + (substitute.len() + 1 + print.len() + 1) * 2;
        let mut buffer = Vec::with_capacity(HEADER + data);
        buffer.extend(MOUNT_POINT_TAG.to_le_bytes());
        buffer.extend(u16::try_from(data).map_err(|_| too_long())?.to_le_bytes());
        buffer.extend(0u16.to_le_bytes());
        buffer.extend(0u16.to_le_bytes());
        buffer.extend(bytes(substitute.len())?.to_le_bytes());
        buffer.extend(bytes(substitute.len() + 1)?.to_le_bytes());
        buffer.extend(bytes(print.len())?.to_le_bytes());
        for unit in substitute.iter().chain([&0]).chain(&print).chain([&0]) {
            buffer.extend(unit.to_le_bytes());
        }
        Ok(buffer)
    }

    fn make(link: &Path, target: &Path) -> Result<()> {
        let data = reparse_data(target)?;
        std::fs::create_dir(link)?;
        let made = OpenOptions::new()
            .write(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(link)
            .and_then(|folder| {
                let mut written = 0u32;
                let done = unsafe {
                    DeviceIoControl(
                        folder.as_raw_handle(),
                        SET_REPARSE_POINT,
                        data.as_ptr().cast(),
                        data.len() as u32,
                        std::ptr::null_mut(),
                        0,
                        &mut written,
                        std::ptr::null_mut(),
                    )
                };
                if done == 0 {
                    return Err(Error::last_os_error());
                }
                Ok(())
            });
        if made.is_err() {
            let _ = std::fs::remove_dir(link);
        }
        made
    }

    pub fn point(link: &Path, target: &Path) -> Result<()> {
        let target = std::fs::canonicalize(target)?;
        if std::fs::symlink_metadata(link).is_ok() {
            if !is_link(link) {
                return Err(Error::new(
                    ErrorKind::AlreadyExists,
                    "a folder is in the way",
                ));
            }
            if std::fs::canonicalize(link).is_ok_and(|there| there == target) {
                return Ok(());
            }
        }
        let name = link.file_name().unwrap_or_default().to_string_lossy();
        let fresh = link.with_file_name(format!("{name}.{}", unique_tag()));
        make(&fresh, &target)?;
        remove(link);
        let moved = std::fs::rename(&fresh, link);
        if moved.is_err() {
            let _ = std::fs::remove_dir(&fresh);
        }
        moved
    }

    pub fn remove(link: &Path) {
        if is_link(link) {
            let _ = std::fs::remove_dir(link);
        }
    }
}

#[cfg(windows)]
pub(super) mod user_path {
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_EXPAND_SZ, REG_SZ,
        REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };

    use super::entries;

    pub const ENVIRONMENT: &str = "Environment";
    const PATH: &str = "Path";
    const LONGEST: usize = 32 * 1024;
    const ANSWER_MS: u32 = 1000;

    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn open(subkey: &str) -> Result<Key, String> {
        let mut handle: HKEY = std::ptr::null_mut();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                wide(subkey).as_ptr(),
                0,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                &mut handle,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("Windows didn't open your PATH (error {status})"));
        }
        Ok(Key(handle))
    }

    fn read(key: &Key) -> Result<Option<(String, REG_VALUE_TYPE)>, String> {
        let unread = |why: String| format!("Windows didn't give your PATH ({why})");
        let mut units = vec![0u16; LONGEST];
        let mut bytes = (units.len() * 2) as u32;
        let mut kind: REG_VALUE_TYPE = 0;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                wide(PATH).as_ptr(),
                std::ptr::null(),
                &mut kind,
                units.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(unread(format!("error {status}")));
        }
        if kind != REG_SZ && kind != REG_EXPAND_SZ {
            return Err(unread("it isn't text".into()));
        }
        units.truncate(bytes as usize / 2);
        while units.last() == Some(&0) {
            units.pop();
        }
        if units.contains(&0) {
            return Err(unread("it holds more than one text".into()));
        }
        let text = String::from_utf16(&units).map_err(|_| unread("it isn't valid text".into()))?;
        Ok(Some((text, kind)))
    }

    fn write(key: &Key, text: &str, kind: REG_VALUE_TYPE) -> Result<(), String> {
        let units = wide(text);
        if units.len() > LONGEST {
            return Err("your PATH has no room left".into());
        }
        let status = unsafe {
            RegSetValueExW(
                key.0,
                wide(PATH).as_ptr(),
                0,
                kind,
                units.as_ptr().cast(),
                (units.len() * 2) as u32,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(format!("Windows didn't change your PATH (error {status})"));
        }
        Ok(())
    }

    pub fn change(subkey: &str, edit: impl Fn(&str) -> Option<String>) -> Result<bool, String> {
        let key = open(subkey)?;
        let (listed, kind) = read(&key)?.unwrap_or((String::new(), REG_EXPAND_SZ));
        let Some(edited) = edit(&listed) else {
            return Ok(false);
        };
        write(&key, &edited, kind)?;
        Ok(true)
    }

    fn tell_windows() {
        let carried = crate::counted::carried();
        let told = std::thread::Builder::new()
            .name("plugin-path-changed".into())
            .spawn(move || {
                let _counting = carried.enter();
                let area = wide(ENVIRONMENT);
                unsafe {
                    SendMessageTimeoutW(
                        HWND_BROADCAST,
                        WM_SETTINGCHANGE,
                        0,
                        area.as_ptr() as isize,
                        SMTO_ABORTIFHUNG,
                        ANSWER_MS,
                        std::ptr::null_mut(),
                    )
                };
            });
        if told.is_err() {
            log::warn!(target: "ardia_app::plugins", "running programs weren't told that PATH changed");
        }
    }

    pub fn add(folder: &str) -> Result<(), String> {
        if !entries::fits(folder) {
            return Err(format!("{folder} can't be on PATH: it has ; \" or % in it"));
        }
        if change(ENVIRONMENT, |listed| entries::with(listed, folder))? {
            tell_windows();
        }
        Ok(())
    }

    pub fn remove_inside(folder: &str) -> Result<(), String> {
        if change(ENVIRONMENT, |listed| {
            entries::without_inside(listed, folder)
        })? {
            tell_windows();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
