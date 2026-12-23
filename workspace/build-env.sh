#!/usr/bin/env bash

if [ -z "${DEV_ENV_LOADED:-}" ] && [ -r "$HOME/dev/machine/env.zsh" ]; then
    . "$HOME/dev/machine/env.zsh" || { return 1 2>/dev/null || exit 1; }
fi
if [ -z "${DEVCACHE:-}" ] || [ -z "${CARGO_HOME:-}" ] || [ -z "${RUSTUP_HOME:-}" ] || [ "$CARGO_HOME" = "$HOME/.cargo" ] || [ "$RUSTUP_HOME" = "$HOME/.rustup" ]; then
    echo "build-env.sh: load ~/dev/machine/env.zsh and run dev-env-check; routed cache and Rust homes are required." >&2
    return 1 2>/dev/null || exit 1
fi

__owner_source_root="$HOME/dev/source"
__owner_pwd="${PWD:-$__owner_source_root}"
__owner_repo_root="$(git -C "$__owner_pwd" rev-parse --show-toplevel 2>/dev/null || printf '%s' "$__owner_pwd")"
__owner_repo_base="${__owner_repo_root##*/}"
__owner_repo_name="$(printf '%s' "$__owner_repo_base" | tr -c '[:alnum:]_.-' '-')"

export OWNER_SOURCE_ROOT="${OWNER_SOURCE_ROOT:-$__owner_source_root}"
export OWNER_DEV_LIBS="${OWNER_DEV_LIBS:-$DEVCACHE/library}"
export XCODE_DERIVED_DATA_PATH="${XCODE_DERIVED_DATA_PATH:-$OWNER_DEV_LIBS/derived-data/$__owner_repo_name}"
export SWIFTPM_SHARED_CACHE="${SWIFTPM_SHARED_CACHE:-$OWNER_DEV_LIBS/swiftpm}"

# The App's xcframework scripts lock and read one Rust target directory. Keep it
# outside the source tree (owner decision 2026-09-25). Other repos leave
# CARGO_TARGET_DIR unset so clean-development routes their output.
if [[ -z "${CARGO_TARGET_DIR:-}" && -f "$__owner_repo_root/teslatlas-core/Cargo.toml" ]]; then
    export CARGO_TARGET_DIR="${TESLATLAS_APP_TARGET_DIR:-$OWNER_DEV_LIBS/teslatlas-app-target}"
fi

if [[ -f "$__owner_repo_root/teslatlas-core/Cargo.toml" ]]; then
    if [[ -z "${DEVELOPER_DIR:-}" && -d /Applications/Xcode.app/Contents/Developer ]]; then
        export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
    fi
    export IOS_DEPLOYMENT_TARGET="${IOS_DEPLOYMENT_TARGET:-26.0}"
    __teslatlas_ios_deployment_major="${IOS_DEPLOYMENT_TARGET%%.*}"
    if [[ ! "$__teslatlas_ios_deployment_major" =~ ^[0-9]+$ ]] || (( __teslatlas_ios_deployment_major < 26 )); then
        export IOS_DEPLOYMENT_TARGET="26.0"
    fi
    export TESLATLAS_REUSABLE_IOS27_SIMULATOR_ID="${TESLATLAS_REUSABLE_IOS27_SIMULATOR_ID:-1E048186-AC03-4295-B764-E226FDE44AD2}"
    # The pinned simulator may have been deleted; fall back to any available plain "iPhone 17".
    if ! xcrun simctl list devices available 2>/dev/null | grep -q "$TESLATLAS_REUSABLE_IOS27_SIMULATOR_ID"; then
        __owner_sim="$(xcrun simctl list devices available 2>/dev/null | grep -E "^[[:space:]]*iPhone 17 \(" | head -1 | sed -E 's/.*\(([0-9A-F-]{36})\).*/\1/' || true)"
        if [[ -n "$__owner_sim" ]]; then
            export TESLATLAS_REUSABLE_IOS27_SIMULATOR_ID="$__owner_sim"
        fi
        unset __owner_sim
    fi
    if [[ -z "${TESLATLAS_SWIFT_TEST_DEVICE_ID:-}" ]]; then
        export TESLATLAS_SWIFT_TEST_DEVICE_ID="$TESLATLAS_REUSABLE_IOS27_SIMULATOR_ID"
    fi
    if [[ -n "${TESLATLAS_SWIFT_TEST_DEVICE_ID:-}" ]]; then
        export TESLATLAS_SWIFT_TEST_DESTINATION="${TESLATLAS_SWIFT_TEST_DESTINATION:-platform=iOS Simulator,id=$TESLATLAS_SWIFT_TEST_DEVICE_ID}"
    fi
    export TESLATLAS_XCODE_TEST_REUSE_SIM_FLAGS="${TESLATLAS_XCODE_TEST_REUSE_SIM_FLAGS:--parallel-testing-enabled NO -maximum-concurrent-test-simulator-destinations 1}"
    # DEC-160: the renamed App scripts read the new names; export both until the workspace rename (M08-T14).
    export TESATLAS_REUSABLE_IOS27_SIMULATOR_ID="${TESLATLAS_REUSABLE_IOS27_SIMULATOR_ID:-}"
    export TESATLAS_SWIFT_TEST_DEVICE_ID="${TESLATLAS_SWIFT_TEST_DEVICE_ID:-}"
    export TESATLAS_SWIFT_TEST_DESTINATION="${TESLATLAS_SWIFT_TEST_DESTINATION:-}"
    export TESATLAS_XCODE_TEST_REUSE_SIM_FLAGS="${TESLATLAS_XCODE_TEST_REUSE_SIM_FLAGS:-}"

    # Teslatlas pins Rust in rust-toolchain.toml. Homebrew's cargo/rustc can
    # carry a different LLVM patch even when the Rust release number matches,
    # which invalidates PGO and weakens parity between tests and framework
    # builds. Put the exact rustup-selected toolchain first for this repo only.
    if command -v rustup >/dev/null 2>&1; then
        __teslatlas_rustc="$(rustup which rustc 2>/dev/null || true)"
        if [[ -n "$__teslatlas_rustc" && -x "$__teslatlas_rustc" ]]; then
            __teslatlas_rust_bin="${__teslatlas_rustc%/*}"
            case ":$PATH:" in
                *":$__teslatlas_rust_bin:"*) ;;
                *) export PATH="$__teslatlas_rust_bin:$PATH" ;;
            esac
            # PATH order is enough; do not export RUSTC/CARGO, which the App's
            # sanitized release/build shell refuses.
            unset RUSTC CARGO
        fi
    fi

    xcodebuild() {
        local has_test=0
        local has_sim_action=0
        local has_parallel=0
        local has_max_sim=0
        local has_destination=0
        local arg
        for arg in "$@"; do
            [[ "$arg" == "test" ]] && has_test=1
            [[ "$arg" == "test" || "$arg" == "build" || "$arg" == "build-for-testing" || "$arg" == "test-without-building" ]] && has_sim_action=1
            [[ "$arg" == "-parallel-testing-enabled" ]] && has_parallel=1
            [[ "$arg" == "-maximum-concurrent-test-simulator-destinations" ]] && has_max_sim=1
            [[ "$arg" == "-destination" ]] && has_destination=1
        done
        if [[ "$has_sim_action" == "1" ]]; then
            local extra=()
            if [[ "$has_destination" == "0" && -n "${TESLATLAS_SWIFT_TEST_DESTINATION:-}" ]]; then
                extra+=("-destination" "$TESLATLAS_SWIFT_TEST_DESTINATION")
            fi
            [[ "$has_parallel" == "0" ]] && extra+=("-parallel-testing-enabled" "NO")
            [[ "$has_max_sim" == "0" ]] && extra+=("-maximum-concurrent-test-simulator-destinations" "1")
            env -u RUSTC -u CARGO xcodebuild "$@" "${extra[@]}"
        else
            env -u RUSTC -u CARGO xcodebuild "$@"
        fi
    }
