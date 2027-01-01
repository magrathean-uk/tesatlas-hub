#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

usage() {
    echo "usage: SOURCE_DATE_EPOCH=UNIX_SECONDS $0 --binary PATH --version VERSION --source-commit 40_HEX --output PATH|--output-dir DIRECTORY --legal-bundle PATH [--architecture amd64|arm64] [--commit-count N] [--flavour NAME]" >&2
    exit 64
}

binary=
version=
source_commit=
output=
output_dir=
architecture=
legal_bundle=
flavour=
commit_count=
while [ "$#" -gt 0 ]; do
    case "$1" in
        --binary) [ "$#" -ge 2 ] || usage; binary=$2; shift 2 ;;
        --version) [ "$#" -ge 2 ] || usage; version=$2; shift 2 ;;
        --source-commit) [ "$#" -ge 2 ] || usage; source_commit=$2; shift 2 ;;
        --output) [ "$#" -ge 2 ] || usage; output=$2; shift 2 ;;
        --output-dir) [ "$#" -ge 2 ] || usage; output_dir=$2; shift 2 ;;
        --architecture) [ "$#" -ge 2 ] || usage; architecture=$2; shift 2 ;;
        --legal-bundle) [ "$#" -ge 2 ] || usage; legal_bundle=$2; shift 2 ;;
        --flavour) [ "$#" -ge 2 ] || usage; flavour=$2; shift 2 ;;
        --commit-count) [ "$#" -ge 2 ] || usage; commit_count=$2; shift 2 ;;
        *) usage ;;
    esac
done

[ -n "$binary" ] && [ -n "$version" ] && [ -n "$source_commit" ] \
    && [ -n "$output$output_dir" ] && [ -n "$legal_bundle" ] || usage
[ -z "$output" ] || [ -z "$output_dir" ] || usage
source_date_epoch=${SOURCE_DATE_EPOCH-}
case "$source_date_epoch" in
    ''|*[!0-9]*)
        echo "SOURCE_DATE_EPOCH must be an explicit Unix timestamp" >&2
        exit 65
        ;;
esac
[ "${#source_date_epoch}" -le 10 ] \
    || { echo "SOURCE_DATE_EPOCH must be an explicit Unix timestamp" >&2; exit 65; }
export SOURCE_DATE_EPOCH=$source_date_epoch
regular_binary_path() {
    input=$1
    label=$2
    [ -f "$input" ] && [ ! -L "$input" ] \
        || { echo "$label is not a regular file" >&2; exit 65; }
    input_directory=$(CDPATH='' cd -- "$(dirname -- "$input")" && pwd)
    printf '%s/%s\n' "$input_directory" "$(basename -- "$input")"
}
require_hub_version() {
    version_binary=$1
    expected_version=$2
    version_output=$(
        version_status=0
        "$version_binary" --version 2>&1 || version_status=$?
        printf '%s' "__TESATLAS_HUB_VERSION_STATUS_${version_status}__"
    )
    expected_output=$(printf 'tesatlas-hub %s\n%s' \
        "$expected_version" '__TESATLAS_HUB_VERSION_STATUS_0__')
    [ "$version_output" = "$expected_output" ]
}
require_hub_source_commit() {
    source_binary=$1
    expected_commit=$2
    source_output=$(
        source_status=0
        "$source_binary" source 2>&1 || source_status=$?
        printf '%s' "__TESATLAS_HUB_SOURCE_STATUS_${source_status}__"
    )
    expected_output=$(printf '%s/tree/%s\n%s' \
        'https://github.com/magrathean-uk/tesatlas-hub' "$expected_commit" \
        '__TESATLAS_HUB_SOURCE_STATUS_0__')
    [ "$source_output" = "$expected_output" ]
}
binary=$(regular_binary_path "$binary" 'binary')
command -v readelf >/dev/null 2>&1 || {
    echo "readelf is required; install binutils" >&2
    exit 69
}
if [ -z "$architecture" ]; then
    architecture=$(dpkg --print-architecture)
fi
case "$architecture" in
    amd64)
        expected_machine='Advanced Micro Devices X86-64'
        expected_interpreters='/lib64/ld-linux-x86-64.so.2'
        ;;
    arm64)
        expected_machine='AArch64'
        expected_interpreters='/lib/ld-linux-aarch64.so.1'
        ;;
    *) echo "unsupported Debian architecture: $architecture" >&2; exit 65 ;;
