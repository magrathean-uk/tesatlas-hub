# Historical SDK acceptance

Acceptance belongs to an exact source revision, package digest, and runtime environment. The checks listed here are historical. They are not proof that the current checkout builds, that a local Hub is running, or that any remote deployment works. The record files themselves are only in the repository history.

## Recorded checks

| Check | Bounded result | Limit |
| --- | --- | --- |
| macOS packed Node and browser run, 2026-09-18 | The recorded packed SDK exercised the current-Hub profile with Node and Chrome on macOS ARM64 | Synthetic source-built Hub; no installed service, real vehicle data, or platform floor claim |
| Candidate package admission, 2026-09-19 | Admission of a particular archive and source export | Does not prove a consumer runtime or update/rollback lifecycle |
| Native Linux ARM64 Docker package, 2026-09-20 | Bounded package installation/import pass for archive `070906b5e3ead04a32223ca996d88ebf6f22be252821e56ef1839da3a13e23d7` | No final Hub/browser journey, complete platform matrix, publication, or production acceptance |

Retired fixture paths, one-attempt authorizations and platform pauses in those records must not be reused as current instructions.

## A new check

For local checks, use [CONTRIBUTING.md](../.github/CONTRIBUTING.md). For a real-Hub journey, obtain a fresh handoff that identifies the exact package and source, endpoint and Hub identity, trust inputs, caller credentials, permitted operations, and cleanup owner. Never reuse a closed invitation, historical private runtime, or receipt as a substitute for a new run.

Keep normal TLS and browser CORS enforcement enabled. A mock, generated schema check, or packed import does not prove ordinary-user behavior. Report only the checks actually run and the exact artifacts they cover.

The [Docker page](docker.md) says what happened to the Docker lane.
