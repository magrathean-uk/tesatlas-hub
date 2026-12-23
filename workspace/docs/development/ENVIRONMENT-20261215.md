> Historical environment from 15 December 2026. See the [current guide](ENVIRONMENT.md) for active work.

# Development environment

The workspace holds two repositories, the public hub and the private App. The hub carries seven package directories: `compute/`, `protocol/` and `sdk-typescript/` (active), `home-assistant/` (parked, kept working) and `edge/`, `sdk-swift/` and `viewer/` (retired with source preserved, not built by the hub gates). The seven old checkouts (`teslatlas-compute`, `teslatlas-edge`, `teslatlas-home-assistant`, `teslatlas-protocol`, `teslatlas-sdk-swift`, `teslatlas-sdk-typescript`, `teslatlas-viewer`) are archived stale copies and must not be edited.

Operating guidance for the existing workspace: script behaviour and owner constraints, not a live inventory. The first master plan, which is [private](../../.plan/archive/README.md), holds ownership, runtime identities and evidence; recheck processes, disk space and artefact identity before using them.

## Product commands

Run commands from the workspace root through the wrapper:

```sh
scripts/dev/run.sh hub cargo check
```

`run.sh` accepts four products: `hub` (the `hub/` Cargo workspace root), `hub-protocol` (`hub/protocol`), `hub-sdk-typescript` (`hub/sdk-typescript`) and `hub-home-assistant` (`hub/home-assistant`). `hub/` is a Cargo workspace since 2026-10-08, so the Compute crate runs as `scripts/dev/run.sh hub cargo test -p teslatlas-compute`; Protocol and the TypeScript client have their own product names. The old sibling names `teslatlas-compute`, `teslatlas-protocol`, `teslatlas-sdk-typescript` and `teslatlas-home-assistant` are archived stale copies and are rejected with exit status 2 and a message naming the replacement; `teslatlas-edge`, `teslatlas-sdk-swift` and `teslatlas-viewer` are retired or excluded and rejected the same way with a pointer to `hub/edge`, `hub/sdk-swift` and `hub/viewer`; App is excluded. The wrapper changes into the product's directory, sources `scripts/dev/env.sh`, loads `~/dev/machine/env.zsh` when needed, preserves routed homes and explicit caller overrides, selects rustup 1.98.1 and runs the command directly at nice 12 (clean-development 0.7.0 retired its `run` shim, which added no policy). Cache and scratch routing comes from `~/dev/machine/env.zsh`, which `env.sh` loads; Cargo writes to the product's git-ignored `target/`. Do not export Cargo, npm or uv cache paths or `CARGO_TARGET_DIR` around the wrapper: a value the caller sets overrides the routed one.

For `hub-sdk-typescript`, the wrapper reads `.node-version` and selects the matching Node under `~/dev/machine/toolchains/node-pinned/vVERSION/bin` (internal pinned copy; the shared `~/dev/machine/toolchains/node` is auto-updated and its npm drifts from the SDK `devEngines` pin), including its npm; it fails when that toolchain is unavailable. Clean Development routes npm's cache; `node_modules` and `dist` stay in `hub/sdk-typescript` as the git-ignored `depDirs` and `buildDirs` declared in `hub/.clean-development.json`.

Clean writers keep sanitised Hub checkouts under `$CLEAN_DEV_WORK/worktrees/teslatlas-hub/<task>`, which the lab's `run-mirror.sh` does not admit (it accepts only `$TESLATLAS_LAB/*` and `$DEVCACHE/teslatlas-mirrors/*`). Run them with `scripts/dev/run-worktree.sh HUB_DIR COMMAND [ARG ...]`. It sources `env.sh`, then refuses with exit 2 unless `CLEAN_DEV_MODE` is `external`, `HUB_DIR` is an absolute path whose real path lies inside that root with no `..` or symlinked components, it holds a regular `Cargo.toml` (or, for the `home-assistant/` directory of a hub worktree, a regular `pyproject.toml`) and a schema 2 `.clean-development.json`, and both the worktree and the Cargo target (a caller's `CARGO_TARGET_DIR`, otherwise `HUB_DIR/target`) sit on the mounted external lab device rather than the home disk or a leftover mount point. It sets or unsets no routing or cache variable; the only thing it may create is an absent `HUB_DIR/target`, seeded once from the Hub dependency template (see Hub build cache), then it changes into `HUB_DIR` and runs the command directly at nice 12. The caller applies the heavy-build lock, guarded run and memory watchdog separately.

