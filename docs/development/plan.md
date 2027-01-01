# Plan: the way to replacing the recorder

The goal is a Hub on Linux that records the household's cars with the legacy
Tesla login, so that the existing recorder can be switched off. [Status](status.md)
says why this is not possible today, and the [feature list](features.md) what is
there. This page replaces the plans that were retired on 29 December 2026.

Sizes: **S** is up to a day of work, **M** a few days, **L** a week or more.

## Decisions for the owner

1. **What must the Hub replace?** It has no dashboards, no web page and no MQTT.
   *Recommendation:* the App, the HTTP API and the export are enough for the
   switch. Keep the recorder's database and dashboards, without the recorder, to
   look at the old history. If step 7 finds a home automation that listens to MQTT,
   MQTT becomes a blocker.
2. **May the installed Hub be upgraded to a package of `main`?** It cannot read
   recorder release 4.6.0. *Recommendation:* yes, after step 5. It goes on
   mirroring, and the recorder is not touched.
3. **May the Hub have the car for a trial week?** One login must never be used by
   two programs, so the recorder stands still, and what the Hub misses is lost.
   *Recommendation:* yes, once steps 1 to 10 are done, in a week without a trip that
   matters.
4. **Who may look up addresses?** Without a lookup service new drives have no
   address. The service receives the positions. *Recommendation:* the public
   OpenStreetMap service, as the recorder does by default, or one of your own.
5. **Will there be a release?** Today every user builds the package.
   *Recommendation:* tag and publish one after the trial, not before.
6. **How many cars change over?** One car can follow this plan. With two or more,
   step 4 comes first. *Recommendation:* settle this now, because it is the
   largest piece of work before the trial.

## Before the car

None of these steps touches the car or the login.

| Step | Why | Size | Done when |
| --- | --- | --- | --- |
| 1. Review the 34 name exceptions that end on 31 January 2027 | From 1 February both gates fail, and with them every check of a release. Two hidden old names, one command and one configuration table, are due for removal | S | The name check passes with its date set to 1 February |
| 2. Let the library tests compile on a Mac again | The development machine cannot run them. One helper is missing in `src/geo/terrain_cache/trust_tests.rs`, and three tests that need Linux do not say so | S | `cargo test --locked --lib` runs on a Mac, and the gate checks the Mac build |
| 3. Do not lose imported routes at the switch | A recording Hub reads no more positions from the recorder. Show in `status` how many drives still wait for their route, and add to the switch guide: after the last import, run the Hub in mirror mode until the number is 0 | M | A switch test with PostgreSQL has every route afterwards, and a switch with routes missing warns |
| 4. Mirror and switch several cars (only if the owner has more than one) | A mirroring Hub follows the car imported last, and a recording Hub refuses every import. A forgotten car would have no history | L | The switch test passes with two cars, each with its drives, charges and routes |
| 5. Prove the package on a clean Debian machine | The tests run the program, not the service. Install, upgrade from the installed version, import, switch with a stand-in for Tesla, reboot, kill, full disk, roll back | M | One written run on one package, named by commit and digest |
| 6. Tell the owner when recording or a backup stops | Today a lost sign-in goes unnoticed until somebody looks. Ship the `recording-check` timer, off until an address is set, and let the check report a failed or late backup | M | In the test machine a stopped collector, a lost login and a failed backup each raise an alarm within 15 minutes |
| 7. List what else uses the recorder | Dashboards, a broker, an API or scripts stop with it. An earlier check found such clients | S | Each one is matched by the Hub, or the owner gives it up |

## Side by side

Here the recorder records and the Hub mirrors. Both never read the car together.

| Step | Why | Size | Done when |
| --- | --- | --- | --- |
| 8. Upgrade the installed Hub and let it catch up (decision 2) | It proves the package on the real history. The first refresh rebuilds the whole history and needs space | S | `historyFreshness` is `current`, and no drive waits for its route |
| 9. Mirror for seven days and compare | It proves the import, the sync and the App before they matter | S | Every drive and charge of the week is equal in both: count, times, distance, energy, cost and address |
| 10. Schedule an encrypted backup to another machine and restore it | A recording Hub holds history that exists nowhere else | S | A restore on a second machine has the same counts, with recording switched off there |

## The switch

Follow [Switch from mirroring to recording](../operations/switch-to-recording.md).
Start with the car parked and unplugged, and with the recorder's key at hand.

| Step | Why | Size | Done when |
| --- | --- | --- | --- |
| 11. Take a full dump of the recorder's database, then switch | The dump is the way back for the history | S | `recording-check` says `ok`, and the first drive is on the phone |
| 12. Watch the first day | Sign-in, stream and sleep show their faults at once | S | One drive, one charge and one sleep of some hours are right |
| 13. Trial of seven days | It settles [what only a real car can prove](status.md#what-only-a-real-car-can-prove) | M | Seven days in a row, ten drives, three charges with one overnight, one reboot and one renewed login, without an unexplained gap |
| 14. Decide | The recorder stays installed but stopped for 30 more days | S | The owner says so |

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

In this order, unless a decision above moves something up.

1. List the recording gaps in a command and the HTTP API. **M**
2. Find a car that joins the account later, without a new sign-in. **M**
3. Record in Docker: give the image an account with a home. **S**, and a test run
4. Say when another program takes the car's live stream. **M**
5. Send the App every charge reading. Today one without power, added energy or ideal
   range stays in the Hub. **M**, protocol first
6. Use less disk for each drive and charge. Half of it was the change journal. **M**
7. Publish live values over MQTT, and statistics in the API. **L** each
8. Correct or delete a drive or a charge. **M**
9. Fleet Telemetry as a second source, for at most about 10 US dollars a month:
   today it is an [offline replay](../architecture/fleet-telemetry.md) only. **L**
10. Write the Hub's history back into the recorder, on request. **L**
11. Providers with their own token, first sign-in in China, several accounts. **L**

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

**In this plan.** Name aliases (step 1), Linux and Mac in the gate (steps 2 and 5),
clean-machine runs (step 5), the switch itself (steps 11 to 14), recording gaps,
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
themselves. Step 5 covers the last two. The full Linux run of 30 December passed.
