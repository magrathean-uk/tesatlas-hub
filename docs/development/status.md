# Status

Checked on 1 January 2027 against `main` at commit `5f715d88`. The corrections since
then, the package proof and the installed Hub are as of 2 January 2027, with `main` at
`d5275e9e` and the Hub's package built from `a35cf82b`. The page is for a household on
Linux with the legacy Tesla login: Tesla's Owner API and the legacy stream. "The
recorder" is the program that [Getting started](../guides/getting-started.md)
imports from.

## Can the Hub replace the recorder today?

**No.** The code for recording is there and passes its tests, but nothing shows
today's code recording a real car. Two things stand in the way:

1. **No proof with a real car.** Earlier builds recorded one for short spells in
   November and December 2026, and that showed faults, among them one charge split
   in several for a reason never proven. Much has changed since, and every result
   for the present code comes from synthetic cars and stand-ins for Tesla. See
   [what only a real car can prove](#what-only-a-real-car-can-prove).
2. **The alarm is not set up.** The package has a
   [timer that reports to a monitor](../operations/runbook.md#run-it-every-five-minutes)
   while recording, delivery and the scheduled backups are in order. It is
   [proven on an installed package](package-proof.md), but until the owner sets an
   address and enables it, nobody is told when recording or a backup stops. It judges
   a Hub that records. Nothing reports a mirror that stands still: look at
   `historyFreshness` in `status`.

A third one is corrected, as step 3 of the [plan](plan.md#before-the-car): the
switch could lose sight of old routes. A Hub that records reads no positions of
imported drives from the recorder any more. `status` now counts the drives that
still wait for theirs, the [switch guide](../operations/switch-to-recording.md)
waits for them, and the take-over refuses while there are any.

The Hub has no dashboards, no web page and no MQTT, and it handles one car. Neither
stands in the way: the owner [decided](plan.md#decisions-of-the-owner) that the Hub
only collects data, reliably, for one car.

The shortest way is a Debian Hub. The Docker image cannot record all the time.

## Where the Hub is

| Area | State |
| --- | --- |
| Mirroring the recorder's history | Works for one car. Needs recorder release 4.6.0 |
| Recording: sign-in, drives, charges, sleep, stream | Complete in code, proven with synthetic cars only |
| The switch, and the way back | Written down, and proven in a test with a real PostgreSQL and a double for Tesla. The old notes mention a take-over of a real login by an earlier build, and nothing since |
| Backup and restore | Work. The schedule is off until you set it up |
| Reading the data | The separate App, a documented HTTP API, and CSV and GPX export |

The [feature list](features.md) has the details, with code and tests.

**Release.** The latest public tag is `v2026.36.1` of September 2026. There is no
GitHub release, package or image to download. `main` calls itself 2026.36.2, which
was never tagged, and the changelog's "Unreleased" section holds nearly everything
that matters for recording: the sign-in that Tesla's service accepts since June
2026, the sign-in without a screen, `recording-check`, and support for recorder
4.6.0.

**The installed Hub.** The [tested package](package-proof.md) replaced the earlier
build on 2 January 2027. The Hub only mirrors; its settings confirm it. The earlier
build had taken in nothing since 26 December 2026, when the recorder moved to release
4.6.0, and nobody was told. The new one read the whole history again, over twelve
million positions, and was current 47 minutes after its start. Then every finished
drive had the same start, end, distance and duration as in the recorder, and every
charge the same end, energy and cost. A few charges begin up to 1.5 seconds earlier in
the Hub, at their first reading. The Hub leaves out drives that the recorder never
closed. The routes of all imported drives
had arrived after another 26 minutes. The service's memory peaked at 17 GB with the
file cache, on a machine with 62 GB; what it needs on a small one is not measured.
The data before the upgrade is kept until the trial is over.

## Tests behind this page

All of it uses synthetic cars.

- **On Linux, 30 December 2026,** the merged tree of this commit passed in full, as
  [pull request 543](https://github.com/magrathean-uk/tesatlas-hub/pull/543)
  records: 5,002 library tests, 254 command-line tests, 93 import and refresh tests
  with PostgreSQL and all 8 switch tests.
- **On a Mac, 1 January 2027,** in a copy with the missing test helper put back (see
  [Risks](#risks)): 5,006 library tests, 286 command-line tests and 51 tests in
  seven journey files passed, and 92 of 93 with PostgreSQL. Three tests failed, and
  all three need Linux: one uses a second loopback address, one expects the Linux
  wording of a hint, and one records all the time, which the Hub never does on a Mac.
- **Not run for this page:** the 8 switch tests, the tests that exist on Linux only,
  a Docker build and a real recorder database. The package on a real systemd ran
  later: see the [package proof](package-proof.md).

## What only a real car can prove

| Unknown | The test that would settle it |
| --- | --- |
| Tesla accepts the Hub's sign-in, and a renewed login keeps working | Sign in or take over, then see at least three renewals and `login="changed"` in the log |
| Tesla accepts a car list every 30 seconds and up to six full reads a minute | Seven days without `collector_api_refused` |
| The car falls asleep as well as with the recorder | Compare the sleep hours and the battery lost while parked over seven days with the week before |
| The first minutes after a wake are kept | Ten drives that begin with a sleeping car. Compare the odometer with the recorded distance |
| One real charge stays one charge. One was once split, and the cause is unproven | Three charges, one of them overnight to the limit. Compare with the charger's own figure |
| Drives and charges are complete | Every drive and charge of seven days, against a list kept by hand |
| A drive or charge that is open at the switch goes on | Not worth a trial. Switch while parked and unplugged |
| A reboot loses nothing but the time it takes | Reboot once while parked and once while charging |

## Risks

- **Tesla can close the Owner API or the stream.** Both are unofficial. The Hub's
  way out, Fleet polling, costs money, and Fleet Telemetry does not record yet.
- **A new recorder release stops the mirror.** Each one needs a review in the code
  first. Do not update the recorder before the switch without checking
  [the supported release](../releases/source-schema-compatibility.md).
- **One login, one user.** The Hub and the recorder must never use the login at the
  same time, so nothing else records the car during a trial.
- **A lost answer from Tesla costs a new sign-in,** and recording stops until
  somebody does it.
- **Disk growth.** In the laboratory a drive and a charge together took about 1 MB,
  some seven times the recorder's figure. The estimate is 1 to 1.5 GB a year.
  It has not been measured on a real car.
- **The repository's name check fails from 1 August 2027** unless 12 of its
  exceptions are reviewed by 31 July 2027. Both gates run that check.
- **Nothing checks a Mac build.** The tests run on Linux. The library tests did not
  compile on a Mac from 30 December 2026. The missing helper is back. The three
  tests that failed there have changed since, and no Mac has run them.
