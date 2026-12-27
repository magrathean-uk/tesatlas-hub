#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

test -s Dockerfile
test -s .dockerignore
test -s compose.yaml
test -s packaging/docker/config.toml
test -s packaging/docker/config.toml.example
test -s packaging/docker/base-images.json
test -s docs/guides/install-docker.md
test -x packaging/docker/prepare-volumes.sh
test -x packaging/docker/check-host-files.sh
test -s packaging/docker/config.history.toml.example
test -s packaging/docker/compose.history-lan.yaml
test -x packaging/docker/initialize-volume.sh
test -x scripts/finalize-container-runtime-evidence.py
test -x scripts/build-container-image.sh
test -x scripts/canonicalize-docker-archive.py
test -x scripts/normalize-tree-mtimes.py

# Reject a malformed topology even if Python optimisation is enabled.
if printf '%s\n' '{"services":{"hub":{"volumes":[{"target":"/etc/machine-id"}]},"volume-init":{}}}' \
        | python3 -O scripts/check-docker-compose-render.py >/dev/null 2>&1; then
    echo "an invalid Compose render passed under Python -O" >&2
    exit 1
fi

# Compose is optional on source-build hosts; when present, validate the
# resolved service definitions without creating containers or touching volumes:
# the core Hub, the history profile, and the macvlan overlay for phones.
check_compose_render() (
    export TESATLAS_HUB_SOURCE_COMMIT=0123456789abcdef0123456789abcdef01234567
    export SOURCE_DATE_EPOCH=1700000000
    export TESATLAS_HUB_TLS_SERVER_NAME=hub.example.invalid
    "$@" -f compose.yaml config --quiet
    "$@" -f compose.yaml config --format json \
        | python3 scripts/check-docker-compose-render.py
)
check_history_render() (
    export TESATLAS_HUB_SOURCE_COMMIT=0123456789abcdef0123456789abcdef01234567
    export SOURCE_DATE_EPOCH=1700000000
    export TESATLAS_HUB_TLS_SERVER_NAME=hub.example.invalid
    docker compose -f compose.yaml --profile history config --quiet
    docker compose -f compose.yaml --profile history config --format json \
        | python3 scripts/check-docker-compose-render.py history
    # The overlay needs Compose 2.24 or later for its !reset and !override tags.
    TESATLAS_HUB_LAN_PARENT=eth0 TESATLAS_HUB_LAN_SUBNET=192.168.1.0/24 \
    TESATLAS_HUB_LAN_GATEWAY=192.168.1.1 TESATLAS_HUB_LAN_IP=192.168.1.60 \
        docker compose -f compose.yaml -f packaging/docker/compose.history-lan.yaml \
        --profile history config --format json \
        | python3 scripts/check-docker-compose-render.py history-lan
)
if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
    check_compose_render docker compose
    check_history_render
elif command -v docker-compose >/dev/null 2>&1 && docker-compose version >/dev/null 2>&1; then
    check_compose_render docker-compose
fi

python3 - <<'PY'
import json
import hashlib
import re
from pathlib import Path

dockerfile = Path("Dockerfile").read_text(encoding="utf-8")
locked = json.loads(Path("packaging/docker/base-images.json").read_text(encoding="utf-8"))
assert locked["schema_version"] == 1
assert locked["claim_scope"].startswith("linux/arm64 only")
expected = {
    "roots": "buildpack-deps",
    "builder": "rust",
    "runtime": "debian",
}
for stage, image in expected.items():
    record = locked["images"][stage]
    assert record["official_repository"] == f"library/{image}"
    for field in ("index_digest", "linux_arm64_manifest_digest", "linux_arm64_config_digest"):
        assert re.fullmatch(r"sha256:[0-9a-f]{64}", record[field]), (stage, field)
    assert record["linux_arm64_config_created"].endswith("Z")
    reference = f'{image}:{record["tag"]}@{record["index_digest"]}'
    assert f"FROM {reference} AS {stage}" in dockerfile

runtime_diff_ids = locked["images"]["runtime"]["linux_arm64_rootfs_diff_ids"]
assert runtime_diff_ids == [
    "sha256:5de7abcf0b931c66a9dd4d75fc69ae8b34866bcb2adf1e550e9a12a3bd156879"
]

