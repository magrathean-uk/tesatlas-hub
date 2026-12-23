## RESULT VAL-v2
status: done
summary:
verdict: gaps
reviewed: 8c8165dda0cfd28f47f25e1452bfb599eb58574c
All 53 tasks lack repository declarations; scope, token protection, admission and acceptance gaps block the plan gate.
Weights total 100; 69 DoD items and seven supported pre-ticks correctly produce 9%.
changes: none
verification:
- PASS: `python3 -B ~/.claude/skills/plan/scripts/percent.py --repo . --check`.
- PASS in Hub: layout, provenance and strict name-policy scripts; source-reader and advertised-profile checks.
- PASS: opened cited evidence and E/K/S/M transfer records; checked tracked-path ownership and task fields.
- FAIL as written from the umbrella repository: `python3 hub/scripts/verify-name-policy.py --strict` exits 2 because it scans the wrong repository.
- SKIPPED: builds, suites, dependency tooling, protocol checks, AppKit and live runs because they can write artefacts.
- PASS: final worktree status is clean and HEAD unchanged.
risks: shared-token use; incomplete backup protection; acceptance passing without the required product evidence
questions_for_g: none

### Findings

1. `.plan/milestones/*.md`: all 53 acceptance blocks omit `- repo:`. Add the correct repository to every block and make its files and commands relative to that root; separate cross-repository changes.

2. `.plan/milestones/M01-goal2-parts.md:21`, `M05-independence.md:39` and `ARCHITECTURE.md:22`: verification commands use wrong roots or literal placeholders. Correct working directories, pass explicit scan roots, replace placeholders, and make negative `rg` checks distinguish “no matches” from execution errors.

3. `.plan/ARCHITECTURE.md:27`: nine tracked Hub files have no owner: three root dotfiles, five `LICENSES/*` files and `RELEASE_SIGNING_KEY.asc`. Assign explicit rows with suitable verification and retained owner restrictions.

4. `.plan/milestones/M01-goal2-parts.md:64`: T05 excludes transferred application, runtime and fixture files, including Part M’s CLI/migration changes. Derive its complete file set from the accepted transfer manifests and verify the final consolidated hashes, including V1/V2.

5. `.plan/milestones/M02-refresh-owner.md:15`: two unchanged source reads plus confirmation can permit an indefinitely active source token; a sleeping source also appears quiet. Keep source credentials disabled throughout this beta; any separately approved exception needs enforced expiry, rollback and restart/source-resumption tests.

6. `.plan/master-plan.md:26` and `M08-beta-acceptance.md`: the supplied product done line requires App v7 on G’s phone against the real Hub, but this plan delivers only a contract note. Retain separate App implementation ownership and add an external acceptance dependency, or record G’s explicit scope change.

7. `.plan/milestones/M05-independence.md:37`: one implementation task includes the dirty-side interface sheet and clean-side work. Split these into separate contexts, with named permitted inputs, fresh clean-side writers and independent comparison review.

8. `.plan/milestones/M03-import.md:38`: one cold and two warm runs cannot establish the required separate warm median of three. Specify three comparable warm measurements and separate cold results, repeated on the accepted build after repairs.

9. `.plan/milestones/M06-backups.md:34`: backup implementation owns storage files only; no task owns service scheduling, configuration or the manual backup UI. Add those integration paths and acceptance through the actual manual and scheduled user flows.

10. `.plan/milestones/M06-backups.md:15`: encrypting credential rows does not close <open security finding>. Add authenticated-generation/path-substitution checks, no plaintext staging, and explicit exclusion tests for owner refresh tokens and Fleet private keys, as the frozen backup decision requires.

11. `.plan/milestones/M05-independence.md:18` and `M08-beta-acceptance.md:60`: provenance is checked before admission, while later work only proposes manifest changes. Assign required manifest updates and require layout, provenance and strict naming to pass on the final beta commit.

12. `.plan/milestones/M07-clients.md:51`: SDK `npm test` runs unit/script tests but omits its dedicated protocol-consistency check. Add `npm run protocol:check` and typechecking against the frozen served profiles.

13. `.plan/milestones/M08-beta-acceptance.md:37`: the proposed user-document path introduces the source-project name, contrary to `ARCHITECTURE.md:44`. Use a neutral path and approved compatibility wording; explicitly reconcile M05’s retained aliases with the naming rule.

14. `.plan/milestones/M00-foundation.md:76`: governance migration omits the product brief’s archive, and its `rg` verification already succeeds despite conflicting governance. Add the archive path and verify removal of obsolete precedence rules, preservation of standing constraints and the new authoritative pointer.

Sequencing risks:

- `.plan/master-plan.md:51`: M01 precedes every other Hub source writer, but M00-T04 may require source repairs first. Explicitly exempt foundation repairs.
- `.plan/ARCHITECTURE.md:20,24` and `M07-clients.md:8`: API and protocol dependencies form a cycle; the protocol decision is not explicitly a prerequisite for dependent parallel work. Freeze the interface first and name task dependencies.
- `.plan/milestones/M05-independence.md:40`: its overlap restriction covers M02-M04 only. Extend scheduling exclusions to M06 backup/authentication and M07 API files.
- `.plan/milestones/M02-refresh-owner.md:63`: explicitly require completed guard implementation, passing tests and independent approval before the first live refresh.

Missing DoD items:

- `.plan/milestones/M00-foundation.md`: add the product-required local gate script per repository, with owners and executable checks; individual Hub commands do not deliver that requirement.
- `.plan/milestones/M07-clients.md`: add explicit HA floor-suite verification and Hub-side journey-6 coverage for prepared results, correction/deletion and restore-generation changes.
- `.plan/milestones/M08-beta-acceptance.md`: add the real-phone dependency and final-commit gate evidence identified above; earlier receipts must be invalidated when relevant code changes.

Top 3 uncovered risks:

- Source-token use can continue after a quiet-read check, exposing both collectors to revocation.
- Backup storage tests can pass while scheduling, authenticated rotation or secret exclusion remains incomplete.
- Wrong-root checks and stale receipts can permit 100% without a complete admitted build or the stated real-device acceptance.
