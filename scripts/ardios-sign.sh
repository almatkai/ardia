#!/usr/bin/env bash
set -euo pipefail

usage="usage: scripts/ardios-sign.sh <Ardios.app> <log dir> <Developer ID identity> <provisioning profile>
  Signs Ardios with Developer ID the way the release signs Ardia: the Developer ID profile for dev.ardia.browser
  embedded, Sparkle and Chrome's framework inside out under the hardened runtime, then the app with Ardia's
  entitlements, or with the iCloud Keychain passkey ones when the profile grants
  com.apple.developer.web-browser.public-key-credential. Then it checks every piece of code and, unless
  ARDIOS_NOTARIZE=0, notarizes and staples the app. Notarization uses the notarytool keychain profile
  ARDIOS_NOTARY_PROFILE (default ardios: xcrun notarytool store-credentials ardios), or NOTARY_KEY, NOTARY_KEY_ID
  and NOTARY_ISSUER for an App Store Connect API key."

case "${1:-}" in -h | --help) echo "$usage"; exit 0 ;; esac
[ $# = 4 ] || { echo "$usage" >&2; exit 64; }
app="$1"
logs="$2"
identity="$3"
profile="$4"
. "$(dirname "$0")/release/lib.sh"
bundle_id=dev.ardia.browser

[ -d "$app" ] || die "$app isn't an app"
[ -f "$profile" ] || die "no provisioning profile at $profile"
mkdir -p "$logs"
[ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist" 2>/dev/null)" = "$bundle_id" ] \
  || die "$app isn't $bundle_id"
team="$(security cms -D -i "$profile" 2>/dev/null | plutil -extract TeamIdentifier.0 raw -o - - 2>/dev/null || true)"
[[ "$team" =~ ^[A-Z0-9]{10}$ ]] || die "$profile has no team identifier"

app_entitlements="$root/crates/ardia-app/resources/release/Ardia.entitlements"
passkeys=0
if grants_browser_passkeys "$profile"; then
  passkeys=1
  app_entitlements="$root/crates/ardia-app/resources/release/Ardia-ICloudPasskeys.entitlements"
fi
say_step() { printf '    %s\n' "$*"; }
say_step "Developer ID ($team, $(basename "$profile"), $(basename "$app_entitlements"))"

unsigned="$logs/unsigned"
rm -rf "$unsigned"
mkdir -p "$unsigned"
mv "$app" "$unsigned/"
"$root/scripts/lib/export-developer-id.sh" "$unsigned/$(basename "$app")" "$app" "$profile" "$app_entitlements" \
  "$identity" "$bundle_id" > "$logs/export.log" 2>&1 || { cat "$logs/export.log" >&2; die "the Developer ID export failed"; }
rm -rf "$unsigned"

say_step "Chrome's framework"
entitlements_dir="$ardiacore/scripts/signing"
fw="$app/Contents/Frameworks/Chromium Framework.framework"
fwv="$(cd "$fw/Versions/Current" && pwd -P)" || die "no Chromium Framework.framework in $app"
sign_pids=()
for lib in "$fwv"/Libraries/*.dylib; do
  sign_as "$identity" "$lib" &
  sign_pids+=("$!")
done
for helper in "$fwv"/Helpers/*.app; do
  case "$(basename "$helper")" in
    *"Renderer).app") sign_as "$identity" --options restrict,kill,runtime --entitlements "$entitlements_dir/renderer.entitlements" "$helper" & ;;
    *"GPU).app") sign_as "$identity" --options restrict,kill,runtime --entitlements "$entitlements_dir/gpu.entitlements" "$helper" & ;;
    *) sign_as "$identity" --options restrict,library,kill,runtime "$helper" & ;;
  esac
  sign_pids+=("$!")
done
for tool in chrome_crashpad_handler app_mode_loader; do
  sign_as "$identity" --options restrict,library,kill,runtime "$fwv/Helpers/$tool" &
  sign_pids+=("$!")
done
if [ -e "$fwv/Helpers/web_app_shortcut_copier" ]; then
  sign_as "$identity" --options restrict,library,kill,runtime \
    --identifier "$bundle_id.web_app_shortcut_copier" "$fwv/Helpers/web_app_shortcut_copier" &
  sign_pids+=("$!")
fi
sign_failed=0
for pid in "${sign_pids[@]}"; do
  wait "$pid" || sign_failed=1
done
[ "$sign_failed" = 0 ] || die "signing Chrome's framework inner binaries failed"
sign_as "$identity" "$fw" > /dev/null
sign_as "$identity" --preserve-metadata=entitlements,requirements,flags,runtime "$app" > /dev/null

say_step "Check"
codesign --verify --deep --strict "$app" || die "$app doesn't verify"
entitlements() { codesign -d --entitlements - --xml "$1" 2>/dev/null; }
app_ents="$(entitlements "$app")"
[[ "$app_ents" == *"$team.$bundle_id.webauthn"* ]] || die "the app lacks the keychain group $team.$bundle_id.webauthn"
if [ "$passkeys" = 1 ]; then
  [[ "$app_ents" == *web-browser.public-key-credential* ]] || die "the profile grants browser passkeys but the app isn't signed with them"
else
  [[ "$app_ents" != *web-browser.public-key-credential* ]] || die "the app is signed with browser passkeys its profile doesn't grant"
fi
for helper in "$fwv"/Helpers/*"Renderer).app" "$fwv"/Helpers/*"GPU).app"; do
  [[ "$(entitlements "$helper")" == *cs.allow-jit* ]] || die "$(basename "$helper") lost allow-jit"
done
while IFS= read -r -d '' code; do
  details="$(codesign -dvv "$code" 2>&1)"
  [[ "$details" == *"TeamIdentifier=$team"* && "$details" == *"Authority=Developer ID Application"* \
    && "$details" == *"Timestamp="* ]] || die "${code#"$app/"} isn't Developer ID-signed by $team with a timestamp"
  [[ "$code" == *.dylib || "$details" == *"(runtime)"* || "$details" == *",runtime"* ]] \
    || die "${code#"$app/"} isn't signed with the hardened runtime, which notarization needs"
  [[ "$(entitlements "$code")" != *get-task-allow* ]] || die "${code#"$app/"} has get-task-allow"
done < <(find "$app" \( -name "*.app" -o -name "*.xpc" -o -name "*.dylib" -o -path "*/Helpers/*" -type f -perm -u+x \
  -o -path "*/MacOS/*" -type f -o -path "*.framework/Versions/*/Autoupdate" \) -print0)

if [ "${ARDIOS_NOTARIZE:-1}" = 0 ]; then
  say_step "Notarization skipped (ARDIOS_NOTARIZE=0)"
  exit 0
fi
say_step "Notarize"
NOTARY_PROFILE="${ARDIOS_NOTARY_PROFILE:-ardios}" "$root/scripts/release/notarize.sh" "$app" "$logs" > "$logs/notarize.log" 2>&1 \
  || { tail -20 "$logs/notarize.log" >&2; die "notarization failed ($logs/notarize.log)"; }
assessment="$(spctl --assess --type execute -vv "$app" 2>&1)" || die "Gatekeeper rejects $app: $assessment"
[[ "$assessment" == *"Notarized Developer ID"* ]] || die "Gatekeeper doesn't see a notarized app: $assessment"
