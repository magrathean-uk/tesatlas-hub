# M02-T07 operator runbook: first collection windows, first own sign-in, first managed refresh

Basis: hub 32a354d (read-only survey), DEC-085, DEC-088, DEC-097, DEC-110, milestone M02 (M02-T07 block and
Definition of Done line 25), `docs/operations/collection-windows.md`. Nothing here was run against Tesla.
`START` (UTC, RFC 3339, for example `2026-11-14T10:00:00Z`) is the only placeholder. Every other value is
read or computed by the commands below. The operator is the lead's worker on G's Mac (Mac15,7, a MacBook
Pro); the Hub host and the issuer are that same Mac (DEC-110 "the Mac is kept awake"; collection-windows.md:50).

Plan in one line (DEC-110): window 1 = START to START+30 min, holds the owner's sign-in; window 2 = 60 min,
starting 6 h after the sign-in (computed in section 4), same day, for the Hub's own managed refresh. No new code.

Same-day rule: window 2 ends at most 7 h 35 min after START (30 min + 6 h + 5 min rounding + 60 min), so START
must be at or before 16:20 GMT for both windows to fall on one day.

## 0. Shell set-up (every operator shell)

```sh
START=...                                    # the only placeholder, UTC, from G via the manager chat
F='%Y-%m-%dT%H:%M:%SZ'
EV=~/dev/machine/records/teslatlas/hub-evidence/M02-T07
P=~/Library/LaunchAgents/com.teslatlas.hub.plist
HUB=$(plutil -extract ProgramArguments.0 raw -o - "$P")      # .../Teslatlas Hub.app/Contents/Resources/teslatlas-hub
CFG=$(plutil -extract ProgramArguments.2 raw -o - "$P")      # the service's own --config file
H() { "$HUB" --config "$CFG" "$@"; }
DB=$(H status | jq -r .database.path)
Q() { sqlite3 -readonly "$DB" "$1"; }                         # read-only; the store is WAL, no exclusive lock
W1_END=$(date -u -j -v+30M -f "$F" "$START" "+$F")
STEP=$(date -u -j -v-15M -f "$F" "$START" +%s)                # keep-awake start, Unix seconds
```

Facts: the LaunchAgent label is `com.teslatlas.hub` and runs `<bundle>/Contents/Resources/teslatlas-hub --config
<cfg> serve` (`src/platform/macos_launch_agent.rs:29`, `macos/.../HubLaunchAgent.swift:10-11,46,63,263`).
`window status/open/trust/close` and `setup` are forwarded to the running service (corrected 14 November: `status` runs locally) and refused with
`service_not_running` otherwise; `window host-id` and the issuer verbs run without it (collection-windows.md:14-22).
`--config` is a global flag (`src/runtime/operator/cli.rs:18`). Store journal mode is WAL
(`src/storage/db/catalogue_helpers.rs:584`), so a read-only `sqlite3` beside the service is safe.

## 1. Preconditions (all must hold; stop at the first that fails)

**P0, before everything else (DEC-117, DEC-118, 14 November 2026).** No Tesatlas App is paired with this Hub. Check (corrected 14 November: this build has no `devices list`): `H control paired-devices` prints `[]`, and read-only `sqlite3 -readonly "$HOME/Library/Application Support/Teslatlas Hub/data/hub.sqlite" 'SELECT COUNT(*) FROM paired_devices; SELECT COUNT(*) FROM pairing_challenges;'` gives 0 and 0 (both 0 at 08:45 GMT on 14 November; never `immutable=1` on the live file); if one is active, stop and report, do not revoke it yourself. Reason: until the import seam has landed on `main` (Hub tasks M03-T18 to M03-T21), a Hub that has collected data beside imported history cannot serve the App correctly, so no collection window is opened on a Hub that has a paired App, and the owner's App is paired with this Hub only after the seam has landed and the lead says so.

