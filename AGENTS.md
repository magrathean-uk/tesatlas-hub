# Tesatlas Hub

The Hub is a Rust service with a native macOS control app. It reads an existing recorder's PostgreSQL database through a read-only role, can also read the car itself during a collection window, keeps a household's car history in SQLite, makes encrypted backups, and serves paired clients on the home network. It is distributed as source, for macOS, Debian and Docker, and it sends no vehicle commands. This repository is public. "The App" in this file means the separate, private client app, not the macOS control app.

## Layout

| Path | What it holds |
| --- | --- |
| `src/` | The service. `storage` (catalogue, backup, restore), `collection` (vehicle reads and windows), `import` (recorder history), `sync` (packs for the App), `api`, `auth`, `runtime`, `platform`, `application` (command line) |
| `macos/TesatlasHubApp` | The AppKit control app and its tests |
| `protocol/` | The public wire contract: schemas, profiles, fixtures, conformance cases |
| `compute/` | The map kernel shared with the App |
| `sdk-typescript/` | The Node client for the Hub's read API |
| `home-assistant/` | A read-only integration, parked, which must keep working |
| `packaging/`, `scripts/` | Debian, Docker and Mac packaging, and the repository checks |
| `docs/` | Guides, operations, architecture and release notes. `docs/development/v7` holds design records |
| `workspace/` | The programme's plans, decisions and shared documents; start with `workspace/README.md`. Not part of any build, check, package or release |

`docs/architecture/source-layout.md` maps the crates and modules. `compute`, `home-assistant`, `protocol` and `sdk-typescript` have their own `AGENTS.md`, which adds to this file.

## Commands

Run them from the repository root unless a row says otherwise. `docs/guides/build-from-source.md` lists the prerequisites.

| Purpose | Command |
| --- | --- |
| Compile | `cargo check --locked` |
| Lint | `cargo clippy --locked --all-targets -- -D warnings` |
| Focused Rust test | `cargo test --locked --lib TEST_FILTER` |
| Command-line tests | `cargo test --locked --bin tesatlas-hub TEST_FILTER` |
| Journeys | `cargo test --locked --test NAME`, with a file name from `tests/` |
| Compute | `cargo test --locked -p tesatlas-compute` |
| Mac app | `scripts/test-macos-appkit-focused.sh TestClass[/testMethod]`, which builds the app and runs the named tests |
| Protocol | `tools/check` in `protocol/` |
| TypeScript | `npm run typecheck`, `npm run protocol:check` and `npm test` in `sdk-typescript/` |
| Home Assistant | `home-assistant/tools/gate.sh` runs both supported versions in separate environments and checks Ruff and the profile hash. |
| Debian scripts | `scripts/test-linux-packaging.sh` |
| Repository rules | `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict --branch-base origin/main`, `python3 scripts/verify-own-code.py` |

- The Rust source is not formatted with rustfmt, and `cargo fmt --check` fails on more than 250 files. Match the code around your change and never reformat a whole file.
- Read how many tests ran: a filter that matches nothing still passes.
- Many PostgreSQL tests are marked `#[ignore]`. `scripts/test-history-postgres.sh [NAME_PART]` runs the import and refresh ones against a throwaway server. Say so when a change to `import` rests on tests you did not run.
- `scripts/gate.sh --dry-run quick` (or `full`) prints the maintainer's list of checks and what this machine cannot run. The gate itself needs a build lock and toolchain settings: run it as `TESATLAS_WORKSPACE="$PWD/workspace" scripts/gate.sh quick`, or run the checks one by one.

## What must stay true

- **The recorder's database is only read.** It belongs to another program, and a write could damage history that exists nowhere else.
- **A row is acknowledged after it is committed, and a repeated delivery changes nothing.** Before you accept a change to `sync`, `import` or `collection`, check an interrupted transfer, a duplicate delivery and recovery after a restart.
- **A schema change only goes forward.** Older programs refuse newer data, so state in the change how a failed upgrade ends, and prove it with a test.
- **A one-time code or refresh token that may have been sent is spent.** Sending it again can end the owner's sign-in.
- **The wire format changes in `protocol/` first.** Published profiles stay as they are. Name the clients that a change affects: the App, `sdk-typescript` and `home-assistant`.
- **No vehicle command is sent.** The public documentation promises it.
- **No source code of the recorder project is opened, copied, translated or adapted, in any language.** The Hub is the owner's own work, and one look cannot be undone. Use the database catalogue of a running copy, measured behaviour, public documentation and release notes. `verify-own-code.py` finds attribution markers only.
- **Tests, examples and logs use synthetic data.** No real car, place, person, address, credential or private path goes into this repository, and logs carry no vehicle identifier, position or token.
- **A Rust source file has at most 3,000 lines.** The layout check fails above that. Its one exception is `src/api/server/tests.rs`, with a limit of 3,200. The same limit holds for the Mac app's own Swift files. Split by responsibility instead of raising a limit or adding an exception.
- **Every Rust source file starts with its SPDX line**, and `verify-provenance.py` fails on a tracked file without a class. `docs/legal/provenance.md` explains the classes. After you add, move or remove a file, update `provenance-manifest.json`, stage the paths and run the check.

## Commits and branches

Work on a topic branch, one subject per branch, and commit there. Push and merge only when the owner asks. This is the one rule for the whole repository, including its packages.

## What needs the owner's approval

- Starting a live service, installing a LaunchAgent, or touching a running Hub or its data. A Hub may be recording on the machine you work on, and a second one would share its login. Validate the source with tests instead.
- Pushes, merges, tags, releases, signing, publication and any change to an installed service.
- Hosted workflows. They stay off, and checks run locally.
- Legal and governance files: `LICENSE`, `NOTICE`, `docs/legal/`, `docs/governance/`, contributor terms, and copyright and attribution lines. The layout check compares ten of them with `docs/legal/owner-controlled-files.sha256`. The others, such as `docs/legal/privacy.md`, need approval just the same, although no check fails when they change.
- Removing a package or a design record under `docs/development`.

## Decisions and state

`docs/releases/changelog.md` records what changed, `docs/releases/upgrade.md` what an upgrade needs, and `docs/architecture/` why the parts are as they are. Update the page that a change makes wrong in the same change.

## Done

The checks for every area you touched have passed, with a test for each corrected failure where one is possible. Report the exact commands, the commit, how many tests ran, and what was not run, such as an installed service, a Mac-only path or a real recorder database.
