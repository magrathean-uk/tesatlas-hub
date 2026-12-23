## RESULT REV-REPO-01
status: done
summary: verdict: changes-required; reviewed: da4f156. History fidelity passes. Blocking issues are inaccurate provenance classification, eight new gitleaks gate findings and the Home Assistant manifest failure.
changes: none
verification: PASS layout, provenance, strict name-policy and normal own-code verifiers; PASS cargo +1.98.1 metadata --locked --offline --no-deps --format-version 1; FAIL frozen-history gitleaks with eight SHA-256 false positives; exact Home Assistant test function fails in both checkouts.
risks: Pytest startup blocked by sandbox temporary-file restrictions; screenshot pixels not OCR-scanned; all-ref gitleaks also reports 31 findings outside the reviewed ancestry.
questions_for_g: none

### Findings

All paths below are relative to `/Volumes/4TB/dev/worktrees/hub/REPO-01`, unless stated otherwise.

1. NOTE - History fidelity passes for all four imports.

| Directory | Merge | Source/import commits | Matching final/source tree |
|---|---|---|---|
| home-assistant | 8066eba | 38/38 | 405da30633a371ab7ef1c2b922d87f3504065928 |
| edge | 75dab0a | 30/30 | 342a4f5ebb825983ed46f62cb53cd02ede682731 |
| sdk-swift | 8f21921 | 35/35 | 1fa3726fcd341d14aab6f57dc1056c7908e1eaca |
| viewer | 5f6b5d1 | 18/18 | d615bb23582a11bf1c0c53c8082ba831eb07aed3 |

Compared `git log --reverse --topo-order --format='%an%x00%ae%x00%aI%x00%s' MERGE^2` against each source `main`: identical authors, author dates, subjects and order. Parent topology also matches.
For every rewritten commit, `git ls-tree --name-only COMMIT` contains only its target directory, whose tree equals the corresponding source tree. Each merge changes only new target paths. Final `git rev-parse da4f156:DIR` equals source `main^{tree}`.

2. BLOCKING - Provenance coverage passes mechanically but misclassifies third-party material.

`provenance-manifest.json:712`, `:720`, `:728`, `:736` classify every imported file as `MAGRATHEAN-ORIGINAL`, including canonical licence texts and the Tesla-derived patch.
Required change: partition these rules into disjoint classifications. Classify the four imported `LICENSE` files, `edge/docs/legal/Apache-2.0-fleet-telemetry.txt` and the Fleet Telemetry patch as `THIRD-PARTY`, with the existing schema's `origin`, `licensing` and `release_treatment` exception fields.
Otherwise the follow-up passes: `git diff-tree --no-commit-id --name-only -r da4f156` lists nine files, none inside imports or named LICENSE/NOTICE/LICENSES. REUSE package licences match their own licences: Apache-2.0 for HA, Swift and Viewer; inherited AGPL-3.0-only for Edge (`REUSE.toml:7`, `:32`, `:38`, `:44`; `edge/NOTICE:5`). Cargo.lock is unchanged; metadata contains only Hub and Compute.

3. NOTE - The layout and naming changes preserve existing checks.

JSON comparison against `25f7ef8` confirms every existing allowance, pin and other policy field is unchanged. The ten new allowances and fourteen valid digest pins match only imported paths.
The four additions at `scripts/verify-repository-layout.py:74` likewise match no pre-existing path. Exact naming occurrences and required frozen/binary pins account for the additions.
Ran `python3 -B scripts/verify-repository-layout.py`, `scripts/verify-provenance.py`, `scripts/verify-name-policy.py --strict` and `scripts/verify-own-code.py`: all pass. Strict naming reports 537 matches and zero errors.

4. NOTE - All ten own-code hits are accounted for; no TeslaMate derivation is recorded.

`edge/LICENSE:4` and `:633` are licence text. The five patch hits identify Tesla Fleet Telemetry, not TeslaMate.
The patch targets `teslamotors/fleet-telemetry` v0.9.4, revision `d64c73ab65e7c5fb5fc12b35fe507e2c6054227b`, under Apache-2.0 (`edge/docs/legal/third-party-notices.md:157`). Attribution, bundled upstream licence and modification notices remain (`edge/NOTICE:13`; patch `:7`, `:162`, `:207`, `:775`, `:792`); the patch removes no copyright/licence notice.
The HA archive hit at `home-assistant/docs/development/archive/2026-08-31-concurrent-foundation-merge-design.md:509` concerns examples copied from this project's Protocol. Swift handoff hits at `sdk-swift/docs/development/d1-component-manifest-handoff-2026-09-09.json:222` and `:246` prohibit copying runtime metadata.
An in-memory imported-directory own-code scan reproduces exactly ten hits. Current and historical text scans find no recorded copying, translation or adaptation from TeslaMate. TeslaMate source was not opened.

5. BLOCKING - The import introduces eight failures in the normal gitleaks gate.

`gitleaks git --no-banner --redact --log-opts='--full-history 25f7ef8..da4f156' .` fails with eight findings. Scanning frozen ancestry through `25f7ef8` passes; through `da4f156` fails with eight. The gate invokes gitleaks at `scripts/gate.sh:50`.
All eight are SHA-256 metadata: `bcea54a7:home-assistant/docs/hub-admission-handoff-2026-09-08.json:153` (also 162, 171, 180, 195); `fc8b1298:home-assistant/docs/hub-admission-handoff-2026-10-07.json:426`; `5d0c894e:edge/docs/development/edge-macos-forwarding-contract-proposal-2026-09-12-r2.json:200`; and that commit's `edge/docs/development/edge-macos-r2-source-candidate-inventory-2026-09-12.json:185`.
Required change: record eight exact fingerprint exceptions in `.gitleaksignore`, identifying the SHA-256 false positives, then rerun the frozen-history scan. Keep generic secret detection intact.
Supplementary scanning covered 1,191 distinct imported blobs and 256 archive members. No credential, private key or home address was identified. VIN-shaped literals and coordinates occur in fixtures/examples. Actual historical lab private IPs remain: <private-lab-address locations>.
Read source HA `git diff origin/main..main`, including all four unpublished commits; no additional secret finding was identified.

6. NOTE - Imported build/runtime code is not invoked by normal Hub paths.

`build.rs:5`, `Cargo.toml:13` and `scripts/gate.sh:46` retain the existing build/test targets. Repository scanners read imported files.
Docker source preparation includes them (`scripts/build-container-image.sh:205`; `scripts/normalize-tree-mtimes.py:19`), and the build context contains them. Explicit `Dockerfile:19` COPY paths exclude their code from the image. No executable glob was found that starts imported code.

7. BLOCKING - Home Assistant's manifest is stale and tied to the former checkout.

`home-assistant/tools/matrix-contract.json:288` binds absolute source-checkout paths; the runtime-schema digest at `:289` and validator digest at `:317` are stale.
The exact test function fails at `home-assistant/tests/test_matrix_live.py:1467` in both imported and source checkouts. This confirms the source failure; writer logs also record 367 passed, two skipped and this failure.
Smallest correct fix: refresh those two digests, make all five bindings checkout-relative and update the resolver/assertion at test `:1465` to verify local files. In-memory local rebinding with current hashes makes the exact function pass in both locations. Preserve the unchanged import commits and apply the repair separately.
