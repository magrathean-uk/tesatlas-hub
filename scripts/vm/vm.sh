#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# vm.sh fetch|up|ssh|scp|reboot|link|status|down <amd64|arm64> [args...]
# Throwaway Debian 13 (trixie) cloud-image guest under QEMU, driven over SSH. Runs on a Linux host
# with qemu, cloud-image-utils and OpenSSH (see scripts/vm/README.md). The guest reaches services on
# the host at 10.0.2.2 (QEMU user networking).
#   fetch   download and verify the image only, for a later "up" without internet (scripts/vm/isolated.sh)
#   up      verify/cache the image, make overlay + cloud-init seed + box-only key, boot, wait for SSH and cloud-init
#   ssh     run a command in the guest as user "debian" (passwordless sudo); no args = shell
#   scp     copy files; a path starting with ":" is on the guest:  vm.sh scp amd64 ./a.deb :/tmp/   |   vm.sh scp amd64 :/etc/os-release ./
#   reboot  "systemctl reboot" in the guest (same QEMU process, real guest reboot), wait for SSH and a new boot_id
#   link    "link <arch> off" pulls the guest's network cable, "link <arch> on" puts it back
#   status  print whether the guest is up
#   down    stop QEMU and delete overlay, seed, key and run dir (the image cache stays)
# Env: VM_HOME (default ~/.cache/tesatlas-vm), VM_CPUS (4), VM_MEM MiB (4096), BOOT_TIMEOUT s (1200),
#      VM_SSH_PORT (default 2201 amd64, 2202 arm64), CLOUD_URL, VM_REFRESH=1 re-download the image.
set -euo pipefail

VM_HOME=${VM_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/tesatlas-vm}
CACHE=$VM_HOME/cache
CLOUD_URL=${CLOUD_URL:-https://cloud.debian.org/images/cloud/trixie/latest}
VM_CPUS=${VM_CPUS:-4}
VM_MEM=${VM_MEM:-4096}
BOOT_TIMEOUT=${BOOT_TIMEOUT:-1200}

die() { echo "vm.sh: $*" >&2; exit 1; }
[ "$#" -ge 2 ] || die "usage: vm.sh fetch|up|ssh|scp|reboot|link|status|down <amd64|arm64> [args...]"
cmd=$1; arch=$2; shift 2
case $arch in
    amd64) port=${VM_SSH_PORT:-2201}; img=debian-13-generic-amd64.qcow2 ;;
    arm64) port=${VM_SSH_PORT:-2202}; img=debian-13-generic-arm64.qcow2 ;;
    *) die "arch must be amd64 or arm64" ;;
esac
d=$VM_HOME/run/$arch
sshopts=(-i "$d/key" -p "$port" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null
         -o LogLevel=ERROR -o BatchMode=yes -o ConnectTimeout=10 -o ServerAliveInterval=15)

# shellcheck disable=SC2029  # the remote command is meant to expand here
guest_ssh() { ssh "${sshopts[@]}" debian@127.0.0.1 "$@"; }
# The run folder outlives a host crash, and the recorded number can then belong to another process.
# It is the guest only while that process is QEMU started with this folder's pid file.
alive() {
    local pid args
    [ -f "$d/pid" ] || return 1
    pid=$(cat "$d/pid")
    [ -r "/proc/$pid/cmdline" ] || return 1
    args=$(tr '\0' '\n' 2>/dev/null < "/proc/$pid/cmdline") || return 1
    grep -q '^[^ ]*qemu-system-' <<< "${args%%$'\n'*}" && grep -Fqx -- "$d/pid" <<< "$args"
}

fetch_image() {
    mkdir -p "$CACHE"
    if [ "${VM_REFRESH:-0}" = 1 ]; then rm -f "$CACHE/$img" "$CACHE/$img.sha512"; fi
    if [ ! -f "$CACHE/$img" ]; then
        echo "downloading $CLOUD_URL/$img"
        curl -fsSL "$CLOUD_URL/SHA512SUMS" -o "$CACHE/SHA512SUMS.$arch"
        grep "  $img\$" "$CACHE/SHA512SUMS.$arch" > "$CACHE/$img.sha512" || die "$img not in published SHA512SUMS"
        curl -fsSL "$CLOUD_URL/$img" -o "$CACHE/$img.part"
        got=$(sha512sum "$CACHE/$img.part" | cut -d' ' -f1)
        [ "$got" = "$(cut -d' ' -f1 "$CACHE/$img.sha512")" ] || { rm -f "$CACHE/$img.part"; die "SHA512 mismatch for $img"; }
        mv "$CACHE/$img.part" "$CACHE/$img"
    fi
    # integrity of the cached copy against the checksum recorded at download time
    got=$(sha512sum "$CACHE/$img" | cut -d' ' -f1)
    [ "$got" = "$(cut -d' ' -f1 "$CACHE/$img.sha512")" ] || die "cached $img fails its recorded SHA512; VM_REFRESH=1 to re-download"
}

wait_ssh() { # seconds
    local t0=$SECONDS
    until guest_ssh true 2>/dev/null; do
        alive || die "qemu died; see $d/console.log"
        [ $((SECONDS - t0)) -lt "$1" ] || die "no SSH after $1 s (boot timeout); console tail: $(tail -c 600 "$d/console.log" 2>/dev/null | tr -d '\r')"
        sleep 5
    done
}

