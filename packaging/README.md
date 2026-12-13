# Linux packaging

`scripts/build-deb.sh` builds `tesatlas-hub_<version>_<arch>.deb` from a prebuilt
binary. This folder holds what the package installs and runs: the systemd unit,
the default configuration and the maintainer scripts.

## Version scheme

The Debian version identifies the build, not only the product version, so dpkg
and apt can tell two builds apart and a rollback is a real downgrade:

```text
<upstream>-1+build<N>.<commit as letters>[.<flavour>]
2026.36.2-1+build736.abcdefghijkl
2026.36.2-1+build736.abcdefghijkl.sentry
```

- `<upstream>` is the binary's own version (`tesatlas-hub --version`). A
  prerelease `1.0.0-beta.1` becomes `1.0.0~beta.1` and sorts before `1.0.0`.
- `<N>` is the number of first-parent commits up to the source commit
  (`git rev-list --first-parent --count <commit>`). It orders builds on one
  branch whatever the builder's clock says: a child commit always sorts above
  its parent, so a later build is an upgrade and an earlier one a downgrade.
  The builder reads it from git when the checkout holds the commit and refuses
  a `--commit-count` that disagrees; without git history (a source archive, a
  shallow clone) pass `--commit-count N`. `SOURCE_DATE_EPOCH` is still required
  for reproducible file times but no longer enters the version.
- The first 12 hex characters of `--source-commit` tell two builds with one count
  apart. They are written as the letters `a` to `p` (`0` is `a`, `f` is `p`),
  because dpkg compares a run of digits as a number, so hashes `01a0...` and
  `001a...` would be equal. Letters compare as written, so no two distinct
  hashes are equal and their order follows the hash. The binary already refuses
  a mismatching commit.
- `--flavour NAME` (1 to 16 lowercase letters, no digits, for the same reason)
  names a build with optional features compiled in. The only flavour today is
  `sentry`, the `sentry` cargo feature (opt-in error reporting). A flavour build
  never shares a version with the stock build of the same commit, and sorts just
  above it. The builder does not inspect the binary for the feature: name the
  flavour you built.
- The same inputs give the same version, so a reproducible rebuild is still one
  version. Package file names carry whatever `--output` says.
- The `+` keeps every build above the plain `-1` revision of the same product
  version, so the first build with an identity upgrades an installed `-1`.

Consequences:

- `apt install ./new.deb` upgrades and `apt install --allow-downgrades ./old.deb`
  (or `dpkg -i ./old.deb`) rolls back, without `--reinstall`.
- A rollback keeps `/var/lib/tesatlas-hub`. It works while both builds use the
  same data schema; an older schema build refuses newer data and leaves it
  untouched (see `docs/releases/upgrade.md`).
- `dpkg -s tesatlas-hub` names the exact build; `tesatlas-hub source` names its
  commit.

## Maintainer scripts

- `preinst` (upgrade or downgrade) records service state and backs up the
  installed binary and unit under `/run`.
- `postinst` creates the `tesatlas` user, `/var/lib/tesatlas-hub` and its
  `imports` folder (both `tesatlas:tesatlas` 0700, an existing folder is brought
  to that mode, a link in its place is refused), migrates the data, restarts the
  service if it ran, and rolls the files back if the new build does not become
  ready.
- `prerm` and `postrm` stop the service and remove the unit; `purge` removes
  data only on request.

`scripts/test-linux-packaging.sh` checks the scripts and the version scheme with
stand-in binaries; `scripts/test-linux-history.sh` runs the install, upgrade and
rollback journey on a Debian guest.
