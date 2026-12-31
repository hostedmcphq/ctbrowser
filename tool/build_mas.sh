#!/usr/bin/env bash
# Builds, signs and packages CTBrowser for the Mac App Store as one universal app
# (docs/superpowers/specs/2026-12-14-desktop-mas-design.md). CI and this Mac run the same script.
#
#   tool/build_mas.sh <version> <build-number>             # signed .pkg, last line MAS_PKG=<path>
#   tool/build_mas.sh <version> <build-number> --unsigned  # the universal .app only, MAS_APP=<path>
#
# Signing identities come from two .p12 files, imported into a throwaway keychain that is deleted
# on every exit; the login keychain stays as it was, and so does the search list after the build.
#   MAS_APP_P12, MAS_APP_P12_PASSWORD              (default ~/.appstoreconnect/ctbrowser-mas/app.p12)
#   MAS_INSTALLER_P12, MAS_INSTALLER_P12_PASSWORD  (default .../installer.p12)
# The profile comes from App Store Connect (tool/asc_mac.py mas-profile). CARGO_TARGET_DIR defaults
# to apps/desktop/src-tauri/target-size, where release experiments live. It never uploads
# (tool/asc_mac.py mac-release does). Never run with `set -x`: the passwords pass through here.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
usage() { echo "usage: tool/build_mas.sh <version> <build-number> [--unsigned]" >&2; exit 2; }
[ $# -ge 2 ] && [ $# -le 3 ] || usage
version=$1 build=$2 mode=${3:-}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || usage
[[ $build =~ ^[0-9]+$ ]] || usage
[ -z "$mode" ] || [ "$mode" = --unsigned ] || usage

TAURI=$ROOT/apps/desktop/src-tauri
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$TAURI/target-size}
SIGN_DIR=${CT_MAS_DIR:-$HOME/.appstoreconnect/ctbrowser-mas}
PROFILE=$TAURI/embedded.provisionprofile
APP=$CARGO_TARGET_DIR/universal-apple-darwin/release/bundle/macos/CTBrowser.app
KC=""
SAVED_LIST=$(security list-keychains -d user | tr -d '"' | sed 's/^ *//')
WORK=$(mktemp -d "${TMPDIR:-/tmp}/mas.XXXXXX")

cleanup() {
  [ -n "$KC" ] && security delete-keychain "$KC" 2>/dev/null || true
  local now
  now=$(security list-keychains -d user | tr -d '"' | sed 's/^ *//')
  if [ "$now" != "$SAVED_LIST" ]; then
    local list=()
    while IFS= read -r k; do [ -n "$k" ] && list+=("$k"); done <<<"$SAVED_LIST"
    security list-keychains -d user -s "${list[@]}"
  fi
  rm -rf "$WORK"
  rm -f "$PROFILE"
}
trap cleanup EXIT

if [ "$mode" = --unsigned ]; then
  : >"$PROFILE"  # tauri.appstore.conf.json copies it; an unsigned build has no profile
else
  app_p12=${MAS_APP_P12:-$SIGN_DIR/app.p12}
  inst_p12=${MAS_INSTALLER_P12:-$SIGN_DIR/installer.p12}
  app_pw=${MAS_APP_P12_PASSWORD:-$(cat "$SIGN_DIR/app.p12.password" 2>/dev/null || true)}
  inst_pw=${MAS_INSTALLER_P12_PASSWORD:-$(cat "$SIGN_DIR/installer.p12.password" 2>/dev/null || true)}
  [ -f "$app_p12" ] && [ -f "$inst_p12" ] || { echo "no signing .p12 (MAS_APP_P12, MAS_INSTALLER_P12)" >&2; exit 1; }
  KC=$WORK/mas.keychain-db
  security create-keychain -p "" "$KC"
  security set-keychain-settings -lut 21600 "$KC"
  security unlock-keychain -p "" "$KC"
  # -A: without it productbuild waits for an "Allow" nobody clicks (BIShare's release.yml).
  security import "$app_p12" -k "$KC" -P "$app_pw" -A -T /usr/bin/codesign >/dev/null
  security import "$inst_p12" -k "$KC" -P "$inst_pw" -A -T /usr/bin/productbuild >/dev/null
  security set-key-partition-list -S apple-tool:,apple: -s -k "" "$KC" >/dev/null 2>&1
  # codesign looks an identity up on the search list, `--keychain` or not (macOS 26: "no identity
  # found"); cleanup puts the list back.
  saved=()
  while IFS= read -r k; do [ -n "$k" ] && saved+=("$k"); done <<<"$SAVED_LIST"
  security list-keychains -d user -s "$KC" ${saved[@]+"${saved[@]}"}
  app_id=$(security find-identity -v "$KC" | awk '/"3rd Party Mac Developer Application: /{print $2; exit}')
  inst_id=$(security find-identity -v "$KC" | awk '/"3rd Party Mac Developer Installer: /{print $2; exit}')
  [ -n "$app_id" ] && [ -n "$inst_id" ] || { echo "the .p12 files hold no Mac App or Mac Installer identity" >&2; exit 1; }
  python3 -I "$ROOT/tool/asc_mac.py" mas-profile "$PROFILE" --commit
