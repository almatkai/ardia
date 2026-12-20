use std::path::{Path, PathBuf};
use std::process::Command;

pub const AUTOMATIC: &str = "auto";
pub const OFF: &str = "off";
pub const BROWSER_PASSKEYS_ENTITLEMENT: &str =
    "com.apple.developer.web-browser.public-key-credential";

pub const CANDIDATES: &[(&str, &str, &str)] = &[
    (
        "com.google.Chrome",
        "Google Chrome",
        "Sign In with Google Chrome…",
    ),
    ("com.brave.Browser", "Brave", "Sign In with Brave…"),
    (
        "com.microsoft.edgemac",
        "Microsoft Edge",
        "Sign In with Microsoft Edge…",
    ),
    ("com.vivaldi.Vivaldi", "Vivaldi", "Sign In with Vivaldi…"),
    ("com.operasoftware.Opera", "Opera", "Sign In with Opera…"),
    (
        "com.google.Chrome.beta",
        "Google Chrome Beta",
        "Sign In with Google Chrome Beta…",
    ),
    (
        "com.google.Chrome.dev",
        "Google Chrome Dev",
        "Sign In with Google Chrome Dev…",
    ),
    (
        "com.google.Chrome.canary",
        "Google Chrome Canary",
        "Sign In with Google Chrome Canary…",
    ),
    (
        "com.brave.Browser.beta",
        "Brave Beta",
        "Sign In with Brave Beta…",
    ),
    (
        "com.brave.Browser.nightly",
        "Brave Nightly",
        "Sign In with Brave Nightly…",
    ),
    (
        "com.microsoft.edgemac.Beta",
        "Microsoft Edge Beta",
        "Sign In with Microsoft Edge Beta…",
    ),
    (
        "com.microsoft.edgemac.Dev",
        "Microsoft Edge Dev",
        "Sign In with Microsoft Edge Dev…",
    ),
    (
        "com.microsoft.edgemac.Canary",
        "Microsoft Edge Canary",
        "Sign In with Microsoft Edge Canary…",
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInBrowser {
    pub bundle_id: String,
    pub name: String,
    pub menu_title: &'static str,
    pub app: PathBuf,
    pub executable: PathBuf,
}

pub fn grants_browser_passkeys(signature_entitlements: &str) -> bool {
    let Some(at) = signature_entitlements.find(BROWSER_PASSKEYS_ENTITLEMENT) else {
        return false;
    };
    let after = &signature_entitlements[at + BROWSER_PASSKEYS_ENTITLEMENT.len()..];
    let next_value = after
        .split_once("</key>")
        .map(|(_, rest)| rest.trim_start())
        .unwrap_or("");
    next_value.starts_with("<true/>")
}

pub fn signed_by_a_team(signature_details: &str) -> bool {
    signature_details.lines().any(|line| {
        line.strip_prefix("TeamIdentifier=")
            .is_some_and(|team| team.len() == 10 && team.chars().all(|c| c.is_ascii_alphanumeric()))
    })
}

fn codesign(args: &[&str], app: &Path) -> Option<String> {
    let output = Command::new("/usr/bin/codesign")
        .args(args)
        .arg(app)
        .output()
        .ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Some(text)
}

fn executable_of(app: &Path) -> Option<PathBuf> {
    let output = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleExecutable", "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output()
        .ok()?;
    let name = String::from_utf8(output.stdout).ok()?;
    let name = name.trim();
    if name.is_empty() || name.contains('/') {
        return None;
    }
    let executable = app.join("Contents/MacOS").join(name);
    executable.is_file().then_some(executable)
}

fn qualifies(
    bundle_id: &str,
    name: &str,
    menu_title: &'static str,
    app: PathBuf,
) -> Option<SignInBrowser> {
    let details = codesign(&["-dvv"], &app)?;
    if !signed_by_a_team(&details) {
        return None;
    }
    let entitlements = codesign(&["-d", "--entitlements", "-", "--xml"], &app)?;
    if !grants_browser_passkeys(&entitlements) {
        return None;
    }
    let executable = executable_of(&app)?;
    Some(SignInBrowser {
        bundle_id: bundle_id.to_owned(),
        name: name.to_owned(),
        menu_title,
        app,
        executable,
    })
}

pub fn installed() -> Vec<SignInBrowser> {
    CANDIDATES
        .iter()
        .filter_map(|(bundle_id, name, menu_title)| {
            let app = crate::app_icons::app_path_for_bundle(bundle_id)?;
            qualifies(bundle_id, name, menu_title, PathBuf::from(app))
        })
        .collect()
}

pub fn chosen<'a>(choice: &str, installed: &'a [SignInBrowser]) -> Option<&'a SignInBrowser> {
    match choice {
        OFF => None,
        AUTOMATIC | "" => installed.first(),
        bundle_id => installed
            .iter()
            .find(|browser| browser.bundle_id == bundle_id)
            .or_else(|| installed.first()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME_ENTITLEMENTS: &str = "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>\
        <key>com.apple.developer.web-browser.public-key-credential</key>\n\t<true/>\
        <key>keychain-access-groups</key><array/></dict></plist>";

    #[test]
    fn the_entitlement_must_be_true() {
        assert!(grants_browser_passkeys(CHROME_ENTITLEMENTS));
        assert!(!grants_browser_passkeys(
            &CHROME_ENTITLEMENTS.replace("<true/>", "<false/>")
        ));
        assert!(!grants_browser_passkeys("<plist><dict></dict></plist>"));
    }

    #[test]
    fn ad_hoc_code_has_no_team() {
        assert!(signed_by_a_team(
            "Identifier=com.google.Chrome\nTeamIdentifier=EQHXZ8M8AV\n"
        ));
        assert!(!signed_by_a_team(
            "Identifier=dev.ardia.browser\nSignature=adhoc\nTeamIdentifier=not set\n"
        ));
    }

    fn browser(bundle_id: &str) -> SignInBrowser {
        SignInBrowser {
            bundle_id: bundle_id.to_owned(),
            name: bundle_id.to_owned(),
            menu_title: "Sign In with x…",
            app: PathBuf::from("/Applications/x.app"),
            executable: PathBuf::from("/Applications/x.app/Contents/MacOS/x"),
        }
    }

    #[test]
    fn automatic_takes_the_first_and_a_missing_choice_falls_back() {
        let installed = vec![browser("com.google.Chrome"), browser("com.brave.Browser")];
        assert_eq!(
            chosen(AUTOMATIC, &installed).map(|b| b.bundle_id.as_str()),
            Some("com.google.Chrome")
        );
        assert_eq!(
            chosen("com.brave.Browser", &installed).map(|b| b.bundle_id.as_str()),
            Some("com.brave.Browser")
        );
        assert_eq!(
            chosen("com.microsoft.edgemac", &installed).map(|b| b.bundle_id.as_str()),
            Some("com.google.Chrome")
        );
        assert_eq!(chosen(OFF, &installed), None);
        assert_eq!(chosen(AUTOMATIC, &[]), None);
    }
}
