#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# isolated.sh COMMAND [ARG...]: run COMMAND on a network of its own, which has loopback and nothing else.
# A guest started there by vm.sh reaches what COMMAND runs on loopback, as 10.0.2.2, and no other
# machine: not the internet, not the local network and not another service of this host. COMMAND may
# also listen on ports below 1024. It keeps the calling account and needs no administrator right,
# only unprivileged user namespaces and util-linux 2.39 or later.
# Download the guest image first (vm.sh fetch), because nothing can be downloaded in here.
set -euo pipefail
[ "$#" -gt 0 ] || { echo "usage: isolated.sh COMMAND [ARG...]" >&2; exit 64; }
# shellcheck disable=SC2016  # expanded by the inner shell
exec unshare --user --map-root-user --net bash -c '
    set -eu; uid=$1 gid=$2; shift 2
    ip link set lo up
    echo 0 > /proc/sys/net/ipv4/ip_unprivileged_port_start
    exec unshare --user --map-user="$uid" --map-group="$gid" "$@"
' isolated "$(id -u)" "$(id -g)" "$@"
