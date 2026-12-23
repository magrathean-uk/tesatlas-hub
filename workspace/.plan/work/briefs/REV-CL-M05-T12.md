# Brief REV-CL-M05-T12 - the one review of the App rename's literal sweep

## Context
- App repository `/Users/owner/dev/source/teslatlas-service/app` (private). Your working directory is a detached checkout at the frozen commit `40b5fcf3` (branch `task/M05-T12-rename-literal-sweep`). Review `git diff 9821c0b9..40b5fcf3 -- . ':(exclude).plan'` (one commit, 121 files, mostly one-for-one restorations of literals). Read-only: do not edit, build or test.
- You are the independent reviewer: GPT-6.1 (Codex) did the sweep. Its table: `/Users/owner/dev/source/teslatlas-service/app/.plan/work/M05-T12/literal-sweep.md` (classes shown, build, moved, bytes), with `literal-rows.tsv`, `restored-values.tsv`, `restored-places.tsv`, `keep-additions.txt` and `verify.sh` beside it, and its result `result.md`. The worklist it started from: `/Users/owner/dev/source/teslatlas-service/app/.plan/work/M05-T10/changed-literals.tsv` (3,792 rows: every literal whose bytes the App rename changed between 9b8b38f5 and 9821c0b9 in non-test, non-doc files).
- Why this sweep exists: the App was renamed from Teslatlas to Tesatlas by a scripted swap with a hand-kept keep-list (merged as 9821c0b9). On the Hub the same tool changed a stored-format marker that its keep-list had missed. The sweep is meant to find every literal in the App that is stored, hashed, signed, compared with data an earlier build or the Hub wrote, or sent to a peer that has not switched, and put its earlier bytes back; and to check that every name an install holds has code that carries it over.
- What the Hub still sends and stores under the earlier spelling, until a later joint switch: the pairing link scheme `teslatlas-hub://`, the `x-teslatlas-*` headers, `/.well-known/teslatlas-hub`, the `urn:teslatlas:` ids, `teslatlas-sync`, the `application/vnd.teslatlas.*` media types, `teslatlas-physical-v3-delta-v1` and `teslatlas-prepared-v1`. Kept on purpose in the App by the owner: the App Store bundle id `com.magrathean.TeslatlasApp` and the StoreKit product ids.

## Task
1. Under-restoration, the dangerous direction: go through the rows of the table classed `shown`, `build` and `moved` that lie under `Tesatlas/`, `tesatlas-core/`, the two Info plists, the entitlements and the Xcode project, and name every value that is in fact stored (file, database, Keychain value, defaults value, export), hashed, signed or authenticated, compared with bytes an earlier build or the Hub wrote, or exchanged with the Hub, Apple or a licence issuer, and is still renamed at 40b5fcf3. For each: path:line, what holds or sends the earlier bytes, and what breaks.
2. `moved` names: for each group, the carrying code the table names exists and carries that value (Keychain services and accounts, defaults domains and keys, files and folders, background-task and notification identifiers, URL schemes, activity types, Spotlight domains). A name with no carrier that an existing install can hold is a finding.
3. Over-restoration: values put back to the earlier spelling that nothing stored, compared or external depends on, so that the rename was undone without need. List them; these are notes unless they change behaviour.
4. The restorations themselves: each `bytes` value at 40b5fcf3 equals the bytes at 9b8b38f5 (before the rename), exactly.
5. Consistency with the Hub's wire names listed above: every one of them that the App sends, expects or checks is at the earlier bytes.
6. The tests and pins the sweep added: do they pin the bytes, or do they only restate the new code.

Report blocking defects, then at most eight should-fix items, then at most five notes. Blocking means: an existing install could lose data, a login, pairing, a licence or a purchase; the App could no longer talk to a Hub at the earlier spelling; or a signed or hashed value would no longer verify. Every item needs path:line at the frozen commit and the concrete sequence. No style points.

Write `/Users/owner/dev/source/teslatlas-service/app/.plan/work/REV-CL-M05-T12/findings.md`.

## Constraints
- Read-only except that folder. No builds, no tests, no simulators, no git writes, no network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one review of the sweep: list every defect class now. One repair follows, then one yes or no.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 40b5fcf3`.
