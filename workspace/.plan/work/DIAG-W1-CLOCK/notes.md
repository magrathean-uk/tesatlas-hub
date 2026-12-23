# DIAG-W1-CLOCK notes

## Cause
A single SNTP probe (time.apple.com, every 300 s while Pending or Open) got no UDP reply within 5 s at 11:25:54. `check_offset` treats a failed measurement exactly like an offset over 30 s, so one lost or late datagram closed the window `clock_invalid`. The clock itself was fine. Test `collection_window_time_offset_is_measured_at_open_and_every_five_minutes` pins this ("so does a failed measurement").

## Would a new window close the same way?
Yes, whenever any one probe in the window fails: it is one UDP packet with a 5 s timeout, one server, no retry. A 30-minute window makes about 7 probes (open plus every 5 min, also while Pending). On today's network the probe works (sntp OK now), so a fresh window probably survives if the network is stable, but the <private-tunnel> tunnel path showed slow replies just before the failure.

## What can be done now, no code change
- The grant (seq 2) is consumed; a new window needs a fresh grant (seq 3). Issue it with a short lead time so fewer Pending probes run.
- Before opening: `sntp -t 5 time.apple.com` a few times; go ahead only if each answers quickly.
- During the window: no network, VPN or tunnel changes (no <private-tunnel> tunnel start/stop, no Wi-Fi switch), no heavy uploads saturating the link.
- Optional, owner's call: keep the <private-tunnel> tunnel down for the window, or confirm UDP 123 to 17.253.0.0/16 leaves via en0 (it does now).

## Smallest product fix
In `controller.rs` `tick()`: a probe that fails to measure (transport error, timeout, bad reply) does not close at once. Keep a `ntp_failures` counter in `Inner`; retry at a short interval (e.g. 30 s, not 300 s); close `clock_invalid` only after N consecutive failures (e.g. 3) or when failures have lasted longer than a bound (e.g. 300 s since the last good measurement). A measured offset over 30 s still closes immediately. Expiry stays enforced by the wall plus monotonic guard and the gate, so tolerance does not extend a window. Optionally a second attempt inside `SntpProbe` against another resolved address (time.apple.com returns three A records).
Also log the refusal detail (e.g. `probe="timeout"` vs `offset=31.2`) on the close line; today the two causes are indistinguishable in logs.

## Test that shows it
Unit, in `tests/collection_window.rs` (ManualClock + ManualProbe): open, `probe.set(Err(ClockOffset))`, advance 301, tick -> still Open; advance 30, tick -> still Open (retry counted); `probe.set(Ok(0.0))`, advance 30, tick -> Open and counter reset; then 3 consecutive failures -> Closing, `ClockInvalid`; separately `Ok(31.0)` -> Closing at once. Update the existing test's "so does a failed measurement" part. Real-path check: a window on the installed Hub with UDP 123 briefly blocked (pf rule or tunnel route) for under the tolerance stays Open.
