## RESULT HA-DEPS
status: blocked
summary: Home Assistant pins aiohttp and Pillow exactly, so no upgrade is possible without bumping Home Assistant itself. Dev (2026.9.4) and floor (2026.8.3) both pin aiohttp 3.14.3 and Pillow 12.3.0. Pillow 13.0.0 only arrives with Home Assistant 2026.11.0 or later. No pytest-homeassistant-custom-component release exists for that yet; the latest is 0.13.375, which needs Home Assistant 2026.10.4 (aiohttp 3.14.5, Pillow 12.3.0). The floor group is the hacs.json minimum, and the single lockfile keeps its vulnerable entries. The acceptance checks were not run because nothing changed.
changes: none
verification: `uv lock --upgrade-package aiohttp --upgrade-package pillow` ran but changed no versions; `git status --porcelain` is empty
risks: none
questions_for_g: Which route? (a) Move dev to Home Assistant 2026.10.4 and plugin 0.13.375. That clears aiohttp in dev only, and the floor still alerts. (b) Wait for a plugin release for Home Assistant 2026.11.x, then raise the dev group and the hacs.json floor (which touches `hacs.json`, `tools/`, `tests/test_package.py` and the README). That clears everything. (c) Dismiss the alerts as a parked, test-only dependency. I recommend (b), with (c) in the meantime. Notes are in `.plan/work/HA-DEPS/notes.md`.
