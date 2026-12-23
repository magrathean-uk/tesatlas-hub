## RESULT EXPL-M02-T07-SHEET
status: done
summary: The owner's part is 6 steps. An operator command sets the window, not the app. The current build cannot produce the "one managed refresh" inside a single 4-hour window.
changes: none in the repo; wrote sheet.md and progress.md only under .plan/work/EXPL-M02-T07-SHEET/
verification: none run (read-only survey: 15 shell commands, rg/sed/ls only; no build, cargo, test or network)
risks: (1) refresh timing, gap 1. (2) No Hub tool prints fence evidence or checks TeslaMate's token row. (3) Captcha behaviour is unknown.
questions_for_g: Gap 1 needs a ruling: approve a second window 6 to 8 hours after sign-in for the refresh, or allow an out-of-window refresh (design.md:276-281, not built). Is the receipt's "one managed refresh" therefore a second approved window?
### Findings
The full 30-line sheet, with the exact on-screen titles and button texts, is in `.plan/work/EXPL-M02-T07-SHEET/sheet.md`.

1. Owner steps, all inside the Hub app (the Tesla page is an in-app window, not the default browser):
   - Approve the window start and expiry in advance (the G gate).
   - Click "Connect Tesla" (`MainWindowController.swift:534-541`).
   - On the page "Choose how Hub connects", "Owner sign-in" is preselected; click "Continue" (`OnboardingWindowController.swift:780,1483`).
   - On the page "Sign in with Tesla", click "Sign in with Tesla" (`:820`).
   - In the window "Connect Tesla Account", type e-mail, password and the second-factor code (`TeslaAuthWindowController.swift:163`).
   - Success closes that window by itself and leads to "Teslatlas Hub is ready" with the row "Cars configured: N" (`OnboardingWindowController.swift:1744-1752`).
   - While the window runs, status rows read "Collection window: Open until <time>". At the end they read "Closed (expired)" (`HubDiagnosticsPresentation.swift:319,348,368`).
   - Failure texts quoted from source are in sheet.md. A closed Tesla window reads "Tesla login was cancelled." Signed in but no cars gives "Retry finding cars", valid 10 minutes (`HubController.swift:2124,2140-2154,4367`).
   - Captcha has no handling or text anywhere in macos/, src/ or docs/. Inferred: it appears inside the Tesla page.
2. The operator sets the window with `teslatlas-hub window issue ... --approver G ... --out GRANT`, then `window open --grant FILE` (`docs/operations/collection-windows.md:91-102`). The ceiling is 4 hours (`src/collection/window.rs:54`). The running service's supervisor stops collection at the deadline, and the egress gate refuses Tesla sends outside an open window (`collection-windows.md:3-6,34-36,185-189`). The app only reads `window status` (`HubController.swift:4436`).
3. Operator order:
   - Preconditions: trust, closed state and no import running.
   - `window host-id`, `window issue`, `window open`, `window status`.
   - The owner signs in; the app runs `setup --all-vehicles` (`HubController.swift:4486`).
   - `status` shows `expiresAt` and `nextRefreshAt` (`src/auth/credential_sign_in/status.rs:12-18`).
   - At expiry, `window status` shows `closeReason` and `lastHandback` (`src/runtime/operator/authority.rs:194-206`).
   - TeslaMate's token-row digest and newest position time are read from its database before and after, with no token value printed.
4. Gaps:
   - No managed refresh fits one window. The access token lasts 8 hours and refresh falls due about 6 hours in (`src/auth/legacy_auth/schedule.rs:19-23,160-176`), but the window ceiling is 4 hours. No operator verb forces a refresh (`src/runtime/operator/cli.rs`).
   - The app cannot open or extend a window (`HubController.swift:4523`).
   - No Hub command prints the fence evidence.
   - `.plan/work/M02-T07/receipt.md` does not exist yet.
   - The docs call the stored login origin `hub_login` (`collection-windows.md:124`); the task block says `OwnLegacyExchange`.
5. Owner attention: 6 steps. A second window for the refresh adds 1 (approval only).

Unknowns: the exact screen that hosts the status rows (`HubController.swift:3065` says "Status"); Tesla's real captcha behaviour; and how the operator reads the fence evidence. A read of `src/storage/db/schema_floor.sql:607` and the `doctor` output would settle the last.
