use super::*;

fn css(edit: impl FnOnce(&mut Boost)) -> String {
    let mut boost = Boost::default();
    edit(&mut boost);
    boost.css_text()
}

#[test]
fn boost_without_changes_has_no_css() {
    assert_eq!(Boost::default().css_text(), "");
    assert!(Boost::default().is_plain());
    assert!(!Boost::default().is_active());
}

#[test]
fn boost_colour_and_dark_repaint_the_page_instead_of_covering_it() {
    let boost = Boost {
        tint: Tint::new(210.0, 0.4),
        dark: true,
        ..Boost::default()
    };
    assert_eq!(boost.css_text(), "", "nothing is laid over the page");
    assert!(boost.is_active());
    let paint = serde_json::to_value(boost.paint().unwrap()).unwrap();
    assert_eq!(
        paint,
        json!({
            "tint": { "hue": 210.0, "strength": 0.4 },
            "dark": true,
            "background": null,
            "text": null,
            "accents": null,
            "photos": null,
            "opacity": null,
            "elements": [],
            "look": null,
        })
    );
    assert_eq!(Boost::default().paint(), None);
    assert_eq!(Tint::new(10.0, 0.0), None, "the centre is no tint");
    assert_eq!(Tint::new(f64::NAN, 0.5), None);
    assert_eq!(Tint::new(-90.0, 4.0).unwrap().hue, 270.0);
}

#[test]
fn boost_parts_are_painted_apart_and_kept_only_when_changed() {
    let boost = Boost {
        text: Shade {
            tint: Tint::new(120.0, 0.5),
            ..Shade::default()
        },
        photos: Shade {
            light: 900,
            saturation: 900,
            ..Shade::default()
        },
        ..Boost::default()
    };
    let paint = boost.paint().expect("paint");
    assert_eq!(
        (paint.tint, paint.background, paint.accents),
        (None, None, None)
    );
    assert_eq!(paint.text.unwrap().tint, Tint::new(120.0, 0.5));
    let photos = paint.photos.unwrap();
    assert_eq!(
        (photos.light, photos.saturation),
        (ADJUST_MAX, SATURATION_MAX)
    );
    let kept = serde_json::to_value(boost.clone().sanitized()).unwrap();
    assert!(kept.get("text").is_some() && kept.get("background").is_none());
    assert_eq!(
        serde_json::from_value::<Boost>(kept).unwrap(),
        boost.sanitized()
    );
    let old = json!({ "enabled": true, "tint": { "hue": 1.0, "strength": 0.5 } });
    assert!(
        serde_json::from_value::<Boost>(old)
            .unwrap()
            .text
            .is_plain()
    );
}

#[test]
fn a_look_colors_the_page_only_where_the_user_chose_nothing() {
    let look = |look, edit: fn(&mut Boost)| {
        let mut boost = Boost {
            look: Some(look),
            ..Boost::default()
        };
        edit(&mut boost);
        boost.paint().expect("a look always paints")
    };
    let soft = look(Look::Soft, |_| {});
    assert_eq!(
        (soft.look, soft.dark, soft.background, soft.accents),
        (Some(Look::Soft), false, None, None)
    );
    let night = look(Look::Night, |_| {});
    assert!(night.dark && night.background.is_some() && night.accents.is_some());
    let own = Tint::new(120.0, 0.5);
    let tinted = look(Look::Night, |b| b.tint = Tint::new(120.0, 0.5));
    assert_eq!(
        (tinted.tint, tinted.background, tinted.accents),
        (own, None, None),
        "a color for the whole page wins over the look's own"
    );
    let paged = look(Look::Paper, |b| b.background.tint = Tint::new(120.0, 0.5));
    assert_eq!(paged.background.unwrap().tint, own);
    let lit = look(Look::Paper, |b| b.background.light = 80).background;
    assert!(lit.is_some_and(|shade| shade.light == 80 && shade.tint.is_some()));
}

