#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only

set -eu
case "${1-}" in
    --history-candidate|--verify-history-candidate)
        exec "$(dirname "$0")/build-macos-history-candidate.sh" "$@"
        ;;
esac
# Earlier variable names still work for one release (DEC-160).
[ -n "${TESATLAS_LAB-}" ] || [ -z "${TESLATLAS_LAB-}" ] || export TESATLAS_LAB="$TESLATLAS_LAB" # rename:keep
[ -n "${TESATLAS_DERIVED_DATA-}" ] || [ -z "${TESLATLAS_DERIVED_DATA-}" ] || export TESATLAS_DERIVED_DATA="$TESLATLAS_DERIVED_DATA" # rename:keep
[ -n "${TESATLAS_HUB_SOURCE_COMMIT-}" ] || [ -z "${TESLATLAS_HUB_SOURCE_COMMIT-}" ] || export TESATLAS_HUB_SOURCE_COMMIT="$TESLATLAS_HUB_SOURCE_COMMIT" # rename:keep
[ -n "${TESATLAS_HUB_SERVICE_SIGNING_IDENTITY-}" ] || [ -z "${TESLATLAS_HUB_SERVICE_SIGNING_IDENTITY-}" ] || export TESATLAS_HUB_SERVICE_SIGNING_IDENTITY="$TESLATLAS_HUB_SERVICE_SIGNING_IDENTITY" # rename:keep

umask 022

MACOSX_DEPLOYMENT_TARGET=13.0
export MACOSX_DEPLOYMENT_TARGET
COPYFILE_DISABLE=1
export COPYFILE_DISABLE
PYTHONDONTWRITEBYTECODE=1
export PYTHONDONTWRITEBYTECODE

die() {
    printf '%s\n' "build-macos-app: $*" >&2
    exit 1
}

# BEGIN TESTABLE RUST TOOLCHAIN HELPER
maintained_rust_toolchain() {
    case "$1" in
        1.98|1.98.0|1.98.1) printf '%s\n' 1.98.1 ;;
        *) return 1 ;;
    esac
}
# END TESTABLE RUST TOOLCHAIN HELPER

usage() {
    cat <<'EOF'
Usage: scripts/build-macos-app.sh [option]

Builds the local ad-hoc-signed macOS app; its embedded Hub service binary is
signed with the stable Apple Development identity named in project.yml.

Options:
  --sign-service-binary PATH  Sign one Hub service binary as the app build does, and stop.
  --history-candidate PATH    Build a private unsigned history-only release candidate.
  --verify-history-candidate PATH  Verify the private candidate against its build record.
EOF
}

sign_only=
while [ "$#" -gt 0 ]; do
    case "$1" in
        --sign-service-binary)
            [ "$#" -ge 2 ] || die "--sign-service-binary needs a path"
            sign_only=$2
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            usage >&2
            die "unknown argument: $1"
            ;;
    esac
done

ROOT=$(CDPATH='' cd "$(dirname "$0")/.." && pwd -P)

# The Hub service binary creates and owns the backup password's Keychain item
# (M06-T17, DEC-123, DEC-156). It is signed with the stable Apple Development
# identity, team and identifier that project.yml names, so a rebuilt or
# updated binary keeps reading that item without a prompt; an ad-hoc build
# would be refused. Only codesign touches the signing identity here.
project_setting() {
    /usr/bin/sed -n "s/^[[:space:]]*$1:[[:space:]]*\"\{0,1\}\([^\"]*\)\"\{0,1\}[[:space:]]*\$/\1/p" \
        "$ROOT/macos/TesatlasHubApp/project.yml" | /usr/bin/head -n 1
}

# The CodeDirectory line of `codesign --display --verbose=2` names the flags,
# for example flags=0x10000(runtime) or flags=0x10002(adhoc,runtime).
signed_with_hardened_runtime() {
    printf '%s\n' "$1" | /usr/bin/grep -Eq '^CodeDirectory .*flags=0x[0-9a-f]+\(([a-z-]+,)*runtime(,[a-z-]+)*\)'
}

