## RESULT M06-T17
status: done
summary: The branch is rebased onto main da80b1d with no conflicts. Head is efee3b2, and it keeps both M06-T19's truthful-completion and Finder-metadata behaviour and this task's service-owned password item and app hand-off. Both test runs pass at that head.
The CR-1 guest proof is complete. Three app builds (4e29495, 5315d02, efee3b2) are each tied to their source by the commit in the app, the sha256 of the app and of the bundled service, and `codesign -dvv`.
In the guest, the old build shows its own refusal text. A password saved by the 5315d02 build is read, compared and replaced by the head build with no prompt, and the head build refuses a password ending in a line break. The guest was stopped afterwards and no Keychain prompt appeared on the host or in the guest.
I added 5315d02 as a third build because 4e29495 is ad-hoc signed, as CR-1 found, so it cannot show access surviving an update. The rebase was the only repository change, so there was nothing new to commit, and `git status --porcelain` is empty.
changes: the branch was rebased onto main (13 commits rewritten, no new commit); outside the repo: .plan/work/M06-T17/evidence.md (Run 6 section), .plan/work/M06-T17/progress.md, .plan/work/M06-T17/probe2/host-run6.sh, .plan/work/M06-T17/probe2/guest-hub6.sh
verification: cargo check --locked --tests at efee3b2 pass (job m06t17-r6check); cargo test --locked --lib backup_ -- --test-threads 3 pass, 77 passed 0 failed 1 ignored; scripts/test-macos-appkit-focused.sh BackupSettingsTests pass, exit 0 (the class has 28 test methods; the script runs xcodebuild in quiet mode, so it prints no count); scripts/build-macos-app.sh at 4e29495, 5315d02 and efee3b2 pass; guest hand-off journey pass, exit 0, no Keychain prompt at any step; all of this ran in heavy job /Volumes/4TB/dev/jobs/teslatlas-service/m06t17-r6, one slot
risks: The guest journey runs each app's bundled teslatlas-hub with exactly the arguments and input framing the app uses; the app's window was not driven. The test fixture passwords remain in the disposable guest's login keychain (accounts under /Users/admin/sp-hub6/).
questions_for_g: none
### Findings
| Build | Commit | Service sha256 | Identifier | Team | Result |
|---|---|---|---|---|---|
| old | 4e29495 | ed2546c1a9e2… | teslatlas_hub-ab6b7c3274fc662e (ad-hoc) | not set | Refuses the new password with "no line ends or NUL bytes", text found only in 4e29495's source; cannot read the signed builds' password |
| mid | 5315d02 | 07bb540fcf2a… | uk.magrathean.teslatlas.hub.service | <apple-team-id> | Saves the password; reads it back as equal after the head build replaced it |
| new | efee3b2 | cba2cc2bc7be… | uk.magrathean.teslatlas.hub.service | <apple-team-id> | Reads mid's password without a prompt; refuses a password ending in a line break with "must not end in a line break", text found only at head |
The app executable is ad-hoc signed as eu.teslatlas.hub.app in all three builds, and every bundle verifies in the guest. Full sha256 and codesign output are in .plan/work/M06-T17/evidence.md (Run 6). The raw guest log is /Volumes/4TB/dev/jobs/teslatlas-service/m06t17-r6/guest-journey.log.