#[test]
fn a_look_is_kept_alone_and_leaves_no_trace_when_taken_off() {
    let mut boost = Boost {
        look: Some(Look::Paper),
        ..Boost::default()
    };
    assert!(boost.is_active() && !boost.is_plain());
    let kept = serde_json::to_value(&boost).unwrap();
    assert_eq!(kept["look"], "paper");
    assert_eq!(serde_json::from_value::<Boost>(kept).unwrap(), boost);
    boost.enabled = false;
    assert_eq!(boost.paint(), None);
    boost.enabled = true;
    boost.look = None;
    assert!(boost.is_plain());
    let kept = serde_json::to_value(&boost).unwrap();
    assert!(kept.get("look").is_none());
}

#[test]
fn boost_adjustments_share_one_filter() {
    let text = css(|b| {
        b.brightness = 90;
        b.contrast = 120;
        b.saturation = 50;
    });
    assert_eq!(
        text,
        "html{filter:brightness(90%) contrast(120%) saturate(50%) !important}"
    );
    assert_eq!(
        css(|b| b.contrast = 110),
        "html{filter:contrast(110%) !important}"
    );
}

#[test]
fn boost_font_skips_code_and_icons_and_escapes_the_name() {
    let text = css(|b| b.font = Some("Avenir Next".into()));
    assert_eq!(
        text,
        "body, body *:not(code):not(pre):not(kbd):not(samp):not([class*=\"icon\"]):not([class*=\"Icon\"]){font-family:\"Avenir Next\",system-ui !important}"
    );
    assert!(css(|b| b.font = Some("a\"b\\c".into())).contains("\"a\\\"b\\\\c\",system-ui"));
    assert!(
        css(|b| b.font = Some("ui-monospace".into())).contains("{font-family:ui-monospace,"),
        "generic families stay unquoted"
    );
    assert_eq!(css(|b| b.font = Some("  ".into())), "");
    assert_eq!(css(|b| b.font = Some("a\nb".into())), "");
}

#[test]
fn boost_size_and_case_cycle_through_their_steps() {
    assert_eq!(css(|b| b.size = 115), "html{font-size:115% !important}");
    assert_eq!(css(|b| b.size = 400), "", "an unknown size falls back");
    let mut boost = Boost::default();
    let sizes: Vec<u16> = (0..5)
        .map(|_| {
            boost.size = boost.next_size();
            boost.size
        })
        .collect();
    assert_eq!(sizes, [115, 130, 150, 85, 100]);
    assert_eq!(
        css(|b| b.case = TextCase::Uppercase),
        "body{text-transform:uppercase !important}"
    );
    let mut case = TextCase::None;
    for expected in [
        TextCase::Lowercase,
        TextCase::Uppercase,
        TextCase::Capitalize,
        TextCase::None,
    ] {
        case = case.next();
        assert_eq!(case, expected);
    }
}

#[test]
fn boost_zaps_hide_elements_and_drop_unsafe_selectors() {
    let text = css(|b| {
        b.zaps = vec![
            "#ad".into(),
            "a{}".into(),
            "div.x > p".into(),
            "#ad".into(),
            "".into(),
        ];
    });
    assert_eq!(text, "#ad,div.x > p{display:none !important}");
}

#[test]
fn boost_rules_keep_their_order_with_user_code_last() {
    let text = css(|b| {
        b.css = "p{color:red}".into();
        b.zaps = vec!["#ad".into()];
        b.case = TextCase::Lowercase;
        b.size = 130;
        b.font = Some("Futura".into());
        b.contrast = 110;
    });
    let at = |part: &str| {
        text.find(part)
            .unwrap_or_else(|| panic!("{part} is missing"))
    };
    let order = [
        at("html{filter"),
        at("font-family"),
        at("font-size"),
        at("text-transform"),
        at("display:none"),
        at("p{color:red}"),
    ];
    assert!(order.is_sorted(), "{order:?}");
    assert!(text.ends_with("p{color:red}"));
}

