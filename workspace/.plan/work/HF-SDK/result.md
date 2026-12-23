## RESULT HF-SDK
status: done
summary: #250 is fixed in 140e80ee (SDK rotation write is now a compare-and-set against the credential it presented). <unpublished security finding>. The slot job was deferred for load (exit 75), so single changed-file checks ran outside it at nice 15 with one worker. Details are in `.plan/work/HF-SDK/notes.md`.
changes: sdk-typescript/src/hub/client.ts, sdk-typescript/tests/unit/hub-client-logout.test.ts, sdk-typescript/tests/unit/next-hub-authority.test.ts, <unpublished security finding>
verification:
- H13-F1 test: fail on base, pass after the fix. Logs are in `/Volumes/4TB/dev/work/jobs/tesatlas/HF-SDK/out`.
- SDK unit files hub-client-logout (48), next-hub-authority (8), hub-client, lifecycle-remediation and hub-acceptance-evidence: pass. The other SDK unit files were not run.
- SDK biome lint and format: pass.
- SDK typecheck: exit 2, the 3 known baseline errors only, none new.
- <unpublished security finding>
- Layout, provenance, own-code and name-policy gates: pass.
- cargo check and clippy: not run, no Rust change. Swift: no change.
risks:
- <unpublished security finding>
- <unpublished security finding>
- Neighbour test `next-hub-authority` "single credential" encoded the old unconditional write: its second store load returned a different credential and still expected a save. I changed it to expect the extra compare-and-set read (loads 2) and kept its intent.
questions_for_g: none
### Findings
- #250: fixed. Test "H13-F1 (#250): an ordinary rotation that finishes after a pairing keeps the paired credential", commit 140e80ee.
- <unpublished security finding>
