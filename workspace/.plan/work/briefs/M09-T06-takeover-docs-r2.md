# Brief M09-T06 - second pass: follow the tree's naming convention so the strict name policy passes

## Context
- Your first pass is commit 917996e1 on branch `task/M09-T06-takeover-docs`, in the worktree `/Volumes/4TB/dev/worktrees/hub/M09-T06`. Continue there. The first brief, `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T06-takeover-docs.md`, still holds; this pass changes only wording and one policy file.
- Why it failed: before your change, `docs/releases/migration.md`, `docs/architecture/security-model.md`, `docs/guides/collection-paths.md` and `docs/operations/collection-windows.md` did not name the source product at all, and the changelog named it seven times, each covered by an entry in `scripts/name-policy/allow.json`. The Hub's docs speak of "the source application" (and similar neutral terms already used in those files) and name the product only where an allow entry covers it. Your pass added 43 uncovered occurrences. `python3 scripts/verify-name-policy.py --strict --summary FILE` writes every occurrence with its path, line and offsets to FILE.
- The lead's ruling on your question: no general exception. The product is named only where a reader cannot do without it.

## Task
1. Reword your additions to the neutral terms those files already use. After this pass the security model, the collection-paths guide and the collection-windows page name the source product nowhere, and the changelog names it no more often than before your change.
2. In `docs/releases/migration.md` the product may be named in exactly these places: once in the sentence that says whose encryption key is meant, and in the citation of its public documentation page (the page title and the address `https://docs.teslamate.org/docs/configuration/environment_variables`). Keep that to the smallest number of occurrences that reads naturally.
3. Add allow entries for exactly those occurrences to `scripts/name-policy/allow.json`, in the form the neighbouring documentation entries use (id, class, paths, match, max_count, reason and authority). Authority text: "M09-T06 acceptance: the key's location is cited from the source product's public documentation; lead ruling 17 November 2026". That file is yours for these entries only. If the policy's own tests pin the entry count or list, update them in the same commit.
4. Keep every fact of your first pass: nothing about the behaviour is removed, only how the source program is referred to.

## Verify
- `python3 scripts/verify-name-policy.py --strict` exits 0 with `"uncovered": 0`; `python3 -m pytest -q scripts/name-policy` if the policy tests run without a build (otherwise say so); `python3 scripts/verify-repository-layout.py`; `python3 scripts/verify-provenance.py`; the acceptance block's `verify:` line still finds nothing.

## Constraints
- Files: the five docs and `scripts/name-policy/allow.json` (plus the policy's test files only if they pin the entries). One more conventional commit with a pathspec. Never push, merge or switch another worktree's branch.
- UK English, no em dashes, no time estimates. No builds, no network, no Keychain access. Do not open TeslaMate's source code.

## Done when
- Strict passes, and the RESULT gives the new head and the count of named occurrences per file.
