## RESULT SHOTS-M02-T22
status: done
summary: All 10 pages were drawn offscreen for both builds, and nothing was opened or brought to the front. The 10 side-by-side images and index.md are in ~/dev/machine/records/teslatlas/design/M02-T22/. Pages 1, 2, 5, 9 and 10 are identical old and new. The changes are on page 3 and 4 (Fleet wording), page 6 (error line becomes the idle notice), page 7 (centred layout, no sign-in button) and page 8 (failure line in a warning card).
changes: none in the repository. Output only in ~/dev/machine/records/teslatlas/design/M02-T22/ (old-*, new-*, side-*.png, index.md) and .plan/work/SHOTS-M02-T22/ (harness.swift, runone.sh, side.py, job logs). Both detached worktrees were removed without --force.
verification: old and new focused test runs through hostload and the heavy-build lock - pass. `ls side-*.png | wc -l` gives 10 (needs at least 7) - pass. `git status --porcelain` in hub is empty, as it was at the start - pass. The sitting state file was checked before each run (stopped null, paused false, last 2c).
risks: Page 7 is the sign-in page as first shown with a window open; no button was pressed. The Fleet set-up page (05) is identical old and new.
questions_for_g: none