esac
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
command -v python3 >/dev/null 2>&1 || {
    echo "python3 is required" >&2
    exit 69
}
legal_helper="$root/scripts/legal-bundle.py"
[ -f "$legal_helper" ] && [ ! -L "$legal_helper" ] \
    || { echo "dependency legal bundle verifier is missing or unsafe" >&2; exit 65; }
verify_legal_bundle() {
    python3 "$legal_helper" --repo "$root" --verify-dir "$legal_bundle"
}
verify_legal_bundle >/dev/null \
    || { echo "dependency legal bundle is invalid" >&2; exit 65; }
# grep matches line by line, so a value with a second line would pass on any one
# line: every field is checked as one line first.
is_one_line() {
    case $1 in
        *'
'*) return 1 ;;
    esac
}
is_one_line "$version" && printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' \
    || { echo "version must be semver with an optional prerelease" >&2; exit 65; }
is_one_line "$source_commit" && printf '%s\n' "$source_commit" | grep -Eq '^[0-9a-f]{40}$' \
    || { echo "source commit must be exactly 40 lowercase hexadecimal characters" >&2; exit 65; }
[ -x "$binary" ] || {
    echo "binary must be executable" >&2
    exit 65
}
require_hub_version "$binary" "$version" || {
    echo "binary version does not match package version" >&2
    exit 65
}
require_hub_source_commit "$binary" "$source_commit" || {
    echo "binary source identity does not match package source commit" >&2
    exit 65
}
# The Debian version carries the build's identity, so dpkg can tell two builds
# of one product version apart and a rollback is a real downgrade:
#   <upstream>-1+build<N>.<commit as letters>[.<flavour>]
# N is the number of commits reachable from the source commit, all parents
# (`git rev-list --count`). A merge commit has more ancestors than either of its
# parents, so on main, which is never rewritten, every build sorts above the
# builds of the commits it contains whatever the builder's clock says. Release
# packages are built from main; a build from any other branch is a test build
# and its order against builds of other branches is not promised. The whole
# commit follows the count, written as the letters a..p (0 is a, f is p) because
# dpkg compares a run of digits as a number, so 01a0 and 001a would be equal,
# while letters compare as written and keep the hash order. A flavour names a
# build with optional features compiled in (for example `sentry`, error
# reporting); it is letters only for the same reason and never shares a version
# with the stock build of the same commit. See packaging/README.md.
case "$flavour" in
    *[!a-z]*) flavour_ok=0 ;;
    *) flavour_ok=1 ;;
esac
if [ -n "$flavour" ] && { [ "$flavour_ok" != 1 ] || [ "${#flavour}" -gt 16 ]; }; then
    echo "flavour must be 1 to 16 lowercase letters (no digits)" >&2
    exit 65
fi
# In a git checkout that holds the source commit, the count is read from its
# history and a caller's number that disagrees is refused. A shallow checkout
# holds a truncated history and would give a smaller count than the real one, so
# it is refused unless the caller states the count. Without git history (a
# source archive) the caller states it too.
git_count=
if [ -e "$root/.git" ] && command -v git >/dev/null 2>&1; then
    if [ "$(git -C "$root" rev-parse --is-shallow-repository 2>/dev/null)" != false ]; then
        if [ -z "$commit_count" ]; then
            echo "this is a shallow git checkout: its history is cut short, so the commit count would be wrong. Run 'git fetch --unshallow' (or 'git fetch --depth=2147483647') and build again, or pass --commit-count N from a full clone" >&2
            exit 65
        fi
    elif git -C "$root" rev-parse --verify --quiet "$source_commit^{commit}" >/dev/null 2>&1; then
        git_count=$(git -C "$root" rev-list --count "$source_commit" 2>/dev/null) || git_count=
    fi
fi
if [ -n "$git_count" ]; then
    if [ -n "$commit_count" ] && [ "$commit_count" != "$git_count" ]; then
        echo "commit count does not match the history of $source_commit ($git_count commits)" >&2
        exit 65
    fi
    commit_count=$git_count
