# Brief REV-CX-M08-T12B - yes or no on the Hub rename, part B, at 208e9f0d

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `208e9f0d` (branch `task/M08-T12-hub-rename`). You judged the rename migrations at `b515df71` and left findings 4 and 5 open. This round covers only what came after: `git log --oneline b515df71..208e9f0d` (five commits). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your earlier re-check: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12A/findings.md`. Findings 4 and 5 are claimed fixed by `17b4e5d9`.
- The writer's result and its list of what was kept and why: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/result.md` and `part-b.md` beside it. Claims to be checked, not trusted.
- Rulings that are not up for review (DEC-169): crypto and stored-format domain strings keep their bytes; the service's signing identifier keeps its value; the Hub keeps emitting the older wire names (pairing link scheme, headers, discovery path, URN, sync name, media types) and accepts both spellings on input until the phone app switches; the Home Assistant domain is renamed.
- Commit `7c631cfa` is a scripted text swap over 849 files. Do not read it file by file; check it by sampling as task 3 says.
- Executing results at 208e9f0d: `cargo check --locked --tests` and Clippy with -D warnings pass; 81 focused rename-migration tests and 68 tests for findings 4 and 5 pass; the full gate passes 12 checks; `cargo test` stopped at `--test interop_fixture` in one full run and that target passes 8 of 8 alone (a full rerun is in progress and is not yours to settle).

## Task
1. Findings 4 and 5: fixed or not at 208e9f0d, with path:line evidence.
2. The hand fixes `b742dbc6` and `208e9f0d` and the legal-lock commit `372bd6be`: name every blocking defect. Look hardest at:
   - what the Hub emits on the wire: every name the phone app at the old spelling depends on must be byte-identical to main `172de47` (pairing link scheme, `x-` and `X-` headers, discovery path, URN, sync name, media types, the physical delta format id, the prepared payload id);
   - both spellings accepted on input wherever main accepted the old one;
   - old-name fallbacks for environment variables, folders, Keychain item names and the launchd label, so that an upgrading install keeps its data, login, pairing and backup password;
   - nothing that an existing data folder, backup bundle or database holds renamed in a way that makes old data unreadable (staging, sweep and claim prefixes, stored kinds, backup manifest kinds).
3. The swap `7c631cfa`, by sampling: list what kept the old spelling with `git grep -n -i teslatlas 208e9f0d -- src macos scripts`, and judge whether anything that must keep its bytes was changed instead (compare specific strings against `git show 172de47:<path>`). Limit this to stored formats, wire names, crypto domain strings, Keychain service and account names and the launchd label. Do not report prose, comments, docs or test names.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12B/findings.md`.

Blocking means: an upgrading owner could lose data, a login, pairing or a backup password; be left with a Hub that does not start; or a phone app at the old spelling could no longer pair or sync. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes-or-no for part B: list every blocking defect now; there is no further round.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 208e9f0d`.
