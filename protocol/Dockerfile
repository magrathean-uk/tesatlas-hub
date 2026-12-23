FROM ghcr.io/astral-sh/uv:0.12.24@sha256:3af4716e991d6956a41e573eab705d0ee08500cd829ed30293eb8472f372c65a AS uv

FROM python:3.14.11-slim-bookworm@sha256:4d84f2ac464feeb211ba2fdc3e8766446938404b01ab71b16171404119d20b85

RUN apt-get update \
    && apt-get install --no-install-recommends --yes \
        build-essential \
        ca-certificates \
        curl \
        libssl-dev \
        openssl \
        procps \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 --shell /usr/sbin/nologin gate

COPY tools/fixture_sqlite.py /tmp/fixture_sqlite.py
RUN curl --fail --silent --show-error --location --proto '=https' \
        https://sqlite.org/2026/sqlite-amalgamation-3530100.zip -o /tmp/sqlite-amalgamation.zip \
    && python /tmp/fixture_sqlite.py /tmp/sqlite-amalgamation.zip /opt/fixture-sqlite \
    && rm /tmp/fixture_sqlite.py /tmp/sqlite-amalgamation.zip
ENV LD_LIBRARY_PATH=/opt/fixture-sqlite
RUN python -c 'import sqlite3; assert sqlite3.sqlite_version == "3.53.1"'

WORKDIR /workspace/tesatlas-protocol

COPY --from=uv /uv /uvx /bin/
COPY pyproject.toml uv.lock ./
RUN uv sync --locked --group dev --no-install-project \
    && chown -R gate:gate .venv

COPY conformance ./conformance
COPY profiles ./profiles
COPY tests ./tests
COPY tools ./tools
COPY docs ./docs
COPY generators/README.md ./generators/README.md
COPY Dockerfile VERSION LICENSE NOTICE README.md ./

# A checkout extracted with umask 077 supplies mode 0600/0700 files.
# Keep the sources root-owned and readable by the unprivileged runner.
RUN chmod a+r Dockerfile VERSION LICENSE NOTICE README.md pyproject.toml uv.lock \
    && chmod -R a+rX conformance profiles tests tools docs generators

ENV PATH="/workspace/tesatlas-protocol/.venv/bin:${PATH}" \
    UV_OFFLINE=1
USER gate

CMD ["./tools/check"]
