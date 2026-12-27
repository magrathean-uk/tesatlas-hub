# Fleet Telemetry

The Hub does not record through Tesla Fleet Telemetry. A configuration with a
`[collector.fleet_telemetry]` table does not load. This page describes the first
step towards it, which works offline.

## What is there

A library function, `fleet_telemetry::replay`, takes recorded or synthetic
messages in the [`receiver-v1`](../../protocol/profiles/receiver-v1/1.0.0/)
envelope and a data directory. It stores drives, positions, charges and charge
samples through the same lifecycle that judges the Hub's own readings.

- Every envelope is validated against the profile's schema before anything is
  written. A malformed one stops the whole replay. Alert and error records are
  skipped, and so are signals that the Hub does not use.
- A value that cannot be read empties its own signal and nothing else. A
  negative speed, range, energy, odometer or pressure, and a heading outside 0
  to 360, cannot be read.
- Messages are sorted by their time. All messages of one time make one
  observation, stored as a sparse Fleet row (`provider_feed` `fleet_telemetry`),
  so the order of arrival does not matter.
- A car sends a signal when it changes, so the state is merged: a value stays
  until the car reports another, the charge it belongs to ends, or the
  connection is lost.
- A value that the car states as empty is no value. An empty gear, which a car
  sends while it sleeps or has just woken, neither ends nor begins a drive.
- Position and heading belong to the message that carried them. A later message
  without them does not store them again under its own time.
- A signal reported as invalid empties its value. The gear is the exception: it
  stays, so that a stop does not lose it.
- A connected car whose gear is still Drive, Reverse or Neutral is still in its
  drive, also while only other signals change. This stops once the car reports
  its gear as invalid, because it may then be parked, or that it is plugged in,
  and starts again when it states a gear.
- A plugged-in car whose last gear was not Park was parked unseen. That gear and
  the last speed are forgotten, so that the pack current of the charge does not
  show the car moving.
- `Soc` is the usable battery level and `BatteryLevel` the battery level. A
  missing signal leaves its value empty.
- `PackCurrent` is negative while the car uses energy and positive while it
  recuperates. Drive power is positive while energy is used, so it is minus pack
  voltage times pack current, when both were reported within 30 seconds. Charger
  power is the AC or DC charging power signal.
- During a known AC charge, successive readings can show a small decline in
  the energy added. When both samples show power flowing, the car remains
  connected and a new session could not have reached the reported total in
  the time available, the Hub allows a fall of up to 0.10 kWh per reading
  with the usual rounding tolerance. The lower reading must still be at least
  1 kWh. The samples keep their readings. The running total keeps its peak.
  The ordinary reset rules still apply to DC and unknown charger types.
- A position takes the odometer only if the car stated it no more than ten
  minutes, the offline gap, before that position. Other signals do not make it
  newer. The older value stays in the merged state until another arrives, but
  cannot set the start of a drive's distance. A recent one still can. Without
  it, travel before the drive's first new odometer may be left out. Where the
  odometer cannot measure the drive, the usual estimate from positions applies,
  if there is enough movement. Not every distance changes or becomes more
  accurate.