| # | Condition | Read-only check | Pass |
|---|---|---|---|
| P1 | The guard review approved | `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T02/result.md` | exit 0 (M02 DoD line 24 is ticked) |
| P2 | Hub app installed, LaunchAgent present | `test -f "$P" && case "$HUB" in *.app/Contents/Resources/teslatlas-hub) echo ok;; esac` | `ok` |
| P3 | Installed build is the reviewed commit | `INST=$("$HUB" source)`; `REV=$(git -C /Users/owner/dev/source/teslatlas-service/hub rev-parse main)`; `case "$INST" in */tree/$REV) echo same;; *) echo DIFFERENT;; esac`; `git -C /Users/owner/dev/source/teslatlas-service/hub merge-base --is-ancestor 32a354d "$REV" && echo contains-sign-in` | `same` and `contains-sign-in` |
| P4 | Service running | `launchctl print gui/$(id -u)/com.teslatlas.hub \| grep -E '^\s*(state\|pid) ='` | `state = running` and a pid |
| P5 | Issuer set up on this Mac | `test -d ~/dev/machine/records/teslatlas/hub-evidence/window-issuer && stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence/window-issuer` | directory exists, `700` |
| P6 | Hub trusts the issuer, window closed, no import | `H window status \| jq '{phase,trusted,faulted,closeReason}'` | `phase` `closed`, `trusted` true, `faulted` false; no import running (the app shows no import in progress) |
| P7 | No refused credential kept, store healthy | `H status \| jq '{ready, refused: has("refusedCredentialPurge"), store: .credentialStore.formatState, legacy: .legacyCredentials \| {present,origin,storeState}}'` | `refused` false; `formatState` `complete`; legacy either absent or `hub_login`/`ok` |
| P8 | Evidence directory | `mkdir -p -m 700 "$EV" && stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence "$EV"` | both `700` |
| P9 | Mac on mains power, lid open | `pmset -g batt \| head -1` | `Now drawing from 'AC Power'` |
| P10 | TeslaMate route answers (read-only) | `TMQ "SELECT 1;"` (section 6 defines `TMQ`) | `1` |
| P11 | Baseline taken | section 6 items E4 and E5 written to `$EV/tm-baseline.txt` | file present |

`teslatlas-hub source` prints the corresponding source URL ending in `/tree/<40-hex commit>` and fails on an
unbound build (`src/lib.rs:59-63`, `src/application/main/dispatch.rs:950-951`); an unbound build does not pass P3.

If P3 says DIFFERENT, or the build is unbound, or P2 fails: open no window. Report the installed commit and
`main` to the lead. The fix is a separate task: install the app built from the reviewed `main` (the documented
build path is `docs/guides/build-from-source.md`), then re-run P2 to P7. A commit that is not reviewed `main` is
never used for a window (M02-T07 block: "the window runs on the reviewed build").

State observed on this Mac during the survey (read-only): no `Teslatlas Hub.app` in /Applications or
~/Applications, no `com.teslatlas.hub` LaunchAgent plist, launchd has no `com.teslatlas.hub` service, so P2, P4
and P6 fail today and `window status` could not be read. The issuer ledger directory `window-issuer/` does not
exist (P5 fails: `window issuer-init` has never run here); `hub-evidence` exists with mode 700; `M02-T07/`
does not exist yet. Power: on AC, `sleep 0`, `standby 1`, `powernap 1`, `hibernatemode 3`.

One-time set-up if P5 or P6 fails (before START, not inside a window; no Tesla traffic):
1. Issuer: `"$HUB" window issuer-init --key-out "$TMPDIR/issuer.key" --trust-out "$EV/issuer-trust.json"`;
   store the key file in 1Password, then remove the local copy (collection-windows.md:54-59). The 1Password
   item name is not yet chosen; record it as `KEYREF` in the lead's notes (never in the repo).
2. Trust: with the service running and the window closed, `H window trust "$EV/issuer-trust.json"`
   (collection-windows.md:77-82). Re-check P6.

## 2. Keep-awake hold (operator, not the owner)

Covers START-15 min to beyond window 2 (latest close START+7 h 35 min) plus margin: 8 h 15 min = 29,700 s.
Start it at START-15 min (or earlier; a longer hold costs nothing), detached under `run-job` so it survives
the chat:

```sh
nohup run-job "$EV/keepawake" -- /usr/bin/caffeinate -i -m -s -t 29700 >/dev/null 2>&1 &   # corrected 14 Nov: detached, or the hold dies with the shell
pmset -g assertions | grep -i -E 'caffeinate|PreventUserIdleSystemSleep|PreventSystemSleep'   # must list caffeinate
pmset -g | grep -E '^\s*sleep\b'                                    # reads "sleep prevented by ... caffeinate ..."
```

Flags: `-i` blocks idle system sleep, `-m` blocks disk idle sleep, `-s` blocks system sleep while on AC power,
`-t 29700` ends the hold by itself. No `-d` (the display may sleep; collection does not need it) and no `-u`.

