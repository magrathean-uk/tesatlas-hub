# Development environment

Read the [handover](../../.plan/STATE.md) for the last verified revisions and the [plan](../../.plan/master-plan.md) for acceptance. Use [setup](BOOTSTRAP.md) for a new checkout. Check each repository independently. Older copies on the same machine can be on different branches or contain local work.

## Product commands

Use the chosen product’s current `AGENTS.md` and build guide. In the Hub, read [the source layout](../../../docs/architecture/source-layout.md) and [the build guide](../../../docs/guides/build-from-source.md) before making a change. Use its documented Cargo checks and targeted library tests. Confirm that the intended tests actually ran. Apply the product’s provenance check to staged path changes. For App work, select the private checkout and follow its current test entry point.

## Shared build scripts

**The scripts in `scripts/dev` are not supported at present.** They were written for the former workspace, with `app/` and `hub/` inside it, and `env.sh` stops unless the private file `~/dev/machine/env.zsh` has set up the shell. They were not adapted to their present place.

- **Hub checks and Rust builds:** use the commands in the Hub's `AGENTS.md` and [build guide](../../../docs/guides/build-from-source.md). They need none of these scripts.
- **Mac app:** `scripts/test-macos-appkit-focused.sh` in the repository root builds and tests it. `scripts/build-macos-app.sh` still asks for the former runner.
- **Debian ARM64 from a Mac:** the recipe that uses `cargo-zigbuild` has no supported runner and its tool setup is not in this repository. Build on an ARM64 Linux machine, or in a guest, until somebody restores the recipe.

## Build storage and lock

Use the Linux worker for Linux builds, services under test, temporary databases, tool downloads, caches and lab images. Use a new private work directory for each experiment. Keep separate targets for different revisions. Check available CPU, disk and memory before starting concurrent builds. Serialise competing writers. Remove only verified disposable work after retaining the revision, results and checksums.

## Hub build cache

Keep caches outside the repositories. Pin the toolchain, dependency lock, build mode and exact source for comparisons. Never mix source checkouts or previous build products when identifying a result.

## Lab and VMs

Use artificial cars and a loopback-only network for collection experiments. Keep credentials, accounts, routing and host-specific commands outside project documentation. Isolate the input, the observer and the products under test. Record OS, architecture, cgroup limits, competing work and any emulation. Compare matching service boundaries. Keep package construction, clean installations, device testing and live operation separate.

## Shared scripts

`scripts/dev` holds what is still used: `env.sh` (Rust toolchain and build limits), `run.sh` (runs a command in the Hub checkout you stand in and prints its commit), `with-heavy-build-lock.sh` (one heavy build at a time) with `retry-lock.sh`, and `merge-gate.sh` (the checks before a push). They need rustup and Python 3.

The [old wrapper guide](ENVIRONMENT-20261215.md) records a previous machine layout. Its commands and permissions are historical.
