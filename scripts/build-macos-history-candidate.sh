#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only

set -eu
umask 077

die() {
    printf 'build-macos-history-candidate: %s\n' "$*" >&2
    exit 1
}

[ "$#" -eq 2 ] || die "provide one option and an absolute candidate directory"
case "$2" in
    /*) candidate=$2 ;;
    *) die "candidate directory must be absolute" ;;
esac
root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd -P)
record="$root/scripts/macos-history-candidate-record.py"
case "$1" in
    --verify-history-candidate)
        exec /usr/bin/python3 "$record" verify "$candidate"
        ;;
    --history-candidate) ;;
    *) die "unknown option" ;;
esac
[ "$(uname -s)-$(uname -m)" = Darwin-arm64 ] || die "an Apple-silicon Mac is required"
[ "${candidate%/*}" != "$candidate" ] && [ "${candidate##*/}" != "" ] || die "pick a new directory"
parent=$(CDPATH='' cd "${candidate%/*}" && pwd -P)
candidate="$parent/${candidate##*/}"
case "$candidate" in
    "$root"|"$root"/*) die "place the candidate outside the checkout" ;;
esac
[ ! -e "$candidate" ] && [ ! -L "$candidate" ] || die "the candidate directory already exists"

cd "$root"
[ -z "$(git status --porcelain)" ] || die "build from a clean checked-out commit"
commit=$(git rev-parse --verify HEAD)
[ "${TESATLAS_HUB_SOURCE_COMMIT:-$commit}" = "$commit" ] || die "source commit differs from the checkout"
TESATLAS_HUB_SOURCE_COMMIT=$commit
RUSTUP_TOOLCHAIN=1.100.1
MACOSX_DEPLOYMENT_TARGET=13.0
COPYFILE_DISABLE=1
PYTHONDONTWRITEBYTECODE=1
export TESATLAS_HUB_SOURCE_COMMIT RUSTUP_TOOLCHAIN MACOSX_DEPLOYMENT_TARGET COPYFILE_DISABLE PYTHONDONTWRITEBYTECODE
rust_compiler=$(rustup which rustc)
rust_toolchain_lib=$("$rust_compiler" --print sysroot)/lib
command -v xcodegen >/dev/null || die "XcodeGen is required"
command -v xcodebuild >/dev/null || die "Xcode is required"
metadata=$(cargo metadata --locked --no-deps --format-version 1)
version=$(printf '%s\n' "$metadata" | /usr/bin/python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="tesatlas-hub"))')
target=$(printf '%s\n' "$metadata" | /usr/bin/python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
printf '%s\n' "$version" | /usr/bin/grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || die "a stable release number is required"

stage=$(mktemp -d "${candidate}.build.XXXXXXXX")
trap 'find "$stage" -depth -delete' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir "$stage/project" "$stage/deliver"
app_source="$root/macos/TesatlasHubApp"
/usr/bin/ditto --noextattr --norsrc "$app_source/TesatlasHubApp" "$stage/project/TesatlasHubApp"
/usr/bin/ditto --noextattr --norsrc "$app_source/TesatlasHubAppTests" "$stage/project/TesatlasHubAppTests"
/usr/bin/install -m 0644 "$app_source/project.yml" "$stage/project/project.yml"

# Keep the release binary optimized and the Xcode 27 build-time Rust helpers unoptimized.
DYLD_FALLBACK_LIBRARY_PATH="$rust_toolchain_lib${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}" \
    CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_OPT_LEVEL=0 RUSTC="$rust_compiler" \
    cargo build --locked --release -j 3 --bin tesatlas-hub
xcodegen generate --quiet --spec "$stage/project/project.yml" --project "$stage/project"
xcodebuild -quiet -jobs 4 -project "$stage/project/TesatlasHubApp.xcodeproj" \
    -scheme TesatlasHubApp -configuration Release -derivedDataPath "$stage/DerivedData" \
    ARCHS=arm64 ONLY_ACTIVE_ARCH=YES CODE_SIGNING_ALLOWED=NO \
    MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$version" \
    TESATLAS_HUB_VERSION="$version" TESATLAS_HUB_SOURCE_COMMIT="$commit" build

app="$stage/deliver/Tesatlas Hub.app"
/usr/bin/ditto --noextattr --norsrc "$stage/DerivedData/Build/Products/Release/Tesatlas Hub.app" "$app"
resources="$app/Contents/Resources"
/usr/bin/install -m 0755 "$target/release/tesatlas-hub" "$resources/tesatlas-hub"
"$root/scripts/legal-bundle.py" --repo "$root" --output-dir "$resources/DependencyLegal" >/dev/null
for entry in \
    'LICENSE|LICENSE' 'NOTICE|NOTICE' \
    'docs/legal/third-party-notices.md|THIRD_PARTY_NOTICES.md' \
    'docs/legal/provenance.md|PROVENANCE.md' \
    'docs/legal/trademarks.md|TRADEMARKS.md' 'docs/legal/privacy.md|PRIVACY.md' \
    'docs/legal/overview.md|LEGAL.md' 'docs/legal/additional-terms.md|ADDITIONAL_TERMS.md' \
    'docs/legal/source-availability.md|SOURCE_AVAILABILITY.md' \
    'docs/releases/verification.md|RELEASE_VERIFICATION.md'; do
    /usr/bin/install -m 0644 "$root/${entry%%|*}" "$resources/${entry#*|}"
done

/usr/bin/python3 "$record" create "$stage/deliver" "$version" "$commit" "$root/Cargo.lock"
/usr/bin/python3 "$record" verify "$stage/deliver" >/dev/null
mkdir "$candidate"
mv "$app" "$stage/deliver/manifest.json" "$candidate/"
printf '%s\n' "$candidate"
