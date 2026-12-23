## RESULT REV-M00-T17
status: done
summary:
verdict: changes-required
reviewed: 53cd68fca91e41243c3e8778bb0c4329009b15ff
One required change: confirmed pre-child failures can still retain the lock indefinitely.
changes: none
verification: `bash scripts/dev/test-with-heavy-build-lock.sh && scripts/gate.sh syntax` blocked by sandbox, exit 2; first diagnostic: `mkdir: /Volumes/4TB/dev/lab/teslatlas-v7/locks/test-wrapper-60920: Operation not permitted`. Separate `scripts/gate.sh syntax` PASS; `git diff --check main...HEAD` PASS.
risks: Runtime acceptance remains untestable here; merge.sh --verify remains the gate. `clean-development doctor` exited 1 with GUI environment, DerivedData and lifecycle-lock findings; no repairs attempted.
questions_for_g: none
### Findings
- MET: leading `--` removed before command dispatch - scripts/dev/with-heavy-build-lock.sh:9.
- NOT MET: every failure before a child exists must release promptly - scripts/dev/with-heavy-build-lock.sh:107,125,148.
- MET by inspection: held-lock exit 75 and holder record, storage exit 2, signal forwarding and normal child exit remain unchanged - scripts/dev/with-heavy-build-lock.sh:22,55,86,119,160.
- MET by inspection: required test cases use a temporary lab lock and cleanup targets test-created paths - scripts/dev/test-with-heavy-build-lock.sh:8,12,18,19,20,23,24. Runtime execution UNTESTABLE because of sandbox restrictions.
- DoD: workspace shell syntax and plan gate PASS; no other milestone DoD closure claimed.
- Scope: both changed paths match the files line; no unexplained paths.
- Security: no added credentials, injection paths, unsafe deserialisation or dependencies; both scripts are mode 100755.
1. scripts/dev/with-heavy-build-lock.sh:125: Any exception outside the `OSError` handler sets `containment_failed`, and line 148 enters the permanent retain loop even when `child is None`. The explicit pre-dispatch `InterruptedError` at line 107 triggers this; non-`OSError` spawn failures also remain affected. Release and exit 126 for confirmed pre-child failures, retain only for a successfully started child, and add regression coverage.
- Non-blocking suggestions: none.