#[test]
fn boost_turned_off_is_kept_but_has_no_css_or_script() {
    let boost = Boost {
        enabled: false,
        dark: true,
        js: "1".into(),
        js_enabled: true,
        ..Boost::default()
    };
    assert_eq!(boost.css_text(), "");
    assert_eq!(boost.paint(), None);
    assert_eq!(boost.script_text(), None);
    let mut boosts = Boosts::default();
    assert!(boosts.set("github.com", Some(boost)));
    assert!(boosts.get("github.com").unwrap().dark);
    assert!(!boosts.active_on("https://github.com/"));
}

#[test]
fn boost_scripts_stay_off_until_turned_on() {
    let mut boost = Boost {
        js: "alert(1)".into(),
        ..Boost::default()
    };
    assert_eq!(boost.script_text(), None);
    boost.js_enabled = true;
    assert_eq!(boost.script_text(), Some("alert(1)"));
}

#[test]
fn boost_sites_come_from_web_urls() {
    for (url, site) in [
        ("https://www.GitHub.com/a?b", Some("github.com")),
        ("https://mail.google.com/", Some("mail.google.com")),
        ("https://example.com:8443/", Some("example.com")),
        ("http://localhost:3000/", Some("localhost:3000")),
        ("http://localhost/", Some("localhost")),
        ("http://127.0.0.1:8080/x", Some("127.0.0.1:8080")),
        ("http://192.168.1.1/", Some("192.168.1.1")),
        ("http://[::1]:3000/", None),
        ("file:///tmp/a.html", None),
        ("ardia://settings", None),
        ("", None),
    ] {
        assert_eq!(site_of(url).as_deref(), site, "{url}");
    }
    assert!(valid_site("localhost:3000"));
    assert!(!valid_site("www.example.com"));
    assert!(!valid_site("example.com:8443"));
    assert!(!valid_site("*.example.com"));
}

#[test]
fn boost_matches_cover_subdomains_and_exact_local_ports() {
    assert_eq!(
        matches_for("github.com"),
        [
            "https://github.com/*",
            "https://*.github.com/*",
            "http://github.com/*",
            "http://*.github.com/*"
        ]
    );
    assert_eq!(
        matches_for("localhost:3000"),
        ["http://localhost:3000/*", "https://localhost:3000/*"]
    );
    assert!(covers("github.com", "https://gist.github.com/x"));
    assert!(covers("github.com", "http://www.github.com:8080/"));
    assert!(!covers("github.com", "https://notgithub.com/"));
    assert!(covers("localhost:3000", "http://localhost:3000/a"));
    assert!(!covers("localhost:3000", "http://localhost:5173/"));
    assert!(!covers("localhost", "http://app.localhost/"));
}

#[test]
fn boost_on_a_parent_site_is_the_one_a_subdomain_edits() {
    let mut boosts = Boosts::default();
    assert_eq!(
        boosts.site_for("https://gist.github.com/").as_deref(),
        Some("gist.github.com")
    );
    boosts.set(
        "github.com",
        Some(Boost {
            dark: true,
            ..Boost::default()
        }),
    );
    assert_eq!(
        boosts.site_for("https://gist.github.com/").as_deref(),
        Some("github.com")
    );
    assert!(boosts.active_on("https://gist.github.com/"));
    assert_eq!(boosts.site_for("about:blank"), None);
}

