#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Verify the governed repository documentation layout and local links."""

from __future__ import annotations

import argparse
import hashlib
import os
from pathlib import Path, PurePosixPath
import posixpath
import re
import stat
import subprocess
import sys

from candidate_source_manifest import CandidateManifestError, load_candidate_paths


DOC_CATEGORIES = {
    "architecture",
    "development",
    "assets",
    "brand",
    "governance",
    "guides",
    "legal",
    "maintainers",
    "operations",
    "releases",
}
REQUIRED_PATHS = {
    "scripts/verify-name-policy.py",
    "scripts/test-name-policy.sh",
    "scripts/name-policy/allow.json",
    "scripts/name-policy/pins.json",
    "scripts/name-policy/milestones.json",
    ".github/CODE_OF_CONDUCT.md",
    ".github/CONTRIBUTING.md",
    ".github/README.md",
    ".github/SECURITY.md",
    ".github/SUPPORT.md",
    "docs/index.md",
}
SOURCE_DOMAINS = {
    "api",
    "application",
    "auth",
    "collection",
    "geo",
    "import",
    "platform",
    "runtime",
    "storage",
    "sync",
}
FORBIDDEN_TOOL_ROOTS = {
    ".agents",
    ".claude",
    ".codex",
    ".cursor",
    ".grok",
    ".idea",
    ".vscode",
}
FORBIDDEN_TOOL_FILES = {"GROK.md"}
ALLOWED_ROOT_MARKDOWN = {"AGENTS.md", "NEXT-RELEASE-URLS.md"}
MAX_RUST_SOURCE_LINES = 3_000
# Programme documents, not part of any release: not checked as repository content.
EXCLUDED_PREFIX = "workspace/"
LEGACY_RUST_LINE_LIMITS = {"src/api/server/tests.rs": 3_200}
# A module counts with the fragments it includes, which share its privacy.
# Lower the two larger limits as responsibilities leave for modules of their own.
MAX_RUST_MODULE_LINES = 15_000
LEGACY_RUST_MODULE_LIMITS = {
    "src/storage/db.rs": 63_000,
    "src/collection/collector.rs": 30_000,
}
RUST_INCLUDE_RE = re.compile(r'^\s*include!\("([^"]+\.rs)"\);', re.MULTILINE)
MAC_APP_SOURCES = "macos/TesatlasHubApp/TesatlasHubApp/"
MAX_SWIFT_SOURCE_LINES = 3_000
# Two files are larger. Lower their limits as they are split; do not raise them.
LEGACY_SWIFT_LINE_LIMITS = {
    MAC_APP_SOURCES + "HubController.swift": 6_700,
    MAC_APP_SOURCES + "OnboardingWindowController.swift": 4_600,
}
DOC_NAME_RE = re.compile(r"^[a-z0-9]+(?:[.-][a-z0-9]+)*\.md$")
RUST_NAME_RE = re.compile(r"^[a-z][a-z0-9]*(?:_[a-z0-9]+)*\.rs$")
# A name says what the file holds; a task code belongs in its header comment.
TASK_CODE_NAME_RE = re.compile(r"^(?:b|c|g|h|hg|m|n|pg|r)\d+[_.]")
# Older names, each to be removed from this list when its file is renamed.
LEGACY_TASK_CODE_NAMES = {
    "src/api/public_query/b3_c6_c1_tests.rs",
    "src/api/public_query/b3_c6_c2_tests.rs",
    "src/api/server/tests/b3_c6_c1.rs",
    "src/api/server/tests/b3_c6_c2.rs",
    "src/api/server/tests/b3_c6_s1.rs",
    "src/application/main/b3_c6_s2_tests.rs",
    "src/application/main/b3_c8_k_tests.rs",
    "src/application/main/n1_cli_report_tests.rs",
    "src/auth/credential_recovery/tests/g24_m2_recovery.rs",
    "src/auth/credentials/r3_fix_tests.rs",
    "src/collection/collector/tests/b3_c7_c.rs",
    "src/collection/collector/tests/b3_c9_a.rs",
    "src/collection/collector/tests/b3_c9_p_checks.rs",
    "src/collection/collector/tests/b3_c9_p_refills.rs",
    "src/collection/collector/tests/b3_c9_p_tidy.rs",
    "src/collection/collector/tests/b3_c9_p.rs",
    "src/collection/collector/tests/b3_c9_s.rs",
    "src/collection/collector/tests/r3_fix_round.rs",
    "src/collection/current_state/b3_c6_c1_tests.rs",
    "src/collection/current_state/b3_c6_s1_tests.rs",
    "src/collection/current_state/b3_c6_s2_tests.rs",
    "src/geo/geocoder/tests/b3_c7_a_tests.rs",
    "src/geo/geocoder/tests/b3_c7_b_tests.rs",
    "src/geo/geocoder/tests/b3_c7_c_tests.rs",
    "src/import/source_db/importer/pg1_handback_timing_tests.rs",
    "src/import/source_db/importer/pg2_handback_tests.rs",
    "src/platform/r78_deadlines.rs",
    "src/platform/r78_lifecycle.rs",
    "src/platform/r78_service.rs",
    "src/runtime/config/b3_c7_c_tests.rs",
    "src/runtime/config/tests/n1.rs",
    "src/runtime/diagnostics/b3_c7_c_tests.rs",
    "src/runtime/diagnostics/b3_c9_w_tests.rs",
    "src/runtime/diagnostics/g24_m2_diagnostics.rs",
    "src/runtime/lifecycle/b3_c1_a_tests.rs",
    "src/runtime/lifecycle/b3_c1_c_tests.rs",
    "src/runtime/lifecycle/b3_c2_a_tests.rs",
    "src/runtime/lifecycle/b3_c2_b_tests.rs",
    "src/runtime/lifecycle/b3_c2_c_tests.rs",
    "src/runtime/lifecycle/b3_c6_i1_tests.rs",
    "src/runtime/lifecycle/gate_tests/c2_a_tests.rs",
    "src/runtime/lifecycle/gate_tests/c2_b_tests.rs",
    "src/runtime/lifecycle/gate_tests/hg1_tests.rs",
    "src/runtime/lifecycle/gate_tests/hg2_tests.rs",
    "src/runtime/lifecycle/gate_tests/hg3_tests.rs",
    "src/storage/db/tests/b3_c1_a.rs",
    "src/storage/db/tests/b3_c1_c.rs",
    "src/storage/db/tests/b3_c2_a.rs",
    "src/storage/db/tests/b3_c2_b.rs",
    "src/storage/db/tests/b3_c2_c.rs",
    "src/storage/db/tests/b3_c6_i1.rs",
    "src/storage/db/tests/b3_c8_l.rs",
    "src/storage/db/tests/b3_c8_sa.rs",
    "src/storage/db/tests/b3_c9_ca.rs",
    "src/storage/db/tests/b3_c9_cb.rs",
    "src/storage/db/tests/b3_c9_cc.rs",
    "src/storage/db/tests/b3_c9_q.rs",
    "src/storage/db/tests/b3_inherited_drives.rs",
    "src/storage/db/tests/g2_4_m1.rs",
    "src/storage/db/tests/g24_m1_suffix.rs",
    "src/storage/db/tests/pg2_consistent_reads.rs",
    "src/storage/db/tests/r3_fix_round.rs",
}
MARKDOWN_LINK_RE = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
HTML_LINK_RE = re.compile(r'(?:href|src)="([^"]+)"')
REMOTE_PREFIXES = ("#", "http://", "https://", "mailto:")
# Owner-controlled legal files and their approved SHA-256 digests (owner, 2026-09-27).
LEGAL_LOCK = "docs/legal/owner-controlled-files.sha256"
# Keep the required paths independent of the inventory being checked.
LEGAL_LOCK_REQUIRED = {
    ".github/CONTRIBUTING.md",
    "LICENSE",
    "NOTICE",
    "docs/governance/corporate-contributor-assignment-agreement.md",
    "docs/governance/developer-certificate-of-origin-1.1.md",
    "docs/governance/governance.md",
    "docs/governance/individual-contributor-assignment-agreement.md",
    "docs/legal/additional-terms.md",
    "docs/legal/overview.md",
    "docs/legal/trademarks.md",
}
LEGAL_LOCK_ENTRY_RE = re.compile(r"^([0-9a-f]{64})  (\S+)$")