from_lines = [line for line in dockerfile.splitlines() if line.startswith("FROM ")]
assert len(from_lines) == 3
assert all(re.fullmatch(r"FROM [^ ]+@sha256:[0-9a-f]{64} AS (roots|builder|runtime)", line) for line in from_lines)
# An image tag may name a tool; no build step may fetch anything.
build_steps = "\n".join(line for line in dockerfile.splitlines() if line not in from_lines)
assert not re.search(r"\b(apt|apt-get|apk|dnf|yum|curl|wget)\b", build_steps)
assert "COPY --from=roots /etc/ssl/certs/ca-certificates.crt ./ca-certificates.crt" in dockerfile
fixture_path = Path("fixtures/source-corpus/v1/updates-lossless-selected-car.sql")
assert hashlib.sha256(fixture_path.read_bytes()).hexdigest() == "3feb7d26022665e9996843bbf62b2352257d24a0019605e184528598da76dbd9"
delivery = Path("src/sync/updates_delivery.rs").read_text(encoding="utf-8")
assert 'include_bytes!("../../fixtures/source-corpus/v1/updates-lossless-selected-car.sql")' in delivery
PY

# The images whose files ship must be recent when a commit is released.
python3 -m unittest scripts/test_check_base_image_age.py
python3 scripts/check-base-image-age.py --epoch "$(git show -s --format=%ct HEAD)"

# Recreate only the builder-stage COPY inputs and compile the production binary.
# This catches release-time include_bytes/include_str dependencies that are
# present in the worktree but absent from a clean Docker build context.
context_root=$(mktemp -d)
trap 'find "$context_root" -depth -delete' EXIT HUP INT TERM
mkdir -p "$context_root/fixtures/source-corpus/v1" "$context_root/packaging/docker"
cp Cargo.toml Cargo.lock build.rs source_identity.rs "$context_root/"
cp -R compute "$context_root/"
cp LICENSE NOTICE "$context_root/"
cp -R src examples tests "$context_root/"
cp fixtures/source-corpus/v1/updates-lossless-selected-car.sql \
    "$context_root/fixtures/source-corpus/v1/"
cp packaging/docker/initialize-volume.sh "$context_root/packaging/docker/"
docker_context_target="${CARGO_TARGET_DIR:-${CLEAN_DEV_BUILDS:-$context_root/target}}/docker-context-check"
docker_context_target=$(
    python3 - "$root" "$docker_context_target" <<'PY_GUARD'
import os
import sys
checkout = os.path.realpath(sys.argv[1])
target = os.path.realpath(sys.argv[2])
if os.path.commonpath([checkout, target]) == checkout:
    print("Docker context check target must be outside the checkout.", file=sys.stderr)
    raise SystemExit(1)
print(target)
PY_GUARD
)
TESATLAS_HUB_SOURCE_COMMIT=0123456789abcdef0123456789abcdef01234567 \
    CARGO_TARGET_DIR="$docker_context_target" \
    cargo check --locked --offline --manifest-path "$context_root/Cargo.toml" \
    --bin tesatlas-hub --quiet

# Repository-selection variables must not redirect the wrapper into an
# alternate checkout even when that checkout advertises the official URL.
alternate_repository="$context_root/alternate-repository"
mkdir "$alternate_repository"
git -C "$alternate_repository" init -q
git -C "$alternate_repository" remote add origin \
    https://github.com/magrathean-uk/tesatlas-hub.git
if GIT_DIR="$alternate_repository/.git" GIT_WORK_TREE="$alternate_repository" \
    ./scripts/build-container-image.sh \
        --output "$context_root/redirected.tar" \
        --tag tesatlas-hub:redirected \
        2>"$context_root/redirected.err"; then
    printf '%s\n' 'container artifact builder accepted redirected Git repository state' >&2
    exit 1
fi
grep -F 'Git repository selection environment is not allowed: GIT_DIR' \
    "$context_root/redirected.err" >/dev/null
test ! -e "$context_root/redirected.tar"
if GIT_EXEC_PATH="$alternate_repository" \
    ./scripts/build-container-image.sh \
        --output "$context_root/fabricated-remote.tar" \
        --tag tesatlas-hub:fabricated-remote \
        2>"$context_root/fabricated-remote.err"; then
    printf '%s\n' 'container artifact builder accepted redirected Git helper path' >&2
    exit 1
fi
grep -F 'Git repository selection environment is not allowed: GIT_EXEC_PATH' \
    "$context_root/fabricated-remote.err" >/dev/null
test ! -e "$context_root/fabricated-remote.tar"

