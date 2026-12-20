use serde_json::{Map, Value, json};

pub const BATCH: usize = 500;

fn lowercase(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_ascii_lowercase)
}

fn partition_key(cookie: &Value) -> Option<Value> {
    match cookie.get("partitionKey")? {
        Value::String(site) if !site.is_empty() => {
            Some(json!({ "topLevelSite": site, "crossSite": false }))
        }
        Value::Object(key) => {
            let site = key
                .get("topLevelSite")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())?;
            let cross = key
                .get("hasCrossSiteAncestor")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Some(json!({ "topLevelSite": site, "crossSite": cross }))
        }
        _ => None,
    }
}

pub fn wire(cookie: &Value, created_ms: f64) -> Option<Value> {
    let name = cookie.get("name")?.as_str()?;
    let value = cookie.get("value")?.as_str()?;
    let domain = cookie.get("domain")?.as_str().filter(|d| !d.is_empty())?;
    let path = cookie.get("path").and_then(Value::as_str).unwrap_or("/");
    let secure = cookie
        .get("secure")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut entry = Map::new();
    entry.insert("name".into(), json!(name));
    entry.insert("value".into(), json!(value));
    entry.insert("domain".into(), json!(domain.to_ascii_lowercase()));
    entry.insert("path".into(), json!(path));
    entry.insert("secure".into(), json!(secure));
    entry.insert(
        "httpOnly".into(),
        json!(
            cookie
                .get("httpOnly")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        ),
    );
    let secure_source =
        cookie.get("sourceScheme").and_then(Value::as_str) == Some("Secure") || secure;
    entry.insert(
        "sourceScheme".into(),
        json!(if secure_source { "secure" } else { "nonSecure" }),
    );
    if let Some(port) = cookie
        .get("sourcePort")
        .and_then(Value::as_i64)
        .filter(|port| (1..=65535).contains(port))
    {
        entry.insert("sourcePort".into(), json!(port));
    }
    entry.insert("created".into(), json!(created_ms));
    let session = cookie
        .get("session")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if let Some(expires) = cookie
        .get("expires")
        .and_then(Value::as_f64)
        .filter(|seconds| !session && seconds.is_finite() && *seconds > 0.0)
    {
        entry.insert("expires".into(), json!(expires * 1000.0));
    }
    if let Some(same_site) = lowercase(cookie.get("sameSite")) {
        entry.insert("sameSite".into(), json!(same_site));
    }
    if let Some(priority) = lowercase(cookie.get("priority")) {
        entry.insert("priority".into(), json!(priority));
    }
    if let Some(key) = partition_key(cookie) {
        entry.insert("partitionKey".into(), key);
    }
    Some(Value::Object(entry))
}

pub fn wipe(cookies: &mut Vec<Value>) {
    for cookie in cookies.iter_mut() {
        if let Some(Value::String(value)) = cookie.get_mut("value") {
            zeroize::Zeroize::zeroize(value);
        }
    }
    cookies.clear();
}

pub fn sites_of(cookies: &[Value]) -> usize {
    let mut domains: Vec<&str> = cookies
        .iter()
        .filter_map(|cookie| cookie.get("domain").and_then(Value::as_str))
        .map(|domain| domain.trim_start_matches('.'))
        .collect();
    domains.sort_unstable();
    domains.dedup();
    domains.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devtools_cookie() -> Value {
        json!({
            "name": "SID", "value": "secret", "domain": ".Example.com", "path": "/",
            "expires": 1_800_000_000.5, "size": 9, "httpOnly": true, "secure": true, "session": false,
            "sameSite": "Lax", "priority": "High", "sourceScheme": "Secure", "sourcePort": 443,
            "partitionKey": { "topLevelSite": "https://example.com", "hasCrossSiteAncestor": true }
        })
    }

    #[test]
    fn a_devtools_cookie_becomes_the_engine_wire() {
        let entry = wire(&devtools_cookie(), 1_700_000_000_000.0).unwrap();
        assert_eq!(entry["domain"], ".example.com");
        assert_eq!(entry["expires"], json!(1_800_000_000_500.0));
        assert_eq!(entry["created"], json!(1_700_000_000_000.0));
        assert_eq!(entry["sameSite"], "lax");
        assert_eq!(entry["priority"], "high");
        assert_eq!(entry["sourceScheme"], "secure");
        assert_eq!(entry["sourcePort"], 443);
        assert_eq!(entry["httpOnly"], true);
        assert_eq!(
            entry["partitionKey"],
            json!({ "topLevelSite": "https://example.com", "crossSite": true })
        );
        assert!(entry.get("size").is_none() && entry.get("session").is_none());
    }

    #[test]
    fn a_session_cookie_has_no_expiry_and_an_old_partition_string_still_reads() {
        let mut cookie = devtools_cookie();
        cookie["session"] = json!(true);
        cookie["expires"] = json!(-1);
        cookie["partitionKey"] = json!("https://news.example");
        let entry = wire(&cookie, 1.0).unwrap();
        assert!(entry.get("expires").is_none());
        assert_eq!(
            entry["partitionKey"],
            json!({ "topLevelSite": "https://news.example", "crossSite": false })
        );
    }

    #[test]
    fn a_cookie_without_a_name_or_domain_is_left_out() {
        let mut cookie = devtools_cookie();
        cookie["domain"] = json!("");
        assert!(wire(&cookie, 1.0).is_none());
        let mut cookie = devtools_cookie();
        cookie.as_object_mut().unwrap().remove("name");
        assert!(wire(&cookie, 1.0).is_none());
    }

    #[test]
    fn wiping_clears_values_and_sites_count_hosts_once() {
        let mut cookies = vec![
            json!({ "domain": ".example.com", "value": "a" }),
            json!({ "domain": "example.com", "value": "b" }),
            json!({ "domain": "accounts.example.org", "value": "c" }),
        ];
        assert_eq!(sites_of(&cookies), 2);
        wipe(&mut cookies);
        assert!(cookies.is_empty());
    }
}