App commands (`source ../build-env.sh`, `scripts/dev/test-app-swift.sh`) are documented in `app/AGENTS.md`.

## Build storage and lock

| Work | Destination |
| --- | --- |
| Hub, Protocol, Compute, TypeScript client and HA managed output | each checkout's git-ignored build directories as declared in its `.clean-development.json` (clean-development 0.6.0 reports no `buildRoot`; the Hub's Cargo target is `hub/target`) |
| App Rust slices | `$OWNER_DEV_LIBS/teslatlas-app-target`, unless an explicit target overrides it |
| App Xcode derived data | `$XCODE_DERIVED_DATA_PATH` (the selected cache root's `builds/DerivedData`, pruned after 14 idle days in external mode and 24 idle hours in internal mode) |
| Shared SwiftPM cache | `$SWIFTPM_SHARED_CACHE` (the selected cache root's `deps/swiftpm`) |
| Hub task worktrees (`$CLEAN_DEV_WORK/worktrees/hub/<task>`) run through `run-worktree.sh` | each worktree's own `target/`, seeded once from the dependency template `$CLEAN_DEVELOPMENT_BUILD_ROOT/cargo-deps-template-hub` (see Hub build cache) |
| Rust toolchain | `~/dev/machine/toolchains/rust` |

Machine preferences live in `~/dev/machine/storage.conf`; clean-development 0.6.0 manages the selected cache root's `deps/` (including `deps/library`), `builds/` (including `builds/DerivedData`), `scratch/` and `trash/` children; `AGENTS.md` describes the routing. Private acceptance evidence and persistent lab state are not managed build cache.

Product build output stays in each checkout's git-ignored build directories declared in its `.clean-development.json` (for the Hub, `target` and `sdk-typescript/dist`); throwaway output goes to `$CLEAN_DEV_BUILDS`; nothing else in a product tree. Keep at least 30 GiB free. Run heavy builds and VM installations through the lock wrapper:

```sh
scripts/dev/with-heavy-build-lock.sh scripts/dev/run.sh hub cargo build --release
```

The wrapper uses a non-blocking `fcntl.flock`, records owner and PID while held and exits 75 if busy; the file's existence is not evidence that the lock is held. It waits for the child with standard input disconnected. Passing `xcodebuild` directly through it bypasses the shell function from `build-env.sh`; follow `app/AGENTS.md` for App builds and tests.

## Hub build cache

Each Hub task worktree builds in its own `target/` again. TOOL-BUILD-01 had pointed every worktree at one shared target, `$CLEAN_DEVELOPMENT_BUILD_ROOT/cargo-target-hub`; that was unsafe (TOOL-BUILD-02, found in M02-T04). Cargo names a workspace member's artefacts without the worktree's absolute path and judges a path package fresh by file times, so once worktree B built after worktree A's last edit, A's next `cargo check`, `cargo test` or `cargo run` reused B's build of `teslatlas-hub` and reported on B's code. `scripts/dev/test-run-worktree.sh` reproduces this with tiny throwaway workspaces and fails against the 3b50bfa wrapper (`RUN_WORKTREE=<copy of that run-worktree.sh> scripts/dev/test-run-worktree.sh`).

What is shared and what is not:

- Not shared: everything of a path package, that is every workspace member (`teslatlas-hub`, `teslatlas-compute` and the rest) and any other path dependency: its fingerprints, dep-info, `deps/` outputs, build-script output, incremental data and the top-level binaries. These exist only in the worktree's own `target/` (or a caller's `CARGO_TARGET_DIR`).
- Shared, read-mostly: the dependency template `$CLEAN_DEVELOPMENT_BUILD_ROOT/cargo-deps-template-hub` (`/Volumes/4TB/machine/cache/builds/cargo-deps-template-hub` on this Mac; never the internal drive, never inside a repository or worktree). Its `tree/` holds only the `deps/`, `.fingerprint/` and `build/` entries of packages whose source is a registry or git (taken from `cargo metadata`); an entry whose name matches any path package name or target name is left out even if a registry package shares it, and the refresh re-checks the copied tree and refuses if one slipped in. `MANIFEST.json` records the source worktree, `Cargo.lock` hash, `rustc -V`, counts and the excluded path packages. Registry and git artefacts are safe to reuse because Cargo keys them by package id, version or git revision, features, profile and compiler in the file name hash, and treats their sources as immutable.
- Seeding: when `run-worktree.sh` runs a Hub Cargo worktree with no caller `CARGO_TARGET_DIR` and the worktree has no `target/` yet, it copies the template's `tree/` to `target/` once (APFS clone copy, an ordinary copy if cloning fails), via a staging directory under the template and an atomic rename. A worktree that already has `target/`, a missing template, a busy template (refresh in progress, waits up to 10 minutes) or a failed copy leaves `target/` as it is and Cargo builds the rest itself. Afterwards the worktree's target is its own; the template is never written by a build.
- Internal storage mode: `run-worktree.sh` refuses to run and `hub-deps-template.sh` refuses every command, so there is no template and no seeding; plain per-worktree targets only.
- A caller's explicit `CARGO_TARGET_DIR` wins, is never seeded and keeps the existing checks (absolute or worktree-relative, no `..`, on the lab device). `home-assistant/` runs, the main `hub/` checkout and `run.sh` are unchanged.
- Hub builds queue on one lock slot: `HEAVY_BUILD_SLOT=hub` does not fall over to the `app` slot, and a Hub build that finds `hub` busy exits 75 like any busy build (`scripts/dev/retry-lock.sh` waits and retries). `all` still takes both slots.

Refresh or clear the template only by explicit command (`scripts/dev/hub-deps-template.sh`), never automatically:

```sh
# Fill: build in a Hub worktree first (its own target/), then copy its registry/git artefacts.
HEAVY_BUILD_SLOT=hub scripts/dev/retry-lock.sh scripts/dev/with-heavy-build-lock.sh \
  scripts/dev/run-worktree.sh "$HUB_WT" cargo check --workspace --all-targets --locked
scripts/dev/hub-deps-template.sh refresh "$HUB_WT"   # replaces the template atomically
scripts/dev/hub-deps-template.sh status              # prints MANIFEST.json
scripts/dev/hub-deps-template.sh clear               # removes tree/ and MANIFEST.json
```

Refresh after `Cargo.lock` or the toolchain changes; a `cargo check` fills check metadata only, while refreshing from a worktree that ran `cargo test` also carries full dependency libraries. A stale template is harmless (Cargo rebuilds what does not match) and so is clearing it (new worktrees then build dependencies themselves). Refresh and clear wait for the template lock and exit 75 when it stays busy.

The old shared target `$CLEAN_DEVELOPMENT_BUILD_ROOT/cargo-target-hub` is no longer used by anything and can be removed while no build uses it. Cargo `target/` folders in old worktrees are not deleted by this change; the coordinator removes them separately.

## Lab and VMs

The lab is `$TESLATLAS_LAB`, normally `/Volumes/4TB/dev/lab/teslatlas-v7` (`$LAB_ROOT/teslatlas-v7`, routed by `~/dev/machine/env.zsh`; for <date-range> the travel block in `~/dev/machine/storage.conf` points `LAB_ROOT` at the internal copy `~/dev/machine/state/<travel-folder>/lab` after the SD card failed, and `return.sh` copies it back afterwards; `with-heavy-build-lock.sh` refuses a lab on internal storage); nothing in it enters Git; credentials stay private and are never printed. The VM farm is `/Volumes/4TB/dev/lab/VM` with its own `README.md` and the guarded `vm-tart` wrapper. `<lab-vm>` is the macOS 13 runtime-verification guest; `<lab-vm>` is the Linux guest for the lane that starts after the Mac Hub is complete. Build on the host and copy exact artefacts into guests over SSH; never install guest toolchains.

Hub source-run modes, the serve lifetime lock and the large-history CLI build are in `hub/AGENTS.md`. The Debian ARM64 cross-build recipe used on 2026-10-01 is kept at `$TESLATLAS_LAB/v7/notes/debian-arm64-crossbuild.md` for the Linux lane.