sign_service_binary() {
    service_binary=$1
    service_identity=${TESATLAS_HUB_SERVICE_SIGNING_IDENTITY:-$(project_setting TESATLAS_HUB_SERVICE_SIGNING_IDENTITY)}
    service_team=$(project_setting TESATLAS_HUB_SERVICE_SIGNING_TEAM)
    service_identifier=$(project_setting TESATLAS_HUB_SERVICE_IDENTIFIER)
    [ -n "$service_identity" ] && [ -n "$service_team" ] && [ -n "$service_identifier" ] \
        || die "the service signing settings are missing from project.yml"
    [ -f "$service_binary" ] && [ ! -L "$service_binary" ] \
        || die "the Hub service binary to sign is missing or unsafe"
    # The hardened runtime, with no exception entitlement, keeps library-injection
    # variables from loading another program's code into the item's owner.
    /usr/bin/codesign --force --options runtime --sign "$service_identity" \
        --identifier "$service_identifier" --timestamp=none "$service_binary" >/dev/null \
        || die "cannot sign the Hub service binary with $service_identity"
    service_signature=$(/usr/bin/codesign --display --verbose=2 "$service_binary" 2>&1) \
        || die "cannot read the Hub service signature"
    printf '%s\n' "$service_signature" | /usr/bin/grep -qx "Identifier=$service_identifier" \
        && printf '%s\n' "$service_signature" | /usr/bin/grep -qx "TeamIdentifier=$service_team" \
        || die "the Hub service binary is not signed by team $service_team as $service_identifier"
    signed_with_hardened_runtime "$service_signature" \
        || die "the Hub service signature lacks the hardened runtime"
    /usr/bin/codesign --verify --strict "$service_binary" \
        || die "the Hub service signature does not verify"
}

if [ -n "$sign_only" ]; then
    sign_service_binary "$sign_only"
    printf '%s\n' "$sign_only"
    exit 0
fi

[ -n "${TESATLAS_DERIVED_DATA-}" ] && [ -n "${TESATLAS_LAB-}" ] \
    || die "set TESATLAS_LAB and TESATLAS_DERIVED_DATA to folders outside the checkout for the app and the Xcode staging"
for output_root in "$TESATLAS_LAB" "$TESATLAS_DERIVED_DATA"; do
    resolved_root=$(/usr/bin/python3 -c 'import os,sys; print(os.path.realpath(sys.argv[1]))' "$output_root")
    case "$resolved_root" in
        "$ROOT"|"$ROOT"/*) die "build output would enter the Hub checkout" ;;
    esac
done
# Accept the checkout's git-ignored Cargo target directory or the legacy managed layout.
TARGET_DIRECTORY=$(cargo metadata --locked --format-version 1 --no-deps | \
    /usr/bin/python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])') \
    || die "cannot read the Cargo target directory from cargo metadata"
# clean-development 0.7.0 dropped `status`; without it there is no managed build
# root and the Cargo target must be the checkout's own git-ignored target/.
MANAGED_BUILD_ROOT=""
CLEAN_DEVELOPMENT_COMMAND=${CLEAN_DEVELOPMENT:-$(command -v clean-development || true)}
if [ -n "$CLEAN_DEVELOPMENT_COMMAND" ] && \
    CLEAN_DEVELOPMENT_STATUS=$("$CLEAN_DEVELOPMENT_COMMAND" status --json 2>/dev/null); then
    MANAGED_BUILD_ROOT=$(printf '%s' "$CLEAN_DEVELOPMENT_STATUS" | \
        /usr/bin/python3 -c 'import json,sys; print(json.load(sys.stdin).get("buildRoot", ""))') \
        || die "cannot read clean-development status"
fi
case "$MANAGED_BUILD_ROOT" in
    '') [ "$TARGET_DIRECTORY" = "$ROOT/target" ] \
        || die "clean-development reports no buildRoot; the Cargo target must be $ROOT/target, not $TARGET_DIRECTORY (do not set CARGO_TARGET_DIR around the runner)" ;;
    /*) ;;
    *) die "clean-development buildRoot is not absolute" ;;
esac
case "$TARGET_DIRECTORY" in
    "$ROOT/target"|"$MANAGED_BUILD_ROOT"/hub-*/cargo/target) ;;
    *) die "Cargo target $TARGET_DIRECTORY is neither $ROOT/target nor $MANAGED_BUILD_ROOT/hub-*/cargo/target" ;;
esac