fi
is_one_line "$commit_count" && printf '%s\n' "$commit_count" | grep -Eq '^[1-9][0-9]{0,8}$' \
    || { echo "commit count must be the number of commits reachable from the source commit (a positive number without leading zeros, 9 digits at most); pass --commit-count when git history is unavailable" >&2; exit 65; }
commit_code=$(printf '%s' "$source_commit" | tr '0123456789abcdef' 'abcdefghijklmnop')
build_identity="build$commit_count.$commit_code"
[ -z "$flavour" ] || build_identity="$build_identity.$flavour"
case "$version" in
    *-*) debian_version=${version%%-*}\~${version#*-}-1+$build_identity ;;
    *) debian_version=$version-1+$build_identity ;;
esac
# Named from the whole version, the package of one build never replaces the
# file of another that is kept for a rollback.
[ -z "$output_dir" ] || output="$output_dir/tesatlas-hub_${debian_version}_${architecture}.deb"
elf_header_field() {
    elf_binary=$1
    elf_field=$2
    LC_ALL=C readelf -h "$elf_binary" 2>/dev/null | awk -F: -v field="$elf_field" '
        {
            key = $1
            sub(/^[[:space:]]+/, "", key)
            sub(/[[:space:]]+$/, "", key)
            if (key == field) {
                value = $2
                sub(/^[[:space:]]+/, "", value)
                sub(/[[:space:]]+$/, "", value)
                print value
                exit
            }
        }
    '
}

validate_elf_binary() {
    elf_binary=$1
    elf_label=$2
    actual_class=$(elf_header_field "$elf_binary" 'Class')
    actual_data=$(elf_header_field "$elf_binary" 'Data')
    actual_os_abi=$(elf_header_field "$elf_binary" 'OS/ABI')
    actual_machine=$(elf_header_field "$elf_binary" 'Machine')
    actual_type=$(elf_header_field "$elf_binary" 'Type')
    [ "$actual_class" = 'ELF64' ] || {
        echo "$elf_label ELF class is ${actual_class:-unknown}, expected ELF64" >&2
        exit 65
    }
    [ "$actual_data" = "2's complement, little endian" ] || {
        echo "$elf_label ELF byte order is ${actual_data:-unknown}, expected little endian" >&2
        exit 65
    }
    case "$actual_os_abi" in
        'UNIX - System V'|'UNIX - GNU') ;;
        *) echo "$elf_label OS ABI is ${actual_os_abi:-unknown}, expected UNIX - System V or UNIX - GNU" >&2; exit 65 ;;
    esac
    [ "$actual_machine" = "$expected_machine" ] || {
        echo "$elf_label machine is ${actual_machine:-unknown}, expected $expected_machine for $architecture" >&2
        exit 65
    }
    case "$actual_type" in
        'EXEC (Executable file)'|'DYN (Position-Independent Executable file)') ;;
        *) echo "$elf_label ELF type is ${actual_type:-unknown}, expected an executable" >&2; exit 65 ;;
    esac

    actual_interpreter=$(LC_ALL=C readelf -l "$elf_binary" 2>/dev/null | awk '
    /Requesting program interpreter:/ {
        value = $0
        sub(/^.*Requesting program interpreter: /, "", value)
        sub(/\].*$/, "", value)
        print value
        exit
    }
')
    validated_binary_is_dynamic=false
    if [ -n "$actual_interpreter" ]; then
        validated_binary_is_dynamic=true
        interpreter_ok=false
        for expected_interpreter in $expected_interpreters; do
            if [ "$actual_interpreter" = "$expected_interpreter" ]; then
                interpreter_ok=true
                break
            fi
        done
        [ "$interpreter_ok" = true ] || {
            echo "$elf_label interpreter is $actual_interpreter, unsupported for $architecture" >&2
            exit 65
        }
    elif LC_ALL=C readelf -d "$elf_binary" 2>/dev/null | awk '/\(NEEDED\)/ { found = 1 } END { exit !found }'; then
        validated_binary_is_dynamic=true
        echo "$elf_label is dynamic but has no program interpreter" >&2
        exit 65
    fi
}

validate_elf_binary "$binary" 'binary'
binary_is_dynamic=$validated_binary_is_dynamic

