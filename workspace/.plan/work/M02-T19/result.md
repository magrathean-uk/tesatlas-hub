## RESULT M02-T19
status: done
summary: Step 1 (read-only) was clean. The installed build is 1c7aa56 and matches hub main and its binary sha256. The service is running idle (pid 62041), listening only on 127.0.0.1:8080, with no UDP socket, no established connection and no setup marker; the window was closed and untrusted.
Step 2 followed runbook section 1: `window issuer-init` exited 0 and wrote the key file (0600) to the session scratch, the ledger to `window-issuer/` (700) and its pin to the Keychain. G approved the 1Password prompt and the Document item <issuer-key-item> was created.
Read-back: `op document get` and `op read` of the reference both gave the same sha256 as the local file. The scratch key copy was then removed.
`window trust` exited 0 (epoch 1). P5 passes (700) and P6 passes (closed, trusted true, faulted false). No window was opened, no sign-in happened and there was no Tesla traffic. The key value was never printed.
KEYREF `<issuer-key-reference>`; item uuid <item-id>.
changes: no tracked files. Records under ~/dev/machine/records/teslatlas/hub-evidence/: window-issuer/ (ledger.jsonl, issuer.lock), M02-T07/install/after-first-start-result.md, M02-T07/install/issuer.md, M02-T07/issuer-trust.json (public trust document, path from the runbook). Also new: one 1Password item, and Keychain items <issuer-key-item> (the ledger pin) and <issuer-key-item> (the Hub's trust anchor).
verification: after-first-start checks for the plist, P2, P3, P4, listeners, status, window status, P7 and setup marker all as expected. sha256 read-back via document get and via op read both the same. P5: 700, pass. P6: phase closed, trusted true, faulted false, pass. Block verify `test "$(stat -f %Lp .../window-issuer)" = 700 && ".../teslatlas-hub" window status | grep -q '"trusted": *true'` gave exit 0, pass.
risks: The item title spells "Tesatlas" exactly as the block gives it; issuance must use that exact reference. P0 cannot be checked with `devices list` because this build has no such subcommand, so the window run needs another way to check P0. issuer-trust.json is in M02-T07/, as the runbook says, which is outside the block's files list.
questions_for_g: none
