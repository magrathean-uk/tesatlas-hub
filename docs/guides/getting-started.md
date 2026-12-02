# Get started with Tesatlas Hub on Mac

TeslaMate keeps recording. Tesatlas Hub is an optional read-only mirror for
one selected car. It stores its copy on your Mac.

## Before you download

- Keep your existing TeslaMate installation recording on its usual host.
- Create a dedicated PostgreSQL reader for the pinned history schema. Give
  the role read access to the documented history relations only. Check the
  [roles and schema requirements](../releases/migration.md#before-you-start)
  and keep its password in an owner-only file.
- Use an Apple-silicon Mac. The app targets macOS 13 or later. Check the
  release page for the macOS versions verified with the download.
- Have the PostgreSQL URL without a password, the car ID and the protected
  password file ready. Use a connection reachable from the Mac. A remote
  database uses the trusted TLS connection described in the migration guide.

## Install and open the first history

1. Use the signed, notarised Tesatlas Hub download from the Magrathean product
   site when the Mac release is available. The bundle identifier is
   `eu.tesatlas.hub.app`. Check the version and checksum published with the
   download. Copy the app to Applications and open it normally.
2. Choose **Connect History**. Enter the PostgreSQL URL and choose the car
   ID and password file. Allow Hub to check the source role and schema.
   If the source is unreachable, check its address and reachability, then
   use **Retry**.
3. Choose **Import History**. Check the selected car and displayed summary
   after the import completes. Finish setup and start the Hub's background
   service from the app.
4. Compare **Latest completed drive** and **Latest completed charge** on the
   dashboard with records for the same car in TeslaMate. An open drive or
   charge stays open until the source records its completion.

## When the Mac or source goes offline

TeslaMate records while the Mac sleeps, shuts down or closes the app window.
The local Hub updates on start, wake and its 30-minute refresh interval.
If the source is unavailable, the previous history stays readable. Check the
last TeslaMate observation and the last successful import on the dashboard.
Hub retries once after one minute, then waits for the next wake or restart.
After restoring source access, you can restart Hub from the app. The Hub can
ask for a manual import when the changes exceed the automatic catch-up limits.

## Pair your client

The release page lists the client combinations verified with the Mac download.

## Keep a recovery copy

Keep an [encrypted recovery copy](../operations/backup-and-recovery.md#mac-history-recovery).
Before replacing a bundle, read [Upgrade and rollback](../releases/upgrade.md).
