# Cleanup ledger
<!-- Deletions are outright (git rm) from a G-approved list. Git history is the archive. -->
| path | reason | evidence nothing references it | approved | commit |
|---|---|---|---|---|
| src/ | untracked; no content (empty dirs and .DS_Store only) | rg -n -F "src/" over git ls-files minus .plan/: hits are product-relative paths (app/, hub/, docs archive), none root-level | G round 2 | n/a (untracked; Trash: teslatlas-M00-T12-20261108T151251Z) |
| sites/ | untracked; no content (empty dirs and .DS_Store only) | rg -n -F "sites/" over git ls-files minus .plan/: only absolute ~/.codex artifact paths in an archived JSON | G round 2 | n/a (untracked; Trash: teslatlas-M00-T12-20261108T151251Z) |
| child-local-files/ | untracked; no content (empty dirs and .DS_Store only) | rg -n -F "child-local-files/" over git ls-files minus .plan/: 0 hits | G round 2 | n/a (untracked; Trash: teslatlas-M00-T12-20261108T151251Z) |

## 10 November 2026 wind-down (G: "delete build rubbish etc not needed after")
- Moved to `/Volumes/4TB/.Trashes/501/tesatlas-build-rubbish-20261110` with `MANIFEST.txt` (G empties the Trash): the cargo build output of the frozen lab mirrors m2v1g, m2v2a, ind-12, m2demo, m2v1 and m2v1-r6check (about 99 GB), and 7 orphaned App worktree folders (M00-T03, M00-T27, m02t06-red-6cb2e484, ro-REV-M00-T01, ro-REV-M00-T12, ro-REV-M00-T16, ro-REV-M01-T04).
- Deleted (own CLEAN_DEV_BUILDS): `/Volumes/4TB/machine/cache/builds/c-0cf06575177d/{teslatlas-app-M00-T15,teslatlas-app-M00-T15-ios,v1-r4-full}` (4.3 GB).
- Removed clean worktrees with `git worktree remove` (branches kept): hub M08-T01, M01-T14h, flake-check-main; 12 workspace worktrees from 7 November.
- Left for G: six `appkit-*` worktrees of a separate clone and two `v1-r9b-*` folders under `/Volumes/4TB/dev/worktrees/teslatlas-service/`; m2v2b's build output (stage B still running at the pause).

- Leftover directory `/Volumes/4TB/dev/work/worktrees/app/fast-first-sync` (9 Dec 2026): worktree deregistered after merge but ignored files remain; `clean-development rm` refuses (no git repo). Remove by hand or let the nightly run take it.