SOURCE_COMMIT=${TESATLAS_HUB_SOURCE_COMMIT-}
/usr/bin/printf '%s\n' "$SOURCE_COMMIT" | /usr/bin/grep -Eq '^[0-9a-f]{40}$' \
    || die "TESATLAS_HUB_SOURCE_COMMIT must be exactly 40 lowercase hexadecimal characters"
export TESATLAS_HUB_SOURCE_COMMIT

APP_SOURCE="$ROOT/macos/TesatlasHubApp"
DERIVED="$TESATLAS_DERIVED_DATA/macos-app"
GENERATED="$DERIVED/generated"
PROJECT_DIR="$DERIVED/project"
PROJECT="$PROJECT_DIR/TesatlasHubApp.xcodeproj"
RUST_BINARY="$TARGET_DIRECTORY/release/tesatlas-hub"
PRODUCT="$DERIVED/Build/Products/Release/Tesatlas Hub.app"
DIST="$TESATLAS_LAB/build/hub/dist"
DIST_APP="$DIST/Tesatlas Hub.app"
DIST_PACKAGE="$DIST/TesatlasHub.pkg"
STALE_DIST_SERVICE_PACKAGE="$DIST/TesatlasHubService.pkg"
LEGAL_BUNDLE="$GENERATED/dependency-legal"
DIST_LEGAL_BUNDLE="$DIST/dependency-legal"

[ -f "$APP_SOURCE/TesatlasHubApp/Resources/AppIcon.icns" ] \
    && [ ! -L "$APP_SOURCE/TesatlasHubApp/Resources/AppIcon.icns" ] \
    || die "tracked app icon is missing or unsafe"

ensure_real_directory() {
    directory=$1
    if [ -e "$directory" ] || [ -L "$directory" ]; then
        [ -d "$directory" ] && [ ! -L "$directory" ] \
            || die "unsafe build directory: $directory"
    else
        /bin/mkdir -p "$directory"
    fi
}

minimum_macos() {
    /usr/bin/otool -l "$1" | /usr/bin/awk '
        $1 == "cmd" { command = $2 }
        command == "LC_BUILD_VERSION" && $1 == "minos" { print $2; exit }
        command == "LC_VERSION_MIN_MACOSX" && $1 == "version" { print $2; exit }
    '
}

require_macos_13_or_earlier() {
    required_macos=$(minimum_macos "$1")
    case "$required_macos" in
        ''|*[!0-9.]*) die "cannot read macOS deployment target: $1" ;;
    esac
    required_macos_major=${required_macos%%.*}
    [ "$required_macos_major" -le 13 ] \
        || die "requires macOS $required_macos, not macOS 13: $1"
}

is_executable_macho() {
    /usr/bin/otool -hv "$1" 2>/dev/null | /usr/bin/awk '
        $1 ~ /^MH_MAGIC(_64)?$/ && $5 == "EXECUTE" { executable = 1 }
        END { exit(executable ? 0 : 1) }
    '
}

reject_appledouble() {
    path=$1
    metadata=$(/usr/bin/find "$path" \( -name '._*' -o -name '.DS_Store' \) -print -quit)
    [ -z "$metadata" ] || die "AppleDouble metadata in $path"
}

command -v rustup >/dev/null 2>&1 || die "rustup is required for the pinned Rust build"
CARGO_RUST_VERSION=$(
    /usr/bin/sed -nE 's/^rust-version = "([0-9]+\.[0-9]+(\.[0-9]+)?)"$/\1/p' \
        "$ROOT/Cargo.toml"
)
RUST_TOOLCHAIN=$(maintained_rust_toolchain "$CARGO_RUST_VERSION") \
    || die "Cargo rust-version is incompatible with maintained Rust 1.98.1"
RUST_CARGO=$(rustup which --toolchain "$RUST_TOOLCHAIN" cargo) \
    || die "cannot find Rust $RUST_TOOLCHAIN cargo"
RUST_COMPILER=$(rustup which --toolchain "$RUST_TOOLCHAIN" rustc) \
    || die "cannot find Rust $RUST_TOOLCHAIN rustc"
