use super::*;
use crate::actions::{Action, NewTab, ProfilePatch};
use crate::boosts::MAX_CODE_BYTES;
use crate::ids::{IdGen, TabId};
use crate::model::TabPin;
use crate::profiles::Profile;
use crate::windows::WindowKind;

struct World {
    state: BrowserState,
    ids: IdGen,
    window: WindowId,
    space: ProfileId,
}

impl World {
    fn new() -> World {
        let ids = IdGen::with_launch("share");
        let mut state = BrowserState::default();
        let home = ProfileId::default_profile();
        Arc::make_mut(&mut state.profile_order).push(home.clone());
        Arc::make_mut(&mut state.profiles).insert(home, Arc::new(Profile::default_profile()));
        let window = state
            .apply(
                Action::OpenWindow {
                    kind: WindowKind::Main,
                    profile: None,
                    url: None,
                    frame: None,
                },
                1,
                &ids,
            )
            .unwrap()
            .window
            .unwrap();
        let space = state.window(window.as_str()).unwrap().profile_id.clone();
        World {
            state,
            ids,
            window,
            space,
        }
    }

    fn act(&mut self, action: Action) -> crate::actions::Outcome {
        self.state.apply(action, 2, &self.ids).unwrap()
    }

    fn tab(&mut self, url: &str) -> TabId {
        self.act(Action::NewTab {
            window: self.window.clone(),
            tab: NewTab {
                url: Some(url.into()),
                background: true,
                ..NewTab::default()
            },
        })
        .tab
        .unwrap()
    }

    fn folder(&mut self, name: &str, tabs: &[&TabId]) -> GroupId {
        self.act(Action::GroupTabs {
            tabs: tabs.iter().map(|tab| (*tab).clone()).collect(),
            name: name.into(),
            pinned: true,
        })
        .group
        .unwrap()
    }
}

fn furnished() -> (World, GroupId) {
    let mut w = World::new();
    let row = w.tab("https://row.example/inbox?label=1");
    let [a, b, c] = [
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
    ]
    .map(|url| w.tab(url));
    w.tab("https://loose.example/private");
    let file = w.tab("file:///Users/me/notes.html");
    w.act(Action::PinTabs {
        tabs: vec![row.clone(), file],
        pin: Some(TabPin::Row),
    });
    w.act(Action::RenameTab {
        tab: row,
        title: Some("Mail".into()),
    });
    let outer = w.folder("Reading", &[&a, &b, &c]);
    let inner = w
        .act(Action::GroupTabs {
            tabs: vec![c],
            name: "Later".into(),
            pinned: true,
        })
        .group
        .unwrap();
    w.act(Action::MoveGroup {
        group: inner,
        before: None,
        pinned: true,
        parent: Some(outer.clone()),
    });
    (w, outer)
}

fn space_file(edit: impl FnOnce(&mut Value)) -> String {
    let mut file = json!({
        "ardiaShare": 1,
        "kind": "space",
        "name": "Trip",
        "folders": [{ "name": "Ideas" }],
        "tabs": [{ "url": "https://a.example/", "title": "A", "folder": 0 }],
    });
    edit(&mut file);
    file.to_string()
}

fn boost_file(boost: &Value) -> String {
    json!({ "ardiaShare": 1, "kind": "boost", "site": "news.example", "boost": boost }).to_string()
}

