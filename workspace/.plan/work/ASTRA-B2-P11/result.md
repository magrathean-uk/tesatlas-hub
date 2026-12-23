## RESULT ASTRA-B2-P11
status: done
summary: All three part 11 pull requests land as they are (#56, #84, #97). Every defect is real at 0746980d and still on main at bc911e27, since main changed only four test files. Only #97 overlaps the Fleet branch, in different parts of the same files, and it applies cleanly. No overlap with other batch pull requests or the M08-T20 storage design. Eight issues disposed, three questions drafted, PROOFS block written.
changes: .plan/work/ASTRA-INTAKE/b2/part-11.md (programme workspace); hub .plan/work/ASTRA-B2-P11/progress.md
verification: read-only reading of PR diffs and code; git apply --check of the three PR diffs on copies of the task/M09-T12-fleet-app files in scratch: pass; no builds or tests run (the lead runs the proofs on the Mac)
risks: #56 and #84 not checked against a live PostgreSQL; run one guided import on the owner's source before landing. #84 rejects a stored source URL with a malformed % escape (the app cannot produce one). #67's fix touches the credential vault, which the Fleet branch also changes; land it after the Fleet branch.
questions_for_g: Vehicle picker in guided import (owner decision; draft recommends yes, explicit choice, nothing preselected). Whether guided import should require a dedicated read-only database role (#63), which means writing a role into the owner's source database.
### Findings
| PR | Astra severity | Reader severity | Verdict | Reason |
| --- | --- | --- | --- | --- |
| #56 | critical | low | land | One `SET LOCAL row_security = off`: a policy-filtered snapshot now fails instead of passing as complete; no cost, no effect without policies |
| #84 | medium | low | land | The app escapes role and database names and Rust sent them still escaped; decoding once at parse is the correct inverse |
| #97 | low | low | land | Car ID range checked at argument parsing for both commands; touches the same two files as the Fleet branch in different places and applies cleanly |
Issues: #64 and #67 (medium and low) fix before 1.0; #68 (low) fix before 1.0; #63, #65, #66, #69 (low) backlog, plus guide wording for #63 before 1.0; #70 not a defect (amend the binding rule).
