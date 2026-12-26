#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

case "$#:${1-}" in
    0:) check_bundle_identity=0 ;;
    1:--check-bundle-identity) check_bundle_identity=1 ;;
    *)
        echo 'usage: test-macos-appkit.sh [--check-bundle-identity]' >&2
        exit 64
        ;;
esac

[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || {
    echo 'test-macos-appkit: Apple-silicon macOS is required' >&2
    exit 69
}

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
if [ -z "${DEV_ENV_LOADED:-}" ] && [ -r "$HOME/dev/machine/env.zsh" ]; then . "$HOME/dev/machine/env.zsh" || exit 1; fi
: "${TMPDIR:?Set TMPDIR to a scratch folder}"
source_root="$root/macos/TesatlasHubApp"
stage=$(mktemp -d "${CLEAN_DEV_BUILDS:-$TMPDIR}/tesatlas-appkit-test.XXXXXX")
# R-E1F6-22: test fixtures live in <per-user Darwin temp dir>/tesatlas-hub-tests (never under the home);
# remove exactly that folder after every run, including an interrupted one, unless another run is alive.
# Another live run has its private volume (/Volumes/TesatlasHubTests-<its script pid>) mounted and shares the
# folder until it detaches: leave the folder for that run to remove.
other_hub_test_run_alive() {
    for candidate in $(mount | sed -n 's|^.* on /Volumes/TesatlasHubTests-\([0-9][0-9]*\) (apfs,.*$|\1|p'); do
        [ "$candidate" = "$$" ] && continue
        kill -0 "$candidate" 2>/dev/null && return 0
    done
    return 1
}
clean_hub_test_scratch() {
    other_hub_test_run_alive && return 0
    darwin_tmp=$(getconf DARWIN_USER_TEMP_DIR 2>/dev/null) || return 0
    [ -n "$darwin_tmp" ] && [ -d "$darwin_tmp" ] || return 0
    scratch="$(CDPATH='' cd -- "$darwin_tmp" && pwd -P)/tesatlas-hub-tests" || return 0
    if [ -L "$scratch" ]; then
        rm -f "$scratch"
    elif [ -d "$scratch" ]; then
        chmod -R u+rwX "$scratch" 2>/dev/null || true
        rm -rf "$scratch"
    fi
}
# The app's own path rules (a descriptor walk from / that refuses links and group-writable ancestors) reject
# every path below the per-user temporary directory (/var is a link) and the shared external volume, so the
# fixtures they validate live on a small disk image mounted hidden for the run and detached afterwards.
hub_test_volume=
detach_hub_test_volume() {
    [ -n "$hub_test_volume" ] || return 0
    hdiutil detach -quiet "$hub_test_volume" >/dev/null 2>&1 || {
        sleep 1
        hdiutil detach -quiet -force "$hub_test_volume" >/dev/null 2>&1 || true
    }
    hub_test_volume=
}
if [ "$check_bundle_identity" -eq 1 ]; then
    trap 'find "$stage" -depth -delete 2>/dev/null || true' EXIT HUP INT TERM
else
    trap 'detach_hub_test_volume; find "$stage" -depth -delete 2>/dev/null || true; clean_hub_test_scratch' EXIT HUP INT TERM
fi
project_root="$stage/TesatlasHubApp"
derived_data="$stage/DerivedData"
mkdir -p "$project_root"

developer_dir=${DEVELOPER_DIR:-/Applications/Xcode-beta.app/Contents/Developer}
if [ -z "${DEVELOPER_DIR-}" ] && [ ! -d "$developer_dir" ]; then
    developer_dir=/Applications/Xcode.app/Contents/Developer
fi
[ -d "$developer_dir" ] && [ ! -L "$developer_dir" ] || {
    echo "test-macos-appkit: Xcode developer directory is unavailable: $developer_dir" >&2
    exit 69
}
DEVELOPER_DIR="$developer_dir"
export DEVELOPER_DIR
TESATLAS_HUB_TEST_MODE=1
export TESATLAS_HUB_TEST_MODE
PATH=/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
export PATH
command -v xcodegen >/dev/null 2>&1 || {
    echo 'test-macos-appkit: xcodegen is required' >&2
    exit 69
}
command -v xcodebuild >/dev/null 2>&1 || {
    echo 'test-macos-appkit: xcodebuild is required' >&2
    exit 69
}

cp "$source_root/project.yml" "$project_root/project.yml"
cp -R "$source_root/TesatlasHubApp" "$project_root/TesatlasHubApp"
cp -R "$source_root/TesatlasHubAppTests" "$project_root/TesatlasHubAppTests"
xcodegen generate --quiet --spec "$project_root/project.yml" --project "$project_root"

build_appkit() {
    xcodebuild \
        -quiet \
        -jobs 3 \
        -project "$project_root/TesatlasHubApp.xcodeproj" \
        -scheme TesatlasHubApp \
        -derivedDataPath "$derived_data" \
        -destination 'platform=macOS,arch=arm64' \
        ARCHS=arm64 \
        ONLY_ACTIVE_ARCH=YES \
        -parallel-testing-enabled NO \
        CODE_SIGNING_ALLOWED=NO \
        "$@"
}

if [ "$check_bundle_identity" -eq 1 ]; then
    build_appkit -configuration Release build
    build_appkit -configuration HostedTests build-for-testing

    products="$derived_data/Build/Products"
    app='Tesatlas Hub.app'
    release_id=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$products/Release/$app/Contents/Info.plist")
    host_id=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$products/HostedTests/$app/Contents/Info.plist")
    if [ "$release_id" != eu.tesatlas.hub.app ] || [ -z "$host_id" ] || [ "$host_id" = "$release_id" ]; then
        echo "test-macos-appkit: invalid Release or test host bundle ID ($release_id, $host_id)" >&2
        exit 1
    fi

    set -- "$products"/*.xctestrun
    if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
        echo 'test-macos-appkit: expected one built XCTest run file' >&2
        exit 1
    fi
    /usr/bin/python3 - "$1" "$products/HostedTests/$app" <<'PY'
import plistlib
import sys
from pathlib import Path

run_file = Path(sys.argv[1])
expected_host = Path(sys.argv[2]).resolve()
with run_file.open("rb") as stream:
    run = plistlib.load(stream)

# Xcode writes a top-level target for a scheme without a test plan.
if "TestConfigurations" in run:
    target = run["TestConfigurations"][0]["TestTargets"][0]
else:
    target = run["TesatlasHubAppTests"]

host = Path(target["TestHostPath"].replace("__TESTROOT__", str(run_file.parent))).resolve()
if host not in (expected_host, expected_host / "Contents/MacOS/Tesatlas Hub"):
    sys.exit(f"test-macos-appkit: XCTest names the wrong host: {host}")

bundle_path = target["TestBundlePath"].replace("__TESTHOST__", str(expected_host))
bundle = Path(bundle_path.replace("__TESTROOT__", str(run_file.parent))).resolve()
expected_bundle = expected_host / "Contents/PlugIns/TesatlasHubAppTests.xctest"
if bundle != expected_bundle or not bundle.is_dir():
    sys.exit(f"test-macos-appkit: XCTest names the wrong bundle: {bundle}")
PY
    echo "test-macos-appkit: bundle identity PASS (Release $release_id, host $host_id)"
    exit 0
fi

command -v hdiutil >/dev/null 2>&1 || {
    echo 'test-macos-appkit: hdiutil is required' >&2
    exit 69
}
volume="/Volumes/TesatlasHubTests-$$"
[ ! -e "$volume" ] || {
    echo "test-macos-appkit: $volume already exists" >&2
    exit 69
}
hdiutil create -size 64m -type SPARSE -fs APFS -volname "TesatlasHubTests-$$" -quiet "$stage/hub-tests" &&
    hdiutil attach -nobrowse -noautoopen -noverify -quiet "$stage/hub-tests.sparseimage" || {
    echo 'test-macos-appkit: cannot mount the private test volume' >&2
    exit 69
}
hub_test_volume=$volume
[ -d "$hub_test_volume" ] || {
    echo 'test-macos-appkit: the private test volume is not mounted' >&2
    exit 69
}
TEST_RUNNER_TESATLAS_HUB_TEST_VOLUME=$hub_test_volume
export TEST_RUNNER_TESATLAS_HUB_TEST_VOLUME
TEST_RUNNER_TESATLAS_HUB_ADDITIONAL_TERMS="$root/docs/legal/additional-terms.md"
export TEST_RUNNER_TESATLAS_HUB_ADDITIONAL_TERMS
# #230: the LaunchAgent label test always compares the app's label with the Rust service's.
TEST_RUNNER_TESATLAS_HUB_LAUNCH_AGENT_SOURCE="$root/src/platform/macos_launch_agent.rs"
[ -r "$TEST_RUNNER_TESATLAS_HUB_LAUNCH_AGENT_SOURCE" ] || {
    echo 'test-macos-appkit: the Rust LaunchAgent source is missing' >&2
    exit 69
}
export TEST_RUNNER_TESATLAS_HUB_LAUNCH_AGENT_SOURCE
# Most tests assert the base English copy; without a pinned language the host app follows the
# machine's (for example en-GB, whose strings differ).
build_appkit -configuration HostedTests -testLanguage en -testRegion US test

echo 'test-macos-appkit: PASS'