#[test]
fn a_space_keeps_its_pinned_tabs_folders_and_look_and_nothing_else() {
    let (mut w, _) = furnished();
    w.act(Action::UpdateProfile {
        profile: w.space.clone(),
        patch: ProfilePatch {
            name: Some("Home".into()),
            icon: Some(Some("🏠".into())),
            color: Some(ProfileColor::Green),
            ..ProfilePatch::default()
        },
    });
    let shared = Shared::space(&w.state, &w.window, &w.space).unwrap();
    let Shared::Space(shelf) = &shared else {
        panic!("a space");
    };
    assert_eq!(
        (shelf.name.as_str(), shelf.icon.as_deref()),
        ("Home", Some("🏠"))
    );
    assert_eq!(shelf.color, Some(ProfileColor::Green));
    let names: Vec<_> = shelf
        .folders
        .iter()
        .map(|f| (f.name.as_str(), f.parent))
        .collect();
    assert_eq!(names, [("Reading", None), ("Later", Some(0))]);
    let urls: Vec<_> = shelf
        .tabs
        .iter()
        .map(|t| (t.url.as_str(), t.folder))
        .collect();
    assert_eq!(
        urls,
        [
            ("https://row.example/inbox?label=1", None),
            ("https://a.example/", Some(0)),
            ("https://b.example/", Some(0)),
            ("https://c.example/", Some(1)),
        ]
    );
    assert_eq!(shelf.tabs[0].name.as_deref(), Some("Mail"));
    let text = shared.to_text();
    for secret in [
        "loose.example",
        "file:",
        w.space.as_str(),
        w.window.as_str(),
        "tab-",
        "group-",
    ] {
        assert!(!text.contains(secret), "{secret} stays here: {text}");
    }
    assert_eq!(Shared::from_text(&text), Ok(shared));
}

#[test]
fn a_folder_takes_its_inner_folders_and_not_its_neighbours() {
    let (w, outer) = furnished();
    let shared = Shared::folder(&w.state, &outer).unwrap();
    assert_eq!((shared.name(), shared.tabs().len()), ("Reading", 3));
    assert_eq!(shared.sites(), ["a.example", "b.example", "c.example"]);
    assert_eq!(shared.file_name(), "Reading Folder.json");
    assert_eq!(Shared::from_text(&shared.to_text()), Ok(shared));
}

#[test]
fn what_is_added_is_new_and_leaves_everything_else_alone() {
    let (mut w, outer) = furnished();
    let shared = Shared::folder(&w.state, &outer).unwrap();
    let Shared::Folder(shelf) = Shared::from_text(&shared.to_text()).unwrap() else {
        panic!("a folder");
    };
    let before = w.state.clone();
    w.act(Action::RestoreLayout {
        window: w.window.clone(),
        layout: Box::new(shelf.layout(&w.space).unwrap()),
        close_others: false,
    });
    for (id, tab) in before.tabs.iter() {
        assert_eq!(w.state.tabs[id].url, tab.url, "a tab that was here stays");
    }
    for (id, group) in before.groups.iter() {
        assert_eq!(&w.state.groups[id].tab_ids, &group.tab_ids);
    }
    assert_eq!(w.state.tabs.len(), before.tabs.len() + 3);
    let again: Vec<_> = w
        .state
        .groups
        .values()
        .filter(|g| g.name == "Reading" && g.pinned)
        .map(|g| g.id.clone())
        .collect();
    assert_eq!(again.len(), 2, "a second folder, not a merged one");
    let copy = again.iter().find(|id| **id != outer).unwrap();
    assert_eq!(Shared::folder(&w.state, copy), Some(shared));
}

#[test]
fn a_photo_an_account_and_private_windows_never_leave() {
    let mut w = World::new();
    let art = json!({
        "stops": [{ "color": { "r": 1, "g": 0, "b": 0, "a": 1 }, "x": 0.5, "y": 0.5 }],
        "art": {
            "points": [{ "color": { "r": 1, "g": 0, "b": 0, "a": 1 }, "x": 0.5, "y": 0.5 }],
            "photo": { "file": "holiday.jpg" },
        },
    });
    let theme = ProfileTheme::sanitize(&art).unwrap();
    w.act(Action::UpdateProfile {
        profile: w.space.clone(),
        patch: ProfilePatch {
            theme: Some(Some(Arc::new(theme))),
            ..ProfilePatch::default()
        },
    });
    let text = Shared::space(&w.state, &w.window, &w.space)
        .unwrap()
        .to_text();
    assert!(
        !text.contains("photo") && !text.contains("holiday"),
        "{text}"
    );
    let given = space_file(|file| file["theme"] = art);
    assert!(
        !Shared::from_text(&given)
            .unwrap()
            .to_text()
            .contains("photo")
    );
    assert_eq!(
        web_address("https://me:secret@a.example/x").as_deref(),
        Some("https://a.example/x")
    );
    let private = w
        .act(Action::OpenWindow {
            kind: WindowKind::Incognito,
            profile: Some(w.space.clone()),
            url: Some("https://hidden.example/".into()),
            frame: None,
        })
        .window
        .unwrap();
    let hidden = w.state.window(private.as_str()).unwrap().profile_id.clone();
    assert_eq!(Shared::space(&w.state, &private, &hidden), None);
}