What does not keep a MacBook awake, whatever the hold:
- closing the lid (the Mac sleeps unless it is in clamshell mode with mains power and an external display and
  input attached);
- running on battery: `-s` has no effect off AC power, and low battery forces sleep;
- Apple menu > Sleep, `pmset sleepnow`, or a thermal or low-battery emergency;
- a restart or log-out (the hold and the per-user LaunchAgent both end; see 8f).
Check settings read-only with `pmset -g`, `pmset -g batt` and `pmset -g assertions`; change nothing.

End the hold after window 2's evidence is written: `run-job --kill "$EV/keepawake"`; `$EV/keepawake/.done`
appears when it has exited. If it reaches `-t` first it ends itself. If window 2 moves later (section 4) and the
hold would end before W2_END+15 min, start a second hold with the remaining span.

## 3. Window 1 (30 minutes, sign-in)

Before START (operator; issuer and Hub are this Mac):

```sh
HOST=$("$HUB" window host-id | jq -r .hostId)   # corrected 14 Nov: the command prints JSON; the raw JSON gave host_mismatch
KEY=$(op-cached --path "$KEYREF")             # 0600 file path; never print its content
"$HUB" window issue --key-file "$KEY" --host-id "$HOST" --starts-at "$START" --expires-at "$W1_END" \
  --approver G --reason "M02-T07 window 1: first own sign-in" --approval-ref "DEC-110 start $START" \
  --out "$EV/grant-w1.json"
H window open --grant "$EV/grant-w1.json"
H window status | jq '{phase,trusted,seq,grantDigest,startsAt,deadline}' | tee "$EV/w1-status-open.json"
```
Pass: `phase` `pending` (before START) then `open` at START, `deadline` = W1_END (collection-windows.md:102-107;
`src/runtime/operator/authority.rs:194-207`). The ceiling is 4 h (`src/collection/window.rs:54`).
The app shows "Collection window: Pending from <start> until <end>", then "Open until <end>"
(`HubDiagnosticsPresentation.swift:319-330`).

Owner (once `phase` is `open`; the sheet `.plan/work/EXPL-M02-T07-SHEET/sheet.md` section 1 has his six steps):
"Connect Tesla" > "Continue" (Owner sign-in) > "Sign in with Tesla" > Tesla page in the app's own
"Connect Tesla Account" window (e-mail, password, second factor) > "Checking your Hub" > "Teslatlas Hub is ready",
"Cars configured: N" > "Start Hub" if shown.

Operator, after the app shows "Teslatlas Hub is ready":

```sh
H status | jq '{ready, collectorRunning, collectionAttention, nVehicles: (.vehicles|length),
  legacy: (.legacyCredentials|{present,origin,refreshOwner,storeState,expiresAt,nextRefreshAt})}' \
  | tee "$EV/w1-status-signed-in.json"
H window status | jq '{phase,deadline}'
```
Pass: `legacy.present` true, `origin` `hub_login`, `refreshOwner` `hub`, `storeState` `ok`, `expiresAt` and
`nextRefreshAt` set, `nVehicles` >= 1 (origin written by `src/auth/credential_vault.rs:896`, string
`src/auth/credential_envelope.rs:71`; fields `src/auth/credential_sign_in/status.rs:12-20`,
`src/application/main/dispatch.rs:122-141`). Note: the M02 task block calls this origin `OwnLegacyExchange`;
the stored and printed value is `hub_login`. The app shows "Tesla login: Signed in with the Hub's own login",
"Credential state: Valid until <time>".

At W1_END nothing is typed: the service stops collection and closes (collection-windows.md:185-189). Then:

```sh
H window status | jq '{phase,closeReason,deadline,lastHandback}' | tee "$EV/w1-status-closed.json"
```
Pass: `phase` `closed`, `closeReason` `expired`. The app shows "Collection window: Closed (expired)".

## 4. Computing window 2's start

