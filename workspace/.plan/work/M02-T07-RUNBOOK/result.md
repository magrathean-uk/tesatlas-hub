## RESULT M02-T07-RUNBOOK
status: done
summary: The runbook is at .plan/work/M02-T07-RUNBOOK/runbook.md, sections 1 to 9 plus the unknowns. START is the only placeholder and every command is given exactly.
Window 2 start = max(sign-in + 6 h, nextRefreshAt + 2 min), rounded up to 5 min, and runs for 60 min. A check prints FITS or OUTSIDE, and each OUTSIDE case has its own step.
On this Mac today: no Hub app, no LaunchAgent and no service; `window status` could not be read. The issuer was never set up (window-issuer/ is absent). hub-evidence is mode 700. The Mac15,7 is on AC power.
changes: .plan/work/M02-T07-RUNBOOK/runbook.md, .plan/work/M02-T07-RUNBOOK/progress.md (no repo files)
verification: read-only local commands only (plist, launchctl, mdfind, stat, pmset -g, sysctl): pass. Nothing built or run against Tesla. The task's verify was not run because the receipt does not exist yet.
risks: (1) The TeslaMate evidence needs a live `ssh <private-server>` read-only route, which M03-T01 source.md:27 says needs a new decision. (2) TeslaMate renews its own token, so a digest that is "unchanged" across the whole 7.5 h is not guaranteed; the receipt compares it across each window instead. (3) The receipt path differs: the milestone is repo: workspace, but the brief names hub/.plan/work/M02-T07/receipt.md.
questions_for_g: Can the two read-only TeslaMate queries (token-row digest, newest position per car) run over `ssh <private-server>` at four points around the windows? I recommend yes: reads only, nothing changes on the <private-server>.
### Findings
Answer: two G-approved windows (30 min, then 60 min about 6 h after the sign-in), with an 8 h 15 min caffeinate hold under run-job. The proof is a read-only check of the Hub store, the app's status rows and TeslaMate's database.
- Refresh timing: expires_at = min(t+expires_in, exp-300) and nextRefreshAt = expires_at - span/4, so about 5 h 56 min for an 8 h token (src/auth/legacy_auth/schedule.rs:165-179, credential_vault.rs:887-890). The refresh is due once now >= N (schedule.rs:195, legacy_auth/authority.rs:145-155).
- An expired access token is refreshed by itself in the next open window with no new sign-in (authority.rs:148-152). Only a rejected refresh token gives relogin_needed and "Re-login needed: sign in again in the next open window" (HubDiagnosticsPresentation.swift:307).
- Window time keeps counting while the Mac sleeps (collection/window/clock.rs:38-42). A reboot closes a pending or open window as "reboot" (collection-windows.md:231).
- Refresh proof and fence: the credential_refresh_attempts row and its outbound_request_receipts row are written before the send (storage/db/credential_pairs.rs:1000-1044; schema_floor.sql:550-589,1132-1146). "Fence held" means no row has outcome 'started'.
- Build commit: `teslatlas-hub source` prints .../tree/<commit> (lib.rs:59-63, dispatch.rs:950). The binary is <app>/Contents/Resources/teslatlas-hub and the LaunchAgent is com.teslatlas.hub (HubLaunchAgent.swift:46,63).
- The stored origin is `hub_login` (credential_envelope.rs:71); the task block's name `OwnLegacyExchange` is only a label.
- Owner sentence: the app shows "Collection window: Closed (expired)" and "Credential state: Valid until <time>". The app has no wording for an expired token (HubDiagnosticsPresentation.swift:219-220,305,334).
- START must be at or before 16:20 GMT for both windows to fall on the same day.
Unknowns (runbook's final section): who installs the reviewed build and which 1Password item holds the issuer key; Tesla's refresh-token lifetime; whether every collector send writes a receipt row; positions only advance while the car is awake; captcha has no handling in the app.