class LayoutError(RuntimeError):
    pass


def tracked_paths(repo: Path) -> set[str]:
    try:
        result = subprocess.run(
            ["git", "ls-files", "-z"],
            cwd=repo,
            check=True,
            capture_output=True,
        )
    except (OSError, subprocess.CalledProcessError) as exc:
        raise LayoutError("cannot read tracked repository paths") from exc
    try:
        paths = {
            item.decode("utf-8")
            for item in result.stdout.split(b"\0")
            if item and not item.startswith(EXCLUDED_PREFIX.encode())
        }
    except UnicodeDecodeError as exc:
        raise LayoutError("tracked paths must be UTF-8") from exc
    if not paths:
        raise LayoutError("repository has no tracked paths")
    return paths


def tracked_directories(paths: set[str]) -> set[str]:
    directories: set[str] = set()
    for path in paths:
        for parent in PurePosixPath(path).parents:
            value = parent.as_posix()
            if value != ".":
                directories.add(value)
    return directories


def regular_file(repo: Path, relative: str) -> Path:
    path = repo / relative
    try:
        metadata = os.lstat(path)
    except OSError as exc:
        raise LayoutError(f"tracked documentation is missing: {relative}") from exc
    if not stat.S_ISREG(metadata.st_mode):
        raise LayoutError(f"tracked documentation must be a regular file: {relative}")
    return path


