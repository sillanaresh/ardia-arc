#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
app="${1:-$repo/target/personal.noindex/Ardia.app}"
plist="$app/Contents/Info.plist"
profile="${ARDIA_PROVISIONING_PROFILE:-}"
source "$repo/version.env"

die() { echo "error: $*" >&2; exit 1; }
set_string() { plutil -replace "$1" -string "$2" "$plist"; }
buddy() { /usr/libexec/PlistBuddy -c "$1" "$2"; }

bundle_id=com.ardia.browser
entitlements="$repo/crates/ardia-app/resources/Ardia.entitlements"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

if [[ -n "$profile" ]]; then
  [[ -f "$profile" ]] || die "no provisioning profile at $profile"
  security cms -D -i "$profile" > "$work/profile.plist" 2>/dev/null || die "$profile isn't a provisioning profile"
  team="$(buddy "Print :TeamIdentifier:0" "$work/profile.plist")"
  app_id="$(buddy "Print :Entitlements:com.apple.application-identifier" "$work/profile.plist")"
  bundle_id="${app_id#"$team".}"
  [[ "$bundle_id" != *"*"* ]] || die "the profile is for a wildcard App ID ($app_id); make it for an explicit App ID"
  [[ "$(buddy "Print :Entitlements:com.apple.developer.web-browser.public-key-credential" "$work/profile.plist" 2>/dev/null)" == true ]] \
    || die "the profile doesn't include Web Browser Public Key Credential Requests: once Apple grants it to $bundle_id, make a new profile"
  if [[ "$(buddy "Print :ProvisionsAllDevices" "$work/profile.plist" 2>/dev/null)" != true ]]; then
    udid="$(system_profiler SPHardwareDataType | awk -F': ' '/Provisioning UDID/ {print $2}')"
    grep -q "<string>$udid</string>" "$work/profile.plist" \
      || die "this Mac (Provisioning UDID $udid) isn't in the profile: register it under Devices and make the profile again"
  fi
  cp "$entitlements" "$work/app.entitlements"
  entitlements="$work/app.entitlements"
  buddy "Add :com.apple.application-identifier string $app_id" "$entitlements"
  buddy "Add :com.apple.developer.team-identifier string $team" "$entitlements"
  buddy "Add :com.apple.developer.web-browser.public-key-credential bool true" "$entitlements"
  cp "$profile" "$app/Contents/embedded.provisionprofile"
  set_string ArdiaActsAs com.ardia.browser
else
  rm -f "$app/Contents/embedded.provisionprofile"
  plutil -remove ArdiaActsAs "$plist" 2>/dev/null || true
fi

set_string CFBundleIdentifier "$bundle_id"
set_string CFBundleName Lucius
set_string CFBundleDisplayName Lucius
set_string CFBundleShortVersionString "$ARDIA_VERSION"
set_string CFBundleVersion "$ARDIA_BUILD"
set_string ArdiaMacApp gpui
set_string ArdiaLoginKeychain YES
for key in SUFeedURL SUPublicEDKey SUEnableAutomaticChecks SUAutomaticallyUpdate SUScheduledCheckInterval; do
  plutil -remove "$key" "$plist" 2>/dev/null || true
done
plutil -lint -s "$plist"

python3 -I "$repo/scripts/personal/brand-engine.py" "$app"

identity="${ARDIA_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' | head -1)}"
identity="${identity:--}"
codesign --force --deep --sign "$identity" "$app"
codesign --force --sign "$identity" --entitlements "$entitlements" "$app"
codesign --verify --deep --strict "$app"
if [[ -n "$profile" ]]; then
  signed_team="$(codesign -dv "$app" 2>&1 | sed -n 's/^TeamIdentifier=//p')"
  [[ "$signed_team" == "$team" ]] || die "signed by team $signed_team, but the profile is for team $team: set ARDIA_SIGN_IDENTITY to a certificate the profile includes"
fi
echo "personalized $app as $bundle_id $ARDIA_VERSION ($ARDIA_BUILD), no update feed, signed by ${identity}${profile:+, with passkeys from $(basename "$profile")}"
