## RESULT M02-T18
status: done
summary: The survey found no existing Hub app, LaunchAgent or service, store, config.toml, keyring, Keychain anchor or installer receipt. Some older leftovers are present; they were recorded and left alone.
Before the copy, the INT-B8 app still matched: its `source` line ends in tree/1c7aa560669e8ea6b19557b89897e79c333ea605, its sha256 is 2e0958a9…040e88 and its ad-hoc signature verifies.
`ditto` copied it to /Applications/Teslatlas Hub.app without sudo. The copy is byte-identical (143 files, per-file sha256), its signature verifies and it has no quarantine attribute.
After the copy there is no LaunchAgent plist, no launchd job, no teslatlas-hub process and no Hub support folder.
The evidence folder ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/ (mode 0700) holds first-start.md, after-first-start.md and uninstall.md. uninstall.md includes the hand recovery for an orphan keyring under DEC-121.
changes: /Applications/Teslatlas Hub.app (new copy). In ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/: build-commit.txt, installed-service-binary.sha256, installed-app-files.sha256, survey.md, first-start.md, after-first-start.md, uninstall.md. No tracked file changed and nothing was committed.
verification: Commands that passed: `teslatlas-hub source` and `shasum -a 256` on the lab app and on the installed app; `codesign --verify --deep --strict` on both; `diff -r` and a comparison of the per-file sha256 manifests.
Block verify, run last: `A="/Applications/Teslatlas Hub.app"; H="$A/Contents/Resources/teslatlas-hub"; "$H" source | grep -q 'tree/1c7aa560669e8ea6b19557b89897e79c333ea605$' && shasum -a 256 "$H" | grep -q '^2e0958a9ae7b34c4c9ef80bf89a7c9b3a6397a1ce5772b40669c5cd968040e88' && codesign --verify --deep "$A" && test ! -e ~/Library/LaunchAgents/com.teslatlas.hub.plist && test -s ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/uninstall.md && test -s ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/first-start.md` gave exit 0 (pass).
No cargo, build, test or simulator run was part of this task.
risks: Milestone DoD line 26 still names tree/32a354d and `state = running`. The installed build is 1c7aa56, so the coordinator should update that line to 1c7aa56 before ticking it.
The SQL table names in the hand recovery (credential_pairs, vehicles, v2_base_bindings) are taken from the source at 1c7aa56 and have not been run against a real store.
Internal free space is 27 GB, below the 40 GB warning threshold.
questions_for_g: none
### Findings
- Tests per acceptance line:
  - The app is unchanged before the copy: `source`, sha256 and codesign on the lab app all pass.
  - Survey before install: survey.md.
  - Copy is byte-identical and the signature verifies: `diff -r`, the sha256 manifests and codesign all pass.
  - Not opened and not registered: no plist, `launchctl print` exit 113, `pgrep -x` finds nothing.
  - Records: the seven files listed under changes.
  - Verify line: exit 0.
- No macOS permission, Keychain or first-launch dialog appeared, because nothing was launched.
- Next step for G: the six clicks in install/first-start.md. After that, an agent runs install/after-first-start.md, which checks P2, P3, P4 and P7, confirms the listeners are loopback-only and reads the non-secret status fields.
