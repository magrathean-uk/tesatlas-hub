# Brief M05-T12 - the one repair after the review of the App rename's literal sweep

## Context
- Your sweep is commit 40b5fcf3 on branch `task/M05-T12-rename-literal-sweep` (your working directory is its worktree). The independent review: `.plan/work/REV-CL-M05-T12/findings.md` with `evidence.md` beside it (in the App repository's plan folder). No blocking defect; four should-fix items and five notes. This is the one repair; the App's gate, which runs these tests, is the executing check afterwards.
- The lead has merged your `keep-additions.txt` into the rename tool's keep-list (`/Users/owner/dev/source/teslatlas-service/scripts/rename/keep.txt`, 83 new rules). With them, `python3 /Users/owner/dev/source/teslatlas-service/scripts/rename/tesatlas-rename.py --repo . --check` still ends with `TOTAL changed=86 ... unknown=0`: 86 places the tool would rename again.

## Task
1. Should-fix 1: the four Dev UI tests that launch `com.magrathean.TesatlasApp.dev` while the project builds `com.magrathean.TeslatlasApp.dev` (the review lists the lines). Make tests and project agree on the identifier the project builds.
2. Should-fix 2: the continued-processing proof. The script expects one spelling of the proof prefix and the UI test prints the other. Find what the app itself prints and parses, and make the script, the UI test and the app agree on that.
3. Should-fix 3: bring the rename tool's check to `changed=0 unknown=0` for this repository. For each of the 86 places decide: it is one of your restorations and must keep its bytes (then give it the inline keep marker the tool honours, or write the missing rule into `.plan/work/M05-T12/keep-additions-2.txt` for the lead to merge), or it is a leftover that should carry the current name (then rename it and whatever reads it together). Say how many went each way.
4. Should-fix 4: the pins that live only in `.plan/work/M05-T12/verify.sh` (the prepared-pack payload, the drive-detail activity type, the Spotlight domain, the Dev bundle identifier, the earlier background-task identifiers, the PGO flush kind and the ledger kind) move into a check the App's gate already runs (for example `Scripts/check-product-identity.py` and its test), as literal bytes.
5. Note 1 of the review (about seventy debug launch keys, tuning switches and proof file names restored without need) is left as it is: they are consistent now. List them in one line each group in `.plan/work/M05-T12/kept-without-need.md` so they can be renamed together later.

## Verify
- `bash .plan/work/M05-T12/verify.sh`; the Python tests next to every script you touch (`python3 -B <test file>`); the rename tool's check as above, ending `changed=0 unknown=0` (or, if rules for the lead remain, `changed=N` with N equal to the lines covered by `keep-additions-2.txt`, stated).
- No builds, simulators or xcodebuild: the host's build slots are busy with the Hub.

## Constraints
- Files as in your first run, plus `Scripts/check-product-identity.py` and its test. One or two conventional commits with pathspecs. Never push or merge.
- No Keychain call of any kind on this Mac. Do not change the App Store bundle identifier, the StoreKit product identifiers or the Hub wire names. Do not open TeslaMate's source code. UK English, no em dashes.

## Done when
- Items 1 to 5 are done, the verify list passes at your final commit, and the RESULT names that commit and the counts for item 3.