grep -F 'COPY Cargo.toml Cargo.lock build.rs source_identity.rs ./' Dockerfile >/dev/null
grep -F 'COPY compute ./compute' Dockerfile >/dev/null
grep -F 'COPY LICENSE NOTICE ./' Dockerfile >/dev/null
grep -F 'COPY fixtures/source-corpus/v1/updates-lossless-selected-car.sql ./fixtures/source-corpus/v1/updates-lossless-selected-car.sql' Dockerfile >/dev/null
grep -F 'COPY packaging/docker/initialize-volume.sh ./packaging/docker/initialize-volume.sh' Dockerfile >/dev/null
grep -F 'TESATLAS_HUB_SOURCE_COMMIT="${TESATLAS_HUB_SOURCE_COMMIT}"' Dockerfile >/dev/null
grep -F 'ARG SOURCE_DATE_EPOCH' Dockerfile >/dev/null
grep -F -- 'RUN --mount=type=tmpfs,target=/tmp/tesatlas-buildkit-required' Dockerfile >/dev/null
grep -F 'SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH}"' Dockerfile >/dev/null
grep -F 'org.opencontainers.image.revision="${TESATLAS_HUB_SOURCE_COMMIT}"' Dockerfile >/dev/null
grep -F 'cargo build --locked --release --bin tesatlas-hub' Dockerfile >/dev/null
# The image ships a stripped copy. The strip comes after the install and before
# the timestamps are set, and never touches the original in target/release.
awk '
    /install -m 0755 \/build\/target\/release\/tesatlas-hub/ && step == 0 { step = 1 }
    /strip/ && !/^#/ {
        if (step != 1 || $0 !~ /^    && strip --strip-unneeded \/image-root\/usr\/local\/bin\/tesatlas-hub \\$/) exit 1
        step = 2
    }
    /find \/image-root -exec touch/ && step == 2 { step = 3 }
    END { if (step != 3) exit 1 }
' Dockerfile || {
    printf '%s\n' 'Dockerfile must strip the shipped Hub binary only, before the timestamps are set' >&2
    exit 1
}
if grep -Eq '^[[:space:]]*strip[[:space:]]*=' Cargo.toml; then
    printf '%s\n' 'the release build must keep its symbols; only packaged copies are stripped' >&2
    exit 1
fi
grep -F -- '--target builder' docs/guides/install-docker.md >/dev/null
grep -F 'official_repository=https://github.com/magrathean-uk/tesatlas-hub.git' scripts/build-container-image.sh >/dev/null
grep -F 'cd -P -- "$(dirname -- "$0")/.." && pwd -P' scripts/build-container-image.sh >/dev/null
grep -F 'git rev-parse --show-toplevel' scripts/build-container-image.sh >/dev/null
grep -F 'GIT_ALTERNATE_OBJECT_DIRECTORIES' scripts/build-container-image.sh >/dev/null
grep -F 'GIT_EXEC_PATH' scripts/build-container-image.sh >/dev/null
grep -F 'GIT_CONFIG_PARAMETERS' scripts/build-container-image.sh >/dev/null
grep -F "'^GIT_CONFIG_[A-Za-z0-9_]*='" scripts/build-container-image.sh >/dev/null
grep -F 'git ls-remote --exit-code "$official_repository" refs/heads/main' scripts/build-container-image.sh >/dev/null
grep -F 'export GIT_NO_REPLACE_OBJECTS=1' scripts/build-container-image.sh >/dev/null
grep -F "refs/replace/" scripts/build-container-image.sh >/dev/null
grep -F 'info/grafts' scripts/build-container-image.sh >/dev/null
grep -F 'git merge-base --is-ancestor "$source_commit" "$remote_main"' scripts/build-container-image.sh >/dev/null
grep -F 'git archive --format=tar "$source_commit" | tar -xf - -C "$source_root"' scripts/build-container-image.sh >/dev/null
grep -F 'normalize-tree-mtimes.py' scripts/build-container-image.sh >/dev/null
grep -F '    "$source_root"' scripts/build-container-image.sh >/dev/null
if grep -Fx '    .' scripts/build-container-image.sh >/dev/null; then
    printf '%s\n' 'container artifact builder must not expose the live checkout to Docker' >&2
    exit 1
