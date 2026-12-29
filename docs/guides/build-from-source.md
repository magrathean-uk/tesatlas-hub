# Build from source

Hub is distributed as source. There are no current prebuilt GitHub installers.
Existing tags and release notes describe historical source states. The current
manifest is `2026.36.2`, with Rust edition 2024 and a minimum Rust version of 1.98.1.
A successful build does not establish live collection or platform acceptance.

## Develop the Rust service

Use rustup and a C toolchain suitable for the host. Fetch the repository and run
commands from its root:

```sh
git clone https://github.com/magrathean-uk/tesatlas-hub.git
cd tesatlas-hub
cargo check --locked
cargo test --locked --lib TEST_FILTER
cargo clippy --locked --all-targets -- -D warnings
```

Replace `TEST_FILTER` with the affected test name. Run broader tests when a
change affects shared behaviour. `rust-toolchain.toml` pins Rust 1.101.0 with
Clippy, and rustup installs and selects it for every `cargo` command below this
folder. The Rust source is not formatted with rustfmt: match the code around
your change and do not reformat a file.

On Linux the tests need `iproute2`, `acl`, a writable `/dev/shm` and unprivileged
user namespaces. A test that misses one of them fails and names it. Set
`TESATLAS_HUB_ALLOW_SKIPPED_TESTS=1` to accept a run without those checks, and say
so in the report. A few tests also refuse a folder below a shared `/tmp`: set
`TMPDIR` to a short path that only your account can write to.

### Check out the product files only

About half of the tracked files are programme records in `workspace/`. No build,
package or test needs them. To clone without them:

```sh
git clone --filter=blob:none --no-checkout https://github.com/magrathean-uk/tesatlas-hub.git
cd tesatlas-hub
git sparse-checkout set --no-cone '/*' '!/workspace/'
git checkout
```

The filter leaves out file contents until they are needed, so commands that read
older versions, such as `git blame`, fetch them from GitHub. In a clone you
already have, run only the `git sparse-checkout set` line. It removes unchanged
records from the folder and leaves the history alone.
`git sparse-checkout disable` brings the records back.

The commands below do not need the records, and neither does a dry run of the
gate. Only a real gate run does: it loads its build lock and settings from
`workspace/scripts/dev/`.

### Repository checks

`scripts/gate.sh --dry-run full` prints every check with its command and says
which ones this machine cannot run and why. The gate itself needs the
maintainer's build lock and environment, so run the commands one by one
elsewhere. `quick` holds the source checks, `full` adds the whole test suite,
the interop fixture, the packaging, Docker, legal and evidence tests, the parked
Home Assistant integration and, on a Mac, the control app.

- The name policy is compared with the commit where the branch left
  `origin/main`, so fetch `origin/main` first. An intended new exception needs
  `HUB_GATE_ACCEPT_GROWTH="reason"` for the gate, or `--accept-growth "reason"`
  for the check alone.
- `scripts/audit-dependencies.sh` works offline and refuses an advisory database
  older than seven days. `scripts/audit-dependencies.sh --fetch` updates it.
- On macOS, the Docker packaging checks (`scripts/test-docker-packaging.sh` and
  `scripts/test-docker-volume-init.sh`) require GNU coreutils (`gstat`, `gln`):
  install it with `brew install coreutils`.
- `scripts/test-linux-imports-swap.sh` checks the root-run Debian install step in
  a disposable container. It needs Docker, and the gate runs it only when the
  `debian:13` image is already on the machine (`docker pull debian:13`).