```sh
SIGNIN=$(Q "SELECT written_at_ms/1000 FROM credential_pairs WHERE slot='owner_api';")
N=$(jq -r .legacy.nextRefreshAt "$EV/w1-status-signed-in.json")
E=$(jq -r .legacy.expiresAt "$EV/w1-status-signed-in.json")
W2=$(( SIGNIN + 21600 ))                       # DEC-110: 6 h after the sign-in
(( W2 < N + 120 )) && W2=$(( N + 120 ))        # never before the refresh is due, plus 2 min
W2=$(( (W2 + 299) / 300 * 300 ))               # round up to 5 minutes
W2_END=$(( W2 + 3600 ))
echo "N-SIGNIN=$(( N - SIGNIN ))s E-SIGNIN=$(( E - SIGNIN ))s W2-SIGNIN=$(( W2 - SIGNIN ))s"
(( W2 - SIGNIN <= 21600 + 600 && N <= W2_END - 2700 && W2 + 900 <= E )) && echo FITS || echo OUTSIDE
date -u -r "$W2" "+$F"; date -u -r "$W2_END" "+$F"
```

Why this works: the stored schedule comes from Tesla's answer at the sign-in send time `t`:
`expires_at = min(t + expires_in, jwt_exp - 300)`, and `next_refresh_at = expires_at - (expires_at - t)/4`
(`src/auth/legacy_auth/schedule.rs:165-179`, skew 300 s at `src/auth/legacy_auth/state.rs:42`; applied at
sign-in by `src/auth/credential_vault.rs:887-890`). For Tesla's 8 h token (`expires_in` 28,800) that is
`nextRefreshAt` about t + 5 h 56 min (JWT with `exp`) or exactly t + 6 h (no `exp`), and `expiresAt` about
t + 7 h 55 min. A refresh is due as soon as `now >= nextRefreshAt` (`schedule.rs:191-197`;
`src/auth/legacy_auth/authority.rs:145-155`), so a window that opens at or after `nextRefreshAt` refreshes as
soon as its collector starts, with the old token still valid for about 1 h 55 min. `written_at_ms` is the
store's write time of the pair (`src/storage/db/credential_pairs.rs:1893-1900`), seconds after `t`.
Margins: W2 starts at least 2 min after `N`, at least 45 min of the window remain after `N` for retries
(60, 120, 240, then 300 s steps, `schedule.rs:51-68`), and W2 starts at least 15 min before `expiresAt`.

If the check prints OUTSIDE:
- `N` later than SIGNIN + 6 h 15 min (Tesla issued a longer lifetime): W2 has already been moved to N + 2 min by
  the second line; this departs from DEC-110's "6 hours after" and needs G's word through the manager chat
  before issuing.
- `expiresAt` earlier than W2 + 15 min (a short lifetime): start W2 at N + 2 min instead (earlier), again with
  G's word. A late window still refreshes (an expired token is owed a refresh, `authority.rs:148-152`), but it
  proves a different path.
- `N` earlier than window 1's end (lifetime under about 40 min): the managed refresh happens inside window 1;
  record it there and tell the lead; window 2 then proves a second refresh.
- W2_END not on START's date: the same-day rule fails; ask G (through the manager) for the next day or an
  earlier START next time.

## 5. Window 2 (60 minutes, managed refresh)

Issue and open it right after window 1 has closed, so the service opens it at W2 without the operator present
(a pending window opens at its start time, collection-windows.md:106-107; a restart on the same boot keeps it,
a reboot closes it, :228-231):

```sh
KEY=$(op-cached --path "$KEYREF")
"$HUB" window issue --key-file "$KEY" --host-id "$HOST" --starts-at "$W2" --expires-at "$W2_END" \
  --approver G --reason "M02-T07 window 2: first managed refresh" --approval-ref "DEC-110 start $START" \
  --out "$EV/grant-w2.json"
H window open --grant "$EV/grant-w2.json"
H window status | jq '{phase,seq,grantDigest,startsAt,deadline}' | tee "$EV/w2-status-pending.json"
```
Pass: `phase` `pending`, `startsAt` = W2, `deadline` = W2_END.

