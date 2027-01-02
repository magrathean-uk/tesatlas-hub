# Plan: the way to replacing the recorder

The goal is a service that runs in the background on Linux, collects the data of
one car with the legacy Tesla login, and does so extremely reliably, so that the
existing recorder can be switched off. Reliability comes before every feature.
[Status](status.md) says why this is not possible today, and the
[feature list](features.md) what is there. This page replaces the plans that were
retired on 29 December 2026.

Sizes: **S** is up to a day of work, **M** a few days, **L** a week or more.

## Decisions of the owner

Taken on 1 January 2027.

| Question | Decision |
| --- | --- |
| What must the Hub replace? | The collecting of data, and nothing else. No MQTT and no home automation. Linux first. Docker and a macOS version come later |
| May the installed Hub be upgraded to a package of `main`? | Yes, in step 7, once the package is proven in step 4 |
| May the Hub have the car for a trial week? | Yes, once steps 1 to 9 are done. The recorder stands still, and what the Hub misses is lost |
| Who looks up addresses? | The public OpenStreetMap service. It receives the positions. Step 10 switches it on |
| Will there be a release? | Yes, but only when everything works: after step 13 |
| How many cars? | One for now |

Nothing waits for a decision today. Step 13 is the next one.

## Before the car

None of these steps touches the car or the login.

| Step | Why | Size | Done when |
| --- | --- | --- | --- |
| 1. Review the 34 name exceptions that end on 31 January 2027. **Done** | From 1 February both gates would have failed. The two hidden old names are gone, 18 frozen format names are permanent and held by a digest, and 12 exceptions are due again by 31 July 2027 | S | The name check passes with its date set to 1 February |
| 2. Say which library tests need Linux. **Done** | The tests run on Linux, and no gate checks a Mac build. A helper that a Mac test needs is back, and three tests no longer expect Linux on a Mac. This was not run on a Mac | S | The library, command-line and PostgreSQL tests pass on Linux |
| 3. Do not lose imported routes at the switch. **Done** | A recording Hub reads no more positions from the recorder. `status` now counts the drives that still wait for their route, the switch guide lets the Hub fetch them after the last import, and the take-over refuses while some wait | M | A switch test with PostgreSQL has every route afterwards, and a switch with routes missing is refused unless the owner accepts it |
| 4. Prove the package on a clean Debian machine. **Done** | The tests run the program, not the service. Every point passed on [one package](package-proof.md): install, upgrade from a build of the installed version, switch with a stand-in for Tesla, reboot, kill, full disk, lost network, restore, roll back | M | One written run on one package, named by commit and digest |
| 5. Tell the owner when recording or a backup stops. **Done** | A lost sign-in went unnoticed until somebody looked. The package now ships the `recording-check` timer, off until an address is set, and the check reports a failed or late backup. [Proven](package-proof.md) on the machine of step 4 | M | In the test machine a stopped collector, a lost login and a failed backup each raise an alarm within 15 minutes |
| 6. List what else uses the recorder. **Done** | Dashboards, a broker, an API or scripts stop with it. On 2 January 2027 only its own parts and the mirroring Hub were connected. The broker had seen no other client for three days, and the recorder's API only health checks. There are no dashboards | S | The owner has seen the list. Nothing on it is rebuilt in the Hub |

## Side by side

Here the recorder records and the Hub mirrors. Both never read the car together.