#[test]
fn a_boost_arrives_with_its_script_off() {
    let mut boost = Boost {
        dark: true,
        css: "p { margin: 0 }".into(),
        js: "run()".into(),
        js_enabled: true,
        enabled: false,
        ..Boost::default()
    };
    boost.zap("#promo");
    boost.style_element(".card", |element| element.opacity = Some(0));
    let shared = Shared::boost("news.example", &boost);
    let back = Shared::from_text(&shared.to_text()).unwrap();
    assert_eq!(back, shared);
    assert!(back.carries_script());
    let Shared::Boost { site, boost: kept } = back else {
        panic!("a boost");
    };
    assert_eq!(site, "news.example");
    assert!(kept.enabled && !kept.js_enabled);
    assert_eq!(
        (kept.js.as_str(), kept.css.as_str()),
        ("run()", "p { margin: 0 }")
    );
    let forced = boost_file(&json!({ "js": "run()", "jsEnabled": true }));
    let Ok(Shared::Boost { boost, .. }) = Shared::from_text(&forced) else {
        panic!("a boost");
    };
    assert!(!boost.js_enabled, "the file can't turn its own script on");
}

#[test]
fn a_boost_that_storage_would_change_is_refused() {
    for boost in [
        json!({}),
        json!({ "zaps": ["a{}"] }),
        json!({ "zaps": ["p; } body { display: none"] }),
        json!({ "elements": [{ "selector": "a{", "opacity": 0 }] }),
        json!({ "size": 900, "dark": true }),
        json!({ "brightness": 5 }),
        json!({ "font": "x".repeat(500) }),
        json!({ "css": "x".repeat(MAX_CODE_BYTES + 1) }),
        json!({ "dark": true, "cookies": "yes" }),
        json!({ "dark": true, "tint": { "hue": 1, "strength": 1, "extra": 1 } }),
        json!({ "dark": { "deep": true } }),
        json!([]),
        json!("dark"),
    ] {
        assert_eq!(
            Shared::from_text(&boost_file(&boost)),
            Err(Refused::Damaged),
            "{boost}"
        );
    }
    for site in [
        "",
        "news.example/path",
        "https://news.example",
        "*",
        "a b",
        "file:",
    ] {
        let file =
            json!({ "ardiaShare": 1, "kind": "boost", "site": site, "boost": { "dark": true } });
        assert_eq!(
            Shared::from_text(&file.to_string()),
            Err(Refused::Address),
            "{site}"
        );
    }
}

#[test]
fn only_ordinary_web_addresses_come_in() {
    for url in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,x",
        "ardia://settings",
        "chrome://flags",
        "https://",
        "https://me:secret@a.example/",
        "a.example",
        "",
    ] {
        let file = space_file(|file| file["tabs"][0]["url"] = json!(url));
        assert_eq!(Shared::from_text(&file), Err(Refused::Address), "{url}");
    }
    let long = format!("https://a.example/{}", "a".repeat(MAX_URL_BYTES));
    let file = space_file(|file| file["tabs"][0]["url"] = json!(long));
    assert_eq!(Shared::from_text(&file), Err(Refused::Address));
}