case $cmd in
fetch) fetch_image; echo "$arch: image ready in $CACHE" ;;
up)
    alive && die "$arch guest already up"
    fetch_image
    rm -rf "$d"; mkdir -p "$d"; chmod 700 "$d"
    ssh-keygen -q -t ed25519 -N '' -C "tesatlas-vm-$arch" -f "$d/key"
    qemu-img create -q -f qcow2 -F qcow2 -b "$CACHE/$img" "$d/overlay.qcow2" "${VM_DISK:-64G}"
    cat > "$d/user-data" <<EOF
#cloud-config
hostname: tesatlas-$arch
ssh_pwauth: false
users:
  - name: debian
    gecos: Debian
    shell: /bin/bash
    sudo: ALL=(ALL) NOPASSWD:ALL
    lock_passwd: true
    ssh_authorized_keys:
      - $(cat "$d/key.pub")
EOF
    printf 'instance-id: tesatlas-%s-%s\nlocal-hostname: tesatlas-%s\n' "$arch" "$(date +%s)" "$arch" > "$d/meta-data"
    cloud-localds "$d/seed.img" "$d/user-data" "$d/meta-data"
    # shellcheck disable=SC2054  # QEMU option values contain commas
    common=(-m "$VM_MEM" -smp "$VM_CPUS" -display none -monitor "unix:$d/monitor,server,nowait" -serial "file:$d/console.log"
            -daemonize -pidfile "$d/pid"
            -netdev "user,id=n0,hostfwd=tcp:127.0.0.1:$port-:22" -device virtio-net-pci,netdev=n0
            -drive "file=$d/overlay.qcow2,if=none,id=hd0,format=qcow2" -device virtio-blk-pci,drive=hd0,bootindex=0
            -drive "file=$d/seed.img,if=none,id=cd0,format=raw,readonly=on" -device virtio-blk-pci,drive=cd0
            -device virtio-rng-pci)
    if [ "$arch" = amd64 ]; then
        if [ -c /dev/kvm ]; then accel=kvm; set -- -accel kvm -cpu host; else accel=tcg; set -- -accel tcg,thread=multi -cpu max; fi
        qemu-system-x86_64 -machine q35 "$@" "${common[@]}"
    else
        accel=tcg
        cp /usr/share/AAVMF/AAVMF_VARS.fd "$d/vars.fd"
        qemu-system-aarch64 -M virt,gic-version=3 -accel tcg,thread=multi -cpu max,pauth-impdef=on \
            -drive if=pflash,format=raw,readonly=on,file=/usr/share/AAVMF/AAVMF_CODE.fd \
            -drive if=pflash,format=raw,file="$d/vars.fd" "${common[@]}"
    fi
    echo "$arch: qemu pid $(cat "$d/pid"), accel $accel, $VM_CPUS vCPU, $VM_MEM MiB"
    t0=$SECONDS
    wait_ssh "$BOOT_TIMEOUT"
    echo "$arch: SSH up after $((SECONDS - t0)) s"
    guest_ssh 'sudo cloud-init status --wait' | tail -1
    echo "$arch: ready after $((SECONDS - t0)) s"
    ;;
ssh) alive || die "$arch guest is not up"; exec ssh "${sshopts[@]}" debian@127.0.0.1 "$@" ;;
scp)
    alive || die "$arch guest is not up"
    args=(); for a in "$@"; do case $a in :*) args+=("debian@127.0.0.1$a") ;; *) args+=("$a") ;; esac; done
    exec scp -q -i "$d/key" -P "$port" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o BatchMode=yes "${args[@]}"
    ;;
reboot)
    alive || die "$arch guest is not up"
    old=$(guest_ssh cat /proc/sys/kernel/random/boot_id)
    pid=$(cat "$d/pid"); t0=$SECONDS
    guest_ssh 'sudo systemctl reboot' 2>/dev/null || true
    while :; do
        new=$(guest_ssh cat /proc/sys/kernel/random/boot_id 2>/dev/null || true)
        [ -n "$new" ] && [ "$new" != "$old" ] && break
        alive || die "qemu died during reboot"
        [ $((SECONDS - t0)) -lt "$BOOT_TIMEOUT" ] || die "reboot timeout after $BOOT_TIMEOUT s"
        sleep 5
    done
    [ "$pid" = "$(cat "$d/pid")" ] || die "qemu pid changed"
    echo "$arch: rebooted (same qemu pid $pid), boot_id $old -> $new, SSH back after $((SECONDS - t0)) s"
    ;;
link)
    case ${1:-} in on|off) ;; *) die "usage: vm.sh link <arch> on|off" ;; esac
    alive || die "$arch guest is not up"
    python3 -c 'import socket, sys, time
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); time.sleep(0.3)
s.sendall(("set_link n0 %s\n" % sys.argv[2]).encode()); time.sleep(0.3)' "$d/monitor" "$1"
    echo "$arch: network cable $1"
    ;;
status) if alive; then echo "$arch: up (qemu pid $(cat "$d/pid"), ssh 127.0.0.1:$port)"; else echo "$arch: down"; fi ;;
down)
    if alive; then
        pid=$(cat "$d/pid"); kill "$pid" 2>/dev/null || true
        for _ in $(seq 20); do alive || break; sleep 0.5; done
        if alive; then kill -9 "$pid" 2>/dev/null || true; fi
    fi
    rm -rf "$d"; echo "$arch: down, overlay and run dir deleted"
    ;;
*) die "unknown command $cmd" ;;
esac