def local_target(raw: str) -> str | None:
    value = raw.strip().split(maxsplit=1)[0].strip("<>")
    if not value or value.startswith(REMOTE_PREFIXES):
        return None
    return value.split("#", 1)[0] or None


def verify_links(repo: Path, paths: set[str]) -> list[str]:
    directories = tracked_directories(paths)
    errors: list[str] = []
    for relative in sorted(path for path in paths if path.endswith(".md")):
        source = regular_file(repo, relative)
        try:
            text = source.read_text(encoding="utf-8", errors="strict")
        except UnicodeError:
            errors.append(f"Markdown is not UTF-8: {relative}")
            continue
        for pattern in (MARKDOWN_LINK_RE, HTML_LINK_RE):
            for match in pattern.finditer(text):
                target = local_target(match.group(1))
                if target is None:
                    continue
                resolved = posixpath.normpath(
                    posixpath.join(posixpath.dirname(relative), target)
                )
                line = text.count("\n", 0, match.start()) + 1
                if resolved == ".." or resolved.startswith("../"):
                    errors.append(
                        f"local link escapes repository: {relative}:{line}: {target}"
                    )
                elif resolved not in paths and resolved not in directories:
                    errors.append(
                        f"broken or case-mismatched local link: "
                        f"{relative}:{line}: {target}"
                    )
    return errors


