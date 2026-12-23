## RESULT EXPL-M02-OWNER
status: done
summary: Case 2 answer is YES. The app can show a failure while the service stores the pair, and it offers no retry. Case 1 is honest and offers a retry. Orphan packs are never deleted. Backup would archive them, and sync is inferred safe. Two small fixes follow.
changes: none (Write was disabled, so no notes.md or progress.md; the full sheet is in this block)
verification: read-only rg and sed, about 19 shell commands (pass); no builds or tests run
risks: 1) The status path that sets accountState (HubController.swift:6209) was not traced to the vault pair. 2) The restore code and the sync serving query were not read. 3) The app-quit path in case 3 is inferred.
questions_for_g: Make the two small fixes below? Recommendation: yes to the first, and the second later.
### Findings
- **Case 2: YES.** The app reports a failure while a pair may be stored.
  - The CLI's own forward timeout is 180 s (`src/application/main/dispatch.rs:247,408`; `src/runtime/operator/channel.rs:398-399`). That is before the app's 300 s (`macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:1169`), so the app's timer fires only if the CLI itself hangs.
  - At 180 s the CLI exits with `control_channel_failed` and the text "answer did not arrive" (`channel.rs:59,182,408`).
  - `signInError` knows only six codes (`HubController.swift:4446`), so the raw CLI text is shown with no message key.
  - This failure path stores no retry grant and does not refresh (`:4261-4288`). The retry grant exists only for discovery failures, so no retry is offered and only "Sign in with Tesla" remains (`OnboardingWindowController.swift:825`).
  - The service keeps running: custody is held through the exchange and discovery (`dispatch.rs:601-617`), and a reply to a gone client is ignored (`channel.rs:551-552`).
  - The owner can therefore believe nothing is stored while a valid pair sits in the vault. A new sign-in during the stall gets "another sign-in is in progress" (`dispatch.rs:605-608`). After the stall it exchanges a new code and replaces the pair (`exchange.rs:195,204`).
  - Whether the app shows Connected afterwards is undetermined. Status sets `accountState` from `selectedPresent`, `legacyPresent` or `fleetPresent` (`HubController.swift:6209`).
- **Case 1: honest, with a retry.** The report becomes `HubOwnerDiscoveryFailure` with key `hub.signIn.discovery.windowClosed` ("You are signed in, but the collection window closed...", `HubController.swift:2135`).
  - The button "Retry finding cars" (`hub.signIn.discovery.retry`) is offered while the grant is held for 10 minutes (`HubController.swift:4261-4272,4350`; `OnboardingWindowController.swift:825`).
  - The service resumes only from an in-memory record, for 600 s, if the stored pair is unchanged (`exchange.rs:154-182`).
- **Case 3: the retry disappears, the pair stays.**
  - The grant lives only in app memory. A quit loses it, and expiry drops it at 10 minutes (`HubController.swift:4331-4345`). The owner then sees `hub.signIn.discovery.expired` ("can no longer be resumed", `Onboarding:1706-1730`).
  - The service's resume record is lost if the service restarts. A fresh sign-in replaces the pair.
  - Inferred: after a quit mid-stall, relaunch shows nothing held and no message.
- **Q B: orphans are never deleted.**
  - The collector publishes in this order: reserve sequence, write pack file, finalise (`src/collection/collector/projection.rs:1031-1048`). That path never calls `remove_unretained_pack`. Its other callers are the importer, `updates_delivery.rs:1391` and `physical_v3_admission.rs:78,192`.
  - The startup sweep removes only `.staging` temp files (`src/sync/hub_pack/validation_helpers.rs:279`; `src/storage/db/store_opening.rs:102`).
  - A later publication writes a new pack under a new UUID (`projection.rs:1035`), so it never reuses or removes the orphan.
  - Discovery reaches this path with an empty snapshot list (`src/collection/collector/fleet_setup.rs:478-486`). Inferred: it publishes a full snapshot when the car has no v2 base.
- **Can an orphan be mistaken for a published pack?**
  - Backup: yes, it archives every canonical file in `packs/sha256` by directory, not by catalogue (`src/storage/data_recovery/encrypted_backup.rs:1026-1045`), so orphans bloat backups and come back on restore as files.
  - Sync: inferred no. Its only `read_dir` targets `.staging` (`src/sync/prepared_map.rs:1660`), so it appears to serve from catalogue rows. Not read: restore code and the serving query.
- **Smallest changes.**
  - Fix 1 (app only): map `control_channel_failed` and `commandTimedOut` on `setup` in `signInError` to a new line, "Hub did not confirm the sign-in; it may be stored; check Hub status before signing in again". Run a status refresh after it. This mirrors `src/auth/credential_sign_in/messages.rs:58`.
  - Fix 2 (service): on error after the pack write in `projection.rs:1046`, call `remove_unretained_pack` under the publication gate.