fi
grep -F 'find /image-root -exec touch -h -d "@${SOURCE_DATE_EPOCH}" {} +' Dockerfile >/dev/null
grep -F 'COPY --from=builder /image-root/ /' Dockerfile >/dev/null
if grep -F -- '--chmod=' Dockerfile >/dev/null; then
    printf '%s\n' 'Dockerfile must keep explicit reviewed runtime ownership and mode steps' >&2
    exit 1
fi
grep -F 'install -d -o 10001 -g 10001 -m 0755 /image-root/var/lib/tesatlas-hub' Dockerfile >/dev/null
grep -F 'the reproducible artifact path requires Docker Engine 26' scripts/build-container-image.sh >/dev/null
grep -F 'docker buildx version' scripts/build-container-image.sh >/dev/null
grep -F 'DOCKER_BUILDKIT=1 docker buildx build' scripts/build-container-image.sh >/dev/null
grep -F '    --load' scripts/build-container-image.sh >/dev/null
grep -F "io.containerd.snapshotter.v1" scripts/build-container-image.sh >/dev/null
grep -F 'secrets.token_hex(16)' scripts/build-container-image.sh >/dev/null
grep -F 'random private cohort tag already exists in the Docker daemon' scripts/build-container-image.sh >/dev/null
grep -F 'docker image save --output "$raw_archive" "$cohort_tag"' scripts/build-container-image.sh >/dev/null
grep -F -- '--input-repository-tag "$cohort_tag"' scripts/build-container-image.sh >/dev/null
grep -F -- '--output-repository-tag "$tag"' scripts/build-container-image.sh >/dev/null
grep -F '[ "$current_image_id" = "$owned_image_id" ]' scripts/build-container-image.sh >/dev/null
grep -F 'docker image rm "$owned_image_id"' scripts/build-container-image.sh >/dev/null
grep -F 'private cohort tag was replaced during cleanup and was preserved' scripts/build-container-image.sh >/dev/null
grep -F 'docker image save --output "$raw_archive" "$cohort_tag"' scripts/build-container-image.sh >/dev/null
test "$(grep -nE 'remove_owned_cohort|canonicalize-docker-archive.py' scripts/build-container-image.sh \
    | tail -n 2 | sed -n '1s/:.*//p')" -lt \
    "$(grep -n 'canonicalize-docker-archive.py' scripts/build-container-image.sh | cut -d: -f1)"
grep -F 'check-base-image-age.py' scripts/build-container-image.sh >/dev/null
grep -F 'atomic_publish_noreplace(parent_descriptor, temporary_name, output_name)' \
    scripts/canonicalize-docker-archive.py >/dev/null
grep -F 'LayerSources' scripts/canonicalize-docker-archive.py >/dev/null
grep -F 'OCI_MANIFEST_MEDIA_TYPE' scripts/canonicalize-docker-archive.py >/dev/null
grep -F 'EMPTY_LAYER_DIGEST' scripts/canonicalize-docker-archive.py >/dev/null
grep -F 'validate_legacy_metadata_chain' scripts/canonicalize-docker-archive.py >/dev/null
if grep -F 'unlink_if_identity' scripts/canonicalize-docker-archive.py >/dev/null; then
    printf '%s\n' 'container archive publication must not use checked-path unlink cleanup' >&2
    exit 1
fi
if grep -E 'docker image (inspect|rm|save).*(^|[^a-z_])"?\$tag"?' scripts/build-container-image.sh >/dev/null; then
    printf '%s\n' 'container artifact builder must not touch the requested tag in Docker' >&2
    exit 1
fi
grep -F 'TESATLAS_HUB_SOURCE_COMMIT: ${TESATLAS_HUB_SOURCE_COMMIT:?' compose.yaml >/dev/null
grep -F 'SOURCE_DATE_EPOCH: ${SOURCE_DATE_EPOCH:?' compose.yaml >/dev/null
grep -F 'USER ${HUB_UID}:${HUB_GID}' Dockerfile >/dev/null
grep -F 'read_only: true' compose.yaml >/dev/null
grep -F 'cap_drop: ["ALL"]' compose.yaml >/dev/null
grep -F 'no-new-privileges:true' compose.yaml >/dev/null
grep -F '127.0.0.1:8443:8443' compose.yaml >/dev/null
grep -F './config.toml:/etc/tesatlas-hub/config.toml:ro' compose.yaml >/dev/null
grep -F './tls:/etc/tesatlas-hub/tls:ro' compose.yaml >/dev/null
grep -F 'hub-data:/var/lib/tesatlas-hub' compose.yaml >/dev/null
grep -F -- '- CMD' compose.yaml >/dev/null
grep -F -- '- /usr/local/bin/tesatlas-hub' compose.yaml >/dev/null
grep -F -- '- healthcheck' compose.yaml >/dev/null
grep -F -- '- --ca-file' compose.yaml >/dev/null
grep -F -- '- --server-name' compose.yaml >/dev/null
grep -F 'TESATLAS_HUB_TLS_SERVER_NAME:?' compose.yaml >/dev/null
grep -F '127, 0, 0, 1' src/application/main/healthcheck.rs >/dev/null
if grep -Eq 'CMD-SHELL|\bcurl\b' compose.yaml; then
    printf '%s\n' 'compose healthcheck must use the Hub binary without a shell or curl' >&2
    exit 1
