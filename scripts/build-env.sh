#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only
# Settings for Hub builds, sourced by scripts/gate.sh.
# It pins the Rust toolchain and limits build parallelism, and needs only a rustup installation.
# Cargo writes to the checkout's git-ignored target/, since nothing here sets CARGO_TARGET_DIR.
# The caller's values win. The gate sources this file from a plain sh, so keep it POSIX.
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.101.0}"
export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}"
# The Mac stays usable while the Hub builds and tests: few compile jobs and few test threads.
# The gate also runs each check at a low scheduling priority.
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}"
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-3}"
# Internal-mode sessions (external volume absent): line tables only, which
# keeps file:line backtraces and roughly halves target size.
if [ "${CLEAN_DEV_MODE:-}" = internal ]; then
    export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-line-tables-only}"
    export CARGO_PROFILE_TEST_DEBUG="${CARGO_PROFILE_TEST_DEBUG:-line-tables-only}"
fi
# rustup proxies first so `cargo` honours RUSTUP_TOOLCHAIN (Homebrew's plain
# cargo would not); cargo-audit/cargo-deny live in CARGO_HOME/bin.
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
