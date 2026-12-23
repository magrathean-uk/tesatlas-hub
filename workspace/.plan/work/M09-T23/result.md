## RESULT M09-T23
status: done
summary: Cause: the state of this Mac, not a Fleet commit. The two test harnesses fed the 5.3 KB take-over script straight into `sh -s`, and the script exits early (20 or 27) at about byte 2,300. When the Mac is short of pipe memory, new pipes get 512 bytes, so the unread rest made the input write fail with "Broken pipe" instead of returning the exit status.
On 0e98f050 both classes pass alone (3 runs each) and after the Fleet classes (559/559). Holding the Mac's pipe memory reproduced the failure: 3 discovery tests failed with "Broken pipe" (38/41).
Fix 14cb53e8: the shell reads the whole script into a test file first, then runs it as `sh -s` from that file. No assertion and no take-over code changed. Live use sends the script over ssh, which reads it in full, so it is not affected.
Counts on 14cb53e8: 41/41 with pipe memory held, 41/41 by name, 957/958 in the whole run (30 classes).
The scratch guard (M08-T33) objects only to HubRenameMigrationTests.swift:202, which is not part of the Fleet work.
changes: macos/TesatlasHubApp/TesatlasHubAppTests/SourceDiscoveryHarness.swift, macos/TesatlasHubApp/TesatlasHubAppTests/SourceDiscoveryHarnessTests.swift, macos/TesatlasHubApp/TesatlasHubAppTests/SourceTakeoverFlowTests.swift
verification: lane step1 on 0e98f050 (each class alone x3: pass; with Fleet classes: pass; with pipe memory held: 3 fail, as expected); lane verify on 14cb53e8 (with pipe memory held: pass 41/41; the two classes by name: pass 41/41; app-all.sh: 957/958, the only failure is HubTestScratchTests, which belongs to M08-T33); verify-repository-layout, verify-provenance, verify-own-code, verify-name-policy --strict: pass
risks: Other app tests that pipe a long script into a shell that can exit early would fail the same way when pipe memory is short; none were found in TesatlasHubAppTests.
questions_for_g: none
### Findings
Notes: .plan/work/M09-T23/notes.md (cause, the run table, the fix, the scratch-guard answer). Job logs: /Volumes/4TB/dev/jobs/teslatlas-service/M09-T23/job-step1/log.txt and job-verify/log.txt.