Before the refresh (at or just after W2, while open):
```sh
H window status | jq '{phase,openedAt,deadline}' | tee "$EV/w2-status-open.json"
H status | jq '.legacyCredentials|{present,origin,storeState,expiresAt,nextRefreshAt}' | tee "$EV/w2-cred-before.json"
GEN0=$(Q "SELECT generation FROM credential_pairs WHERE slot='owner_api';")   # a random UUID, not a secret; keep in the shell only
```
After (a few minutes later; repeat until it changes or W2_END):
```sh
H status | jq '.legacyCredentials|{present,origin,storeState,expiresAt,nextRefreshAt}' | tee "$EV/w2-cred-after.json"
Q "SELECT r.outcome, r.started_at_ms/1000, r.completed_at_ms/1000, r.http_status,
          a.output_generation IS NOT NULL, a.input_generation = '$GEN0',
          a.output_generation = (SELECT generation FROM credential_pairs WHERE slot='owner_api')
   FROM credential_refresh_attempts a JOIN outbound_request_receipts r ON r.id = a.receipt_id
   WHERE a.slot = 'owner_api' ORDER BY r.id;" | tee "$EV/w2-refresh-attempts.txt"
```
What proves the refresh, without a token: `expiresAt` and `nextRefreshAt` both later than before (about +6 h
from the refresh), `origin` still `hub_login`, and one attempt row whose receipt is `success`, started inside
[W2, W2_END), whose input is the sign-in generation and whose output is the generation now stored. The refresh
writes a `started` receipt (operation `token_refresh`, transport `legacy_auth`) and its fence row in one
transaction before sending (`src/storage/db/credential_pairs.rs:1000-1044`; tables
`src/storage/db/schema_floor.sql:550-589,1119-1146`) and sets the output generation on success (`:1158`).
At W2_END the window closes by itself as in window 1: `H window status | jq '{phase,closeReason,deadline,lastHandback}' | tee "$EV/w2-status-closed.json"`.

## 6. Evidence for the receipt (read-only commands)

TeslaMate database route on this Mac: the source TeslaMate PostgreSQL runs on the <private-server> in container
`<private-server>` and was read before through `ssh <private-server>` and `docker exec` (`.plan/work/M03-T01/source.md:8`);
the local copy on 127.0.0.1:<port> is a static dump (`source.md:14`) and cannot show live tokens or positions.
`psql` inside the container connects over its local socket, so no password is read on this Mac (inferred from
the stock PostgreSQL image; no secret file was opened). Role and database `teslamate` (as in the copy, `source.md:14`).

```sh
TMQ() { printf '%s\n' 'BEGIN TRANSACTION READ ONLY;' "$1" 'COMMIT;' \
  | ssh <private-server> sudo -n docker exec -i <private-server> psql -U teslamate -d teslamate -At -q -v ON_ERROR_STOP=1; }
```

| # | Item | Command | Pass |
|---|---|---|---|
| E1 | The grant (both windows) | `shasum -a 256 "$EV"/grant-w1.json "$EV"/grant-w2.json`; `jq -r .grantDigest "$EV"/w1-status-open.json "$EV"/w2-status-pending.json`; issuer ledger head: `ls -l ~/dev/machine/records/teslatlas/hub-evidence/window-issuer/` | approver `G`, approval ref names DEC-110 and START; lengths 30 and 60 min |
| E2 | Automatic stop at expiry | `jq '{closeReason,deadline,lastHandback}' "$EV"/w1-status-closed.json "$EV"/w2-status-closed.json`; no Tesla send after either deadline: `Q "SELECT count(*) FROM outbound_request_receipts WHERE started_at_ms >= $W2_END*1000;"` and the same for W1_END up to W2 | `closeReason` `expired` both; counts 0 |
| E3 | Fence held | `Q "SELECT count(*) FROM outbound_request_receipts WHERE operation='token_refresh' AND outcome='started';"` after W2 closes; `Q "SELECT count(*) FROM credential_refresh_attempts a JOIN outbound_request_receipts r ON r.id=a.receipt_id WHERE r.outcome='success' AND a.slot='owner_api';"`; `H status \| jq '.credentialStore.legacyFences'` | 0 unresolved `started`; exactly 1 success; no refresh outside the two windows |
| E4 | TeslaMate's token row unchanged | `TMQ "SELECT encode(sha256(convert_to(t::text,'UTF8')),'hex'), t.updated_at FROM private.tokens t;"` at P11, after W1, before W2, after W2 | the digest is equal across each window (before vs after); prints a digest and a time only, never a value |
| E5 | TeslaMate's positions advancing | `TMQ "SELECT car_id, max(date) FROM positions GROUP BY car_id;"` at the same four points, plus once after the car has been driven or woken by the owner after W2 | the newest time per car moves forward (collection-windows.md:215-218) |
| E6 | Hub collected inside the windows | `jq .lastHandback "$EV"/w1-status-closed.json "$EV"/w2-status-closed.json` (coverage and high-water marks, collection-windows.md:44-46) | coverage > 0 |
| E7 | Build and host | `"$HUB" source`, `sw_vers -productVersion`, `sysctl -n hw.model` | reviewed commit |

