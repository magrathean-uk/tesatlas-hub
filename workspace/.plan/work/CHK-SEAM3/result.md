## RESULT CHK-SEAM3
status: done
summary: The collector rerun on 871d4ae passed with the short job folder (S3-8298). The 50 tests that failed at start-up on the socket path now pass, which confirms the path-length cause.
check: pass
checked: 871d4ae382876967db567314816a41e2aa0762c2
Verify: `collection::collector` ran 657 passed, 0 failed, 82 ignored. All 50 earlier failures appear as ok.
With these 50 the whole library suite of 871d4ae stands at 3444 passed, 0 failed, 114 ignored across the two runs.
No open findings. Tasks 2 to 5 were skipped as the brief says. Evidence is in `.plan/work/CHK-SEAM3/evidence.md`.
changes: none (wrote only under `.plan/work/CHK-SEAM3/`)
verification:
- Worktree `HEAD` and `git status --porcelain` at start: 871d4ae, clean, pass.
- `hostload.sh status` with the extra slot (load 10.99, slot free): pass.
- `cargo test --locked --lib collection::collector -- --test-threads=3`, run through `run-job --timeout 1500`, `hostload.sh run --strict --wait 1800`, `retry-lock.sh`, `with-heavy-build-lock.sh`, `nice -n 12` and `run-worktree.sh`: exit 0, pass.
risks:
- The 3444 figure adds two runs of the same commit; the 82 ignored here are a subset of the first run's 114.
- Name-policy and the unguarded negative-test gap noted in CHK-M03-SEAM2 are not covered by this check.
questions_for_g: none
### Findings
- No review findings to judge: `.plan/work/REV-M03-T17/result.md` does not exist, and the brief skips tasks 2 to 5.
- The 50 `collection::collector::tests` failures from CHK-M03-SEAM2: closed. All 50 pass in this rerun (`.plan/work/CHK-M03-SEAM2/failing.txt`, matched against the job log).
