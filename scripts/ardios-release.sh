#!/usr/bin/env bash
set -euo pipefail

usage="usage: scripts/ardios-release.sh <main|nightly> [--publish] [--notes <file>] [--version <x.y.z[-nightly.n]>]
  Builds Ardios, the fork's own app, with its own version line (ardios.env), Sparkle inside and the
  fork's update key, then zips and signs the update and writes appcast.xml into dist/ardios/<version>.
  main picks the next patch version, nightly the next <next patch>-nightly.<n>; --version sets one.
  --version with the version ardios.env already records adds the Mac to a release Windows published first:
  it keeps the build number, uploads next to the Windows installer and leaves ardios.env alone.
  Nothing leaves this Mac without --publish. With it, the DMG and the update zip go to the GitHub release
  ardios-v<version> on ARDIOS_REPO (a prerelease for a nightly), appcast.xml replaces the one on the
  ARDIOS_FEED_TAG release the app reads, and ardios.env is committed and pushed with the new version.
  --publish runs only on the open release branch for that version, release/ardios-<x.y.z>, at origin's
  tip (scripts/ardios-release-branch.sh).
  The update key is the Sparkle EdDSA key stored in the login keychain under ARDIOS_KEY_ACCOUNT
  (made once with generate_keys --account <account>); its public half is ARDIOS_PUBLIC_ED_KEY.
  Environment: ARDIACORE_FRAMEWORK picks the Chromium Framework to bundle (default: the newest cached
  engine); ARDIOS_ALLOW_DIRTY=1 builds uncommitted changes (never with --publish).
  Signing: ad hoc unless ARDIOS_SIGN_IDENTITY (a Developer ID Application identity in the keychain) and
  ARDIOS_PROVISIONING_PROFILE (the Developer ID profile for dev.ardia.browser) are both set. Then
  scripts/ardios-sign.sh signs, notarizes and staples the app, the DMG is signed and notarized too, and a
  profile granting com.apple.developer.web-browser.public-key-credential turns on iCloud Keychain passkeys.
  ARDIOS_NOTARY_PROFILE names the notarytool keychain profile (default ardios); ARDIOS_NOTARIZE=0 skips
  notarization for a local build (never with --publish)."

root="$(cd "$(dirname "$0")/.." && pwd -P)"
die() { echo "error: $*" >&2; exit 1; }
say() { printf '==> %s\n' "$*"; }

lane=""
publish=0
notes_file=""
version=""
while [ $# -gt 0 ]; do
  case "$1" in
    main | nightly) lane="$1" ;;
    --publish) publish=1 ;;
    --notes) notes_file="${2:?$usage}"; shift ;;
    --version) version="${2:?$usage}"; shift ;;
    -h | --help) echo "$usage"; exit 0 ;;
    *) die "unknown argument $1 ($usage)" ;;
  esac
  shift
done
[ -n "$lane" ] || die "say main or nightly ($usage)"

env_file="$root/ardios.env"
. "$env_file"
feed_url="https://github.com/$ARDIOS_REPO/releases/download/$ARDIOS_FEED_TAG/appcast.xml"

next_version() {
  python3 -I - "$1" "$2" <<'PY'
import re, sys
last, lane = sys.argv[1:]
match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:-nightly\.(\d+))?", last)
if not match:
    sys.exit(f"error: ARDIOS_VERSION {last!r} isn't x.y.z or x.y.z-nightly.n")
major, minor, patch, nightly = match.groups()
major, minor, patch = int(major), int(minor), int(patch)
if lane == "main":
    print(f"{major}.{minor}.{patch if nightly else patch + 1}")
elif nightly:
    print(f"{major}.{minor}.{patch}-nightly.{int(nightly) + 1}")
else:
    print(f"{major}.{minor}.{patch + 1}-nightly.1")
PY
}

[ -n "$version" ] || version="$(next_version "$ARDIOS_VERSION" "$lane")"
case "$version" in
  *-nightly.*) channel=nightly ;;
  *) channel=stable ;;
esac
{ [ "$lane" = nightly ] && [ "$channel" = nightly ]; } || { [ "$lane" = main ] && [ "$channel" = stable ]; } \
  || die "$version isn't a $lane version"