stage=
output_stage=
cleanup() {
    trap '' HUP INT TERM
    [ -z "$stage" ] || find "$stage" -depth -delete
    [ -z "$output_stage" ] || find "$output_stage" -depth -delete
}
# A signal must end the build. A handler that only cleans up returns to the
# script, which would then package whatever it stages after the signal.
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
stage=$(mktemp -d "${TMPDIR:-/tmp}/tesatlas-hub-deb.XXXXXX")
package_root="$stage/debian/tesatlas-hub"

# Ship the binary stripped: the release build keeps its symbols, which is most
# of its size. Stripping is deterministic, so a reproducible build stays so.
# A foreign architecture needs its cross strip (binutils-aarch64-linux-gnu and
# binutils-x86-64-linux-gnu); STRIP overrides the choice.
strip_tool=${STRIP-}
if [ -z "$strip_tool" ]; then
    host_architecture=$(dpkg --print-architecture 2>/dev/null || true)
    if [ "$architecture" = "$host_architecture" ]; then
        strip_tool='strip'
    else
        case "$architecture" in
            amd64) strip_tool=x86_64-linux-gnu-strip ;;
            arm64) strip_tool=aarch64-linux-gnu-strip ;;
        esac
    fi
fi
command -v "$strip_tool" >/dev/null 2>&1 || {
    echo "$strip_tool is required to strip the $architecture binary; install binutils (or the cross binutils for that architecture)" >&2
    exit 69
}
install -D -m 0755 "$binary" "$package_root/usr/bin/tesatlas-hub"
"$strip_tool" --strip-unneeded "$package_root/usr/bin/tesatlas-hub"
require_hub_version "$package_root/usr/bin/tesatlas-hub" "$version" || {
    echo "stripped binary version does not match package version" >&2
    exit 65
}
require_hub_source_commit "$package_root/usr/bin/tesatlas-hub" "$source_commit" || {
    echo "stripped binary source identity does not match package source commit" >&2
    exit 65
}
mkdir -p "$stage/debian"
printf '%s\n' \
    'Source: tesatlas-hub' \
    'Section: utils' \
    'Priority: optional' \
    'Maintainer: György Bolyki <contact@magrathean.uk>' \
    '' \
    'Package: tesatlas-hub' \
    "Architecture: $architecture" \
    'Description: Self-hosted multi-car vehicle telemetry hub' > "$stage/debian/control"
runtime_dependencies=
if [ "$binary_is_dynamic" = true ]; then
    command -v dpkg-shlibdeps >/dev/null 2>&1 || {
        echo "dpkg-shlibdeps is required for dynamic binaries; install dpkg-dev" >&2
        exit 69
    }
    set -- -O -e "debian/tesatlas-hub/usr/bin/tesatlas-hub"
    if ! shlib_substvars=$(CDPATH='' cd -- "$stage" && dpkg-shlibdeps "$@"); then
        echo "failed to determine shared-library dependencies" >&2
        exit 65
    fi
    runtime_dependencies=$(printf '%s\n' "$shlib_substvars" | awk '
        /^shlibs:Depends=/ {
            if (found) {
                invalid = 1
                next
            }
            found = 1
            sub(/^shlibs:Depends=/, "")
            dependencies = $0
        }
        END {
            if (!found || invalid) {
                exit 1
            }
            print dependencies
        }
') || {
        echo "dpkg-shlibdeps returned invalid dependency output" >&2
        exit 65
    }
fi
runtime_dependency_suffix=
if [ -n "$runtime_dependencies" ]; then
    runtime_dependency_suffix=", $runtime_dependencies"
fi
escaped_runtime_dependency_suffix=$(printf '%s' "$runtime_dependency_suffix" | sed 's/[&|\\]/\\&/g')

install -D -m 0644 "$root/packaging/linux/tesatlas-hub.service" \
    "$package_root/usr/lib/systemd/system/tesatlas-hub.service"
for check_unit in tesatlas-recording-check.service tesatlas-recording-check.timer; do
    install -D -m 0644 "$root/packaging/linux/$check_unit" \
        "$package_root/usr/lib/systemd/system/$check_unit"
done
install -D -m 0644 "$root/packaging/linux/config.toml" \
    "$package_root/etc/tesatlas-hub/config.toml"
