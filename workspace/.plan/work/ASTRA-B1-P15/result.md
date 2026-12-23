## RESULT ASTRA-B1-P15
status: done
summary: All three PRs read at deb0b194, main 259bf7dd and their branches. None of the files they touch has changed on main, and none of the four landing branches I could find locally touches them (the start-up admission branch was not among them). #19 hold: a flush on every commit reverses an earlier recorded decision, adds to the new intake latency figure, and breaks a macOS-only test. #25 land-with-change: drop SQLITE_OPEN_NOFOLLOW. #40 land-with-change: the production start path creates the data root before the new barrier runs. No open issues for this part; P15-F03 stays with Part 01.
changes: .plan/work/ASTRA-INTAKE/b1/part-15.md (in the workspace root), hub/.plan/work/ASTRA-B1-P15/progress.md
verification: none (read-only brief; no builds or tests run)
risks: #25 as it stands would stop installs whose data path runs through a symlinked folder (for example /var or /tmp on a Mac, or a linked home or data drive), and the workspace's routed TMPDIR hides this in tests; #40 as it stands passes its proof but never syncs the folder above the data root on the real init and serve paths; #19's cost on the owner's Mac is unmeasured
questions_for_g: Should every saved write be flushed to the drive (safest after a power cut, but adds delay to every live sample), or only pairing, revocation and identity writes? Recommend flushing everything if the Mac measurement keeps intake latency inside the M04-T11 budget, otherwise only those three.
### Findings
| PR | severity (claimed / read) | verdict | reason |
| --- | --- | --- | --- |
| #19 | critical / medium | hold | Flushing the drive cache on every commit puts a flush on every live sample's commit and reverses the decision recorded in C5-R3-03 and R3C-02. It breaks the macOS test src/storage/db/tests/r3_fix_round.rs:81. Measure M04-T11 intake latency on the Mac, then either land with that test updated or limit the flush to pairing, revocation and identity writes. |
| #25 | medium / low | land-with-change | Checking the data folder and catalogue before every read is right and costs a few file checks per open. Remove SQLITE_OPEN_NOFOLLOW at pr/25:src/storage/db/store_opening.rs:155,502,510: it rejects any symlinked folder on the path, and the test passes without it. |
| #40 | critical / low | land-with-change | (a) The lifetime lock creates the data root earlier without a sync (src/platform/user_lifetime_lock.rs:80), so it needs the same durable creation plus a test that admits, then initialises. (b) Use durable_sync_fd so macOS gets F_FULLFSYNC. (c) Sync after protect in walk (src/platform/private_directory.rs:212,223), so a failed sync cannot leave an unprotected folder. |
Issues: none open for part 15. P15-F03 (extended ACLs): fix before the Hub is installed on the owner's Mac if Part 01 shows it is real. #40 residual (a retry after an interrupted creation never syncs that folder): backlog.
Owner questions: directory sync, ACL sequencing and alias history are already settled as rules; drafts are in the file. One new question from #19 is in questions_for_g.
Mac checks:
- #25: run the proof with the default TMPDIR, then one backup verify and restore.
- #40: a fresh install through the app's LaunchAgent, and F_FULLFSYNC on a directory on APFS.
- #19: c5_r3_03 plus the latency measurement.
PROOFS
25 d7b6961bb541b2b61bb33feb31b8cf9d619377c3 5a57d082392fde1379beb9d7175bdf7fb92494e0 lib=catalogue_path_admission
40 bfee4f79cd4a0c5ccd7b116c2de0ee2170c8fec8 f431fc2b6d54fb48324e0fd26e6c67f95b674405 lib=directory_parent_persistence lib=p3bf5_creating_and_tightening_a_directory_move_the_file_counter
