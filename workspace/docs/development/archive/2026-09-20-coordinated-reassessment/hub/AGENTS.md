> Archived copy, kept as a record. Do not follow it as current instructions; `workspace/AGENTS.md` applies.

# teslatlas-hub

Rust crate at this directory (`Cargo.toml`). `#![forbid(unsafe_code)]`.

## Current programme and model policy

Follow `../WORKSPACE_AUTHORITY.md`, `../docs/development/MASTER_PLAN.md`,
`../docs/development/COORDINATION.md` and this product's `docs/development/PLAN.md`.
Current policy: Sol 5.6/max coordinator; Sol 5.6/high implementation and review;
Luna exploration. No fast mode. Legacy product chats/goals are historical.
No App or Viewer work. Use only the currently assigned bounded work item.

```bash
cargo check
cargo test
cargo clippy --all-targets
```

Graph project: `Users-owner-dev-source-teslatlas-service-hub`. Use relevant Rust skills when available. App/core changes are outside this programme.

Do not search `../upstream/`, `../repository-roots/`, or `../app/vendor/`.

## Release versions

Distribution is source-only. Do not create GitHub Releases or upload prebuilt
assets unless explicitly requested. Ordinary fixes need no new release or tag.
Preserve existing source tags; users build their own packages.

Future Hub releases use `YEAR.WEEK.REVISION` calendar versions, starting with
the agreed `2026.36.1` (`v2026.36.1` tag), not a new `1.x` version. Follow
[the versioning policy](docs/releases/versioning.md) for ISO week-year rollover,
revision allocation, platform metadata, and immutable tags. Preserve historical
`v1.0.0` and prerelease tags. A documented version is not a published release.

## Local execution

Run task-relevant disposable local checks and repair failures without repeated approval when the lane is open. Existing owner pauses, workspace authority, production and release gates remain in force.