fi
grep -F '0.0.0.0:8443' packaging/docker/config.toml >/dev/null
grep -F 'volume-init' packaging/docker/prepare-volumes.sh >/dev/null
grep -F 'cap_add: ["CHOWN", "FOWNER", "DAC_OVERRIDE"]' compose.yaml >/dev/null
grep -F 'condition: service_completed_successfully' compose.yaml >/dev/null
grep -F '/usr/local/libexec/tesatlas-hub-initialize-volume' compose.yaml >/dev/null
test "$(grep -Fc 'cap_drop: ["ALL"]' compose.yaml)" -eq 4

# Container start-up fixes found by the first clean-host run: a 64 MiB /tmp
# crash-looped the Hub, the image has no /etc/machine-id, and the image user has
# no writable home for imports.
grep -F 'size=256m' compose.yaml >/dev/null
if grep -F 'size=64m' compose.yaml >/dev/null; then
    printf '%s\n' 'compose /tmp tmpfs is below the Hub start-up need' >&2
    exit 1
fi
test "$(grep -Fc 'target: /etc/machine-id' compose.yaml)" -eq 2
test "$(grep -Ec '^ +create_host_path: false$' compose.yaml)" -eq 2
test "$(grep -Fc 'HOME: /var/lib/tesatlas-hub' compose.yaml)" -eq 2

# History-only profile: own volume, reader password as a secret, recorder
# network, one fixed bridge address, loopback publish, operator-channel health.
test "$(grep -Fc 'profiles: ["history"]' compose.yaml)" -eq 2
grep -F 'volume-init-history:' compose.yaml >/dev/null
grep -F 'hub-history-data:/var/lib/tesatlas-hub' compose.yaml >/dev/null
grep -F 'source: recorder_password' compose.yaml >/dev/null
grep -F 'target: recorder-password' compose.yaml >/dev/null
grep -F 'TESATLAS_RECORDER_NETWORK' compose.yaml >/dev/null
grep -F 'ipv4_address: ${TESATLAS_HUB_API_IP:-10.213.77.2}' compose.yaml >/dev/null
grep -F '${TESATLAS_HUB_HISTORY_PUBLISH_IP:-127.0.0.1}' compose.yaml >/dev/null
grep -F -- '- paired-devices' compose.yaml >/dev/null
grep -F 'mode = "history-only"' packaging/docker/config.history.toml.example >/dev/null
grep -F 'bind = "127.0.0.1:8443"' packaging/docker/config.history.toml.example >/dev/null
grep -F 'enabled = false' packaging/docker/config.history.toml.example >/dev/null
grep -F 'volume-init-history' packaging/docker/prepare-volumes.sh >/dev/null
grep -F 'driver: macvlan' packaging/docker/compose.history-lan.yaml >/dev/null
grep -F 'check-host-files.sh' docs/guides/install-docker.md >/dev/null
grep -F -- '--profile history' docs/guides/install-docker.md >/dev/null
grep -F -- '--history-only' docs/guides/install-docker.md >/dev/null
grep -F 'lan-tls --listen-ip' docs/guides/install-docker.md >/dev/null
grep -F 'Compose **v2.27.1**' docs/guides/install-docker.md >/dev/null
grep -F '/etc/machine-id' docs/guides/install-docker.md >/dev/null
grep -F 'Phones on your network' docs/guides/install-docker.md >/dev/null
# A running history Hub holds its fixed address, so `compose run` fails: the
# renewal steps must stop it first and start it last.
awk '
    /^The certificate ends after 397 days/ { renewal = 1 }
    /^The history Hub.s health check/ { renewal = 0 }
    !renewal { next }
    $0 == "docker compose --profile history stop hub-history" && step == 0 { step = 1 }
    /--renew$/ { if (step != 1) exit 1; step = 2 }
    $0 == "./packaging/docker/check-host-files.sh history --apply" && step == 2 { step = 3 }
    $0 == "docker compose --profile history up -d --force-recreate hub-history" && step == 3 { step = 4 }
    END { if (step != 4) exit 1 }