fi

(cd "$ROOT/apps/desktop" && npm ci --silent)
cd "$TAURI"
# No APPLE_* variables: Tauri leaves the app unsigned (ad hoc) and this script signs it.
env -u APPLE_SIGNING_IDENTITY -u APPLE_CERTIFICATE -u APPLE_CERTIFICATE_PASSWORD -u APPLE_ID -u APPLE_PASSWORD \
  -u APPLE_API_KEY -u APPLE_API_ISSUER -u APPLE_API_KEY_PATH \
  cargo tauri build --target universal-apple-darwin --bundles app --config tauri.appstore.conf.json \
  --config "{\"version\":\"$version\",\"bundle\":{\"macOS\":{\"bundleVersion\":\"$build\"}}}"
BIN=$APP/Contents/MacOS/ctbrowser
lipo -info "$BIN" | grep -q 'x86_64 arm64' || { lipo -info "$BIN" >&2; echo "not universal" >&2; exit 1; }
plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$APP/Contents/Info.plist"; }
[ "$(plist CFBundleShortVersionString)" = "$version" ] && [ "$(plist CFBundleVersion)" = "$build" ] \
  || { echo "Info.plist has $(plist CFBundleShortVersionString) ($(plist CFBundleVersion)), want $version ($build)" >&2; exit 1; }
binary_size=$(stat -f %z "$BIN")
x86_size=$(lipo "$BIN" -thin x86_64 -output "$WORK/x86_64" && stat -f %z "$WORK/x86_64")

if [ "$mode" = --unsigned ]; then
  echo "binary $binary_size B (x86_64 slice $x86_size B)"
  echo "MAS_APP=$APP"
  exit 0
fi

codesign --force --sign "$app_id" --keychain "$KC" --entitlements "$TAURI/Entitlements.plist" "$APP"
mkdir -p "$CARGO_TARGET_DIR/mas"
PKG=$CARGO_TARGET_DIR/mas/CTBrowser-$version-$build.pkg
rm -f "$PKG"
xcrun productbuild --sign "$inst_id" --keychain "$KC" --component "$APP" /Applications "$PKG"

# Ready to upload (the spec's checks): the signature holds, the entitlements are the file's and
# match the profile, the installer identity signed the package, and both slices are in it.
codesign --verify --deep --strict "$APP"
python3 -I - "$APP" "$TAURI/Entitlements.plist" <<'EOF'
import plistlib, subprocess, sys
app, wanted = sys.argv[1], sys.argv[2]
signed = plistlib.loads(subprocess.run(["codesign", "-d", "--entitlements", "-", "--xml", app],
                                       capture_output=True, check=True).stdout)
want = plistlib.load(open(wanted, "rb"))
if signed != want:
    sys.exit(f"signed entitlements differ from {wanted}")
profile = plistlib.loads(subprocess.run(["security", "cms", "-D", "-i", f"{app}/Contents/embedded.provisionprofile"],
                                        capture_output=True, check=True).stdout)["Entitlements"]
for key in ("com.apple.application-identifier", "com.apple.developer.team-identifier"):
    if signed[key] != profile[key]:
        sys.exit(f"{key}: {signed[key]} is not the profile's {profile[key]}")
EOF
pkgutil --check-signature "$PKG" | grep -q "3rd Party Mac Developer Installer" || { echo "package not signed by the installer identity" >&2; exit 1; }
echo "binary $binary_size B (x86_64 slice $x86_size B), package $(stat -f %z "$PKG") B"
echo "MAS_PKG=$PKG"
