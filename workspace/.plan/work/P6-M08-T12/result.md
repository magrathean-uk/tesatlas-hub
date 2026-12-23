## RESULT P6-M08-T12
status: done
summary: The renamed build 1ac8196a took over from the 172de47 bundle in the guest with no Keychain dialog: data, service, config paths, settings, backup password, window anchors, credential-recovery export, kill -9 resume and collector-busy refusal all passed.
Step 11 behaved as DEC-181 describes: an unlock dialog appeared, the load ended after two 5 s bounded reads, no helper was killed, securityd kept the same pid and no crash report appeared. After an unlock in the GUI session the next load finished.
Step 12: the old-format export blocks Delete Hub and Data ("Nothing was changed"). With it moved out, earlier-name folders and both settings domains are removed.
Step 4 "no onboarding" not shown: a Hub with no car shows the welcome in both builds. Step 9 notification permission: not done, because neither build asks for it.
Guest stopped from inside (`vm-tart list`: stopped), slot released.
changes: no source; outside the repo: .plan/work/M08-T12/guest-proof.md (workspace), ~/dev/machine/records/teslatlas/hub-evidence/M08-T12/guest-proof-1ac8196a/, .plan/work/P6-M08-T12/progress.md and notes.md
verification: scripts/build-macos-app.sh via run-worktree, cargo 1.98.1: pass; codesign -dvv both bundles (same team <apple-team-id> and service identifier): pass; guest steps 1-8, 10, 11, 12: pass; step 4 onboarding item: not shown; step 9 unit test with TESATLAS_HUB_KEYCHAIN_GUEST=1 (1 passed): pass, notification item not done; guest stopped: pass
risks: The "no onboarding" item needs a Hub with a configured car to prove. Earlier-name anchor items are never removed after a current write, so they stay in the Keychain. The release-note line "macOS asks again … notifications" does not match this build.
questions_for_g: none
### Findings
- Table, notes 1-5: .plan/work/M08-T12/guest-proof.md (workspace, outside the repo)
- Step 2/10 set-up deviation: the old app's "Pair a phone…" set up LAN TLS, then the old Restart refused ("at least one configured vehicle is required"); the bind was set to 127.0.0.1:8443 by hand so the Hub would create its cursor key.
- Step 8 needed one lab step: the leftover earlier-name consumption anchor (epoch 1) blocked the scratch Hub's trust; with it deleted, `window open` gave `collector_busy: another collector holds this host`.
- Step 11: unlocking over SSH did not unlock the keychain for the GUI session (the dialog came back); an unlock inside the GUI session did.
- The window-claim folders under both spellings are not deletion roots, the same as on main.
