# Tesatlas Hub

The Hub is a public Rust workspace with a Mac control app. Read `docs/architecture/source-layout.md` for the relevant crate. Start a change to the wire format in the shared Protocol package. Identify which App and SDK consumers need compatibility checks. Keep private App files and lab records out of this repository.

`workspace/` holds the programme's plans, decisions and shared documents (start with `workspace/README.md`). It is not part of any build, check, package or release.

For source work, read `docs/guides/build-from-source.md`. From the Hub root use `cargo check --locked` and `cargo test --locked --lib TEST_FILTER`, replacing the filter with a matching test. Check the number of tests that actually ran. For AppKit use `scripts/test-macos-appkit-focused.sh` with the affected XCTest selector.

Use synthetic telemetry. Check interrupted transfer, duplicate delivery and recovery before accepting changes to synchronisation. Keep the parked integration compatible. Do not start a live service, install a LaunchAgent or touch a running Hub to validate the source tree.

After staging path changes, check each new file against `provenance-manifest.json` and run `python3 scripts/verify-provenance.py`. Preserve owner-controlled legal and governance files. Keep hosted workflows off. Distribution and service changes need separate approval.
