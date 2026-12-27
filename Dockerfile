# SPDX-License-Identifier: AGPL-3.0-only

ARG SOURCE_DATE_EPOCH

# The builder image follows the pinned Rust release and gets no updates once a
# newer Rust is out, so the public CA roots come from their own, newer image.
FROM buildpack-deps:trixie-curl@sha256:0ef1f7985094f84de459839374fcab108f9d03dd4b324b68bdc6daf7a7905f4c AS roots

FROM rust:1.100-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS builder
ARG TESATLAS_HUB_SOURCE_COMMIT
ARG SOURCE_DATE_EPOCH
WORKDIR /build

# SOURCE_DATE_EPOCH is a predefined BuildKit argument. The mount is deliberately
# BuildKit-only so the legacy builder cannot silently produce a distributable
# image with wall-clock layer and configuration timestamps.
RUN --mount=type=tmpfs,target=/tmp/tesatlas-buildkit-required \
    case "${SOURCE_DATE_EPOCH}" in \
        ''|*[!0-9]*) exit 64 ;; \
    esac

# Keep dependency resolution bound to Cargo.lock and outside the runtime layer.
COPY Cargo.toml Cargo.lock build.rs source_identity.rs ./
COPY compute ./compute
COPY LICENSE NOTICE ./
COPY src ./src
COPY examples ./examples
COPY tests ./tests
COPY fixtures/source-corpus/v1/updates-lossless-selected-car.sql ./fixtures/source-corpus/v1/updates-lossless-selected-car.sql
COPY packaging/docker/initialize-volume.sh ./packaging/docker/initialize-volume.sh
COPY --from=roots /etc/ssl/certs/ca-certificates.crt ./ca-certificates.crt
# Only the copy that ships loses its symbols, as in the Debian package. The
# original stays in this stage; docs/guides/install-docker.md says how to export it.
RUN TESATLAS_HUB_SOURCE_COMMIT="${TESATLAS_HUB_SOURCE_COMMIT}" \
    SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH}" \
    cargo build --locked --release --bin tesatlas-hub \
    && install -d -m 0755 \
        /image-root/etc/ssl/certs \
        /image-root/usr/local/bin \
        /image-root/usr/local/libexec \
        /image-root/usr/share/doc/tesatlas-hub \
    && install -d -o 10001 -g 10001 -m 0755 /image-root/var/lib/tesatlas-hub \
    && install -m 0644 ca-certificates.crt \
        /image-root/etc/ssl/certs/ca-certificates.crt \
    && install -m 0755 /build/target/release/tesatlas-hub \
        /image-root/usr/local/bin/tesatlas-hub \
    && strip --strip-unneeded /image-root/usr/local/bin/tesatlas-hub \
    && install -m 0755 packaging/docker/initialize-volume.sh \
        /image-root/usr/local/libexec/tesatlas-hub-initialize-volume \
    && install -m 0644 LICENSE NOTICE /image-root/usr/share/doc/tesatlas-hub/ \
    && find /image-root -exec touch -h -d "@${SOURCE_DATE_EPOCH}" {} +

FROM debian:13-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979 AS runtime
ARG TESATLAS_HUB_SOURCE_COMMIT
ARG SOURCE_DATE_EPOCH
ARG HUB_UID=10001
ARG HUB_GID=10001

# Keep the runtime independent of mutable package repositories. One staged
# rootfs copy carries exact ownership, modes, file contents and commit-epoch
# mtimes. The pinned roots image supplies the public root bundle needed by Hub's
# outbound TLS clients; the private Compose health probe trusts only its
# explicitly mounted CA.
COPY --from=builder /image-root/ /
LABEL org.opencontainers.image.title="Tesatlas Hub" \
      org.opencontainers.image.version="2026.36.2" \
      org.opencontainers.image.source="https://github.com/magrathean-uk/tesatlas-hub" \
      org.opencontainers.image.revision="${TESATLAS_HUB_SOURCE_COMMIT}"

ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt
USER ${HUB_UID}:${HUB_GID}
WORKDIR /var/lib/tesatlas-hub
ENTRYPOINT ["/usr/local/bin/tesatlas-hub"]
CMD ["--config", "/etc/tesatlas-hub/config.toml", "serve"]