#[test]
fn boost_ids_fit_the_engine_rules_and_stay_distinct() {
    let long = format!("{}.example", "a".repeat(60));
    for site in ["github.com", "localhost:3000", long.as_str()] {
        for id in [style_id(site), paint_id(site), script_id(site)] {
            assert!(id.len() <= 64, "{id}");
            assert!(id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
        }
    }
    assert_ne!(style_id("a-b.com"), style_id("a.b.com"));
}

#[test]
fn boosts_survive_a_restart_and_bad_rows_are_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path());
    let mut boosts = Boosts::default();
    assert!(boosts.set(
        "github.com",
        Some(Boost {
            tint: Tint::new(120.0, 0.5),
            font: Some("Futura".into()),
            zaps: vec!["#x".into()],
            ..Boost::default()
        })
    ));
    boosts.save(&data).unwrap();
    assert_eq!(Boosts::load(&data), boosts);
    let doc = json!({ "sites": {
        "ok.com": { "dark": true, "brightness": 900 },
        "bad site": { "dark": true },
        "broken.com": 4,
        "plain.com": {}
    }});
    let read = Boosts::from_value(doc.as_object().unwrap());
    assert_eq!(read.iter().count(), 1);
    assert_eq!(read.get("ok.com").unwrap().brightness, ADJUST_MAX);
}

#[test]
fn clearing_a_boost_removes_the_site() {
    let mut boosts = Boosts::default();
    boosts.set(
        "a.com",
        Some(Boost {
            size: 130,
            ..Boost::default()
        }),
    );
    assert!(boosts.set("a.com", Some(Boost::default())));
    assert_eq!(boosts, Boosts::default());
    assert!(!boosts.set("a.com", None));
}

#[test]
fn a_site_turned_off_stays_off_without_other_changes() {
    let mut boosts = Boosts::default();
    boosts.set(
        "a.com",
        Some(Boost {
            enabled: false,
            ..Boost::default()
        }),
    );
    assert!(!boosts.get("a.com").unwrap().enabled);
}

#[test]
fn a_selector_that_leaves_something_open_is_refused() {
    for selector in [
        "a[href",
        "a[href=\"x]",
        "p:not(.a",
        "p)",
        "p:is([)])",
        ".a\\",
        "a{color:red}b",
        "a;b",
        "a/*",
        "@media",
        "</style>",
        "a\nb",
        "  ",
    ] {
        assert!(!safe_selector(selector), "{selector:?}");
    }
    assert!(!safe_selector(&"a".repeat(MAX_SELECTOR_BYTES + 1)));
    for selector in [
        "#ad",
        "a[href=\")\"]",
        "p:not(.a):is(b, [c])",
        ".lg\\3a w-1\\2f 2",
    ] {
        assert!(safe_selector(selector), "{selector:?}");
    }
}

#[test]
fn zaps_are_added_once_up_to_the_limit_and_restored_one_at_a_time() {
    let mut boost = Boost::default();
    assert!(boost.zap("#ad"));
    assert!(!boost.zap("#ad"));
    assert!(!boost.zap("a{}"));
    assert!(boost.zap(".b"));
    assert_eq!(boost.css_text(), "#ad,.b{display:none !important}");
    assert!(boost.restore("#ad"));
    assert!(!boost.restore("#ad"));
    assert_eq!(boost.zaps, [".b"]);
    for index in 0..MAX_ZAPS {
        boost.zap(&format!(".n{index}"));
    }
    assert_eq!(boost.zaps.len(), MAX_ZAPS);
    assert!(!boost.zap(".more"));
}

#[test]
fn a_boost_saved_before_zaps_and_code_still_loads() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join(DOCUMENT),
        r#"{"version":1,"sites":{"github.com":{"enabled":true,"tint":{"hue":120.0,"strength":0.5},"dark":true,"brightness":100,"contrast":100,"saturation":100,"font":"Futura","size":115,"case":"lowercase"}}}"#,
    )
    .unwrap();
    let boosts = Boosts::load(&DataDir::new(dir.path()));
    let boost = boosts.get("github.com").expect("the old boost");
    assert!(boost.dark && boost.size == 115 && boost.font.as_deref() == Some("Futura"));
    assert!(boost.zaps.is_empty() && boost.css.is_empty() && boost.js.is_empty());
    assert!(!boost.js_enabled);
    assert_eq!(boost.script_text(), None);
}

