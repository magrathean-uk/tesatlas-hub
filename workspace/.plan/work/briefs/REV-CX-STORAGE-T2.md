# Brief REV-CX-STORAGE-T2 - Tier A review of reference-led census and reclaim

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/STORAGE-T2-st2 frozen at acff492e, base main 8c673064 (one commit). Spec: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-STORAGE-SIZE/design.md section 4 and implementation item 2. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T2/notes.md. Task 1 archive layout: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T1/notes.md.
Read with git show, git diff 8c673064..acff492e, git grep. Do not check out, switch branches or build.

Task: correctness and fence only, no style. Above all: can --reclaim delete a file a valid kept record names (current archive generation, its source JSON, a legacy raw pair), a file mid-conversion or mid-publication (task 1 crash states, including a generation written but not yet swapped while the gate is held by an import or backup), anything outside the store, or follow a link? Does it hold the lifetime lock and publication gate for the whole decision-to-unlink span? Are damaged or ambiguous records refused rather than guessed? Report each defect once with file, line and a concrete failure. One pass only.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T2/findings.md with verdict approve or changes required.
