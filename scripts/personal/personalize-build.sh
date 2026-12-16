#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
app="${1:-$repo/target/personal.noindex/Ardia.app}"
plist="$app/Contents/Info.plist"
source "$repo/version.env"

set_string() { plutil -replace "$1" -string "$2" "$plist"; }
set_string CFBundleIdentifier com.ardia.browser
set_string CFBundleName Ardia
set_string CFBundleDisplayName Ardia
set_string CFBundleShortVersionString "$ARDIA_VERSION"
set_string CFBundleVersion "$ARDIA_BUILD"
set_string ArdiaMacApp gpui
set_string ArdiaLoginKeychain YES
for key in SUFeedURL SUPublicEDKey SUEnableAutomaticChecks SUAutomaticallyUpdate SUScheduledCheckInterval; do
  plutil -remove "$key" "$plist" 2>/dev/null || true
done
plutil -lint -s "$plist"

identity="${ARDIA_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' | head -1)}"
identity="${identity:--}"
codesign --force --deep --sign "$identity" "$app"
codesign --force --sign "$identity" --entitlements "$repo/crates/ardia-app/resources/Ardia.entitlements" "$app"
codesign --verify --deep --strict "$app"
echo "personalized $app as com.ardia.browser $ARDIA_VERSION ($ARDIA_BUILD), no update feed, signed by ${identity}"