Store every raw output in `$EV` (mode 700); the receipt holds only each file's path and sha256
(`shasum -a 256 "$EV"/*`). Never print a token, VIN, address or e-mail; `status` output is filtered with `jq`
above because its `vehicles` block is not needed.

## 7. Receipt template

Write to `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07/receipt.md` (the task is
`repo: workspace`, so its verify reads `.plan/work/M02-T07/receipt.md` from the workspace root; the brief also
names `hub/.plan/work/M02-T07/receipt.md`; see the unknowns). Verify, from the workspace root:
`test -s .plan/work/M02-T07/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M02-T07 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`

```markdown
# M02-T07 receipt: first G-approved windows and managed refresh (redacted attestation)
- repo@sha: hub@<40-hex from `teslatlas-hub source`> (= reviewed main; contains 32a354d)
- host: G's Mac, <hw.model>, macOS <version>; Hub host = issuer host
- approval: G via manager, DEC-110; START <START>; window 1 <START> to <W1_END>; window 2 <W2> to <W2_END>
- keep-awake: caffeinate -i -m -s -t 29700 under run-job, <start> to <end>; pmset assertion seen: yes/no
## Grant
- window 1: seq <n>, grantDigest <hex>, grant sha256 <hex> (<path>)
- window 2: seq <n>, grantDigest <hex>, grant sha256 <hex> (<path>)
## Sign-in (window 1)
- stored at <UTC>; origin hub_login, refreshOwner hub, storeState ok; cars configured <n>
- expiresAt <UTC>, nextRefreshAt <UTC> (N - sign-in = <s> s)
## Managed refresh (window 2)
- attempt started <UTC>, outcome success, input = sign-in generation: yes, output = stored generation: yes
- expiresAt <before> -> <after>; nextRefreshAt <before> -> <after>
## Automatic stop
- window 1: closeReason expired at <deadline>; Tesla sends after deadline: 0
- window 2: closeReason expired at <deadline>; Tesla sends after deadline: 0
## Fence held
- unresolved started refresh receipts: 0; successful refreshes: 1; refreshes outside windows: 0
## TeslaMate
- token row digest: baseline <first 12 hex>, after W1 <..>, before W2 <..>, after W2 <..>; equal across each window: yes/no; updated_at <times>
- newest position per car: <car_id>: <t0> -> <t1> -> <t2> -> <t3>
## Raw evidence (all in ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/, mode 700)
| file | sha256 |
|---|---|
| ... | ... |
- no token value, VIN, address or e-mail printed or stored in this receipt
```

## 8. Failure branches

