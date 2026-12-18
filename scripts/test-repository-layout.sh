#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
VERIFIER="$ROOT/scripts/verify-repository-layout.py"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/tesatlas-layout-test.XXXXXX")
cleanup() {
    find "$TMP" -depth -delete 2>/dev/null || true
}
trap cleanup EXIT HUP INT TERM

make_fixture() {
    destination=$1
    mkdir -p "$destination/.github" "$destination/docs/guides" "$destination/src"
    git -C "$destination" init -q
    for name in README SECURITY SUPPORT CONTRIBUTING CODE_OF_CONDUCT; do
        printf '# %s\n' "$name" >"$destination/.github/$name.md"
    done
    printf '%s\n' '# Documentation' '[Guide](guides/operator-guide.md)' \
        >"$destination/docs/index.md"
    printf '%s\n' '# Operator guide' '[Security](../../.github/SECURITY.md)' \
        >"$destination/docs/guides/operator-guide.md"
    printf '%s\n' '// SPDX-License-Identifier: AGPL-3.0-only' >"$destination/src/lib.rs"
    for domain in api application auth collection geo import platform runtime storage sync; do
        mkdir -p "$destination/src/$domain"
        printf '%s\n' '// SPDX-License-Identifier: AGPL-3.0-only' \
            >"$destination/src/$domain/mod.rs"
    done
    mkdir -p "$destination/scripts/name-policy"
    for name in verify-name-policy.py test-name-policy.sh; do
        printf '%s\n' '# synthetic required gate fixture' >"$destination/scripts/$name"
    done
    for name in allow pins milestones; do
        printf '%s\n' '{}' >"$destination/scripts/name-policy/$name.json"
    done
    python3 - "$destination" <<'PY'
import hashlib
from pathlib import Path
import sys

repo = Path(sys.argv[1])
rows = ["# Synthetic approved files"]
for relative in (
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
):
    path = repo / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.exists():
        path.write_text(f"Approved fixture for {relative}\n", encoding="utf-8")
    rows.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {relative}")
(repo / "docs/legal/owner-controlled-files.sha256").write_text("\n".join(rows) + "\n", encoding="utf-8")
PY
    git -C "$destination" add .
}

make_fixture "$TMP/valid"
python3 "$VERIFIER" --repo "$TMP/valid" >/dev/null

cp -R "$TMP/valid" "$TMP/root-markdown"
printf '%s\n' '# forbidden' >"$TMP/root-markdown/README.md"
git -C "$TMP/root-markdown" add README.md
if python3 "$VERIFIER" --repo "$TMP/root-markdown" >/dev/null 2>&1; then
    echo 'repository layout test: root Markdown was accepted' >&2
    exit 1
fi

cp -R "$TMP/valid" "$TMP/bad-name"
printf '%s\n' '# bad name' >"$TMP/bad-name/docs/guides/Bad_Name.md"
git -C "$TMP/bad-name" add docs/guides/Bad_Name.md
if python3 "$VERIFIER" --repo "$TMP/bad-name" >/dev/null 2>&1; then
    echo 'repository layout test: nonconforming documentation name was accepted' >&2
    exit 1
fi

cp -R "$TMP/valid" "$TMP/broken-link"
printf '%s\n' '# Documentation' '[Missing](guides/missing.md)' \
    >"$TMP/broken-link/docs/index.md"
git -C "$TMP/broken-link" add docs/index.md
if python3 "$VERIFIER" --repo "$TMP/broken-link" >/dev/null 2>&1; then
    echo 'repository layout test: broken local link was accepted' >&2
    exit 1
fi

cp -R "$TMP/valid" "$TMP/tool-metadata"
mkdir -p "$TMP/tool-metadata/.claude"
printf '%s\n' '# local tool rules' >"$TMP/tool-metadata/.claude/settings.md"
git -C "$TMP/tool-metadata" add -f .claude/settings.md
if python3 "$VERIFIER" --repo "$TMP/tool-metadata" >/dev/null 2>&1; then
    echo 'repository layout test: tool-specific metadata was accepted' >&2
    exit 1
fi

cp -R "$TMP/valid" "$TMP/flat-source"
printf '%s\n' '// flat module' >"$TMP/flat-source/src/server.rs"
git -C "$TMP/flat-source" add src/server.rs
if python3 "$VERIFIER" --repo "$TMP/flat-source" >/dev/null 2>&1; then
    echo 'repository layout test: flat source module was accepted' >&2
    exit 1
fi

cp -R "$TMP/valid" "$TMP/oversized-source"
awk 'BEGIN { for (line = 1; line <= 3001; line++) print "// line" }' \
    >"$TMP/oversized-source/src/api/oversized.rs"
git -C "$TMP/oversized-source" add src/api/oversized.rs
if python3 "$VERIFIER" --repo "$TMP/oversized-source" >/dev/null 2>&1; then
    echo 'repository layout test: oversized Rust source was accepted' >&2
    exit 1
fi

lock=docs/legal/owner-controlled-files.sha256
for problem in omitted duplicate empty untracked; do
    bad="$TMP/lock-$problem"
    cp -R "$TMP/valid" "$bad"
    case "$problem" in
        omitted) sed '/  NOTICE$/d' "$TMP/valid/$lock" >"$bad/$lock" ;;
        duplicate) grep '  LICENSE$' "$TMP/valid/$lock" >>"$bad/$lock" ;;
        empty) printf '%s\n' '# No entries' >"$bad/$lock" ;;
        untracked) git -C "$bad" rm -q --cached -- "$lock" ;;
    esac
    if python3 "$VERIFIER" --repo "$bad" >/dev/null 2>&1; then
        echo "repository layout test: $problem owner checksum was accepted" >&2
        exit 1
    fi
done

cp -R "$TMP/valid" "$TMP/legal-lock"
printf '%s\n' 'Changed notice' >"$TMP/legal-lock/NOTICE"
if python3 "$VERIFIER" --repo "$TMP/legal-lock" >/dev/null 2>&1; then
    echo 'repository layout test: changed owner-controlled legal file was accepted' >&2
    exit 1
fi

echo 'repository layout tests passed'
