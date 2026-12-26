"""Regression checks for the Home Assistant documentation."""

from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).parents[1]


def _read(relative: str) -> str:
    return (ROOT / relative).read_text()


def test_current_docs_bind_the_checked_profile_and_pending_boundary() -> None:
    documents = [
        _read(path)
        for path in (
            "README.md",
            "docs/architecture/overview.md",
            "docs/reference/protocol-readiness.md",
            "docs/reference/product-versioning.md",
        )
    ]
    for document in documents:
        assert "hub-http-v1@1.3.0" in document
        for line in document.splitlines():
            if "hub-http-v1@1.0.0" in line:
                assert "retired" in line.casefold()
    corpus = "\n".join(documents)

    assert "candidate" in corpus.casefold()
    assert "not been published through HACS" in corpus
    assert "uses only the released public current-Hub HTTP API" not in corpus


def test_container_candidate_and_manual_install_boundaries_stay_explicit() -> None:
    compose = _read("compose.yaml")
    docker = _read("docs/guides/docker.md")
    readme = _read("README.md")

    assert "ghcr.io/home-assistant/home-assistant:2026.12.3" in compose
    assert "stop_grace_period: 60s" in compose
    assert (
        "custom_components/tesatlas_hub:/config/custom_components/tesatlas_hub:ro"
        in compose
    )
    assert "selected Debian 13 ARM64 lane" in docker
    assert "not a general support" in docker
    assert "SSL_CERT_FILE" in docker
    assert "REQUESTS_CA_BUNDLE" in docker
    assert "copy only" in readme
    assert "not a Supervisor add-on or a HACS" in readme