- A new `Odometer` reading with `Gear` can measure a drive from departure,
  even if it repeats the parked value. It can arrive in the same message or
  in a separate one at the same time. A gear change alone gives no new
  odometer reading. On supported cars, Tesla's
  [`include_fields` option](https://developer.tesla.com/docs/fleet-api/announcements)
  lets a sender include `Odometer` whenever it sends `Gear`. Allow for extra
  signals when comparing costs. The Hub does not change the car's settings.
- A charge takes its place from the parked position only when the odometer
  shows that the car has not moved, as for the Hub's own readings.
- A replay starts from an empty state. Give it a recording from its start. A
  repeated replay, or one that completes a shorter one, stores nothing
  twice. A replay adds nothing older than the newest observation already stored.
  To include an earlier message that was missing, or to recalculate history
  after a change to the replay rules, replay the full recording into an empty
  directory. For recalculation, use the complete export, unchanged, from its
  start. Replaying it into the old directory does not recalculate stored history.
- Do not cut a recording between two messages of the same time or within
  30 seconds after a charge or a connection ends: the second part cannot change
  what the first one stored. The same holds after more than ten minutes of
  silence for a reading that comes up to 30 seconds before its connection opens:
  do not cut between the two. Without the new connection the reading is added to
  the state of before, which can stretch a charge across the silence.
- A final counter can arrive 30 seconds after charging ends. If the connection
  dropped just before that counter arrived, the replay looks 30 seconds beyond
  the drop for a new connection. It can take almost a minute after charging
  ends to know whether to count the last reading.
- The time of each value of the newest row is kept, so the current summary shows
  speed, drive power and charger power while they are fresh. It hides them once
  they are old, as for any source, so a recording that finished some time ago
  shows none. When that row says the car is unplugged, the kept state holds no
  cable or fast-charger facts.

## Charges

- `DetailedChargeState` decides the charging state. `ChargeState` is not read,
  because its values are a different set.
- The counter, AC and DC power, voltage, current and phases belong to one
  charge. `Complete` or `Disconnected` ends them. The cable and fast-charger
  facts stay while the car is plugged in and end with `Disconnected`.
- A car can report a last counter just after the state that ends a charge. The
  replay looks 30 seconds ahead and puts that counter, and the battery level and
  ranges, into the ending. It stops looking if the car starts another charge,
  drives or loses the connection.
- A car that states a drive gear or a speed above zero is not plugged in. Unless
  it has stated `Disconnected`, and if that message states no charging state, the
  unplug was not received. The charging state and the readings of that charge and
  plug-in are forgotten, as at `Disconnected`. This also applies when no state is
  known, as after a loss: an old counter that was sent again is forgotten too.
- A reading of one charge that arrives while none runs goes to the next charge
  if that begins within 30 seconds, and is otherwise dropped. It never makes a
  charge by itself. What is lost: a last counter that arrives more than
  30 seconds after the ending, so that charge shows a little less energy.

## Connections

One real car was observed:

- After a real gap, where every connection had ended for at least 14 minutes,
  the first message restated every configured signal within two seconds, empty
  ones included: the charging state, the gear and both charge counters.
- When a new connection replaced one that was still open, or opened within a
  second of its end, the car restated nothing and sent only later changes.
- A connection that changed while the car was awake restated neither the gear
  nor the charging state, also after a hole of up to eight seconds. Only after a
  real sleep did the car bring everything again.
- A new connection during a charge, and a hole between eight seconds and
  14 minutes, were not seen.

So the replay follows the open connections by their `ConnectionId`:

- The end of one connection loses nothing while another is open.
- The end of the last one loses nothing when a connection opens again within
  30 seconds. Otherwise the car was lost at the time of that end.
- A status without a `ConnectionId` is taken as it stands: its disconnection
  loses the car at once.
- A connection whose end was never reported, for example because the receiver
  stopped, is dropped when a new connection opens after more than ten minutes
  without any message, and what the car stated before is forgotten. The new
  connection may open up to 30 seconds after the first message that follows the
  silence. Without such a silence the old one counts as open for the rest of the
  replay, and a later loss of the car goes unnoticed.
- A recording whose signals come more than 30 seconds before its first status
  began inside a connection. That one counts as open until an end arrives for a
  connection that was never seen to open, a status without an ID ends them all,
  or the silence above. With a shorter lead the signals are taken for those of
  the first connection named: an older one would then not be known, and the end
  of a newer one could forget the gear of a running drive.

## A lost connection

A lost car forgets everything it reported, the gear and the charging state
included. After it, only what the car reports again is known, and what a later
reading confirms of the three things below. A drive or a charge that was open is
then judged as for a gap in the Hub's own readings:

- A connection that is back within 30 seconds, as after a short tunnel, loses
  nothing. After a slightly longer loss a drive goes on once the car reports a
  speed or its gear, and a charge goes on with its next state or a risen counter.
- After a long one, such as ten hours, an open drive ends at its last reading
  before the loss. A charge ends at its last reading when the car drives, when
  the counter has restarted, or when nothing shows that it is the same charge.
  It goes on if a risen counter confirms it, as below, or if a state, a counter
  that has not fallen and an unchanged odometer arrive in one message time.

What a later reading confirms:

- **The gear.** A Drive, Reverse or Neutral stated before the loss comes back
  with the first speed above zero, because a moving car is not parked. A zero or
  missing speed confirms nothing. It is dropped when the car states a gear or
  that it is plugged in.
- **A charge.** If a charge was running or paused (`Starting`, `Charging`,
  `Stopped` or `NoPower`) at a loss, and after it the car has neither driven nor
  stated a charging state in an earlier message, a counter above the last one
  shows that it is the same charge. A state stated after a loss does not discard
  the last counter, which the car does not send again while it is unchanged: a
  further loss keeps the charge or the ended counter with it. The replay then
  reads a risen counter as `Charging`, unless the same message states another state, also one that ends the charge. A
  repeated counter shows nothing. A counter that has fallen by more than
  0.05 kWh is another charge's, as for the Hub's own readings, and what was kept
  of the old charge is forgotten.
- **The odometer.** When the counter confirms that charging continued, the
  Hub restores the last odometer reading unless the car has sent another.
  This keeps the charge and its place together. The reading keeps its original
  time, so the counter cannot make it recent enough for the next drive.
  When extending an older replay, the Hub uses that time from the first new
  observation onwards. It leaves the earlier rows alone.
  A charging state stated between two losses drops that odometer, unless
  the car states it again: after a long second loss a risen counter then starts a
  second row without a place, and the energy of both rows stays right.

The counter of a charge that had ended before a loss, with `Complete` or
`Disconnected`, or because the car has driven away from it, is ignored when the
car sends it again, until it states another. A car can send it before it says that it is charging once more. This is the last
counter it stated, also one that came too late for the ending. If a completed
charge goes on from that value, its energy is empty until the counter changes.

## A growing export

`fleet_telemetry::replay::replay_settled` reads a growing export offline
in a private replay directory. Each call takes the whole export again,
from the same unedited start, with new messages appended in time order. Equal
times are allowed.

The Hub checks the whole export before opening the store. It then decodes the
messages again as it writes them. It can release older decoded messages as time
advances. It usually holds about 70 seconds of them, including the minute needed
to decide which readings belong together. A burst of messages, a large group
with one timestamp or many connection identifiers can still take more memory.
The caller keeps the original bytes. Each call still reads from the start.

The first call that stores settled rows marks the directory. Every later call
there, to `replay_settled` or `replay`, must supply the whole earlier envelope
sequence first, in the same order and with the exact same bytes. This includes
skipped envelopes, read-ahead and all ties. Only new envelopes may follow. The
store keeps only a count and a digest for this check, updated atomically with
each replay. A verified longer export is remembered in full, even when no further
observation is ready.

Losing the beginning to receiver retention, reserialising, editing or omitting
envelopes makes the check fail. Preserve a private copy of the export. Replay a
changed export into a fresh empty directory. `replay_settled` rejects a populated
store without the mark. Older binaries do not check it and must stay out of a
marked directory.

Every envelope is validated. Order and time are then judged on the data and
connectivity envelopes that the parser keeps, including a data record with an
empty `data` or only unknown signals. Alerts, errors and a data record whose
`data` is absent or null are skipped. A decreasing time is
`SettledReplayError::Order`, and other failures are the `ReplayError` of
`replay`, wrapped.

With the newest kept time at M, it stores only times strictly before M minus 60
seconds and reads the rest ahead. This covers the two waits of 30 seconds, for
the last readings of a charge and for a new connection, which can add up to
almost 60 seconds. Silence does not move that limit. On first use, an export with
no settled group returns an empty report and creates no directory or mark.

It is not a live receiver. It does not mark a result as provisional, correct what
is stored for a message that arrives late, or show that the export is complete.
When the capture has truly ended, finish with `replay`. In a marked directory,
data and connectivity times must still not go backwards. This final call refuses
further appends, and an identical full repeat changes nothing. Without the mark,
`replay` on its own works as before.

## Counting what was supplied

`fleet_telemetry::replay::count_signals` helps to compare export settings with
daily traffic. It takes the same envelopes as `replay`, needs no data directory
and writes nothing. It counts before unused signals are discarded and repeats
are reduced. The [`fleet-count`](../guides/cli.md#count-a-fleet-telemetry-export)
command gives the same kind of counts for an NDJSON export on standard input.

- It counts all envelopes supplied. It also counts the skipped, connectivity and
  data messages among them.
- For each UTC day of the envelope time, it counts all signal entries and those
  under names that the Hub does not use. It does not keep those names.
- For each day and each name that the Hub uses, it counts the entries and those
  with a value the parser can read. A name with a null or invalid value is still
  an entry.

These are entries in the parsed JSON. Parsing may already have collapsed
duplicate keys of an object. A list that repeats a signal name is refused, as by
`replay`. A readable value need not change what a replay stores. A repeated
delivery counts each time. The export cannot tell us which signals were billed
or which messages never arrived. These figures cannot establish a spending limit.

Every envelope is validated, in any order. All of them must name one car,
skipped ones included. A failure returns no counts. At most 62 distinct UTC days
are accepted, skipped messages included. The result holds no unused names,
values, positions, identifiers, exact times or supplied error text. Its days and
counts still show when and how much a car reported.

The counts cover one call. For a growing export, count the whole export again and
replace the earlier counts. Adding them would count messages twice.

## Summarising a final export

`fleet_telemetry::replay::summarise_signal_lines` shows what a replay of one
final export stores, without a data directory. The
[`fleet-summary`](../guides/cli.md#summarise-a-fleet-telemetry-export) command
prints its result. It reads lines as `fleet-count` does. By default it sorts the
full input, then merges and stores it in one transaction as `replay` does. All
envelopes must name one car, skipped ones included.

The store is a SQLite database held only in memory. The summary creates no files,
including temporary files, and uses no live service or network. The directory
rules of `replay` and `replay_settled` stay the same.

The input can be at most 32 MiB, including line endings, with at most 120,000
envelopes. Each envelope can be at most 256 KiB, excluding the line ending. The
main in-memory SQLite database has a separate ceiling of 512 MiB. This is not a
limit on the memory of the whole process, which can be higher. By default the
whole export is also held in memory while it is sorted.

With `--ordered`, the `timestamp_ms` of messages that the decoder keeps must never
decrease. Headers of skipped messages are not checked for order. Equal times are
allowed and keep the same stable tie order as the default. The single-car rule,
total input limits and SQLite ceiling still apply.

This mode processes earlier message groups while it reads, in one private
in-memory transaction. Let M be the newest kept time. When M has advanced by at
least ten seconds, a batch first resolves connections strictly before M minus 30
seconds. It uses them as lookahead to write observations strictly before M minus
60 seconds. The command finishes the last minute at the end of input.

It prints the same single JSON answer only at the end. Any error, including a
late message out of order, leaves no summary. Memory can still grow with the
in-memory database, heavy bursts of messages and remembered connection IDs. This
mode adds no live listener or saved state. A later run cannot resume without the
full input.

Totals include only closed sessions. `drive_open` and `charge_open` show whether
a session is still open. `drive_elapsed_ms` and `charge_elapsed_ms` add end time
minus start time, so they include stops within a drive and pauses within a
charging session. A summary cannot show that the export is complete or which
signals were billed.

## Limits

- When the end of a connection is never reported and a Park stated in a hole
  does not arrive, the drive goes on until the car has been silent for more than
  ten minutes, which can be hours later.
- An unplug that does not arrive leaves the car plugged in until it states a
  drive gear or a speed above zero. If neither is received, later readings can
  stretch the charge in the same way; its energy stays right.
- A drive and a new charge elsewhere that both fall wholly into one loss, with
  a counter above the old one and no new odometer, are taken for the old charge,
  with its place.
- After a long loss, a new charging state without a counter in its message, such
  as `Charging` after `Stopped`, ends the old charge, also when the counter rises
  just after. The row is judged when the state arrives.
- A last counter that the car never stated before a loss, but sends after it,
  cannot be told from a new one. A later `Charging` without a counter starts
  with it.
- One low counter reading after a loss is enough to forget the kept charge, so a
  charge whose counter comes back can be split.
- With no message at all for more than ten minutes, a drive ends at its last
  reading, also if the car stayed in Drive.
- The final `replay` call holds the whole decoded recording in memory to sort it.
  Each call to `replay` or `replay_settled` uses one transaction. A failed call
  leaves earlier commits intact and must be repeated.
- A recording that starts after a charge began, and never states the charging
  state, stores no charge.
- AC and DC charging are told apart by the signals the car sends; `ChargeAmps`
  and `ChargerVoltage` are those of the AC charger only.
- The height of a position and the pilot current stay empty: the car sends no
  signal for them.

## Signals

The names and units were checked against Tesla's Fleet Telemetry list of
available data and `vehicle_data.proto`. The sign of the current and overlapping
connections were also checked against recorded signals. The sample contained
neither `EstBatteryRange` nor `ChargeState`.
`VehicleSpeed` is in mph, `Odometer` and the ranges in miles, temperatures in
degrees Celsius, tyre pressures in bar and `DCChargingEnergyIn` in kWh at the
battery, for AC and DC charging. `ACChargingPower` is the input power of the AC
charger. The Hub estimates energy used from power readings with the same rules
as for its own readings. It does not read `ACChargingEnergyIn`, so the estimate
can differ from the charger's counter.

Enum values are read with or without their type name, and
`ChargingCableType` and `FastChargerType` are stored in the words of the Hub's
own readings, such as `IEC` and `Supercharger`. `ChargeRateMilePerHour` is not
read, because nothing stores it.

## What a live source has to do differently

The decoder, the merge rules and the counter memory can be used again. These
parts of the replay cannot:

- It looks up to 30 seconds ahead for a connection that opens again, and up to
  30 seconds ahead for the last readings of a charge. The two waits can add up
  to almost a minute. A live source has to wait for both or correct the result
  afterwards.
- It sorts the whole recording first. A live message that arrives late, or a
  second one with a time already stored, would be ignored by the lifecycle, and
  a Park could be lost that way.
- It saves no merged state. What is kept across a loss, held readings, whether
  the gear is stated and the open connections have to be saved with the state,
  or a restart of the Hub loses them.
- It stores the recording in one transaction and marks its directory, which
  `serve` refuses. Live recording needs a commit for each message time and a
  directory that a service accepts.

## What is not there

- No listener, configuration, network access or login, and no command that
  replays into a data directory. `fleet-count` only counts. `fleet-summary`
  replays in memory and keeps no history.
- No saved merged state between replays, so a later part of a recording cannot
  be replayed on its own.
- Doors, windows, software updates, firmware version and vehicle configuration
  signals are not read.

## Data directory and login

Telemetry keeps its own data directory. The replay accepts an absent or empty
directory or one that an earlier replay made, and one vehicle in it. It never
shares the store of a Hub that records with another login. `serve` and `observe`
refuse to start on a replay's directory, so no legacy login is used on it. Do not copy a
login into it.
