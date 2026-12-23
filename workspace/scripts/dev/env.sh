#!/bin/bash
# Source this file through run.sh for Teslatlas development commands.
# Package caches and scratch are routed by ~/dev/machine/env.zsh
# (clean-development 0.6.0); Cargo writes to each product's git-ignored target/
# (declared in its .clean-development.json buildDirs), since nothing here sets
# CARGO_TARGET_DIR. This file pins toolchains, sets build parallelism and keeps
# persistent lab state and locks under TESLATLAS_LAB.
if [ -z "${DEV_ENV_LOADED:-}" ] && [ -r "$HOME/dev/machine/env.zsh" ]; then
    . "$HOME/dev/machine/env.zsh" || return 1
fi
if [ -z "${CARGO_HOME:-}" ] || [ -z "${RUSTUP_HOME:-}" ] || [ -z "${CLEAN_DEVELOPMENT_SCRATCH_ROOT:-}" ]; then
    echo "Load ~/dev/machine/env.zsh before using the Teslatlas command wrapper." >&2
    return 1
fi
TESLATLAS_LAB="${TESLATLAS_LAB:-${DEVLAB:?Load ~/dev/machine/env.zsh}/teslatlas-v7}"
export TESLATLAS_LAB
export CLEAN_DEVELOPMENT="${CLEAN_DEVELOPMENT:-${DEVMACHINE:-$HOME/dev/machine}/bin/clean-development}"
export CARGO_HOME RUSTUP_HOME
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.98.1}"
export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}"
# Owner's Mac stays usable while the Hub builds and tests (owner, 2026-10-22): few compile jobs,
# few test threads, and (in run.sh) cargo at low scheduling priority. Caller values win.
_j=3
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-$_j}"
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-$_j}"
# Internal-mode sessions (external volume absent): line tables only, which
# keeps file:line backtraces and roughly halves target size. Caller values win.
if [ "${CLEAN_DEV_MODE:-}" = internal ]; then
    export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-line-tables-only}"
    export CARGO_PROFILE_TEST_DEBUG="${CARGO_PROFILE_TEST_DEBUG:-line-tables-only}"
fi
export TMPDIR="${TMPDIR:-$CLEAN_DEVELOPMENT_SCRATCH_ROOT/tmp}"
export TART_NO_AUTO_PRUNE=1
# rustup proxies first so `cargo` honours RUSTUP_TOOLCHAIN (Homebrew's plain
# cargo would not); cargo-audit/cargo-deny live in CARGO_HOME/bin.
export PATH="$CARGO_HOME/bin:$PATH"
