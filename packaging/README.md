# Linux packaging

`scripts/build-deb.sh --output-dir DIRECTORY` builds
`tesatlas-hub_<Debian version>_<arch>.deb` from a prebuilt binary. This folder
holds what the package installs and runs: the systemd unit, the default
configuration and the maintainer scripts.

## Version scheme

The Debian version identifies the build, not only the product version, so dpkg
and apt can tell two builds apart and a rollback is a real downgrade:

```text
<upstream>-1+build<N>.<commit as letters>[.<flavour>]
2026.36.2-1+build736.abcdefghijklmnopabcdefghijklmnopabcdefgh
2026.36.2-1+build736.abcdefghijklmnopabcdefghijklmnopabcdefgh.sentry
```

- `<upstream>` is the binary's own version (`tesatlas-hub --version`). A
  prerelease `1.0.0-beta.1` becomes `1.0.0~beta.1` and sorts before `1.0.0`.
- `<N>` is the number of commits reachable from the source commit, through all
  parents (`git rev-list --count <commit>`). A merge commit has more ancestors
  than either parent, so on `main`, which is never rewritten, a later build is
  always an upgrade and an earlier one a downgrade, whatever the builder's
  clock says. **Release packages are built from `main`.** A build from any other
  branch is a test build: its order against builds of other branches (or of
  `main` after a rebase) is not promised. The builder reads `N` from git when
  the checkout holds the commit and refuses a `--commit-count` that disagrees.
  It refuses a shallow checkout, whose history is cut short, unless
  `--commit-count N` is given: run `git fetch --unshallow` first (a source
  archive has no history, so it takes `--commit-count N` from a full clone).
  `SOURCE_DATE_EPOCH` is still required for reproducible file times but does not
  enter the version.
- The whole `--source-commit` (40 hex characters) follows the count, so two
  commits with one count never share a version. It is written as the letters `a`
  to `p` (`0` is `a`, `f` is `p`), because dpkg compares a run of digits as a
  number, so hashes `01a0...` and `001a...` would be equal. Letters compare as
  written, so no two distinct commits are equal and their order follows the
  hash. The binary already refuses a mismatching commit.
- `--flavour NAME` (1 to 16 lowercase letters, no digits, for the same reason)
  names a build with optional features compiled in. The only flavour today is
  `sentry`, the `sentry` cargo feature (opt-in error reporting). A flavour build
  never shares a version with the stock build of the same commit, and sorts just
  above it. The builder does not inspect the binary for the feature: name the
  flavour you built.
- The same inputs give the same version, so a reproducible rebuild is still one
  version. `--output-dir` names the package file after that version, so the
  file of an earlier build that is kept for a rollback is not replaced;
  `--output PATH` takes any name.
- The `+` keeps every build above the plain `-1` revision of the same product
  version, so the first build with an identity upgrades an installed `-1`.

Consequences:

- `apt install ./new.deb` upgrades and `apt install --allow-downgrades ./old.deb`
  (or `dpkg -i ./old.deb`) rolls back, without `--reinstall`.
- A rollback keeps `/var/lib/tesatlas-hub`. A build from the first one that
  reads the newer history refresh row downgrades in place while both builds use
  the same data schema; an older build must not be installed over the newer
  data, and you restore the backup you made before upgrading instead. A build
  with an older data schema refuses newer data and leaves it untouched (see
  `docs/releases/upgrade.md` for the first tolerant build and the steps).
- `dpkg -s tesatlas-hub` names the exact build; `tesatlas-hub source` names its
  commit.

## Maintainer scripts

- `preinst` (upgrade or downgrade) records service state and backs up the
  installed binary and unit under `/run`.
- `postinst` creates the `tesatlas` user, `/var/lib/tesatlas-hub` and its
  `imports` folder (both `tesatlas:tesatlas` 0700, an existing folder is brought
  to that mode, a link in its place is refused). An upgrade then goes in this
  order:
  1. The installed program must be the one from this package (`tesatlas-hub
     source`). After a rollback it is not, and the package has to be installed
     again with `dpkg -i`: apt does not unpack a file whose version dpkg already
     holds as unconfigured.
  2. The new build must accept the configuration.
  3. `preflight` reports the stored and the supported schema version. Only when
     the stored one is lower does the package run the migration
     (`tesatlas-hub init`), and from then on the old program is never put back.
  4. A service that ran before is started. The same process must answer for
     several seconds. A closed collection window, a sign-in that needs attention
     or a stored history pack that is missing or damaged does not fail the
     upgrade; the last two print a warning.

  A failure before the migration, or in an upgrade that needs none, puts the
  old files back. Otherwise the new program stays, stopped, and
  `dpkg --configure tesatlas-hub` finishes once the cause is cleared, starting
  the Hub again if it ran before.
- `prerm` and `postrm` stop the service and remove the unit. `purge` also
  removes `config.toml`. No step removes the data in `/var/lib/tesatlas-hub` or
  the files an owner added to `/etc/tesatlas-hub`.

`scripts/test-linux-packaging.sh` checks the scripts and the version scheme with
stand-in binaries; `scripts/test-linux-imports-swap.sh` checks, in a disposable
Debian 13 container (needs Docker), that the root-run `postinst` cannot be sent
to another folder by a swapped `imports` link; `scripts/test-linux-history.sh`
runs the install, upgrade and rollback journey on a Debian guest.
