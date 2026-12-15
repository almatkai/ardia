use serde::Deserialize;
use serde_json::Value;

use super::{MAX_SELECTOR_BYTES, safe_selector};

pub const MAX_DEPTH: usize = 32;
pub const MAX_TAG_CHARS: usize = 64;
pub const MAX_NAME_CHARS: usize = 128;
pub const MAX_CLASSES: usize = 2;
pub const MAX_NTH: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZapNode {
    pub tag: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub nth: Option<u32>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
#[allow(clippy::empty_enum_variants_with_brackets)]
enum Message {
    Pick { path: Vec<ZapNode> },
    Idle {},
    Left {},
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZapReply {
    Picked(String),
    Idle,
    Left,
    Refused,
}

pub fn escape_name(name: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(name.len());
    let dashed = name.starts_with('-');
    for (index, c) in name.chars().enumerate() {
        let leads = index == 0 || (index == 1 && dashed);
        let plain = (c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            && !(leads && c.is_ascii_digit())
            && name != "-";
        if plain {
            out.push(c);
        } else {
            let _ = write!(out, "\\{:x} ", u32::from(c).max(1));
        }
    }
    out
}

fn fits(name: &str, limit: usize) -> bool {
    !name.is_empty() && name.chars().count() <= limit
}

impl ZapNode {
    fn selector(&self) -> Option<String> {
        let sound = fits(&self.tag, MAX_TAG_CHARS)
            && self.id.as_deref().is_none_or(|id| fits(id, MAX_NAME_CHARS))
            && self.classes.len() <= MAX_CLASSES
            && self.classes.iter().all(|class| fits(class, MAX_NAME_CHARS))
            && self.nth.is_none_or(|nth| (1..=MAX_NTH).contains(&nth));
        if !sound {
            return None;
        }
        if let Some(id) = &self.id {
            return Some(format!("#{}", escape_name(id)));
        }
        let mut out = escape_name(&self.tag);
        for class in &self.classes {
            out.push('.');
            out.push_str(&escape_name(class));
        }
        if let Some(nth) = self.nth {
            out.push_str(&format!(":nth-of-type({nth})"));
        }
        Some(out)
    }
}

pub fn selector_for(path: &[ZapNode]) -> Option<String> {
    if path.is_empty() || path.len() > MAX_DEPTH {
        return None;
    }
    if path.len() == 1 && path[0].id.is_none() && path[0].classes.is_empty() {
        return None;
    }
    let parts: Option<Vec<String>> = path.iter().rev().map(ZapNode::selector).collect();
    let selector = parts?.join(" > ");
    (selector.len() <= MAX_SELECTOR_BYTES && safe_selector(&selector)).then_some(selector)
}

pub fn read_reply(reply: Option<&Value>) -> ZapReply {
    let Some(reply) = reply else {
        return ZapReply::Left;
    };
    match Message::deserialize(reply) {
        Ok(Message::Pick { path }) => {
            selector_for(&path).map_or(ZapReply::Refused, ZapReply::Picked)
        }
        Ok(Message::Idle {}) => ZapReply::Idle,
        Ok(Message::Left {}) => ZapReply::Left,
        Err(_) => ZapReply::Refused,
    }
}

#[cfg(test)]
#[path = "zaps_tests.rs"]
mod tests;