[ -x "$RUST_CARGO" ] || die "cargo is not executable"
[ -x "$RUST_COMPILER" ] || die "rustc is not executable"
RUST_TOOLCHAIN_LIB="$($RUST_COMPILER --print sysroot)/lib"
[ -d "$RUST_TOOLCHAIN_LIB" ] || die "Rust toolchain library directory is missing"
if [ -n "${DYLD_FALLBACK_LIBRARY_PATH-}" ]; then
    RUST_TOOLCHAIN_LIB="$RUST_TOOLCHAIN_LIB:$DYLD_FALLBACK_LIBRARY_PATH"
fi
command -v xcodegen >/dev/null 2>&1 || die "xcodegen is required"
command -v xcodebuild >/dev/null 2>&1 || die "xcodebuild is required"
[ "$(/usr/bin/uname -m)" = arm64 ] || die "an Apple-silicon Mac is required"

version=$(
    /usr/bin/sed -nE '/^version = "[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?"$/ {
        s/^version = "([0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?)"$/\1/
        p
        q
    }' "$ROOT/Cargo.toml"
)
[ -n "$version" ] || die "cannot read Cargo package version"
/usr/bin/printf '%s\n' "$version" | /usr/bin/grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' \
    || die "invalid package version: $version"
marketing_version=${version%%-*}
case "$version" in
    *-alpha.[0-9]*) bundle_version="${marketing_version}a${version##*-alpha.}" ;;
    *-beta.[0-9]*) bundle_version="${marketing_version}b${version##*-beta.}" ;;
    *-rc.[0-9]*) bundle_version="${marketing_version}fc${version##*-rc.}" ;;
    *-*) die "unsupported prerelease for macOS version: $version" ;;
    *) bundle_version=$marketing_version ;;
esac

ensure_real_directory "$DERIVED"
ensure_real_directory "$GENERATED"
case "$PROJECT_DIR" in
    "$TESATLAS_DERIVED_DATA/macos-app/project") ;;
    *) die "refusing unsafe generated project directory" ;;
esac
if [ -e "$PROJECT_DIR" ] || [ -L "$PROJECT_DIR" ]; then
    [ -d "$PROJECT_DIR" ] && [ ! -L "$PROJECT_DIR" ] \
        || die "unsafe generated project directory"
    /usr/bin/find "$PROJECT_DIR" -depth -delete
fi
ensure_real_directory "$PROJECT_DIR"
ensure_real_directory "$DIST"
/usr/bin/ditto --noextattr --norsrc \
    "$APP_SOURCE/TesatlasHubApp" "$PROJECT_DIR/TesatlasHubApp"
/usr/bin/ditto --noextattr --norsrc \
    "$APP_SOURCE/TesatlasHubAppTests" "$PROJECT_DIR/TesatlasHubAppTests"
/usr/bin/install -m 0644 "$APP_SOURCE/project.yml" "$PROJECT_DIR/project.yml"

(
    cd "$ROOT"
    # The Xcode 27 linker corrupts optimized Rust proc-macro dylibs. Keep only
    # build-time helpers unoptimized; the shipped Hub binary remains optimized.
    DYLD_FALLBACK_LIBRARY_PATH="$RUST_TOOLCHAIN_LIB" RUSTC="$RUST_COMPILER" \
        CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_OPT_LEVEL=0 \
        cargo build --locked --release --bin tesatlas-hub
)