' docs/guides/install-docker.md || {
    printf '%s\n' 'install-docker.md must stop the history Hub before it renews the certificate' >&2
    exit 1
}
sh -n packaging/docker/check-host-files.sh
sh -n packaging/docker/prepare-volumes.sh

# check-host-files.sh against a fake docker: it must accept files the container
# user can use, name the host id that maps to UID 10001, and print the fix for
# files it cannot. No daemon is used.
check_host_files_case() (
    case_root=$(mktemp -d)
    trap 'find "$case_root" -depth -delete' EXIT HUP INT TERM
    mkdir "$case_root/bin" "$case_root/work"
    cat > "$case_root/bin/docker" <<'FAKE'
#!/bin/sh
# Handles only the calls check-host-files.sh makes.
case "$1" in
    image) exit 0 ;;
    run)
        while [ "$#" -gt 0 ]; do
            if [ "$1" = -v ]; then : > "${2%%:*}/owner"; fi
            shift
        done
        exit 0 ;;
    compose)
        while [ "$#" -gt 0 ] && [ "$1" != sh ]; do shift; done
        shift
        for path in "$@"; do
            line=$(grep -F "$path " "$FAKE_STAT" || true)
            case "$line" in
                '') printf '%s ? 000 denied\n' "$path" ;;
                *" denied") printf '%s\n' "$line" ;;
                *) printf '%s ok\n' "$line" ;;
            esac
        done ;;
