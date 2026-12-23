# Data and retention

Tesatlas Hub processes precise location, journeys, charging, vehicle state,
vehicle identifiers, provider credentials, client pairing authority, and
security diagnostics.

## Stored data

- SQLite catalogue and bounded current state;
- immutable compressed history packs;
- encrypted provider credentials;
- device pairing and bearer records;
- bounded provider-response observations after credential-field stripping;
- bounded service and diagnostic logs;
- optional bounded terrain cache.

Raw processing rows are pruned after lifecycle projection. Hub is not designed
as an unlimited raw provider archive.

A published history writes a new set of packs. Hub keeps the replaced set for 24
hours, so that a paired App can finish its download, and the running service
deletes it about an hour later. Packs a current history, a download or a backup
still needs stay. With the service stopped, `storage-census` prints how many files
and bytes each kind of pack holds and how many could go, and
`storage-census --reclaim` frees them at once.

## Not collected by default

Hub does not require a Magrathean account, advertising identifier, analytics
SDK, Grafana, or MQTT broker. Self-hosted vehicle data does not reach
MAGRATHEAN UK LTD unless the operator deliberately sends support material or
uses a separately described Magrathean service.

## Operator duties

The operator controls retention and access. Consider drivers, employees,
family, passengers, lawful basis, notices, rights requests, access control,
backups, incident response, processor contracts, and employee-monitoring or
DPIA obligations.

See the [privacy policy](../legal/privacy.md) for the full deployment-role statement.

## Deletion

Stopping Hub does not delete history. On macOS, Remove Background Service
preserves data; Delete Hub and Data removes the service, Hub folder, logs and
app-owned settings and caches after confirmation. Backups and exports elsewhere
remain. It refuses a Hub folder containing a backup, export, link or another
disk.

Recovery passwords saved for backups also remain, in the owner's login keychain,
because a backup kept elsewhere cannot be opened without its password. Every
password typed in Backups has an item of its own, named
`uk.magrathean.tesatlas.hub.backup`, so earlier ones are there too. When no
backup needs them any more, open Keychain Access, search for `hub.backup`, which
also finds items saved under the product's earlier name, and delete them.

The Debian package preserves data by default. Permanent deletion is a
separate deliberate action after backup-retention obligations are checked.

Never attach a catalogue, pack, production log, VIN, coordinate, token, or
pairing payload to a public issue.