case "$LEGAL_BUNDLE" in
    "$GENERATED"/*) ;;
    *) die "refusing unsafe generated legal input path" ;;
esac
if [ -e "$LEGAL_BUNDLE" ] || [ -L "$LEGAL_BUNDLE" ]; then
    [ -d "$LEGAL_BUNDLE" ] && [ ! -L "$LEGAL_BUNDLE" ] \
        || die "unsafe generated legal input path"
    /usr/bin/find "$LEGAL_BUNDLE" -depth -delete
fi
"$ROOT/scripts/legal-bundle.py" --repo "$ROOT" \
    --output-dir "$LEGAL_BUNDLE" >/dev/null

xcodegen generate --quiet \
    --spec "$PROJECT_DIR/project.yml" \
    --project "$PROJECT_DIR"
xcodebuild \
    -project "$PROJECT" \
    -scheme TesatlasHubApp \
    -configuration Release \
    -derivedDataPath "$DERIVED" \
    clean >/dev/null
xcodebuild \
    -project "$PROJECT" \
    -scheme TesatlasHubApp \
    -configuration Release \
    -derivedDataPath "$DERIVED" \
    ARCHS=arm64 \
    ONLY_ACTIVE_ARCH=YES \
    MACOSX_DEPLOYMENT_TARGET=13.0 \
    MARKETING_VERSION="$marketing_version" \
    CURRENT_PROJECT_VERSION="$bundle_version" \
    TESATLAS_HUB_VERSION="$version" \
    TESATLAS_HUB_SOURCE_COMMIT="$SOURCE_COMMIT" \
    CODE_SIGNING_ALLOWED=NO \
    build >/dev/null

[ -d "$PRODUCT" ] || die "Xcode did not produce the app"
resources="$PRODUCT/Contents/Resources"
/bin/mkdir -p "$resources"
[ -f "$resources/AppIcon.icns" ] && [ ! -L "$resources/AppIcon.icns" ] \
    || die "App icon resource is missing or unsafe"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$PRODUCT/Contents/Info.plist")" = AppIcon ] \
    || die "App icon Info.plist value is missing"
/usr/bin/install -m 0755 "$RUST_BINARY" "$resources/tesatlas-hub"
for required_release_legal_file in LICENSE NOTICE docs/legal/third-party-notices.md \
    docs/legal/provenance.md docs/legal/additional-terms.md \
    docs/legal/source-availability.md docs/releases/verification.md; do
    [ -f "$ROOT/$required_release_legal_file" ] \
        && [ ! -L "$ROOT/$required_release_legal_file" ] \
        || die "required release legal file is missing or unsafe: $required_release_legal_file"
done
/bin/mkdir -p "$resources/DependencyLegal"
for legal_component in "$LEGAL_BUNDLE"/*; do
    /usr/bin/install -m 0644 "$legal_component" \
        "$resources/DependencyLegal/$(/usr/bin/basename "$legal_component")"
done
"$ROOT/scripts/legal-bundle.py" --repo "$ROOT" \
    --verify-dir "$resources/DependencyLegal" >/dev/null \
    || die "app dependency legal bundle is invalid"
for legal_entry in \
    'LICENSE|LICENSE' \
    'NOTICE|NOTICE' \
    'docs/legal/third-party-notices.md|THIRD_PARTY_NOTICES.md' \
    'docs/legal/provenance.md|PROVENANCE.md' \
    'docs/legal/trademarks.md|TRADEMARKS.md' \
    'docs/legal/privacy.md|PRIVACY.md' \
    'docs/legal/overview.md|LEGAL.md' \
    'docs/legal/additional-terms.md|ADDITIONAL_TERMS.md' \
    'docs/legal/source-availability.md|SOURCE_AVAILABILITY.md' \
    'docs/releases/verification.md|RELEASE_VERIFICATION.md'; do
    legal_source=${legal_entry%%|*}
    legal_name=${legal_entry#*|}
    if [ -f "$ROOT/$legal_source" ]; then
        /usr/bin/install -m 0644 "$ROOT/$legal_source" "$resources/$legal_name"
    fi
done
/usr/bin/xattr -cr "$resources" >/dev/null 2>&1 \
    || die "cannot clear resource metadata"
[ "$(/usr/bin/lipo -archs "$resources/tesatlas-hub")" = arm64 ] \
    || die "embedded Hub binary is not arm64-only"
is_executable_macho "$resources/tesatlas-hub" \
    || die "embedded Hub binary is not a Mach-O executable"
require_macos_13_or_earlier "$resources/tesatlas-hub"
reject_appledouble "$resources"
app_binary="$PRODUCT/Contents/MacOS/Tesatlas Hub"
[ "$(/usr/bin/lipo -archs "$app_binary")" = arm64 ] \
    || die "App binary is not arm64-only"
is_executable_macho "$app_binary" || die "App binary is not a Mach-O executable"
require_macos_13_or_earlier "$app_binary"

# The Hub service binary is signed with the stable identity (see
# sign_service_binary); nothing binds its build-time bytes to evidence.
sign_service_binary "$resources/tesatlas-hub"
/usr/bin/codesign --force --options runtime --sign - --timestamp=none "$PRODUCT" >/dev/null
/usr/bin/codesign --verify --deep --strict "$PRODUCT"
product_signature=$(/usr/bin/codesign --display --verbose=2 "$PRODUCT" 2>&1) \
    || die "cannot read the app signature"
signed_with_hardened_runtime "$product_signature" \
    || die "the app signature lacks the hardened runtime"

case "$DIST_APP" in
    "$TESATLAS_LAB/build/hub/dist/Tesatlas Hub.app") ;;
    *) die "refusing unsafe distribution destination" ;;
esac
if [ -e "$DIST_APP" ] || [ -L "$DIST_APP" ]; then
    [ -d "$DIST_APP" ] && [ ! -L "$DIST_APP" ] \
        || die "refusing unsafe distribution app destination"
    /bin/rm -rf "$DIST_APP"
fi
/usr/bin/ditto --noextattr --norsrc "$PRODUCT" "$DIST_APP"
/usr/bin/xattr -cr "$DIST_APP" >/dev/null 2>&1 \
    || die "cannot clear distribution metadata"
reject_appledouble "$DIST_APP"
[ -f "$DIST_APP/Contents/Resources/AppIcon.icns" ] \
    && [ ! -L "$DIST_APP/Contents/Resources/AppIcon.icns" ] \
    || die "distribution app icon resource is missing or unsafe"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$DIST_APP/Contents/Info.plist")" = AppIcon ] \
    || die "distribution app icon Info.plist value is missing"
/usr/bin/codesign --verify --deep --strict "$DIST_APP"

for distribution_package in "$DIST_PACKAGE" "$STALE_DIST_SERVICE_PACKAGE"; do
    case "$distribution_package" in
        "$TESATLAS_LAB/build/hub/dist/TesatlasHub.pkg"|"$TESATLAS_LAB/build/hub/dist/TesatlasHubService.pkg") ;;
        *) die "refusing unsafe distribution package destination" ;;
    esac
    if [ -e "$distribution_package" ] || [ -L "$distribution_package" ]; then
        [ -f "$distribution_package" ] && [ ! -L "$distribution_package" ] \
            || die "refusing unsafe distribution package destination"
        /bin/rm -f "$distribution_package"
    fi
done
[ ! -e "$DIST_PACKAGE" ] && [ ! -L "$DIST_PACKAGE" ] \
    && [ ! -e "$STALE_DIST_SERVICE_PACKAGE" ] \
    && [ ! -L "$STALE_DIST_SERVICE_PACKAGE" ] \
    || die "stale installer was not removed"

# The first two folders are what an earlier builder left for programs that the
# app no longer contains.
for dist_evidence in "$DIST/go-proxy-evidence" "$DIST/fleet-telemetry-evidence" "$DIST_LEGAL_BUNDLE"; do
    case "$dist_evidence" in
        "$DIST"/*) ;;
        *) die "refusing unsafe distribution evidence path" ;;
    esac
    if [ -e "$dist_evidence" ] || [ -L "$dist_evidence" ]; then
        [ -d "$dist_evidence" ] && [ ! -L "$dist_evidence" ] \
            || die "unsafe distribution evidence path"
        /usr/bin/find "$dist_evidence" -depth -delete
    fi
done
/usr/bin/ditto --noextattr --norsrc "$LEGAL_BUNDLE" "$DIST_LEGAL_BUNDLE"
"$ROOT/scripts/legal-bundle.py" --repo "$ROOT" --verify-dir "$DIST_LEGAL_BUNDLE" >/dev/null \
    || die "distribution dependency legal bundle is invalid"

# Drop the exact Xcode staging tree so repeated builds do not retain hundreds
# of megabytes. Failed builds intentionally keep it for diagnosis.
case "$DERIVED" in
    "$TESATLAS_DERIVED_DATA/macos-app") ;;
    *) die "refusing unsafe Xcode staging cleanup" ;;
esac
[ -d "$DERIVED" ] && [ ! -L "$DERIVED" ] \
    || die "unsafe Xcode staging cleanup target"
/usr/bin/find "$DERIVED" -depth -delete
[ ! -e "$DERIVED" ] && [ ! -L "$DERIVED" ] \
    || die "cannot clean Xcode staging"

printf '%s\n' \
    'build-macos-app: local unsigned build; release signing and notarization are not included.' >&2
printf '%s\n' "$DIST_APP"