esac
FAKE
    chmod 0755 "$case_root/bin/docker"
    cp "$root/packaging/docker/check-host-files.sh" "$case_root/work/check-host-files.sh"
    cd "$case_root/work"
    mkdir tls
    : > config.toml
    : > tls/server.pem
    : > tls/server-key.pem
    : > tls/ca.pem
    export PATH="$case_root/bin:$PATH" FAKE_STAT="$case_root/stat"
    printf '%s\n' \
        '/etc/tesatlas-hub/config.toml 10001 644' \
        '/etc/tesatlas-hub/tls 10001 700' \
        '/etc/tesatlas-hub/tls/server.pem 10001 644' \
        '/etc/tesatlas-hub/tls/server-key.pem 10001 600' \
        '/etc/tesatlas-hub/tls/ca.pem 0 644' > "$FAKE_STAT"
    sh ./check-host-files.sh core >"$case_root/good.out"
    grep -F 'ok    config.toml' "$case_root/good.out" >/dev/null
    # The server admits its leaf certificate only when the service owns it.
    # The CA used by the probe is allowed to be root-owned.
    sed 's@tls/server.pem 10001 644@tls/server.pem 0 644@' "$FAKE_STAT" > "$case_root/root-leaf"
    if FAKE_STAT="$case_root/root-leaf" sh ./check-host-files.sh core >"$case_root/root.out" 2>"$case_root/root.err"; then
        printf '%s\n' 'check-host-files.sh accepted a root-owned server identity' >&2
        exit 1
    fi
    grep -F 'BAD   tls/server.pem' "$case_root/root.out" >/dev/null
    grep -F 'ok    tls/ca.pem' "$case_root/root.out" >/dev/null
    # A config the user created with cp (their own uid) and a key that is group readable.
    printf '%s\n' \
        '/etc/tesatlas-hub/config.toml 3001 644' \
        '/etc/tesatlas-hub/tls 10001 700' \
        '/etc/tesatlas-hub/tls/server.pem 10001 666' \
        '/etc/tesatlas-hub/tls/server-key.pem 10001 640' > "$FAKE_STAT"
    if sh ./check-host-files.sh core >"$case_root/bad.out" 2>"$case_root/bad.err"; then
        printf '%s\n' 'check-host-files.sh accepted files the container user cannot use' >&2
        exit 1
    fi
    host_owner="$(id -u):$(id -g)"
    grep -F "BAD   config.toml" "$case_root/bad.out" >/dev/null
    grep -F "BAD   tls/server.pem" "$case_root/bad.out" >/dev/null
    grep -F "BAD   tls/server-key.pem" "$case_root/bad.out" >/dev/null
    grep -F "BAD   tls/ca.pem" "$case_root/bad.out" >/dev/null
    grep -F "chown $host_owner config.toml" "$case_root/bad.err" >/dev/null
    grep -F "chmod 0600 tls/server-key.pem" "$case_root/bad.err" >/dev/null
    # History profile: the password file must be owned by the container user.
    rm -rf secrets
    mkdir secrets
    : > secrets/recorder-password
    : > secrets/history-config.toml
    printf '%s\n' \
        '/etc/tesatlas-hub/config.toml 0 644' \
        '/run/secrets/recorder-password 10001 600' > "$FAKE_STAT"
    sh ./check-host-files.sh history >"$case_root/history.out"
    grep -F 'ok    ./secrets/recorder-password' "$case_root/history.out" >/dev/null
    # Successful stat is insufficient. Verify effective access from the service.
    for denied in config password; do
        sed -e '/config.toml/s/0 644/0 600/' -e "/$denied/s/$/ denied/" "$FAKE_STAT" > "$case_root/denied"
        if FAKE_STAT="$case_root/denied" sh ./check-host-files.sh history >"$case_root/denied.out" 2>"$case_root/denied.err"; then
            printf 'check-host-files.sh accepted an unreadable %s\n' "$denied" >&2
            exit 1
        fi
        grep -F 'BAD   ' "$case_root/denied.out" | grep -F "$denied" >/dev/null
        grep -F 'chmod 0600' "$case_root/denied.err" >/dev/null
    done
    printf '%s\n' \
        '/etc/tesatlas-hub/config.toml 0 644' \
        '/run/secrets/recorder-password 3001 600' > "$FAKE_STAT"
    if sh ./check-host-files.sh history >/dev/null 2>&1; then
        printf '%s\n' 'check-host-files.sh accepted a password file owned by another user' >&2
        exit 1
    fi
    # Operator paths with spaces and shell metacharacters stay one quoted word in
    # the printed fix, and --apply passes them as arguments, never to sh -c.
    hostile='secrets/pw $(touch pwned); touch pwned2 .txt'
    TESATLAS_RECORDER_PASSWORD_FILE="./$hostile"
    export TESATLAS_RECORDER_PASSWORD_FILE
    : > "$hostile"
    printf '%s\n' \
        '/etc/tesatlas-hub/config.toml 0 644' \
        "/run/secrets/recorder-password 3001 600" > "$FAKE_STAT"
    if sh ./check-host-files.sh history >"$case_root/hostile.out" 2>"$case_root/hostile.err"; then
        printf '%s\n' 'check-host-files.sh accepted a password file owned by another user (spaced path)' >&2
        exit 1
    fi
    grep -F "BAD   ./$hostile" "$case_root/hostile.out" >/dev/null
    grep -F "sudo chown $host_owner './$hostile' && sudo chmod 0600 './$hostile'" "$case_root/hostile.err" >/dev/null
    if grep -F 'sh -c' "$case_root/hostile.err" >/dev/null; then
        printf '%s\n' 'check-host-files.sh still prints sh -c commands' >&2
        exit 1
    fi
    # --apply: fake sudo records its argv one argument per line.
    printf '%s\n' '#!/bin/sh' 'for a; do printf "%s\n" "$a"; done > "$FAKE_SUDO_ARGS.$$"; cat "$FAKE_SUDO_ARGS.$$" >> "$FAKE_SUDO_ARGS"; rm -f "$FAKE_SUDO_ARGS.$$"' > "$case_root/bin/sudo"
    chmod 0755 "$case_root/bin/sudo"
    : > "$case_root/sudo.args"
    FAKE_SUDO_ARGS="$case_root/sudo.args" sh ./check-host-files.sh history --apply >/dev/null 2>&1 || true
    [ ! -e pwned ]
    [ ! -e pwned2 ]
    grep -Fx "./$hostile" "$case_root/sudo.args" >/dev/null
    grep -Fx 'chown' "$case_root/sudo.args" >/dev/null
    grep -Fx 'chmod' "$case_root/sudo.args" >/dev/null
    # A path the entry format cannot carry is refused, not guessed.
    if TESATLAS_RECORDER_PASSWORD_FILE='./secrets/a:b' sh ./check-host-files.sh history >/dev/null 2>&1; then
        printf '%s\n' 'check-host-files.sh accepted a path with a colon' >&2
        exit 1
    fi
)
check_host_files_case