def verify_legal_lock(repo: Path, paths: set[str]) -> list[str]:
    """Owner-controlled legal files must match their owner-approved digests."""
    if LEGAL_LOCK not in paths:
        return [f"missing owner-controlled file inventory: {LEGAL_LOCK}"]
    try:
        lines = regular_file(repo, LEGAL_LOCK).read_text(encoding="utf-8", errors="strict").splitlines()
    except (LayoutError, OSError, UnicodeError):
        return [f"legal lock is unreadable: {LEGAL_LOCK}"]
    errors: list[str] = []
    seen: set[str] = set()
    for number, line in enumerate(lines, 1):
        if not line.strip() or line.startswith("#"):
            continue
        match = LEGAL_LOCK_ENTRY_RE.fullmatch(line)
        if match is None:
            errors.append(f"malformed legal lock entry: {LEGAL_LOCK}:{number}")
            continue
        digest, relative = match.groups()
        if relative in seen:
            errors.append(f"duplicate legal lock entry: {LEGAL_LOCK}:{number}: {relative}")
            continue
        seen.add(relative)
        if relative not in paths:
            errors.append(f"owner-controlled legal file is not tracked: {relative}")
            continue
        try:
            actual = hashlib.sha256(regular_file(repo, relative).read_bytes()).hexdigest()
        except (LayoutError, OSError):
            errors.append(f"owner-controlled legal file is unreadable: {relative}")
            continue
        if actual != digest:
            errors.append(
                f"owner-controlled legal file changed: {relative}; change it, "
                f"and {LEGAL_LOCK}, only on the owner's explicit instruction"
            )
    for missing in sorted(LEGAL_LOCK_REQUIRED - seen):
        errors.append(f"missing legal lock entry: {missing}")
    return errors


def module_lines(repo: Path, relative: str) -> int:
    """The lines of a Rust file and of every fragment it includes."""
    text = (repo / relative).read_text(encoding="utf-8", errors="strict")
    folder = posixpath.dirname(relative)
    return len(text.splitlines()) + sum(
        module_lines(repo, posixpath.normpath(posixpath.join(folder, included)))
        for included in RUST_INCLUDE_RE.findall(text)
    )


