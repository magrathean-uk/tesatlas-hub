# M08-T37 leftover (direct fix, no further review)

Worktree /Volumes/4TB/dev/worktrees/hub/M08-T37, branch task/M08-T37-t37. First `git merge --ff-only origin/main` is NOT allowed; instead base your fix on the branch as it is (0d227d38, already on main).
Read DAY-RULES.md (lane label tesatlas-M08-T37; all rules apply).

Fix the one finding in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T37b/findings.md: an HTTP status that does not prove the vehicle refused (5xx, 408, 429 and any gateway/upstream failure) after a send must be reported as the unknown outcome ("may have been sent") with the receipt, like a transport error; only explicit provider rejections stay "rejected". Add a focused test (HTTP 504 after a Flash Lights send).
Through the lane: cargo clippy --locked --all-targets -D warnings; the focused tests named in .plan/work/M08-T37/result.md plus your new test; the four gates. Commit with pathspecs; update notes.md; RESULT. No Tesla traffic, never cargo fmt.