#[test]
fn a_file_that_is_not_exactly_a_share_adds_nothing() {
    assert!(Shared::from_text(&space_file(|_| {})).is_ok());
    for text in ["", "[]", "{", "null", "{\"tabs\": []}", "\u{0}"] {
        assert_eq!(Shared::from_text(text), Err(Refused::NotShared), "{text}");
    }
    let nested = format!("{}{}", "[".repeat(5000), "]".repeat(5000));
    assert_eq!(Shared::from_text(&nested), Err(Refused::NotShared));
    type Edit = fn(&mut Value);
    let edits: [(Edit, Refused); 17] = [
        (|f| f["ardiaShare"] = json!(2), Refused::Newer),
        (|f| f["ardiaShare"] = json!("1"), Refused::NotShared),
        (|f| f["ardiaShare"] = json!(0), Refused::NotShared),
        (|f| f["kind"] = json!("window"), Refused::Damaged),
        (|f| f["kind"] = json!(null), Refused::Damaged),
        (|f| f["cookies"] = json!([]), Refused::Damaged),
        (|f| f["tabs"][0]["profileId"] = json!("p"), Refused::Damaged),
        (|f| f["tabs"][0]["folder"] = json!(1), Refused::Damaged),
        (|f| f["tabs"][0]["folder"] = json!(-1), Refused::Damaged),
        (|f| f["folders"][0]["parent"] = json!(0), Refused::Damaged),
        (|f| f["folders"][0]["parent"] = json!(9), Refused::Damaged),
        (
            |f| f["folders"][0]["color"] = json!("url(x)"),
            Refused::Damaged,
        ),
        (
            |f| f["icon"] = json!("https://t.example/pixel.png"),
            Refused::Damaged,
        ),
        (|f| f["name"] = json!("Trip\u{202E}gpj"), Refused::Damaged),
        (|f| f["name"] = json!("two\nlines"), Refused::Damaged),
        (|f| f["theme"] = json!({ "stops": [] }), Refused::Damaged),
        (
            |f| f["tabs"][0]["title"] = json!("x".repeat(201)),
            Refused::Damaged,
        ),
    ];
    for (at, (edit, why)) in edits.into_iter().enumerate() {
        assert_eq!(Shared::from_text(&space_file(edit)), Err(why), "edit {at}");
    }
}

#[test]
fn sizes_counts_and_depth_are_bounded() {
    let tabs = |count: usize| {
        space_file(|file| {
            file["tabs"] = json!(vec![json!({ "url": "https://a.example/" }); count]);
        })
    };
    assert!(Shared::from_text(&tabs(MAX_LAYOUT_TABS)).is_ok());
    assert_eq!(
        Shared::from_text(&tabs(MAX_LAYOUT_TABS + 1)),
        Err(Refused::TooMany)
    );
    let folders = |count: usize, chained: bool| {
        space_file(|file| {
            file["folders"] = (0..count)
                .map(|at| {
                    if chained && at > 0 {
                        json!({ "name": "f", "parent": at - 1 })
                    } else {
                        json!({ "name": "f" })
                    }
                })
                .collect();
        })
    };
    assert!(Shared::from_text(&folders(MAX_LAYOUT_GROUPS, false)).is_ok());
    assert_eq!(
        Shared::from_text(&folders(MAX_LAYOUT_GROUPS + 1, false)),
        Err(Refused::TooMany)
    );
    assert!(Shared::from_text(&folders(MAX_GROUP_DEPTH + 1, true)).is_ok());
    assert_eq!(
        Shared::from_text(&folders(MAX_GROUP_DEPTH + 2, true)),
        Err(Refused::TooMany)
    );
    let big = format!("{}{}", space_file(|_| {}), " ".repeat(MAX_FILE_BYTES));
    assert_eq!(Shared::from_text(&big), Err(Refused::TooBig));
}

#[test]
fn a_folder_file_needs_one_root_and_tabs_inside_it() {
    let folder = |edit: fn(&mut Value)| {
        Shared::from_text(&space_file(|file| {
            file["kind"] = json!("folder");
            edit(file);
        }))
    };
    assert!(folder(|_| {}).is_ok());
    for (at, edit) in [
        (|f: &mut Value| f["tabs"] = json!([])) as fn(&mut Value),
        |f| f["tabs"][0] = json!({ "url": "https://a.example/" }),
        |f| f["folders"] = json!([{ "name": "a" }, { "name": "b" }]),
        |f| f["color"] = json!("green"),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(folder(edit), Err(Refused::Damaged), "edit {at}");
    }
}

#[test]
fn a_file_name_is_safe_on_every_system() {
    let named = |name: &str| {
        Shared::Space(SharedShelf {
            name: name.into(),
            ..SharedShelf::default()
        })
        .file_name()
    };
    assert_eq!(named("a/b:c"), "a-b-c Space.json");
    assert_eq!(named("../.."), "- Space.json");
    assert_eq!(named(""), "Space.json");
    assert_eq!(
        Shared::boost("localhost:3000", &Boost::default()).file_name(),
        "localhost-3000 Boost.json"
    );
}