install -D -m 0644 "$root/packaging/linux/config.history-only.example.toml" \
    "$package_root/usr/share/doc/tesatlas-hub/config.history-only.example.toml"
install -D -m 0644 "$root/packaging/linux/config.address-lookup.example.toml" \
    "$package_root/usr/share/doc/tesatlas-hub/config.address-lookup.example.toml"
install -D -m 0644 "$root/LICENSE" "$package_root/usr/share/doc/tesatlas-hub/copyright"
install -D -m 0644 "$root/NOTICE" "$package_root/usr/share/doc/tesatlas-hub/NOTICE"
install -D -m 0644 "$root/docs/legal/third-party-notices.md" \
    "$package_root/usr/share/doc/tesatlas-hub/THIRD_PARTY_NOTICES.md"
install -D -m 0644 "$root/docs/legal/provenance.md" \
    "$package_root/usr/share/doc/tesatlas-hub/PROVENANCE.md"
install -D -m 0644 "$root/docs/legal/additional-terms.md" \
    "$package_root/usr/share/doc/tesatlas-hub/ADDITIONAL_TERMS.md"
install -D -m 0644 "$root/docs/legal/source-availability.md" \
    "$package_root/usr/share/doc/tesatlas-hub/SOURCE_AVAILABILITY.md"
install -D -m 0644 "$root/docs/releases/verification.md" \
    "$package_root/usr/share/doc/tesatlas-hub/RELEASE_VERIFICATION.md"
dependency_legal="$package_root/usr/share/doc/tesatlas-hub/dependency-legal"
mkdir -p "$dependency_legal"
chmod 0755 "$dependency_legal"
for legal_component in RUST_THIRD_PARTY_NOTICES.generated.md \
    rust-dependency-inventory.json rust-sbom.spdx.json legal-bundle-manifest.json; do
    install -m 0644 "$legal_bundle/$legal_component" "$dependency_legal/$legal_component"
done
verify_legal_bundle >/dev/null \
    || { echo "dependency legal bundle changed while packaging" >&2; exit 65; }
for legal_component in "$legal_bundle"/*; do
    component_name=$(basename -- "$legal_component")
    cmp "$legal_component" "$dependency_legal/$component_name" >/dev/null \
        || { echo "staged dependency legal component changed: $component_name" >&2; exit 65; }
done
install -D -m 0755 "$root/packaging/linux/preinst" "$package_root/DEBIAN/preinst"
install -D -m 0755 "$root/packaging/linux/postinst" "$package_root/DEBIAN/postinst"
# postinst refuses to configure a program built from another commit.
sed "s/@SOURCE_COMMIT@/$source_commit/g" "$root/packaging/linux/postinst" \
    > "$package_root/DEBIAN/postinst"
install -D -m 0755 "$root/packaging/linux/prerm" "$package_root/DEBIAN/prerm"
install -D -m 0755 "$root/packaging/linux/postrm" "$package_root/DEBIAN/postrm"
sed \
    -e "s/@VERSION@/$debian_version/g" \
    -e "s/@ARCHITECTURE@/$architecture/g" \
    -e "s|@RUNTIME_DEPENDS@|$escaped_runtime_dependency_suffix|g" \
    "$root/packaging/linux/control.in" > "$package_root/DEBIAN/control"
printf '%s\n' '/etc/tesatlas-hub/config.toml' > "$package_root/DEBIAN/conffiles"

# dpkg-deb empties its output file before it writes, so an interrupted build
# would destroy an earlier package of that name. Build beside the output, on the
# same filesystem, and move the finished file into place.
[ ! -d "$output" ] || output="$output/tesatlas-hub_${debian_version}_${architecture}.deb"
# Moving into place would replace a device or a pipe with the package.
if [ -e "$output" ] && [ ! -f "$output" ]; then
    echo "output exists and is not a regular file: $output" >&2
    exit 65
fi
output_parent=$(dirname -- "$output")
mkdir -p "$output_parent"
output_stage=$(mktemp -d "$output_parent/.tesatlas-hub-deb.XXXXXX")
dpkg-deb --root-owner-group --build "$package_root" "$output_stage/package.deb"
mv -f "$output_stage/package.deb" "$output"
echo "built $output"
