# Tesatlas Compute

The map kernel (raster and raw-position cleaning) that the App and the Hub both compile in. `../AGENTS.md` applies too.

- The Hub uses this crate as a member of its Cargo workspace. The App keeps its own copy at a recorded commit, so a change here does not reach the App by itself.
- A fix that changes the output raises `ALGORITHM_VERSION`, because stored results from two versions must not be mixed.
- Keep it free of dependencies, `unsafe` and network code. That is what lets both products embed it.
- The package keeps its Apache-2.0 licence, separate from the Hub's.

Check with `cargo test --locked -p tesatlas-compute` from the repository root.