- `scripts/test-history-postgres.sh` runs the import and refresh tests that
  `cargo test` reports as ignored, against a throwaway PostgreSQL server. It
  needs the PostgreSQL server tools and an account other than root; see the
  [fixture](../../fixtures/history-recorder/README.md#import-and-refresh-tests).
- `cargo test --locked --test switch_to_recording_journey -- --ignored` walks the
  [switch from mirroring to recording](../operations/switch-to-recording.md) and
  the way back with stand-ins, and has the same needs. On Linux it refuses to run
  beside an active `tesatlas-hub.service`.

Two tests are in no gate, because they need more than a checkout:

- `scripts/test-linux-history.sh` installs a built package in a Debian guest and
  walks the history-only route; see [its guide](../../scripts/vm/README.md).
- `scripts/test-physical-v3-capture-postgres.sh` runs one capture test against a
  private dump of a real recorder's schema (`TESATLAS_TEST_SOURCE_SCHEMA_DUMP`).
  It needs macOS, PostgreSQL 18 from Homebrew and the maintainer's build lock.

## Tesatlas Compute

Hub uses the Tesatlas Compute library (`tesatlas-compute`, Apache-2.0) from
the `compute/` directory of this repository, a Cargo workspace member and path
dependency. The source includes the bounded paged-generation API and algorithm
identity 0.1.1, while its package version remains 0.1.0. No sibling checkout or
network fetch is needed for it. The `protocol/` and `sdk-typescript/` directories
hold the contracts package and the TypeScript client; they are not built by
`cargo`. The existing
source-evidence gates remain enabled. A source commit and dependency binding
do not establish package, installed, live or platform acceptance.

## Source identity

An ordinary development build has no distributable source identity. Without
`TESATLAS_HUB_SOURCE_COMMIT`, discovery identifies the source repository but
`tesatlas-hub source` fails. Do not present that binary as a source-bound release.

## Bind distributable builds to source

Start from a tracked-clean checkout at the exact official pushed commit you
intend to reproduce. These commands only inspect local and remote source state:

```sh
HUB_SOURCE_COMMIT=$(git rev-parse HEAD)
SOURCE_DATE_EPOCH=$(git show -s --format=%ct "$HUB_SOURCE_COMMIT")
export SOURCE_DATE_EPOCH
test -z "$(git status --short)"
git cat-file -e "${HUB_SOURCE_COMMIT}^{commit}"
git ls-remote origin | awk -v commit="$HUB_SOURCE_COMMIT" '$1 == commit { found=1 } END { exit !found }'
```

The Hub commit contains the Compute source in `compute/`, a workspace member, so
the commit identifies it. Keep the commit, toolchain versions and artifact
checksums with your build record.
Build identity does not confer signing, notarisation or support.

## macOS app

### History-only release preparation

On Apple silicon, build a private candidate from a clean checkout using
Rust 1.101.0, Xcode and XcodeGen. Choose a new absolute output path outside
the checkout. The build uses the Rust history service and AppKit.

```sh
./scripts/build-macos-app.sh --history-candidate "/absolute/path/to/private-candidate"
./scripts/build-macos-app.sh --verify-history-candidate "/absolute/path/to/private-candidate"
```

The output contains the app and `manifest.json` with the source commit,
Cargo lock digest, toolchains and file hashes. The verifier checks the
AppKit and embedded Rust versions, the source identity, Apple-silicon
executables and the Release configuration. This output is unsigned.
End-user installation uses the separately approved Developer ID signed
and notarised download.

### Legacy developer build

The source includes an AppKit control app and an app-only builder
for Apple-silicon macOS, with a macOS 13 deployment target. The current
`scripts/build-macos-app.sh` is not portable: it requires output folders outside
the checkout and the maintainer's signing identity for the embedded service
binary.

The packager checks Xcode, XcodeGen and rustup. It expects
Cargo output in the checkout's git-ignored `target/` directory, so leave
`CARGO_TARGET_DIR` unset.

The packaging source checks select exactly the maintained Rust 1.101.0 toolchain
for `Cargo.toml`'s `1.98.1` minimum and reject incompatible minimum changes. That
check proves the source-level toolchain selection only; a successful local
app build and ordinary-user install or upgrade acceptance remain required.

```sh
TESATLAS_HUB_SOURCE_COMMIT="$HUB_SOURCE_COMMIT" \
  TESATLAS_LAB=/absolute/path/to/output \
  TESATLAS_DERIVED_DATA=/absolute/path/to/xcode-staging \
  ./scripts/build-macos-app.sh
```

The script prints one app path on success, under `$TESATLAS_LAB/build/hub/dist`.
Xcode staging goes under `$TESATLAS_DERIVED_DATA`; it is removed after a
successful build and kept after a failure for diagnosis. Inspect the printed path
instead of assuming a location under the source checkout. The service binary and
the app are signed with the hardened runtime. Mac builds are not
automatically Developer ID signed or notarised. Do not disable macOS security
controls to install one. Copy the validated app to `/Applications` or
`~/Applications`, then follow
[Mac setup](install-macos.md). The
[source-run control app](../../macos/TesatlasHubApp/DEVELOPMENT.md) describes
unsigned development mode separately.

## Mac to Debian ARM64 development build

The Rust service can be cross-built on Apple silicon with
Rust 1.101.0, cargo-zigbuild 0.23.4 and Zig 0.16.0. Install the official Rust target
`aarch64-unknown-linux-gnu` on the build host; no guest toolchain is needed.
The `.2.28` suffix below selects the glibc ABI baseline.

Put cargo-zigbuild and Zig on the `PATH`, keep Zig's caches outside the source
tree, and run from the repository root. Cargo writes to the checkout's git-ignored
`target/` directory:

```sh
cargo zigbuild --locked --release --target aarch64-unknown-linux-gnu.2.28 \
  --bin tesatlas-hub --message-format json-render-diagnostics
cargo zigbuild --locked --release --target aarch64-unknown-linux-gnu.2.28 \
  --test tls_import_e2e --message-format json-render-diagnostics
```

The second command builds the existing TLS test executable without running it.
Resolve each executable from Cargo's JSON artifact record. Copy the regular executable
files to the Debian guest. On the guest, select the copied CLI explicitly and run
the copied test harness directly:

```sh
TESATLAS_HUB_SMOKE_BINARY=/absolute/path/to/tesatlas-hub \
  /absolute/path/to/tls_import_e2e-TEST_ARTIFACT --test-threads=1
```

The local 2026-10-01 check ran the exact 20,188,176-byte unbound development CLI on
Debian 13.7 ARM64 with glibc 2.41. Its isolated, credential-free service passed
start/restart/stop, certificate and hostname validation, config/PID-bound HTTPS
readiness, all eight doctor checks, persistent identity across restart and data-only
backup/restore. Both signed TLS tests passed under the guest's normal `0002` umask.
This establishes the bounded development route, not an official package,
companion-service installation, live collection or Mac App-to-Debian acceptance.

Linux runs ordinary `serve` with CLI/systemd controls; the macOS source-run control
app and its development-mode admission remain separate. See
[Debian service operation](install-debian.md#start-and-check).

## Debian core package

`scripts/build-deb.sh` accepts a prebuilt service binary, legal bundle, exact
source commit, version, architecture and output folder. It supports `amd64` and
`arm64` package metadata. Package construction does not prove the resulting
binary works on Debian 13 or on either architecture.

The cross-built development ELF above is unbound and cannot be presented as an
official package. The existing builder executes the supplied binary to validate
version and source identity, and requires Linux ELF and Debian dependency tools;
it does not package a Linux executable directly on macOS. Keep its source and
provenance checks intact.

The following recipe is for a standalone native Debian build host with Python 3,
Rust, a C toolchain and Debian packaging tools. Use a new, absolute directory outside the
checkout for `HUB_BUILD`; legal generation refuses to overwrite an existing bundle.

```sh
HUB_BUILD=/absolute/path/to/new-hub-build
HUB_SOURCE_ROOT=$(pwd -P)
mkdir -p "$HUB_BUILD"
CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}
case $CARGO_HOME in /*) ;; *) CARGO_HOME=$HUB_SOURCE_ROOT/$CARGO_HOME ;; esac
export CARGO_HOME
HUB_SEP=$(printf '\037')
HUB_RUSTFLAGS="--remap-path-prefix=$HUB_SOURCE_ROOT=/usr/src/tesatlas-hub"
HUB_RUSTFLAGS="$HUB_RUSTFLAGS${HUB_SEP}--remap-path-prefix=$HUB_BUILD/target=/usr/src/tesatlas-hub-build"
HUB_RUSTFLAGS="$HUB_RUSTFLAGS${HUB_SEP}--remap-path-prefix=$CARGO_HOME=/usr/src/tesatlas-hub-cargo"
cargo fetch --locked
TESATLAS_HUB_SOURCE_COMMIT="$HUB_SOURCE_COMMIT" \
  CARGO_ENCODED_RUSTFLAGS="$HUB_RUSTFLAGS" \
  cargo build --locked --release --bin tesatlas-hub --target-dir "$HUB_BUILD/target"
python3 scripts/legal-bundle.py --repo . --output-dir "$HUB_BUILD/dependency-legal"
HUB_VERSION=$("$HUB_BUILD/target/release/tesatlas-hub" --version | awk '{print $2}')
SOURCE_DATE_EPOCH=$(git show -s --format=%ct "$HUB_SOURCE_COMMIT")
export SOURCE_DATE_EPOCH
HUB_ARCH=$(dpkg --print-architecture)
scripts/build-deb.sh \
  --binary "$HUB_BUILD/target/release/tesatlas-hub" \
  --legal-bundle "$HUB_BUILD/dependency-legal" \
  --version "$HUB_VERSION" --architecture "$HUB_ARCH" \
  --source-commit "$HUB_SOURCE_COMMIT" \
  --output-dir "$HUB_BUILD"
```

The package file is named after the full Debian version,
`tesatlas-hub_<Debian version>_<architecture>.deb`, so it can stand beside the
package of an earlier build that you keep for a rollback. `--output PATH` sets
the file name yourself instead. An interrupted build exits with an error and
leaves no new package; an earlier package of that name stays as it was.

The Debian version carries the build identity
(`<version>-1+build<N>.<commit as letters>`), where `N` is the number of commits
reachable from the source commit, all parents (`git rev-list --count "$HUB_SOURCE_COMMIT"`),
so versions on `main` follow commit order whatever the builder's clock says. Build release
packages from `main`; a build from another branch is a test build whose order is not
promised. The builder reads `N` from git when it can and refuses a `--commit-count` that
disagrees. It refuses a shallow clone: run `git fetch --unshallow` first, or pass the
count from a full clone (`--commit-count N`, as for a source archive). `SOURCE_DATE_EPOCH` is still set to the
commit time (`git show -s --format=%ct "$HUB_SOURCE_COMMIT"`) for reproducible file times.
A build with optional cargo features passes `--flavour NAME` (letters only, for example
`sentry` for `--features sentry`). The scheme is in [packaging/README.md](../../packaging/README.md).

The builder ships the binary stripped (`strip --strip-unneeded` on the packaged
copy, after the version and source-identity checks, and again after stripping);
stripping is deterministic, so a reproducible build stays reproducible. It needs
`binutils` for the package's own architecture. To build the `arm64` package on an
`amd64` host (or the reverse), add the foreign architecture first so that
`dpkg-shlibdeps` can read the foreign binary, and install the cross `strip`. The
builder also runs the foreign binary to check its version, so the host needs
`qemu-user-static` and `binfmt-support`:

```sh
dpkg --add-architecture arm64
apt update
apt install libc6:arm64 libgcc-s1:arm64 binutils-aarch64-linux-gnu qemu-user-static binfmt-support
```

Use `binutils-x86-64-linux-gnu` for the reverse direction, or set `STRIP` to
another strip tool. The package's own journey test is
[`scripts/test-linux-history.sh`](../../scripts/vm/README.md).

`cargo fetch --locked` supplies all locked dependency metadata for the offline
legal gate, including target-specific dependencies. Keep the fixed path
remaps and the source commit timestamp for reproducibility. The remaps cover
Rust paths under the checkout, the Cargo home and the build's `target` folder.
Paths from the C compiler or a resolved symbolic link may still appear.

This package is core/Legacy only. Fleet also requires compatible companions and
evidence. See [Fleet setup](fleet-setup.md). Do not replace a Fleet deployment with a
core-only package. See [Debian installation](install-debian.md) for local use.

## Container candidate

`scripts/build-container-image.sh` builds a Linux ARM64 candidate image archive.
It takes `--tag REPOSITORY:TAG` and `--output PATH`, checks the official source
identity, and uses a fresh Git archive context. It requires Docker and Buildx;
its archive validation is specific to the supported Docker save format.

Follow the [Docker guide](install-docker.md) for the exact requirements and
candidate checks. Use an output path outside the checkout. A candidate archive
is not evidence of a working installation or reproducibility; that requires
independent builds and the documented runtime checks.

## Validate and redistribute

Test installation, start/stop, pairing, collection and backup recovery for the
exact artifact and platform before relying on it. Back up before replacing an
installation. Include the required licence texts, notices and
[Corresponding Source](../legal/source-availability.md) when redistributing.
