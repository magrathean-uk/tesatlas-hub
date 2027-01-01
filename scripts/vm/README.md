# Debian 13 guests for package journeys

`vm.sh` boots a throwaway official Debian 13 (trixie) cloud image under QEMU and
drives it over SSH. `scripts/test-linux-history.sh` uses it to install the Hub's
`.deb` in a clean guest and walk the history-only route, and
`scripts/test-linux-recording.sh` to walk from there to a Hub that records, and back.
Nothing here is
specific to one machine: it needs a Linux host with the packages below.

```sh
scripts/vm/vm.sh up amd64          # download and verify the image, boot, wait for SSH and cloud-init
scripts/vm/vm.sh ssh amd64 'sudo systemctl status tesatlas-hub'
scripts/vm/vm.sh scp amd64 ./pkg.deb :/tmp/     # a leading ":" is the guest
scripts/vm/vm.sh link amd64 off    # pull the guest's network cable; "on" puts it back
scripts/vm/vm.sh reboot amd64      # a real guest reboot: same QEMU process, new boot_id
scripts/vm/vm.sh down amd64        # stop QEMU and delete the overlay, key and run folder
```

## Host prerequisites

```sh
apt install qemu-system-x86 qemu-system-arm qemu-efi-aarch64 qemu-utils cloud-image-utils openssh-client curl docker.io openssl python3
```

(`qemu-system-arm` and `qemu-efi-aarch64` only for ARM64 guests; Docker only for
the recorder fixture, which also runs without it, on the PostgreSQL server tools:
`FIXTURE_NATIVE=1`.) `scripts/test-linux-recording.sh` also needs Node 22. The guest is accelerated with KVM when `/dev/kvm`
exists; otherwise it runs under QEMU's software emulation (TCG), which is exact
but slow: a boot takes about two minutes, and an ARM64 guest on an amd64 host
a little longer.

## How it works

- Image: `debian-13-generic-<arch>.qcow2` from `cloud.debian.org/images/cloud/trixie/latest`,
  checked against the published `SHA512SUMS` at download and cached in
  `$VM_HOME/cache` (default `~/.cache/tesatlas-vm`); the cached copy is re-checked on every
  `up`. `VM_REFRESH=1` downloads the current "latest".
- Per run: a qcow2 overlay on the cached image, a cloud-init NoCloud seed (user
  `debian` with passwordless `sudo`, key-only SSH) and a fresh ed25519 key that lives
  only in `$VM_HOME/run/<arch>/`. `down` deletes all of it; the image cache stays.
- Network: QEMU user networking, outbound only. The guest reaches the host at
  `10.0.2.2` (that is how the journey test reaches the recorder container) and
  gets its own address `10.0.2.15`. SSH comes in through `127.0.0.1:2201` (amd64) or
  `:2202` (arm64) on the host (`VM_SSH_PORT` changes it).
- Env: `VM_HOME`, `VM_CPUS` (4), `VM_MEM` MiB (4096), `VM_DISK` (64G; the import needs about 1 GiB plus 2.5 KiB for each source row), `BOOT_TIMEOUT` seconds (1200),
  `CLOUD_URL`, `VM_REFRESH`.

## Without a way out

`isolated.sh COMMAND` runs a command, and every guest it starts, on a network that has
loopback and nothing else. The guest still reaches what the command runs on loopback,
as `10.0.2.2`, but no other machine and no other service of this host. It needs no
administrator right. Download the image first, because nothing can be downloaded inside:

```sh
scripts/vm/vm.sh fetch amd64
PREVIOUS_DEB=old.deb FIXTURE_NATIVE=1 scripts/vm/isolated.sh \
  scripts/test-linux-recording.sh new.deb amd64
```

The recording journey refuses to run any other way. It tests the shipped package, which
has no setting for Tesla's addresses, so the guest's `/etc/hosts` names this host for
them and the guest trusts the test's own certificate authority. `stand-in.mjs` answers
there as Tesla's sign-in service, Owner API and stream, and as the https monitor of the
recording check. A guest that lost its hosts file finds nobody at all.

## The probe

`journey-probe.py` is a standard-library helper that the journey test copies into
the guest. It claims a pairing link over HTTPS with the pinned certificate
and lists each drive and charge with its position or sample IDs. A pending
route gets up to ten seconds to become available. An empty or incomplete
route fails the fixture comparison. The helper also summarises the Hub
database for comparison after restore.