joins=0
[ "$version" != "$ARDIOS_VERSION" ] || joins=1
build=$((ARDIOS_BUILD + 1 - joins))
tag="ardios-v$version"
stem="Ardios-$version-macos-arm64"
dist="$root/dist/ardios/$version"
commit="$(git -C "$root" rev-parse HEAD)"

[ "$(uname -m)" = arm64 ] || die "Ardios builds for Apple Silicon on an Apple Silicon Mac"
sign_identity="${ARDIOS_SIGN_IDENTITY:-}"
provisioning_profile="${ARDIOS_PROVISIONING_PROFILE:-}"
developer_id=0
if [ -n "$sign_identity" ] || [ -n "$provisioning_profile" ]; then
  [ -n "$sign_identity" ] && [ -n "$provisioning_profile" ] \
    || die "Developer ID signing needs both ARDIOS_SIGN_IDENTITY and ARDIOS_PROVISIONING_PROFILE"
  [ -f "$provisioning_profile" ] || die "no provisioning profile at $provisioning_profile"
  identities="$(security find-identity -v -p codesigning)"
  [[ "$identities" == *"$sign_identity"* ]] || die "the keychain has no signing identity '$sign_identity'"
  [[ "$sign_identity" =~ ^[0-9A-F]{40}$ || "$sign_identity" == "Developer ID Application:"* ]] \
    || die "ARDIOS_SIGN_IDENTITY must be a Developer ID Application identity (its name or SHA-1)"
  [ "$publish" = 0 ] || [ "${ARDIOS_NOTARIZE:-1}" != 0 ] || die "a published Ardios is notarized: drop ARDIOS_NOTARIZE=0"
  developer_id=1
fi
dirty="$(git -C "$root" status --porcelain --untracked-files=no)"
if [ -n "$dirty" ]; then
  [ "$publish" = 0 ] && [ "${ARDIOS_ALLOW_DIRTY:-0}" = 1 ] || { echo "$dirty" >&2; die "commit these first: a release builds a commit"; }
fi
if [ "$publish" = 1 ]; then
  command -v gh >/dev/null || die "--publish needs the gh CLI, signed in (gh auth login)"
  gh auth status >/dev/null 2>&1 || die "gh isn't signed in: run gh auth login"
  git -C "$root" fetch -q origin
  [ -n "$(git -C "$root" branch -r --contains "$commit" 2>/dev/null)" ] || die "push $commit first: the release tag points at it on GitHub"
  release_branch="$(python3 -I "$root/scripts/ardios-release-train.py" branch "$version")"
  on_branch="$(git -C "$root" symbolic-ref --quiet --short HEAD || true)"
  [ "$on_branch" = "$release_branch" ] \
    || die "Ardios $version ships only from $release_branch, and this is ${on_branch:-a detached HEAD} (.agents/skills/ardios-release-train/SKILL.md)"
  open_branch="$("$root/scripts/ardios-release-branch.sh" current)" || exit 1
  [ "$open_branch" = "$release_branch" ] \
    || die "the open release branch is $open_branch, not $release_branch: releases go out in version order"
  [ "$(git -C "$root" rev-parse "origin/$release_branch")" = "$commit" ] \
    || die "$release_branch here isn't origin's tip: pull or push it first, so the release carries everything merged into it"
  if listed="$(gh release view "$tag" -R "$ARDIOS_REPO" --json assets -q '.assets[].name' 2>/dev/null)"; then
    [ "$joins" = 1 ] || die "$tag is already released: once ardios.env records it, --version $version adds the Mac"
    [[ "$listed" != *macos-arm64* ]] || die "$tag already has a Mac build"
  elif [ "$joins" = 1 ]; then
    die "ardios.env records $version, but $tag has no release to add the Mac to"
  fi
fi

sparkle_home="$("$root/scripts/release/sparkle.sh")" || die "couldn't get Sparkle"
"$sparkle_home/bin/generate_keys" --account "$ARDIOS_KEY_ACCOUNT" -p 2>/dev/null | grep -qx "$ARDIOS_PUBLIC_ED_KEY" \
  || die "the keychain has no update key for '$ARDIOS_KEY_ACCOUNT' matching ARDIOS_PUBLIC_ED_KEY: without it no installed Ardios would take this update"