# fixtures/history-recorder/up.sh deletes a state folder and removes a container
# by the names it is given. Against a fake docker it must touch only what carries
# the fixture marker file and label.
check_fixture_guards_case() (
    case_root=$(mktemp -d)
    trap 'find "$case_root" -depth -delete' EXIT HUP INT TERM
    mkdir "$case_root/bin"
    cat > "$case_root/bin/docker" <<'FAKE'
#!/bin/sh
case "$1" in
    inspect)
        [ "${FAKE_CONTAINER:-0}" = 1 ] || exit 1
        printf '%s\n' "${FAKE_LABEL:-}" ;;
    rm) printf '%s\n' "$*" >> "$FAKE_DOCKER_LOG" ;;
    *) exit 0 ;;
esac
FAKE
    chmod 0755 "$case_root/bin/docker"
    export PATH="$case_root/bin:$PATH" FAKE_DOCKER_LOG="$case_root/docker.log"
    up="$root/fixtures/history-recorder/up.sh"
    : > "$FAKE_DOCKER_LOG"
    # A folder that is not a fixture state folder (a home folder, say) survives down and up.
    mkdir "$case_root/home"
    : > "$case_root/home/precious"
    if bash "$up" down --name fixture --state "$case_root/home" >/dev/null 2>"$case_root/err"; then
        printf '%s\n' 'up.sh down deleted a folder without the fixture marker' >&2
        exit 1
    fi
    grep -F 'fixture state folder' "$case_root/err" >/dev/null
    [ -e "$case_root/home/precious" ]
    if bash "$up" up --name fixture --state "$case_root/home" >/dev/null 2>"$case_root/err"; then
        printf '%s\n' 'up.sh up replaced a folder without the fixture marker' >&2
        exit 1
    fi
    [ -e "$case_root/home/precious" ]
    [ ! -s "$FAKE_DOCKER_LOG" ]
    # A container without the fixture label is never removed, even over a marked state folder.
    mkdir "$case_root/marked"
    : > "$case_root/marked/.tesatlas-history-recorder-fixture"
    if FAKE_CONTAINER=1 FAKE_LABEL='' bash "$up" down --name postgres --state "$case_root/marked" >/dev/null 2>"$case_root/err"; then
        printf '%s\n' 'up.sh down removed a container without the fixture label' >&2
        exit 1
    fi
    grep -F 'fixture label' "$case_root/err" >/dev/null || grep -F 'tesatlas.fixture' "$case_root/err" >/dev/null
    [ -d "$case_root/marked" ]
    [ ! -s "$FAKE_DOCKER_LOG" ]
    # The fixture's own container and state folder are removed.
    FAKE_CONTAINER=1 FAKE_LABEL=history-recorder bash "$up" down --name fixture --state "$case_root/marked" >/dev/null
    [ ! -e "$case_root/marked" ]
    grep -F 'rm -f fixture' "$FAKE_DOCKER_LOG" >/dev/null
    # A state folder that does not exist yet is fine.
    bash "$up" down --name fixture --state "$case_root/absent" >/dev/null
)
check_fixture_guards_case

sh scripts/test-docker-volume-init.sh
if grep -F -- '--tokens-stdin' docs/guides/install-docker.md >/dev/null; then
    printf '%s\n' 'install-docker.md names the removed setup --tokens-stdin input' >&2
    exit 1
fi
grep -F 'docker compose run --rm hub source' docs/guides/install-docker.md >/dev/null
grep -F 'packaging/docker/base-images.json' docs/guides/install-docker.md >/dev/null
grep -F '/config.toml' .gitignore >/dev/null
grep -F '/tls/' .gitignore >/dev/null
grep -Fx '.git' .dockerignore >/dev/null
grep -Fx 'config.toml' .dockerignore >/dev/null
grep -Fx 'tls/' .dockerignore >/dev/null
grep -Fx '*.key' .dockerignore >/dev/null
grep -Fx '*.pem' .dockerignore >/dev/null
grep -Fx '*.p12' .dockerignore >/dev/null
grep -Fx '*.pfx' .dockerignore >/dev/null
grep -Fx 'target/' .dockerignore >/dev/null
python3 -m unittest scripts/test_finalize_container_runtime_evidence.py
python3 -m unittest scripts/test_canonicalize_docker_archive.py
python3 -m unittest scripts/test_normalize_tree_mtimes.py
printf '%s\n' 'docker packaging static checks passed'
