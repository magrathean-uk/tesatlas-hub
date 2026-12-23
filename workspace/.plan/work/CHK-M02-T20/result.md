## RESULT CHK-M02-T20
status: done
summary: The verify passed once on 7a47832 and the Go digest matches the lock. The diff changes values only, and no check, refusal or test is removed or loosened. The Opus review file `.plan/work/REV-M02-T20/result.md` does not exist; the only review on record is the Codex one (REV-CX-M02-T20), with 3 non-blocking doc findings and no blocking ones. I did not set `PLAN_LOCK_DIR` or `PLAN_HEAVY_SLOTS`, because the brief's Extra notes say the extra slot ended on 12 November, while its Task text said to set them.
check: pass
checked: 7a478325a07749c7b0db639014948953eee32a2a
verify counts: 0 failed, 0 ignored; the scripts print "Go toolchain selection tests passed", "go-proxy-evidence fail-closed test passed" and "fleet-telemetry evidence tests passed", plus one Go package `ok` (datastore/teslatlas).
open (non-blocking): `docs/legal/provenance.md:33` and `:92` still say Go 1.27.3, and `:81` still quotes the old overlay digest 33b3c1ab.
open (non-blocking): `provenance-manifest.json:210` still mentions the Go 1.27.3 build.
changes: none (worktree clean before and after; evidence in `.plan/work/CHK-M02-T20/evidence.md`)
verification: `shasum -a 256` of the Go 1.27.4 binary equals `scripts/tesla-proxy-lock.json` build_host.go sha256 and binary_sha256 (05f88ad8...5252), pass; worktree rev-parse HEAD is 7a47832 and `git status --porcelain` is empty, pass; the block's verify via run-job and hostload strict (job `CHK-M02-T20-20261114T0050Z`), exit 0, pass.
risks: The App build and AppKit suite are unverified here and need a coordinator-arranged run. The bridge lock has no binary subject digests or sizes, so the bridge rebuild is not checked against lock subjects (the Linux sidecar lock rows are checked). The three doc findings sit in owner-controlled files, outside the task's file list.
questions_for_g: none
### Findings
1. `docs/legal/provenance.md:33` and `:92` still say Go 1.27.3: open (non-blocking). No test covers it; the file is outside the task's file list and the author flags it as owner-controlled.
2. `docs/legal/provenance.md:81` quotes the stale overlay digest 33b3c1ab, where `scripts/build-fleet-telemetry-bridge.sh` now has `PATCH_SHA256` 9b0332bd: open (non-blocking). The evidence test `scripts/test-fleet-telemetry-evidence.sh` passed on the new digest, but nothing checks the provenance doc.
3. `provenance-manifest.json:210` mentions the Go 1.27.3 build: open (non-blocking, historical metadata). The module graph is unchanged.

No new refusal or guard appears in the diff, so none lacks a negative test. The existing fail-closed test in `scripts/test-go-proxy-evidence.sh` still passed, and the diff updates only its expected constants.
