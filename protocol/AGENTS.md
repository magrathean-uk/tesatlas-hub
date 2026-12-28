# Tesatlas protocol

The public wire contract between the Hub and its clients. `../AGENTS.md` applies too. The Hub, the App and independently installed clients consume it. It is Apache-2.0, so copy no Hub (AGPL) or App source into it.

## Contract rules

- An unaffiliated client must be able to implement every name, field, algorithm and limit from the public files alone. Keep schemas neutral about where the data came from.
- The machine-readable files are the authority. If one disagrees with the text, stop and settle it before anything else changes.
- A contract change updates the schemas, OpenAPI file, examples, fixtures, profiles, conformance cases, generated files and tests together. Never change wire behaviour silently.
- `README.md` lists the published profiles. A published profile folder is not edited or removed without the owner's decision, because installed clients pin it.
- Keep semantic versions, capability negotiation, opaque cursors, UTC timestamps, ETags and stable error codes. Clients must tolerate added fields.
- `MUST`, `SHOULD` and `MAY` in capitals have their RFC 2119 and RFC 8174 meaning.
- Schema fields are lowercase `snake_case`, except where the current Hub profile fixes another spelling: `sourceUrl`, `pairingId`, `expiresAtMs` and `tlsPin`.
- Fixtures are deterministic and synthetic.

## Checks

Run `tools/check` in this folder. `tools/check-current-hub` reads from a real Hub: run it only when the owner asks, and keep its configuration folder and bearer header out of examples, fixtures and output.