if ! xcrun -sdk macosx metal --version >/dev/null 2>&1; then
  [ -d /Applications/Xcode.app/Contents/Developer ] || die "Ardios ships compiled Metal shaders: install Xcode"
  export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
  xcrun -sdk macosx metal --version >/dev/null 2>&1 || die "Xcode has no Metal toolchain: run xcodebuild -downloadComponent MetalToolchain"
fi

framework="${ARDIACORE_FRAMEWORK:-}"
if [ -z "$framework" ]; then
  framework="$(ls -dt "$HOME"/Library/Caches/ardia-engines/*/"Chromium Framework.framework" 2>/dev/null | head -1 || true)"
fi
[ -n "$framework" ] && [ -x "$framework/Chromium Framework" ] || die "no Chromium Framework to bundle: set ARDIACORE_FRAMEWORK or run a dev build once"

say "Ardios $version (build $build, $channel) from $commit"
rm -rf "$dist"
mkdir -p "$dist"
(cd "$root" && ARDIA_RELEASE_VERSION="$version" "$root/scripts/build-gpui-macos.sh" --release --brand release \
  --framework "$framework" --out "$dist/build") > "$dist/build.log" 2>&1 \
  || { tail -25 "$dist/build.log" >&2; die "the app didn't build ($dist/build.log)"; }
[ -x "$dist/build/Ardia.app/Contents/MacOS/ardia" ] || die "the build made no Ardia.app"
app="$dist/build/Ardios.app"
mv "$dist/build/Ardia.app" "$app"
mv "$app/Contents/MacOS/ardia" "$app/Contents/MacOS/Ardios"
for helper in "$app/Contents/Frameworks/Chromium Framework.framework"/Versions/Current/Helpers/*"Alerts).app"; do
  [ -f "$helper/Contents/Info.plist" ] || continue
  plutil -replace CFBundleName -string Ardios "$helper/Contents/Info.plist"
  plutil -replace CFBundleDisplayName -string Ardios "$helper/Contents/Info.plist"
done

say "Sparkle and the update keys"
ditto "$sparkle_home/Sparkle.framework" "$app/Contents/Frameworks/Sparkle.framework"
plist="$app/Contents/Info.plist"
put() { plutil -replace "$1" "$2" "$3" "$plist" || die "couldn't set $1"; }
put CFBundleIdentifier -string dev.ardia.browser
put CFBundleName -string Ardios
put CFBundleDisplayName -string Ardios
put CFBundleExecutable -string Ardios
put ArdiaBrandName -string Ardios
put CFBundleShortVersionString -string "$version"
put CFBundleVersion -string "$build"
put LSMinimumSystemVersion -string "$ARDIOS_MIN_MACOS"
put ACUpdateChannel -string "$channel"
put ArdiaMacApp -string gpui
put ArdiaGpuiCommit -string "$commit"
put SUFeedURL -string "$feed_url"
put SUPublicEDKey -string "$ARDIOS_PUBLIC_ED_KEY"
put SUEnableAutomaticChecks -bool true
put SUAutomaticallyUpdate -bool true
put SUScheduledCheckInterval -integer 28800
put ACReleaseNotesURL -string "https://github.com/$ARDIOS_REPO/releases"
put ACFeedbackURL -string "https://github.com/$ARDIOS_REPO/issues/new?body=%s"
plutil -lint -s "$plist" || die "Info.plist doesn't read"

if [ "$developer_id" = 1 ]; then
  say "Sign with Developer ID"
  "$root/scripts/ardios-sign.sh" "$app" "$dist/signing" "$sign_identity" "$provisioning_profile"
else
  say "Sign ad hoc"
  codesign --force --deep --sign - "$app" > "$dist/codesign.log" 2>&1 || { cat "$dist/codesign.log" >&2; die "signing failed"; }
  codesign --verify --deep --strict "$app" || die "the signed app doesn't verify"
fi

say "Zip and sign the update"
zip="$dist/$stem.zip"
ditto -c -k --sequesterRsrc --keepParent "$app" "$zip"
signature="$("$sparkle_home/bin/sign_update" --account "$ARDIOS_KEY_ACCOUNT" "$zip")" || die "sign_update failed"
ed_signature="$(sed -n 's/.*sparkle:edSignature="\([^"]*\)".*/\1/p' <<<"$signature")"
length="$(sed -n 's/.*length="\([0-9]*\)".*/\1/p' <<<"$signature")"
[ -n "$ed_signature" ] && [ -n "$length" ] || die "sign_update said: $signature"
shasum -a 256 "$zip" | awk '{ print $1 }' > "$dist/$stem.zip.sha256"

