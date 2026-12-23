## RESULT REV-CX-R2
status: done
summary: Completed both reviews; detailed evidence in .plan/work/REV-CX-R2/findings.md.
changes: .plan/work/REV-CX-R2/findings.md, .plan/work/REV-CX-R2/progress.md
verification: Git source inspection and Python pin/hash/localisation checks PASS; no checkout, builds or tests.
risks: Findings are source traces, not executed reproductions.
questions_for_g: none
### Findings
FIX-B4: F3 closed; repair not approved.
P2 - src/storage/db/observation_persistence.rs:142: an older reply admitted for its newer charge group also unconditionally merges stale vehicle metadata. Battery advances correctly, but an older vehicle_state.car_version overwrites newer firmware in materialised_cars.
TM450-PIN: approved; no P1/P2 defects found in scope.
