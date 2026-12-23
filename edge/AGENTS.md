# Tesatlas Edge (retired)

Edge took vehicle telemetry from the Internet and handed it to a Hub. The current Hub refuses its delivery. Do not develop, build or publish it unless the owner asks for that.

If the owner does ask, `../AGENTS.md` applies, and these stay true: telemetry is encrypted and bounded on disk; the Hub authenticates with mutual TLS and a bearer; delivery is at least once, and a record is dropped only after the Hub has committed it; receipts, sequences and gap notices survive a restart; and logs never carry a vehicle identifier, position, payload or key.

`.github/CONTRIBUTING.md` holds the build requirements. The bridge test downloads and builds its pinned Go source, so it is not an offline check.
