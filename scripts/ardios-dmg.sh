#!/usr/bin/env bash
set -euo pipefail

usage="usage: scripts/ardios-dmg.sh <Ardios.app> <out.dmg>  (packs the app into a drag-to-Applications disk image)"
app="${1:?$usage}"
out="${2:?$usage}"
root="$(cd "$(dirname "$0")/.." && pwd)"
die() { echo "error: $*" >&2; exit 1; }

[ -d "$app" ] || die "$app isn't an app"
app_name="$(basename "$app")"
volume="${app_name%.app}"
[ ! -e "/Volumes/$volume" ] || die "eject the mounted $volume volume first"

venv="$HOME/.cache/ardia/dmgbuild-1.6.7"
if [ ! -x "$venv/bin/dmgbuild" ]; then
  py="$(PATH="/opt/homebrew/bin:$PATH" command -v python3)"
  "$py" -c 'import sys; sys.exit(sys.version_info < (3, 10))' || die "needs Python 3.10 or later (brew install python)"
  rm -rf "$venv"
  "$py" -m venv "$venv"
  "$venv/bin/pip" install -q --disable-pip-version-check dmgbuild==1.6.7 || die "couldn't install dmgbuild"
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/ardios-dmg.XXXXXX")"
trap 'rm -rf "$work"' EXIT
cat > "$work/settings.py" <<EOF
files = ["$app"]
symlinks = {"Applications": "/Applications"}
icon = "$app/Contents/Resources/AppIcon.icns"
background = "$root/scripts/dmg/background.tiff"
format = "ULFO"
window_rect = ((200, 160), (660, 384))
default_view = "icon-view"
show_icon_preview = False
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
arrange_by = None
label_pos = "bottom"
text_size = 13
icon_size = 112
icon_locations = {"$app_name": (176, 208), "Applications": (484, 208)}
EOF
rm -f "$out"
"$venv/bin/dmgbuild" -s "$work/settings.py" "$volume" "$out" > "$work/log" 2>&1 || { cat "$work/log" >&2; die "dmgbuild failed"; }
hdiutil verify "$out" > /dev/null 2>&1 || die "$out doesn't verify"
echo "$out"