say "Disk image"
dmg="$dist/$stem.dmg"
"$root/scripts/ardios-dmg.sh" "$app" "$dmg" > /dev/null
if [ "$developer_id" = 1 ]; then
  . "$root/scripts/release/lib.sh"
  sign_as "$sign_identity" "$dmg" > /dev/null
  if [ "${ARDIOS_NOTARIZE:-1}" != 0 ]; then
    NOTARY_PROFILE="${ARDIOS_NOTARY_PROFILE:-ardios}" "$root/scripts/release/notarize.sh" "$dmg" "$dist/signing" \
      > "$dist/signing/notarize-dmg.log" 2>&1 || { tail -20 "$dist/signing/notarize-dmg.log" >&2; die "the DMG's notarization failed"; }
  fi
fi
shasum -a 256 "$dmg" | awk '{ print $1 }' > "$dmg.sha256"

say "Install guide"
guide_name="Ardios-Install-Guide.pdf"
chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
[ -x "$chrome" ] || die "rendering $guide_name from ardios/install-guide.html needs Google Chrome"
chrome_profile="$(mktemp -d "${TMPDIR:-/tmp}/ardios-guide.XXXXXX")"
"$chrome" --headless=new --disable-gpu --no-first-run --user-data-dir="$chrome_profile" --no-pdf-header-footer \
  --print-to-pdf="$dist/$guide_name" "file://$root/ardios/install-guide.html" > "$dist/guide.log" 2>&1 || true
rm -rf "$chrome_profile"
[ -s "$dist/$guide_name" ] || die "Chrome made no $guide_name ($dist/guide.log)"

say "appcast.xml"
current_feed="$dist/published-appcast.xml"
curl -fsSL --retry 3 -o "$current_feed" "$feed_url" 2>/dev/null || : > "$current_feed"
python3 -I - "$current_feed" "$dist/appcast.xml" "$version" "$build" "$channel" "$ARDIOS_MIN_MACOS" \
  "https://github.com/$ARDIOS_REPO/releases/download/$tag/$stem.zip" "$ed_signature" "$length" \
  "https://github.com/$ARDIOS_REPO/releases/tag/$tag" <<'PY'
import sys
import xml.etree.ElementTree as ET
from email.utils import formatdate

current, out, version, build, channel, min_macos, url, signature, length, notes = sys.argv[1:]
SPARKLE = "http://www.andymatuschak.org/xml-namespaces/sparkle"
ET.register_namespace("sparkle", SPARKLE)
s = lambda name: f"{{{SPARKLE}}}{name}"
try:
    rss = ET.parse(current).getroot()
except (ET.ParseError, FileNotFoundError):
    rss = ET.Element("rss", {"version": "2.0"})
    ET.SubElement(ET.SubElement(rss, "channel"), "title").text = "Ardios"
feed = rss.find("channel")
for item in feed.findall("item"):
    if item.findtext(s("version")) == build or item.findtext(s("shortVersionString")) == version:
        sys.exit(f"error: the published feed already has build {build} or version {version}")
item = ET.Element("item")
ET.SubElement(item, "title").text = f"Ardios {version}"
ET.SubElement(item, "pubDate").text = formatdate(usegmt=True)
ET.SubElement(item, s("version")).text = build
ET.SubElement(item, s("shortVersionString")).text = version
if channel == "nightly":
    ET.SubElement(item, s("channel")).text = "nightly"
