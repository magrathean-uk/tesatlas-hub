## RESULT INV-deps
status: done
summary:
- Toolchain is consistent at 1.98.1 across the three pinned products; cargo-deny 0.19.9 and cargo-audit 0.22.2 are installed but were not run against any product.
- App core has a deny.toml and no denied HTTP, server or telemetry crates in its lock; hub, edge and compute have no deny config.
- Hub's 20 checked direct deps are permissive-licensed per the local registry cache; the only copyleft-flagged crate, r-efi, is OR-licensed.
- Two frozen mirrors have drift: compute tests, and the SDK TypeScript package files.
- Nothing was installed, built or fetched; no command failed.
changes: none in the repo; notes written to /Users/owner/dev/source/teslatlas-service/.plan/work/INV-deps/notes.md
verification: Grep/Read of rust-toolchain, deny.toml, manifests and locks (pass); rg for denied crates in app/teslatlas-core/Cargo.lock (pass, no matches); cargo-deny --version and cargo-audit --version (pass); diff -q and diff -rq on mirrors (pass, drift found); clean-development doctor (pass, 5 WARN dot-folder lines)
risks:
- Licence and advisory posture of the full lock trees is unverified; only direct deps were checked, from the registry cache.
- Machine toolchain state (stable default, extra rustc versions) may conflict with the "1.98.1 only" policy.
- Frozen teslatlas-compute mirror differs from hub/compute in tests.
questions_for_g: none
### Findings
1. exists
- Toolchain pins: app/rust-toolchain.toml:2, hub/compute/rust-toolchain.toml:2, teslatlas-compute/rust-toolchain.toml:2 (all 1.98.1). app/Scripts/rust-toolchain-provenance.json.
- Cargo locks: hub/Cargo.lock (3415 lines), app/teslatlas-core/Cargo.lock (1564), teslatlas-edge/Cargo.lock (2514), teslatlas-compute/Cargo.lock (7). No app workspace root lock.
- Python locks: hub/protocol/uv.lock, teslatlas-protocol/uv.lock, teslatlas-home-assistant/uv.lock.
- npm locks: hub/sdk-typescript/package-lock.json, teslatlas-sdk-typescript/package-lock.json, teslatlas-viewer/package-lock.json. No pnpm lock.
- Swift: app/Teslatlas.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved; teslatlas-sdk-swift/Package.swift:1 (tools 6.0).
- Supply-chain config: app/deny.toml (licence allow-list, bans, sources); app/vendor/rustsec-advisory-db; app/vendor/teslatlas-compute; app/vendor/trtz-0.1.1 (MPL-2.0). No deny or audit config in hub/, teslatlas-edge/ or teslatlas-compute/.
- Manifests: hub/Cargo.toml:4-6 (edition 2024, AGPL-3.0-only, path dep :34); app/teslatlas-core/Cargo.toml:42, :64 (path deps into app/vendor); teslatlas-compute/Cargo.toml:4-6 (Apache-2.0); teslatlas-home-assistant/pyproject.toml (requires-python >=3.14.2, HA pinned in dev and floor groups); teslatlas-protocol/pyproject.toml; teslatlas-sdk-typescript/package.json:6, :13, :108-121.
2. works
- Toolchain pins read by Grep/Read: all 1.98.1.
- `cargo-deny --version` (0.19.9) and `cargo-audit --version` (0.22.2): run, both print versions.
- `clean-development doctor`: all checks ok; 5 WARN dot-folder lines in ~.
- Direct licence check of 20 hub deps from the registry cache (Cargo.toml licence fields): all permissive or dual-licensed.
- `rg` for denied crates in app/teslatlas-core/Cargo.lock: no matches.
- `diff -q` hub/protocol vs teslatlas-protocol: identical (uv.lock and pyproject.toml).
- `diff -rq` hub/compute vs app/vendor/teslatlas-compute: src identical; README, PROVENANCE, tests differ or are missing.
3. broken
- none confirmed. No command failed. Not run: cargo deny check, cargo audit, cargo build, npm ci, uv sync.
4. dead candidates
- app/vendor/rustsec-advisory-db (5.4M): no references checked (rg not run).
- teslatlas-compute/tests/golden.rs and tests/regressions.rs differ from hub/compute/tests (diff -rq); frozen-mirror drift.
- Extra rustup toolchains 1.88.0, 1.89.0, 1.94.1 and stable on this Mac (~/dev/machine/toolchains/rust/rustup/toolchains): disk use, not dead code.
- hub/Cargo.toml: rusqlite and tempfile listed in two places (around :51/:91, :53/:92); section split inferred.
5. contradictions
- AGENTS.md:87 ("rustup 1.98.1 only") vs four other installed toolchains and stable as default.
- hub/Cargo.toml:5 rust-version "1.98" vs teslatlas-compute/Cargo.toml:5 "1.98.1".
- AGENTS.md "frozen mirror, never edit" for teslatlas-compute vs test drift against hub/compute.
- app/deny.toml bans axum and reqwest for the App core; hub (AGPL) has both as direct deps. Scope difference, not a violation under the rule text.
6. open questions
- Does `cargo deny check` pass for app/teslatlas-core with app/deny.toml? Needs advisory DB or network; not run.
- Whole-tree licence list for hub and app locks (not only direct deps). Settle with cargo-deny licenses after a fetch; not run.
- Is there a licence or deny gate for hub/ and teslatlas-edge/? Settle: `rg -l 'deny|licen' hub/scripts hub/tools`.
- What differs between hub/sdk-typescript and teslatlas-sdk-typescript (package.json, package-lock.json)? Settle with a `diff` in a worktree; only `diff -q` was run.
- Does the homeassistant pin in teslatlas-home-assistant/uv.lock match pyproject? Settle: `rg -n -A1 '^name = "homeassistant"$' teslatlas-home-assistant/uv.lock`.
- Neighbouring area: hub/Dockerfile and hub/compose.yaml pin base images and packages; not inspected.