| Step | Why | Size | Done when |
| --- | --- | --- | --- |
| 7. Upgrade the installed Hub and let it catch up. **Done** | It proves the package on the real history. Upgraded on 2 January 2027; the history was current after 47 minutes, [equals the recorder's](status.md#where-the-hub-is), and every route arrived | S | `historyFreshness` is `current`, and no drive waits for its route |
| 8. Mirror for seven days and compare. **Began on 2 January 2027** | It proves the import, the sync and the App before they matter | S | Every drive and charge of the week is equal in both: count, times, distance, energy, cost and address. A charge may begin up to 2 seconds earlier in the Hub, at its first reading |
| 9. Schedule an encrypted backup to another machine and restore it | A recording Hub holds history that exists nowhere else | S | A restore on a second machine has the same counts, with recording switched off there |

## The switch

Follow [Switch from mirroring to recording](../operations/switch-to-recording.md).
Start with the car parked and unplugged, and with the recorder's key at hand.

| Step | Why | Size | Done when |
| --- | --- | --- | --- |
| 10. Take a full dump of the recorder's database, then switch, with address lookup on | The dump is the way back for the history | S | `recording-check` says `ok`, and the first drive is on the phone |
| 11. Watch the first day | Sign-in, stream and sleep show their faults at once | S | One drive, one charge and one sleep of some hours are right |
| 12. Trial of seven days | It settles [what only a real car can prove](status.md#what-only-a-real-car-can-prove) | M | Seven days in a row, ten drives, three charges with one overnight, one reboot and one renewed login, without an unexplained gap |
| 13. Decide | The recorder stays installed but stopped for 30 more days | S | The owner says so |

Measure the disk, the memory and the number of requests to Tesla during the trial.

## The way back

Go back at once when a drive or charge is missing without a reason, when the data
of two cars mixes, when Tesla refuses the login, or when the car no longer sleeps.

- **Before the recording Hub has started** everything can be undone, and the
  recorder's login is untouched.
- **After that,** follow [Go back](../operations/switch-to-recording.md#go-back).
  The recorder needs a new Tesla sign-in. It gets none of the drives that the Hub
  recorded: they stay in the Hub, which mirrors again.
- **The time between the two is lost.** Nothing can fill it.
- Writing the Hub's drives back into the recorder's database was asked for on 13
  December 2026. It is **L**, needs a permission that the Hub does not have by
  design, and is not needed for the trial. It stays on the list below.

## After the replacement

In this order.

1. Publish a release, once the trial has passed. **S**
2. List the recording gaps in a command and the HTTP API. **M**
3. Say when another program takes the car's live stream. **M**
4. Use less disk for each drive and charge. Half of it was the change journal. **M**
5. Send the App every charge reading. Today one without power, added energy or ideal
   range stays in the Hub. **M**, protocol first
6. Record in Docker: give the image an account with a home. **S**, and a test run
7. Record on macOS as a background service, perhaps with a menu bar item. The native
   Mac app was retired on 29 December 2026, and the Hub refuses always-on recording
   on a Mac, so this needs its own design first. **L**
8. Mirror, switch and record several cars, and find a car that joins the account
   later. A mirroring Hub follows the car imported last, and a recording Hub refuses
   every import. **L**
9. Correct or delete a drive or a charge. **M**
10. Fleet Telemetry as a second source, for at most about 10 US dollars a month:
    today it is an [offline replay](../architecture/fleet-telemetry.md) only. **L**
11. Write the Hub's history back into the recorder, on request. **L**
12. Providers with their own token, first sign-in in China, several accounts. **L**

Not planned: MQTT, home automation, dashboards and statistics in the Hub.

## Documentation to correct

Small errors were corrected together with this page. These need more work:

- `docs/index.md` and the first lines of several guides describe a Hub that only
  mirrors. Recording on Linux needs its own start page.
- The [collection windows](../operations/collection-windows.md) page mixes the
  signed windows of the retired Mac app with always-on recording. Split it, and
  decide whether windows stay.
- The Docker guide has no switch procedure. It needs one once Docker can record.
- The restore guide for a clean host covers a mirroring Hub only.
- No page says plainly that positions lie unencrypted in the database and the
  sync packs.
- The command line says "4.6.0 or later" for the recorder, but a newer schema is
  refused. This is text in the code.
- `AGENTS.md` says that hosted workflows stay off. CodeQL runs on every push.
- The legal changelog line that the owner approved earlier waits for an
  independent own-code check of the release commit.

## What became of the old backlog

Every open entry of the last backlog (commit `ab14455d`) was checked against the
code.

**Done, as the code or Git shows.** Keyring recovery at the start; open sessions at
a hand-back; the window and grace edges; the stream's stop allowance; publication
outside the gate; gaps for stalls; charge continuity (CC-1 to CC-3); upgrade of an
older store; the stuck history at the pack limit; the rebuild after every upgrade;
folding after an online import; root rows in every chunk; private-network take-over;
addresses for recorded drives; always-on recording; Fleet polling; backup scratch
space; the `0700` import folder; error-report scrubbing; digests of older packs;
advisories known in November (the audit was not repeated here).

**In this plan.** Name aliases (step 1), Linux and Mac in the gate (step 2: Linux only),
clean-machine runs (step 4), the switch itself (steps 10 to 13), recording gaps,
late cars, the second listener, charge readings without power, disk growth, provider
logins and write-back (after the replacement).

**Kept, small, and not in the way of recording.** Take one when its file is open
anyway:

- *Import:* a position that points at another car's drive fails the whole import.
  The rebuild asks for more space than it needs and leaves out the stable chunks. A
  refusal's figures are in the log only. Each pack is checked several times. TLS
  faults other than a rejected certificate look alike.
- *Publication:* three weak spots in the live overlay (a dropped signal on a busy
  lock, a log line on every plan, a column added outside a transaction). A failed
  release of the claim hides the first error. The head of a store with an open
  session has an identifier without the projection revision, and its cut-off and row
  count are slightly off. No size limit for retired packs, and no durable index of
  changes. Replacing a base after recording is refused.
- *Stream and windows:* root certificates load at every connection. The first reading
  waits for a commit. Every gap is blamed on the far side. Two timing faults at a
  window's end, for Fleet only. An early close still reserves its 15 minutes.
- *Storage and backup:* a hand-back unpacks a raw copy. Restore reads two large lists
  into memory and opens its files by path, so a process of the same user could swap
  them. A scheduled backup accepts a folder that others can read. A short backup
  interval can cancel a rebuild again and again. Repair receipts are lost at a
  restart. The unused frozen base record waits for its second half or its removal.
- *Pairing:* a device paired before the first car needs a new pairing. Revoking an
  expired invitation reports success, and `--vehicle-id` is ignored there. The
  certificate rules of a phone are checked only in part.
- *Tests and tools:* fixed dates and a simple certificate in the interop fixture, the
  timing tests under load, a licence policy for dependencies, the environment name
  in error-report check-ins, a start test with error reporting on, and the two newest
  guide steps in the virtual-machine journey.

**Dropped.** Everything about the Mac app, its keychain, its alerts and its signing,
and everything about the Home Assistant package: both are retired. Private machines,
old guests and worker tools: they are not part of this repository. A history of
retired identity aliases: nobody needs it. The open G2 remainders on enrichment,
storage columns, protocol families and a four-times corpus: their wording no longer
says what was meant, and no fault is known behind them.

**Elsewhere.** Entries about the App belong to the App's own repository.

**Unknown.** Whether the old load-only test failures are gone, whether a rebuild can
resume where it stopped, and whether stale stable rows after a downgrade clear
themselves. Step 4 did not settle the last two. The full Linux run of 30 December passed.