fi

# Check effective destinations even when a caller retained an active session.
# A missing external volume must fail before mkdir can recreate its mountpoint.
__teslatlas_output_ready() {
    case "$1" in
        /*) ;;
        *) echo "build-env.sh: output path must be absolute: $1" >&2; return 1 ;;
    esac
    __teslatlas_output_parent="$1"
    while [ ! -e "$__teslatlas_output_parent" ]; do
        __teslatlas_output_parent="${__teslatlas_output_parent%/*}"
        [ -n "$__teslatlas_output_parent" ] || __teslatlas_output_parent=/
    done
    [ -d "$__teslatlas_output_parent" ] && [ -w "$__teslatlas_output_parent" ] && [ -x "$__teslatlas_output_parent" ] || {
        echo "build-env.sh: output ancestor is not writable: $__teslatlas_output_parent" >&2
        return 1
    }
    case "$1" in
        /Volumes/*)
            __teslatlas_output_volume="${1#/Volumes/}"
            __teslatlas_output_volume="/Volumes/${__teslatlas_output_volume%%/*}"
            /sbin/mount | /usr/bin/awk -v target="$__teslatlas_output_volume" 'index($0, " on " target " (") { found=1 } END { exit !found }' || {
                echo "build-env.sh: external output volume is not mounted: $__teslatlas_output_volume" >&2
                return 1
            }
            __teslatlas_volume_device="$(/usr/bin/stat -L -f %d "$__teslatlas_output_volume")" || return 1
            __teslatlas_parent_device="$(/usr/bin/stat -L -f %d "$__teslatlas_output_parent")" || return 1
            [ "$__teslatlas_parent_device" = "$__teslatlas_volume_device" ] || {
                echo "build-env.sh: external output resolves outside its volume: $1" >&2
                return 1
            }
            ;;
    esac
}
for __teslatlas_output in "$DEVCACHE" "$OWNER_DEV_LIBS" "$XCODE_DERIVED_DATA_PATH" "$SWIFTPM_SHARED_CACHE" "${CLANG_MODULE_CACHE_PATH:-}" "${CARGO_TARGET_DIR:-}"; do
    [ -z "$__teslatlas_output" ] || __teslatlas_output_ready "$__teslatlas_output" || { return 1 2>/dev/null || exit 1; }
done
mkdir -p "$XCODE_DERIVED_DATA_PATH" "$SWIFTPM_SHARED_CACHE" "$OWNER_DEV_LIBS" || { return 1 2>/dev/null || exit 1; }
unset -f __teslatlas_output_ready
unset __teslatlas_output __teslatlas_output_parent __teslatlas_output_volume __teslatlas_volume_device __teslatlas_parent_device
unset __owner_source_root __owner_pwd __owner_repo_root __owner_repo_base __owner_repo_name __teslatlas_ios_deployment_major __teslatlas_rustc __teslatlas_rust_bin
