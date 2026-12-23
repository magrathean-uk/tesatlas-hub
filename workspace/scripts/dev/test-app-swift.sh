#!/bin/bash
# One explicitly requested App test run on a receipted disposable simulator.
set -euo pipefail

source "$HOME/dev/machine/env.zsh"
dev_script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
dev_workspace="$(cd "$dev_script_dir/../.." && pwd)"
source "$dev_script_dir/env.sh"
export TESLATLAS_HEAVY_BUILD_LOCK="$TESLATLAS_LAB/locks/heavy-build"

# Use the reviewed local source CLI without updating runtime installation or
# global Xcode preferences.
dev_clean_source="${TESLATLAS_CLEAN_DEVELOPMENT_SOURCE:-$HOME/dev/source/clean-development}"
dev_clean_entry="$dev_clean_source/bin/clean-development.js"
[[ -f "$dev_clean_entry" ]] || {
  echo "Clean Development source CLI is unavailable: $dev_clean_entry" >&2
  exit 2
}
for dev_argument in "$@"; do
  case "$dev_argument" in
    --destination-id|-destination|-destination=*)
      echo "This runner selects its own disposable simulator; use ci-test-swift.sh directly for an explicitly reused device." >&2
      exit 2
      ;;
  esac
done

cd "$dev_workspace/app"
source ../build-env.sh
dev_rust_framework_output="$CARGO_TARGET_DIR/TeslatlasCore.xcframework"
# The App's sanitized Rust phase owns its pinned toolchain and rejects ambient
# Cargo job/toolchain overrides. Pass the external framework as a build setting.
dev_supervision_receipt="$TESLATLAS_LAB/runs/owned-swift-supervision-$$-$RANDOM.json"
# The supervisor's work budget: 30 minutes by default; the whole UI target
# needs more, up to the supervisor's own 3600 s cap.
dev_work_seconds="${TESLATLAS_SWIFT_WORK_SECONDS:-1800}"
case "$dev_work_seconds" in
  ''|*[!0-9]*) echo "TESLATLAS_SWIFT_WORK_SECONDS must be whole seconds, 1..3600" >&2; exit 2 ;;
esac
(( dev_work_seconds >= 1 && dev_work_seconds <= 3600 )) || {
  echo "TESLATLAS_SWIFT_WORK_SECONDS must be 1..3600" >&2
  exit 2
}
exec "$dev_script_dir/with-heavy-build-lock.sh" python3 "$dev_script_dir/supervise-command.py" \
  "$dev_work_seconds" "$dev_supervision_receipt" -- node "$dev_clean_entry" xcode test-run \
  --device-type com.apple.CoreSimulator.SimDeviceType.iPhone-17 \
  --runtime "${TESLATLAS_SWIFT_TEST_RUNTIME_ID:-com.apple.CoreSimulator.SimRuntime.iOS-27-0}" \
  --session skip -- env -u CARGO_BUILD_JOBS -u RUSTUP_TOOLCHAIN bash Scripts/ci-test-swift.sh "$@" \
  "TESLATLAS_RUST_FRAMEWORK_OUTPUT_DIR=$dev_rust_framework_output" \
  "TESATLAS_RUST_FRAMEWORK_OUTPUT_DIR=$dev_rust_framework_output"
