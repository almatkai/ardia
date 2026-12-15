use serde_json::json;

use super::*;
use crate::boosts::Boost;

fn node(tag: &str, classes: &[&str], nth: Option<u32>) -> ZapNode {
    ZapNode {
        tag: tag.into(),
        id: None,
        classes: classes.iter().map(|class| (*class).to_owned()).collect(),
        nth,
    }
}

fn identified(id: &str) -> ZapNode {
    ZapNode {
        id: Some(id.into()),
        ..node("div", &[], None)
    }
}

#[test]
fn a_path_always_makes_the_same_selector_from_the_outside_in() {
    let path = [
        node("a", &["card", "wide"], Some(3)),
        node("li", &[], Some(2)),
        identified("feed"),
    ];
    let selector = selector_for(&path).unwrap();
    assert_eq!(
        selector,
        "#feed > li:nth-of-type(2) > a.card.wide:nth-of-type(3)"
    );
    assert_eq!(selector_for(&path.clone()).unwrap(), selector);
    assert!(safe_selector(&selector));
}

#[test]
fn names_are_escaped_so_they_stay_names() {
    for (name, escaped) in [
        ("plain-Name_1", "plain-Name_1"),
        ("1up", "\\31 up"),
        ("-1up", "-\\31 up"),
        ("-", "\\2d "),
        ("--x", "--x"),
        ("lg:w-1/2", "lg\\3a w-1\\2f 2"),
        ("a}b{", "a\\7d b\\7b "),
        ("é", "\\e9 "),
        ("\0", "\\1 "),
    ] {
        assert_eq!(escape_name(name), escaped, "{name:?}");
    }
}

#[test]
fn a_hostile_name_cannot_leave_the_rule_it_is_put_in() {
    let hostile = "x{}body{display:none}/*</style><script>@import';\"\\\n";
    for path in [
        vec![node("div", &[hostile], None)],
        vec![identified(hostile)],
        vec![node(hostile, &["a"], None)],
    ] {
        let selector = selector_for(&path).expect("an escaped selector");
        assert!(
            !selector.contains(['{', '}', ';', '@', '<', '\n', '"', '\'', '(']),
            "{selector}"
        );
        let css = Boost {
            zaps: vec![selector.clone()],
            ..Boost::default()
        }
        .css_text();
        assert_eq!(css, format!("{selector}{{display:none !important}}"));
    }
}

#[test]
fn oversized_or_vague_paths_make_no_selector() {
    let long = "a".repeat(MAX_NAME_CHARS + 1);
    let deep: Vec<ZapNode> = (0..=MAX_DEPTH).map(|_| node("p", &["a"], None)).collect();
    let wide: Vec<ZapNode> = (0..MAX_DEPTH)
        .map(|_| node("p", &["é".repeat(40).as_str()], None))
        .collect();
    for path in [
        vec![],
        vec![node("div", &[], Some(1))],
        vec![node("", &["a"], None)],
        vec![node("div", &[""], None)],
        vec![node("div", &["a", "b", "c"], None)],
        vec![node("div", &["a"], Some(0))],
        vec![node("div", &["a"], Some(MAX_NTH + 1))],
        vec![node(&"t".repeat(MAX_TAG_CHARS + 1), &["a"], None)],
        vec![node("div", &[long.as_str()], None)],
        vec![identified(&long)],
        deep,
        wide,
    ] {
        assert_eq!(selector_for(&path), None, "{path:?}");
    }
}

#[test]
fn replies_are_read_strictly() {
    let pick = json!({ "kind": "pick", "path": [
        { "tag": "div", "id": "ad", "classes": [], "nth": null }
    ]});
    assert_eq!(read_reply(Some(&pick)), ZapReply::Picked("#ad".into()));
    assert_eq!(read_reply(Some(&json!({ "kind": "idle" }))), ZapReply::Idle);
    assert_eq!(read_reply(Some(&json!({ "kind": "left" }))), ZapReply::Left);
    assert_eq!(read_reply(None), ZapReply::Left);
    for bad in [
        json!(null),
        json!("#ad"),
        json!([]),
        json!({ "kind": "pick" }),
        json!({ "kind": "pick", "path": [] }),
        json!({ "kind": "pick", "selector": "body{}" }),
        json!({ "kind": "pick", "path": [{ "tag": "div" }] }),
        json!({ "kind": "pick", "path": [{ "tag": "div", "id": 4, "classes": [], "nth": null }] }),
        json!({ "kind": "pick", "path": [
            { "tag": "div", "id": "a", "classes": [], "nth": null, "css": "x" }
        ]}),
        json!({ "kind": "eval", "code": "1" }),
    ] {
        assert_eq!(read_reply(Some(&bad)), ZapReply::Refused, "{bad}");
    }
}