ET.SubElement(item, s("minimumSystemVersion")).text = min_macos
ET.SubElement(item, s("releaseNotesLink")).text = notes
ET.SubElement(item, "enclosure", {
    "url": url,
    "type": "application/octet-stream",
    s("edSignature"): signature,
    "length": length,
})
items = feed.findall("item")
position = list(feed).index(items[0]) if items else len(feed)
feed.insert(position, item)
ET.indent(rss)
ET.ElementTree(rss).write(out, encoding="utf-8", xml_declaration=True)
PY

notes="$dist/notes.md"
if [ -n "$notes_file" ]; then
  cp "$notes_file" "$notes"
else
  previous="$(git -C "$root" tag --list 'ardios-v*' --sort=-creatordate | head -1)"
  {
    echo "Ardios $version ($channel). Installed Ardios updates itself: Ardios › Check for Updates."
    echo
    echo "## Changes"
    if [ -n "$previous" ]; then
      git -C "$root" log --no-merges --format='- %s' -60 "$previous..$commit"
    else
      git -C "$root" log --no-merges --format='- %s' -20 "$commit"
    fi
    echo
    echo "## First install"
    if [ "$developer_id" = 1 ]; then
      echo "Download \`$stem.dmg\`, open it and drag Ardios onto the Applications folder. Ardios is signed with Developer ID and notarized by Apple, so it opens like any other app."
    else
      echo "Download \`$stem.dmg\`, open it and drag Ardios onto the Applications folder. Ardios isn't signed by Apple yet, so macOS asks once: the step-by-step guide with pictures is \`$guide_name\` below."
    fi
    echo
    echo "After that, Ardios updates itself: Ardios › Check for Updates."
    echo
    echo "SHA-256 of the DMG: \`$(cat "$dmg.sha256")\`"
    echo
    echo "The zip is the file the in-app updater downloads; you don't need it."
  } > "$notes"
fi

if [ "$publish" = 0 ]; then
  say "Built $dmg, $zip and $dist/appcast.xml. Nothing was published: run again with --publish to release it."
  exit 0
fi

say "Publish $tag on $ARDIOS_REPO"
prerelease=()
[ "$channel" = nightly ] && prerelease=(--prerelease)
if [ "$joins" = 1 ]; then
  gh release upload "$tag" "$dmg" "$zip" "$dist/$guide_name" -R "$ARDIOS_REPO" --clobber
  [ -z "$notes_file" ] || gh release edit "$tag" -R "$ARDIOS_REPO" --notes-file "$notes"
  [ "$channel" = nightly ] || gh release edit "$tag" -R "$ARDIOS_REPO" --latest
else
  gh release create "$tag" "$dmg" "$zip" "$dist/$guide_name" -R "$ARDIOS_REPO" --target "$commit" --title "Ardios $version" \
    --notes-file "$notes" ${prerelease[@]+"${prerelease[@]}"}
fi
if ! gh release view "$ARDIOS_FEED_TAG" -R "$ARDIOS_REPO" >/dev/null 2>&1; then
  gh release create "$ARDIOS_FEED_TAG" -R "$ARDIOS_REPO" --target "$commit" --prerelease --title "Ardios update feed" \
    --notes "The update feed installed Ardios reads (appcast.xml). Download Ardios from its own releases, not from here."
fi
gh release upload "$ARDIOS_FEED_TAG" "$dist/appcast.xml" -R "$ARDIOS_REPO" --clobber

if [ "$joins" = 0 ]; then
  say "Record $version in ardios.env"
  sed -i '' -e "s/^ARDIOS_VERSION=.*/ARDIOS_VERSION=$version/" -e "s/^ARDIOS_BUILD=.*/ARDIOS_BUILD=$build/" "$env_file"
  git -C "$root" add "$env_file"
  git -C "$root" commit -q -m "chore(ardios): release $version (build $build)"
  git -C "$root" push -q origin HEAD
fi
say "Clean up the build: its files are on GitHub now"
rm -rf "$dist"
python3 -I "$root/scripts/agent/sweep-targets.py" --repo "$root" --only "$root" --idle-hours 0 || true
say "Released Ardios $version: https://github.com/$ARDIOS_REPO/releases/tag/$tag"
if [ "$joins" = 0 ]; then
  say "Windows: on a Windows PC, git pull and run scripts/ardios-release-windows.ps1 -Publish to add its installer and update feed"
fi