| Case | What the Hub app shows (its own words) | Next step |
|---|---|---|
| a. Sign-in cancelled | "Tesla login was cancelled." (`TeslaAuthWindowController.swift:37`) | Owner clicks "Sign in with Tesla" again while window 1 is open. |
| a. Window 1 over before sign-in | "Sign-in needs an open collection window. Open a window, then sign in again." (`HubController.swift:4520-4523`) | New 30-min window: G's new start via the manager; section 3 again. |
| a. Sign-in timed out in the app | "Hub did not confirm the sign-in in time. It may have been stored. Check Hub's status before signing in again." (`HubController.swift:2121-2125`) | Operator runs the section 3 status read. `present` true with `hub_login`: signed in, carry on (cars: case b). `present` false: owner signs in again while the window is open. A window closed mid-sign-in may still land the write later (collection-windows.md:165-181, DEC-097). |
| a. Other Tesla page errors | "Tesla returned an incomplete login callback." / "Tesla login state did not match. Start login again." (`TeslaAuthWindowController.swift:40-41`) | Sign in again once; if it repeats, stop and tell the lead. |
| b. No cars found | "You are signed in, but Tesla listed no car on this account. Check that the car belongs to this Tesla account, then retry finding cars." and a "Retry finding cars" button; other codes: "...more than one car...", "...could not read Tesla's list of cars...", "...the collection window closed before Hub could find your cars. Open a window, then retry finding cars." (`HubController.swift:2138-2154`) | Owner clicks "Retry finding cars" within 10 minutes, while the window is open and before any service restart (collection-windows.md:143-148); after that a new sign-in in a new window is needed. |
| c. Mac slept through part of window 2 | While asleep nothing runs; window time keeps counting through sleep (Darwin `CLOCK_MONOTONIC`, `src/collection/window/clock.rs:38-42`). On waking before W2_END the window is open and the due refresh runs at once (inferred: the supervisor polls on wake). | If at least about 10 min remain, wait and read section 5. If the refresh is not done by W2_END, treat as case c-all. |
| c. Mac slept through all of window 2 | "Collection window: Closed (expired)"; "Tesla login: Signed in with the Hub's own login"; "Credential state: Valid until <time>" (`HubDiagnosticsPresentation.swift:296,305,334,348`; the time may already be past, the app has no expired wording, `:219-220`) | Nothing was sent. `nextRefreshAt` unchanged, no attempt row. Ask G (manager) for one more 60-min window as soon as possible; with `now >= nextRefreshAt` the refresh runs as soon as the collector starts. Restart the hold if it has ended. |
| d. Refresh not due inside window 2 | "Collection window: Closed (expired)", credential row unchanged | Confirm `nextRefreshAt > W2_END` and no attempt row; new 60-min window starting at nextRefreshAt + 2 min (G's word). |
| e. Access token expired before a refresh | Credential row still "Valid until <past time>" (no expiry wording) | The Hub recovers by itself in the next open window: a token past its usability is owed a refresh whatever the schedule (`authority.rs:145-155`), sent with the stored refresh token; no owner sign-in. Only if Tesla rejects the refresh token does the window close with `relogin_needed`: "Collection window: Closed (re-login needed)", "Credential state: Re-login needed: sign in again in the next open window" (`HubDiagnosticsPresentation.swift:307,350`; collection-windows.md:192-195). Then a new window and a fresh owner sign-in, and the 6 h plan restarts. |
| e. Refresh failed for a network or Tesla outage | Window stays open; attempt rows end `transport_error`, `timeout` or `http_error` | Retries at 60, 120, 240, then every 300 s (`schedule.rs:51-68`). If none succeeds before W2_END: as case c-all. |
| f. Service restart between windows (same boot) | Briefly "Collection window: Unknown: Hub is not running" (`HubDiagnosticsPresentation.swift:341`) | Nothing lost: the login stays stored; a pending window 2 resumes on the same boot until its original deadline (collection-windows.md:226-230). Re-read P4 and section 5's pending status. |
| f. Mac restart between windows | "Collection window: Closed (the Mac restarted)" (`HubDiagnosticsPresentation.swift:353`) if window 2 was already pending | The pending grant is consumed (collection-windows.md:231). G logs in (the per-user LaunchAgent starts only at login); operator restarts the keep-awake hold, issues and opens a new window-2 grant for the same slot (a fresh seq), re-runs P4 and P6. The stored login survives. |

## 9. One sentence for the owner

If the Mac slept through the second window, the Hub app's status shows "Collection window: Closed (expired)"
with "Tesla login: Signed in with the Hub's own login" and "Credential state: Valid until <a time that may
already be past>": nothing is broken and nothing was sent to Tesla, and you will be asked to approve one more
60-minute window.

## Not settled from documentation and source alone

1. Nothing is installed: no Hub app, LaunchAgent or service on this Mac, and the issuer was never initialised;
   who installs the reviewed build, and the 1Password item for the issuer key (`KEYREF`), are open.
2. The TeslaMate reads (E4, E5) need a live read-only `ssh <private-server>` route; `.plan/work/M03-T01/source.md:27` says a
   live read-only route needs a new decision, and ARCHITECTURE.md:9 says "No <private-server> step".
3. "TeslaMate's token row unchanged" across the whole 7.5 h span: TeslaMate renews its own token on its own
   schedule (documented behaviour, not verified here), so the digest may change between windows for reasons
   unrelated to the Hub; the receipt therefore compares it across each window and records `updated_at`.
4. Positions advance only while the car is awake or driving (collection-windows.md:215-218); a car asleep for
   the whole span shows no movement without anyone at fault.
5. Receipt path: the milestone task is `repo: workspace` (verify from the workspace root), while the brief names
   `hub/.plan/work/M02-T07/receipt.md`; one must be chosen.
6. Tesla's refresh-token lifetime is not in the code, so how long after a missed window 2 the Hub can still
   recover without a new sign-in is unknown (DEC-110's plan needs only hours).
7. Whether every Owner API send of the collector writes an `outbound_request_receipts` row (E2's count relies on
   it) was inferred from the schema, not traced.
8. Captcha on Tesla's page has no handling in the app (sheet gap 4).
