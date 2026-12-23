# FIX-B4 round 2 - #102 coverage evidence

Same worktree and branch as round 1. Read DAY-RULES.md (lane label tesatlas-FIX-B4) and
/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/FIX-B4.md for limits, and your round 1 notes.

Lead's ruling for #102: a car keeps whole-window coverage if any observation for it arrived
during the window; a car with none gets no coverage. Implement it in collection_coverage.rs
(and the import_seam_coverage tests that pin the old rule), one commit ending "Fixes #102",
focused tests and clippy through the lane, the four gates, a "Round 2" section in notes.md,
RESULT block. #13 stays out of scope.
