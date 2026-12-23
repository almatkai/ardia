use super::entries;

const FOLDER: &str = r"C:\Users\me\AppData\Local\Ardia\Programs\cli\.live\bin";

#[test]
fn a_folder_joins_the_end_of_path_once_and_leaves_the_rest_as_written() {
    let listed = r"%USERPROFILE%\bin;;C:\Tools\;";
    let added = entries::with(listed, FOLDER).unwrap();
    assert_eq!(added, format!(r"%USERPROFILE%\bin;;C:\Tools\;{FOLDER}"));
    assert_eq!(entries::with(&added, FOLDER), None);
    assert_eq!(entries::with(&added, &FOLDER.to_uppercase()), None);
    assert_eq!(entries::with(&added, &format!(r"{FOLDER}\")), None);
    assert_eq!(entries::with("", FOLDER).as_deref(), Some(FOLDER));
}

#[test]
fn only_the_plugin_s_own_folders_leave_path() {
    let live = r"C:\Users\me\AppData\Local\Ardia\Programs\cli\.live";
    let beside = format!("{live}-other");
    let listed = format!(r"C:\Tools;{FOLDER};{beside};%USERPROFILE%\bin;{live}");
    assert_eq!(
        entries::without_inside(&listed, live),
        Some(format!(r"C:\Tools;{beside};%USERPROFILE%\bin"))
    );
    assert_eq!(entries::without_inside(r"C:\Tools", live), None);
}

#[test]
fn a_folder_that_would_split_or_expand_stays_off_path() {
    assert!(entries::fits(FOLDER));
    for folder in ["", r"C:\a;b", "C:\\a\"b", r"C:\%TEMP%\a"] {
        assert!(!entries::fits(folder), "{folder}");
    }
}

#[cfg(windows)]
mod windows {
    use std::path::Path;

    use super::super::{conceal, expose, junction, user_path};
    use crate::plugins::programs::{Places, Program};

    #[test]
    fn a_junction_follows_the_current_version_and_never_replaces_a_folder() {
        let root = tempfile::tempdir().unwrap();
        for version in ["1", "2"] {
            std::fs::create_dir_all(root.path().join(version)).unwrap();
            std::fs::write(root.path().join(version).join("kit.exe"), version).unwrap();
        }
        let live = root.path().join(".live");
        for version in ["1", "1", "2"] {
            junction::point(&live, &root.path().join(version)).unwrap();
            assert_eq!(
                std::fs::read_to_string(live.join("kit.exe")).unwrap(),
                version
            );
        }
        junction::remove(&live);
        assert!(std::fs::symlink_metadata(&live).is_err());
        assert!(root.path().join("2/kit.exe").is_file());

        std::fs::create_dir(&live).unwrap();
        std::fs::write(live.join("mine"), "").unwrap();
        assert!(junction::point(&live, &root.path().join("1")).is_err());
        junction::remove(&live);
        assert!(live.join("mine").is_file());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 3);
    }

    #[test]
    fn path_keeps_its_type_and_an_unreadable_one_is_left_alone() {
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, REG_DWORD, REG_EXPAND_SZ, REG_SZ, RRF_NOEXPAND, RRF_RT_ANY,
            RegCloseKey, RegCreateKeyW, RegDeleteKeyW, RegGetValueW, RegSetValueExW,
        };
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let subkey = format!(r"Software\ArdiaPathTest-{}", uuid::Uuid::new_v4().simple());
        let mut key = std::ptr::null_mut();
        assert_eq!(
            unsafe { RegCreateKeyW(HKEY_CURRENT_USER, wide(&subkey).as_ptr(), &mut key) },
            0
        );
        let set = |kind: u32, bytes: &[u8]| unsafe {
            RegSetValueExW(
                key,
                wide("Path").as_ptr(),
                0,
                kind,
                bytes.as_ptr(),
                bytes.len() as u32,
            )
        };
        let text =
            |text: &str| -> Vec<u8> { wide(text).iter().flat_map(|u| u.to_le_bytes()).collect() };
        let get = || {
            let (mut kind, mut data, mut size) = (0u32, vec![0u8; 4096], 4096u32);
            let status = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    wide(&subkey).as_ptr(),
                    wide("Path").as_ptr(),
                    RRF_RT_ANY | RRF_NOEXPAND,
                    &mut kind,
                    data.as_mut_ptr().cast(),
                    &mut size,
                )
            };
            assert_eq!(status, 0);
            data.truncate(size as usize);
            (kind, data)
        };
        let append = |listed: &str| Some(format!("{listed};added"));

        for kind in [REG_SZ, REG_EXPAND_SZ] {
            assert_eq!(set(kind, &text(r"%USERPROFILE%\bin")), 0);
            assert_eq!(user_path::change(&subkey, append), Ok(true));
            assert_eq!(get(), (kind, text(r"%USERPROFILE%\bin;added")));
            assert_eq!(user_path::change(&subkey, |_| None), Ok(false));
        }
        for (kind, bytes) in [(REG_DWORD, vec![1, 0, 0, 0]), (REG_SZ, text("a\0b"))] {
            assert_eq!(set(kind, &bytes), 0);
            assert!(user_path::change(&subkey, append).is_err());
            assert_eq!(get().0, kind);
            assert!(get().1.starts_with(&bytes[..3]));
        }
        unsafe {
            RegCloseKey(key);
            RegDeleteKeyW(HKEY_CURRENT_USER, wide(&subkey).as_ptr());
        }
    }

    #[test]
    fn a_program_runs_through_the_live_folder_with_its_arguments_untouched() {
        let root = tempfile::tempdir().unwrap();
        let store = root.path().join("Programs");
        let version = store.join("kit").join("1.0-abc");
        std::fs::create_dir_all(version.join("bin")).unwrap();
        let whoami = Path::new(&std::env::var("SYSTEMROOT").unwrap()).join(r"System32\whoami.exe");
        std::fs::copy(whoami, version.join(r"bin\kit.exe")).unwrap();
        assert!(crate::plugins::os_fs::pointer::swap(
            &store.join("kit"),
            "current",
            "1.0-abc"
        ));
        let places = Places::new(store, root.path().join("bin"));
        assert!(!places.user_path, "a test never changes the person's PATH");
        let programs = [Program {
            name: "kit".into(),
            path: "bin/kit.exe".into(),
        }];

        let folder = expose("kit", "1.0-abc", &programs, &["kit".into()], &places)
            .unwrap()
            .unwrap();
        assert!(folder.ends_with(r"kit\.live\bin"), "{}", folder.display());
        assert!(
            std::process::Command::new(folder.join("kit.exe"))
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(expose("kit", "2.0-def", &programs, &["kit".into()], &places).is_err());
        assert_eq!(expose("kit", "1.0-abc", &programs, &[], &places), Ok(None));

        conceal("kit", &places);
        assert!(!folder.exists());
        assert!(version.join(r"bin\kit.exe").is_file());
    }
}
