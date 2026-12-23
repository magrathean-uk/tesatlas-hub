## RESULT M00-T08
status: done
summary: verdict: changes-required - all three readings (pathspec default, pathspec glob, gitignore) show 0 gaps in both repositories. Pathspec readings show 0 overlaps; under gitignore, hub has 28 overlaps from root-file names matching at any depth and from "except" carves. Home Assistant (120 paths) is clean under all three.
reviewed: 734fc0aba6a655061a8e91baf9d970e084c92b10 5e39828202547280ffb30b6768dd21ff8cd3c837
changes: new files in .plan/work/M00-T08/ only: evidence-r2.md, match2.py, match2.out, match3.py, match3.out, ignore/, ignore3/ (generated exclude files)
verification: match2.py (git ls-files with pathspec and with --exclude-from, both repositories) pass, finds 28 gitignore overlaps in hub; match3.py with the proposed anchoring finds 0 gaps and 0 overlaps under all three readings; both checkouts clean at the reviewed shas
risks: literal `/x` is fatal as a git pathspec (git says the path is outside the repository), so tooling must translate a leading `/` to `:(top)`; hub-ops `.gitleaksignore` still matches no tracked path; clean-development 0.6.6 lifecycle registration failed at session start, so G should run `clean-development doctor`
questions_for_g: none
### Findings
- Gaps: none in either repository under any reading.
- hub-docs `/*.md`: fixed. It matches AGENTS.md, CLAUDE.md and NEXT-RELEASE-URLS.md only.
- Overlap A (12 paths): under gitignore, a slash-free name matches at any depth:
  - `Cargo.toml` (runtime-app) also matches compute/Cargo.toml.
  - `.gitignore` (ops) also matches the compute/, protocol/ and sdk-typescript/ copies.
  - `Dockerfile` and `.dockerignore` (ops) also match protocol/Dockerfile and protocol/.dockerignore.
  - `LICENSE` and `NOTICE` (legal) also match the copies in compute/, protocol/ and sdk-typescript/.
- Overlap B (16 paths): git cannot re-include a file whose parent directory is excluded, so a plain `!` negation does not work:
  - docs/legal/** (12) and docs/governance/** (3) are claimed by both hub-docs and hub-legal.
  - src/application/main/migration.rs is claimed by both hub-import and hub-runtime-app.
- Proposed row change: add a leading `/` to every root-file name, the same style as hub-docs:
  - hub-runtime-app: `/build.rs`, `/source_identity.rs`, `/Cargo.toml`, `/Cargo.lock`
  - hub-ops: `/Dockerfile`, `/compose.yaml`, `/.gitleaksignore`, `/.clean-development.json`, `/.dockerignore`, `/.gitignore`
  - hub-docs: `/CITATION.cff`, `/provenance-manifest.json`
  - hub-legal: `/LICENSE`, `/NOTICE`, `/REUSE.toml`, `/RELEASE_SIGNING_KEY.asc`
- Proposed header sentence: "except X" removes the whole of X. A gitignore encoding re-includes the parent directory first (`!docs/legal/` then `!docs/legal/**`); a pathspec encoding uses `:(exclude)`.
- With both changes, match3.out shows hub with 1687 tracked paths, 0 gaps and 0 overlaps under all three readings.
- Detail: /Users/owner/dev/source/teslatlas-service/.plan/work/M00-T08/evidence-r2.md