#[test]
fn javascript_turned_on_before_any_is_written_stays_on() {
    let mut boosts = Boosts::default();
    assert!(boosts.set(
        "a.com",
        Some(Boost {
            js_enabled: true,
            ..Boost::default()
        })
    ));
    let boost = boosts.get("a.com").unwrap();
    assert!(boost.js_enabled);
    assert_eq!(boost.script_text(), None);
    assert!(!boost.is_active());
}

#[test]
fn boost_opacity_is_bounded_kept_only_when_changed_and_found_by_page() {
    let clear = |opacity| Boost {
        opacity,
        ..Boost::default()
    };
    assert_eq!(clear(60).paint().unwrap().opacity, Some(60));
    assert_eq!(clear(0).paint().unwrap().opacity, Some(OPACITY_MIN));
    assert_eq!(clear(100).paint(), None);
    assert_eq!(clear(900).sanitized().opacity, 100);
    let kept = serde_json::to_value(clear(60)).unwrap();
    assert_eq!(kept["opacity"], 60);
    let plain = serde_json::to_value(Boost::default()).unwrap();
    assert!(plain.get("opacity").is_none());
    let mut boosts = Boosts::default();
    boosts.set("example.com", Some(clear(60)));
    let dark = Boost {
        dark: true,
        ..Boost::default()
    };
    boosts.set("solid.example", Some(dark));
    let off = Boost {
        enabled: false,
        ..clear(60)
    };
    boosts.set("off.example", Some(off));
    assert!(boosts.see_through_on("https://www.example.com/a"));
    assert!(!boosts.see_through_on("https://solid.example/"));
    assert!(!boosts.see_through_on("https://off.example/"));
}

#[test]
fn an_element_keeps_its_own_style_and_leaves_no_trace_when_plain_again() {
    let mut boost = Boost::default();
    boost.style_element("#top", |_| {});
    boost.style_element("a{}", |element| element.opacity = Some(0));
    assert!(boost.is_plain(), "nothing chosen, nothing kept");
    boost.style_element("#top", |element| element.opacity = Some(0));
    boost.style_element(".nav", |element| {
        element.text.tint = Tint::new(40.0, 0.5);
        element.text.light = 900;
        element.background.light = 60;
    });
    let paint = boost.paint().expect("paint");
    assert_eq!(paint.opacity, None, "the page itself stays solid");
    assert_eq!(paint.elements, boost.elements);
    assert_eq!(boost.element("#top").unwrap().opacity, Some(0));
    let nav = boost.element(".nav").unwrap();
    assert_eq!(nav.text.light, ADJUST_MAX);
    assert!(
        nav.background.is_plain(),
        "brightness needs a color to act on"
    );
    let kept = serde_json::to_value(&boost).unwrap();
    assert_eq!(
        kept["elements"][0],
        json!({ "selector": "#top", "opacity": 0 })
    );
    assert_eq!(serde_json::from_value::<Boost>(kept).unwrap(), boost);
    boost.style_element("#top", |element| element.opacity = None);
    boost.style_element(".nav", |element| element.text.tint = None);
    assert!(boost.is_plain());
    let plain = serde_json::to_value(Boost::default()).unwrap();
    assert!(plain.get("elements").is_none());
}

#[test]
fn stored_elements_are_checked_and_bounded() {
    let faded = |selector: &str| ElementStyle {
        opacity: Some(900),
        ..ElementStyle::new(selector)
    };
    let mut elements = vec![
        faded("#a"),
        faded("#a"),
        faded("b{}"),
        ElementStyle::new("#c"),
    ];
    elements.extend((0..MAX_ELEMENTS).map(|index| faded(&format!(".n{index}"))));
    let boost = Boost {
        elements,
        ..Boost::default()
    }
    .sanitized();
    assert_eq!(boost.elements.len(), MAX_ELEMENTS);
    assert_eq!(boost.elements[0].opacity, Some(100));
    assert_eq!(boost.elements[1].selector, ".n0");
    assert!(!boost.has_room_for_element());
}
