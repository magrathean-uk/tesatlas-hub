## RESULT P6f-M08-T16
status: done
summary: Case H on a 2.28 GB store (14,000,010 state rows) made with 172de47. The fixed build's main window came after 45.5 s (pass by about 1.6 s). A repeat on a fresh state was refused at 45.6 s; Try Again after the service served gave the main window in 2.3 s.
The cause is new since 172de47 (698ac03a). Before it serves, serve runs hub_awaits_owner_sign_in -> catalogue_check: a full PRAGMA quick_check plus a hash of every pack. That took 44 to 54 s cold in the guest against the hand-over's 45 s serving-check. The old build served at once on the same store.
H2: reopen with the service idle 0.6 s; straight after a restart 1.4 s warm and 10.8 s cold (service about 51.6 s), with no hand-over work and no alert. Guest stopped and confirmed stopped.
changes: .plan/work/M08-T12/guest-proof.md (Part 4 rows H, H-r, H-r Try Again, H2 x2, Case H paragraph); .plan/work/P6f-M08-T16/notes.md, progress.md; evidence ~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-878cd3ca/case-H/ (README, logs 00-34, scripts, guest-files, shots). No source changed, nothing committed.
verification: day lane M08-T16-guest-H, guest booted 13:50:31 to 14:15:07 UTC, tart exit 0, vm-tart list stopped: pass
verification: guest free space 6.7 GiB before, 4.4 GiB with the grown store; store moved by rename (one copy): pass
verification: H pass, H-r refused (step 4 result), H-r Try Again pass, H2 idle/warm/cold pass; Keychain-dialog watcher 0 sightings in every case
verification: guard: capture from 13:55:26 has 78 lines, no Tesla host and no outgoing SYN; the stub refused every Tesla name; /etc/hosts restored
risks: The owner's check also hashes 19 GB of packs at every serve start (not measurable in the guest), so his hand-over is likely to run past the 45 s serving-check. Until each check ends, the API stays closed and the app shows "Hub service: Installed · needs attention".
risks: I re-ran push.sh at 13:55 and wiped the guest run folder. The block copy was rebuilt, and the stub and capture restarted, but the capture of 13:51:33 to 13:55:26 (state making against the stub) and three state screenshots are lost.
risks: Not checked: what readiness the owner's service reports during its 12 to 14 minute hand-back publication. serving-check accepts only ready and between_windows.
questions_for_g: none
### Findings
| Case | Time | Result |
|---|---|---|
| store | 2,280,214,528 B, 556,693 pages, 14,000,010 rows (table 1,343 MiB, index 830 MiB), parented head on the car's own sync base; old build accepts it | made |
| old service on it | serving at first probe (+0.0 s), status 0.04 s, 1.2 CPU s in 90 s | never busy |
| H hand-over (cache purged) | bootout, disable, bootstrap, serving-check 45; no kickstart; service served at +44.0 s; main window 45.5 s, same account, car and generation, earlier plist gone, no alert | pass by about 1.6 s |
| H-r repeat | service served at +54.1 s; alert at 45.6 s: "the Hub service did not start under its current name: the Hub service is not serving its configuration on its listener"; earlier plist and note kept | refused |
| H-r Try Again | already serving, no restart; main window at the front | 2.3 s, pass |
| H2 idle | no hand-over requests | 0.6 s, pass |
| H2 after restart | warm 1.4 s (service 3.8 s); cold 10.8 s (service about 51.6 s); "Installed · needs attention" until served | pass |
Plain line: an owner with a 2 GB store is not shown to come through the upgrade. In the guest, one of two cold hand-overs was refused, and his store also carries 19 GB of packs that the check hashes. During the upgrade he sees no window, only the Dock icon, until the confirmation or the alert. After any later restart the window says "Installed · needs attention" until the check ends. Cause and options: .plan/work/P6f-M08-T16/notes.md.
