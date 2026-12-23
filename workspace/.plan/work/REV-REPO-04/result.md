## RESULT REV-REPO-04
status: done
summary: verdict: changes-required; reviewed: d5ca2ef. Finding 5 is closed. Finding 2 remains open for inaccurate Apache metadata and an overlooked bundled licence; stack 25f7ef8..d5ca2ef is not ready for main.
changes: none
verification: PASS all four verifiers; PASS frozen-history gitleaks; PASS fingerprint comparison and source-tree checks; FAIL all-ref gitleaks gate, 31 findings.
risks: all-ref gate remains red on an unrelated branch
questions_for_g: none

### Findings

- BLOCKING - [provenance-manifest.json:852](/Volumes/4TB/dev/worktrees/hub/REPO-04/provenance-manifest.json:852) incorrectly says Apache licence modification is forbidden. The [ASF FAQ](https://www.apache.org/foundation/license-faq.html) expressly permits modification with naming conditions. Required change: correct this licensing string and remove the unsupported “Copyright 2004 The Apache Software Foundation” claims at lines 852 and 878. The bundled texts contain no such attribution; retaining them verbatim remains an appropriate release policy.

- BLOCKING - `viewer/artifacts/teslatlas-sdk-2026.36.2.tgz` contains `package/LICENSE`, matching the canonical Apache text after whitespace normalisation. [The archive rule](/Volumes/4TB/dev/worktrees/hub/REPO-04/provenance-manifest.json:807) still classifies it as `MAGRATHEAN-ORIGINAL`. Required change: replace that archive’s original classification with a disjoint `GENERATED` exception identifying the project SDK, embedded Apache licence and preservation treatment. No other additional third-party source or fixtures were identified.

- NOTE - Exactly the six requested files changed to `THIRD-PARTY`: the four imported `LICENSE` files, Edge’s bundled Apache text and Fleet Telemetry patch. No wholly project-authored file was reclassified. Patch origin and treatment agree with `edge/NOTICE` and `edge/docs/legal/third-party-notices.md`. All 612 imported files match exactly one rule: 606 original, six third-party.

- NOTE - `.gitleaksignore` preserves its previous contents and adds exactly one comment plus eight commit:file:rule:line fingerprints. Reproducing round 1 yields exactly those eight fingerprints. Historical lines contain six `openapi_json_sha256` and two `credential_metadata_sha256` fields, each 64 hexadecimal characters.

- NOTE - `gitleaks git --no-banner --redact --log-opts='--full-history d5ca2ef' .` passes: 609 commits, no leaks.

- NOTE - `python3 -B scripts/verify-repository-layout.py`, `verify-provenance.py`, `verify-name-policy.py --strict` and `verify-own-code.py` all pass at the clean `d5ca2ef` checkout.

- NOTE - Frozen trees equal source `main^{tree}` for `edge` (`342a4f5`), `sdk-swift` (`1fa3726`) and `viewer` (`d615bb2`). Home Assistant differs only in `tests/test_matrix_live.py`, `tools/gate.sh` and `tools/matrix-contract.json`, exactly the three files changed by `bfb1210`.

- NOTE - The gate scan reports 31 findings, all outside `d5ca2ef` ancestry. Containing refs and counts: `refs/heads/task/M01-T05-admit-ekms`: 31; no other refs.
