# Product versioning

The Python project, lockfile and Home Assistant manifest identify this integration as `2026.36.2`. The manifest supplies Home Assistant's displayed integration version.

Keep these version identities distinct:

| Identity | Recorded value | Meaning |
| --- | --- | --- |
| Integration | `2026.36.2` | Candidate component version |
| Home Assistant development | `2026.12.3` | Locked Python test environment |
| Home Assistant minimum | `2026.8.3` | Minimum version declared in `hacs.json` |
| Compose example | `2026.12.3` | Pinned isolated evaluation image |
| Hub HTTP profile | `hub-http-v1@1.3.0` | Embedded protocol contract |

[compatibility/hub.json](../../compatibility/hub.json) pins the exact bundled profile hash. Its `locally_verified` status means that the test suites in this folder check that profile with synthetic HTTP fixtures; run them to repeat the check. No Hub runtime version or source fingerprint is claimed as tested. A matching calendar version alone does not establish compatibility.

The latest source has no record of installed testing. No HACS, production, real-data, replacement-upgrade or general platform-support claim follows from the version number.