def verify(repo: Path, source_paths: set[str] | None = None) -> None:
    paths = source_paths if source_paths is not None else tracked_paths(repo)
    errors: list[str] = []
    root_markdown = sorted(
        path
        for path in paths
        if "/" not in path and path.endswith(".md") and path not in ALLOWED_ROOT_MARKDOWN
    )
    if root_markdown:
        errors.append("tracked root Markdown is forbidden: " + ", ".join(root_markdown))
    missing = sorted(REQUIRED_PATHS - paths)
    if missing:
        errors.append("required repository documents are missing: " + ", ".join(missing))
    forbidden_tools = sorted(
        path
        for path in paths
        if PurePosixPath(path).parts[0] in FORBIDDEN_TOOL_ROOTS
        or path in FORBIDDEN_TOOL_FILES
    )
    if forbidden_tools:
        errors.append("tool-specific repository metadata is forbidden: " + ", ".join(forbidden_tools))
    source_domains = {
        PurePosixPath(path).parts[1]
        for path in paths
        if path.startswith("src/") and len(PurePosixPath(path).parts) >= 3
    }
    missing_domains = sorted(SOURCE_DOMAINS - source_domains)
    unknown_domains = sorted(source_domains - SOURCE_DOMAINS)
    if missing_domains:
        errors.append("required source domains are missing: " + ", ".join(missing_domains))
    if unknown_domains:
        errors.append("unknown source domains: " + ", ".join(unknown_domains))
    flat_rust = sorted(
        path for path in paths if path.startswith("src/") and path.count("/") == 1 and path != "src/lib.rs"
    )
    if flat_rust:
        errors.append("flat source modules are forbidden: " + ", ".join(flat_rust))
    for relative in sorted(path for path in paths if path.startswith("src/") and path.endswith(".rs")):
        parts = PurePosixPath(relative).parts
        if not RUST_NAME_RE.fullmatch(parts[-1]):
            errors.append(f"Rust filename is not lowercase snake_case: {relative}")
        if TASK_CODE_NAME_RE.match(parts[-1]) and relative not in LEGACY_TASK_CODE_NAMES:
            errors.append(f"Rust filename starts with a task code: {relative}")
        for directory in parts[1:-1]:
            if not re.fullmatch(r"[a-z][a-z0-9]*(?:_[a-z0-9]+)*", directory):
                errors.append(f"Rust source directory is not lowercase snake_case: {relative}")
                break
        source = repo / relative
        try:
            line_count = len(source.read_text(encoding="utf-8", errors="strict").splitlines())
        except (OSError, UnicodeError):
            errors.append(f"Rust source is missing or not UTF-8: {relative}")
            continue
        line_limit = LEGACY_RUST_LINE_LIMITS.get(relative, MAX_RUST_SOURCE_LINES)
        if line_count > line_limit:
            errors.append(
                f"Rust source exceeds {line_limit} lines: {relative} ({line_count})"
            )
        if parts[-1] == "tests.rs":
            continue
        module_limit = LEGACY_RUST_MODULE_LIMITS.get(relative, MAX_RUST_MODULE_LINES)
        try:
            module_count = module_lines(repo, relative)
        except (OSError, UnicodeError):
            errors.append(f"Rust source includes a missing fragment: {relative}")
            continue
        if module_count > module_limit:
            errors.append(
                f"Rust module exceeds {module_limit} lines with its includes: "
                f"{relative} ({module_count})"
            )
    for relative in sorted(
        path for path in paths if path.startswith(MAC_APP_SOURCES) and path.endswith(".swift")
    ):
        try:
            line_count = len((repo / relative).read_text(encoding="utf-8", errors="strict").splitlines())
        except (OSError, UnicodeError):
            errors.append(f"Swift source is missing or not UTF-8: {relative}")
            continue
        line_limit = LEGACY_SWIFT_LINE_LIMITS.get(relative, MAX_SWIFT_SOURCE_LINES)
        if line_count > line_limit:
            errors.append(
                f"Swift source exceeds {line_limit} lines: {relative} ({line_count})"
            )
    for relative in sorted(
        path for path in paths if path.startswith("docs/") and path.endswith(".md")
    ):
        parts = PurePosixPath(relative).parts
        if len(parts) == 2 and relative != "docs/index.md":
            errors.append(f"uncategorised documentation path: {relative}")
        elif len(parts) >= 3 and parts[1] not in DOC_CATEGORIES:
            errors.append(f"unknown documentation category: {relative}")
        if relative != "docs/index.md" and not DOC_NAME_RE.fullmatch(parts[-1]):
            errors.append(f"documentation filename is not lowercase kebab-case: {relative}")
        try:
            regular_file(repo, relative)
        except LayoutError as exc:
            errors.append(str(exc))
    errors.extend(verify_links(repo, paths))
    errors.extend(verify_legal_lock(repo, paths))
    if errors:
        raise LayoutError("\n".join(errors))
    markdown_count = sum(path.endswith(".md") for path in paths)
    root_count = len(paths & ALLOWED_ROOT_MARKDOWN)
    print(
        f"repository layout passed: {len(paths)} "
        f"{'candidate files' if source_paths is not None else 'tracked files'}, "
        f"{markdown_count} Markdown files, {root_count} root Markdown, "
        f"{len(SOURCE_DOMAINS)} source domains, Rust files <= {MAX_RUST_SOURCE_LINES} lines"
    )


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", type=Path, default=Path.cwd())
    parser.add_argument(
        "--candidate-manifest",
        type=Path,
        help="verify this exact content-bound candidate file set instead of the Git index",
    )
    args = parser.parse_args()
    try:
        repo = args.repo.resolve()
        source_paths = (
            load_candidate_paths(repo, args.candidate_manifest.resolve())
            if args.candidate_manifest is not None
            else None
        )
        verify(repo, source_paths)
    except (LayoutError, CandidateManifestError) as exc:
        print(f"repository-layout: {exc}", file=sys.stderr)
        raise SystemExit(1) from exc


if __name__ == "__main__":
    main()
