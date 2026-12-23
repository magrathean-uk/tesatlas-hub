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
# The intended direction of docs/architecture/source-layout.md: a domain uses the ones before it.
DOMAIN_ORDER = (
    "platform", "storage", "geo", "auth", "sync", "import", "collection", "runtime", "api", "application",
)
# Uses against that direction that exist today. Remove an entry with its last use, and add none.
KNOWN_UPWARD_USES = {
    "platform": {"storage", "auth", "sync", "collection", "runtime", "api"},
    "storage": {"geo", "auth", "sync", "import", "collection", "runtime", "api"},
    "geo": {"auth", "sync", "import", "runtime"},
    "auth": {"import", "collection", "runtime", "api"},
    "sync": {"import", "runtime", "api"},
    "import": {"collection", "runtime", "api"},
    "collection": {"runtime", "api"},
    "runtime": {"api"},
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
LINE_COMMENT_RE = re.compile(r"//[^\n]*")
CRATE_USE_RE = re.compile(r"\bcrate::(\w+|\{)")
LIB_REEXPORT_RE = re.compile(r"^pub(?:\(crate\))? use (\w+)::([^;]+);", re.MULTILINE)
# An inline test module, up to its closing brace at the start of a line.
TEST_MODULE_RE = re.compile(
    r"^#\[cfg\(test\)\]\n(?:#\[[^\n]*\]\n)*(?:pub(?:\([^)]*\))? )?mod \w+ \{\n.*?^\}$",
    re.MULTILINE | re.DOTALL,
)
DOC_NAME_RE = re.compile(r"^[a-z0-9]+(?:[.-][a-z0-9]+)*\.md$")
RUST_NAME_RE = re.compile(r"^[a-z][a-z0-9]*(?:_[a-z0-9]+)*\.rs$")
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


def use_tree_items(text: str) -> list[str]:
    """The top-level items of a use tree, from after its opening brace."""
    items, depth = [""], 1
    for character in text:
        depth += (character == "{") - (character == "}")
        if depth == 0:
            break
        if character == "," and depth == 1:
            items.append("")
        else:
            items[-1] += character
    return [item.strip() for item in items if item.strip()]


def library_names(text: str) -> dict[str, str]:
    """The names `src/lib.rs` re-exports at the crate root, by owning domain."""
    names = {domain: domain for domain in SOURCE_DOMAINS}
    for domain, tree in LIB_REEXPORT_RE.findall(LINE_COMMENT_RE.sub("", text)):
        if domain in SOURCE_DOMAINS:
            _, brace, inner = tree.partition("{")
            for item in use_tree_items(inner) if brace else [tree]:
                names[re.split(r"::|\s+as\s+", item.strip())[-1]] = domain
    return names


def is_test_source(relative: str) -> bool:
    *directories, name = relative.split("/")
    return name == "tests.rs" or name.endswith("_tests.rs") or any(
        directory.endswith("tests") for directory in directories
    )


def new_upward_uses(relative: str, text: str, names: dict[str, str]) -> list[str]:
    """The domains a product source uses against the direction, beyond today's list."""
    domain = relative.split("/")[1]
    if domain not in DOMAIN_ORDER or is_test_source(relative):
        return []
    text = TEST_MODULE_RE.sub("", LINE_COMMENT_RE.sub("", text))
    used = set()
    for match in CRATE_USE_RE.finditer(text):
        items = [match.group(1)] if match.group(1) != "{" else use_tree_items(text[match.end():])
        used.update(names.get(re.match(r"\w*", item).group()) for item in items)
    above = set(DOMAIN_ORDER[DOMAIN_ORDER.index(domain) + 1:])
    return sorted((used & above) - KNOWN_UPWARD_USES.get(domain, set()))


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
    names: dict[str, str] = {}
    if "src/lib.rs" in paths:
        names = library_names((repo / "src/lib.rs").read_text(encoding="utf-8", errors="replace"))
    for relative in sorted(path for path in paths if path.startswith("src/") and path.endswith(".rs")):
        parts = PurePosixPath(relative).parts
        if not RUST_NAME_RE.fullmatch(parts[-1]):
            errors.append(f"Rust filename is not lowercase snake_case: {relative}")
        for directory in parts[1:-1]:
            if not re.fullmatch(r"[a-z][a-z0-9]*(?:_[a-z0-9]+)*", directory):
                errors.append(f"Rust source directory is not lowercase snake_case: {relative}")
                break
        source = repo / relative
        try:
            text = source.read_text(encoding="utf-8", errors="strict")
            line_count = len(text.splitlines())
        except (OSError, UnicodeError):
            errors.append(f"Rust source is missing or not UTF-8: {relative}")
            continue
        line_limit = LEGACY_RUST_LINE_LIMITS.get(relative, MAX_RUST_SOURCE_LINES)
        if line_count > line_limit:
            errors.append(
                f"Rust source exceeds {line_limit} lines: {relative} ({line_count})"
            )
        for used in new_upward_uses(relative, text, names):
            errors.append(
                f"source domain {parts[1]} may not use {used}: {relative}; "
                "see docs/architecture/source-layout.md"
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
