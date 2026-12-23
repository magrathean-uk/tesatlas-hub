#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Build every Hub fuzz target (libFuzzer + AddressSanitizer) into $FZ/bin and stage seeds, dictionaries
# and the campaign table. Run on Linux, or inside the container described by fuzz/Containerfile:
#
#   fuzz/build.sh
#
# Environment (all optional):
#   FZ                  campaign directory, default target/fuzz-campaign in this checkout
#   RUSTUP_TOOLCHAIN    nightly to use, default $PINNED_NIGHTLY (nightly-2026-12-01, rustc 1.102.0-nightly 2026-11-30)
#   FUZZ_JOBS           build parallelism, default half of the processors (minimum 1)
#   CARGO_FUZZ          path of an existing cargo-fuzz binary (default: cargo-fuzz on PATH, else built into $FZ/tools)
#
# Architecture neutral: nothing here names x86; the host triple comes from rustc.
# Idempotent: re-running syncs the source again and rebuilds only what changed (build trees live in $FZ/build).
set -euo pipefail

PINNED_NIGHTLY=nightly-2026-12-01
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
REPO=$(cd "$HERE/.." && pwd)
FZ=${FZ:-$REPO/target/fuzz-campaign}
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-$PINNED_NIGHTLY}
JOBS=${FUZZ_JOBS:-$(( $(nproc) / 2 ))}
[ "$JOBS" -ge 1 ] || JOBS=1
export CARGO_BUILD_JOBS=$JOBS
export PATH="$FZ/tools/bin:$HOME/.cargo/bin:$PATH"

mkdir -p "$FZ"/{repos/hub,build/hub,bin,seeds,dicts,corpus,crashes,tools,logs}

# 1. Source copy, so the checkout may be read-only and stays free of build output.
#    The fuzz crate path-depends on the Hub crate ("..") and the crate include_str!s from sibling
#    folders (fixtures, docs, macos fixtures), so the whole repository is copied (about 65 MB).
rsync -a --delete \
  --exclude '/target' --exclude '/fuzz/target' --exclude '/fuzz/corpus' --exclude '/fuzz/artifacts' \
  --exclude '/.git' --exclude '/workspace' \
  "$REPO/" "$FZ/repos/hub/"

# 2. Toolchain: pinned nightly with rust-src (cargo-fuzz builds std with the sanitizer).
if ! rustup toolchain list | grep "^${RUSTUP_TOOLCHAIN}" >/dev/null; then
  rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --component rust-src
fi
rustc --version

# 3. cargo-fuzz.
if [ -n "${CARGO_FUZZ:-}" ]; then
  FUZZ_BIN=$CARGO_FUZZ
elif command -v cargo-fuzz >/dev/null 2>&1; then
  FUZZ_BIN=$(command -v cargo-fuzz)
else
  cargo install cargo-fuzz --locked --root "$FZ/tools"
  FUZZ_BIN=$FZ/tools/bin/cargo-fuzz
fi
"$FUZZ_BIN" --version

# 4. Build all targets: fuzzer + address sanitizer + debug assertions (cargo-fuzz defaults).
HOST=$(rustc -vV | sed -n 's/^host: //p')
"$FUZZ_BIN" fuzz build --fuzz-dir "$FZ/repos/hub/fuzz" --target-dir "$FZ/build/hub" --target "$HOST"

# 5. Binaries, seeds, dictionaries, campaign table. Seeds are not tracked (binary files need name-policy
#    digest pins); they are regenerated from the repository's fixtures into $FZ/seeds-gen on every run.
rm -rf "$FZ/seeds-gen"
python3 -I "$HERE/tools/gen_seeds.py" "$FZ/seeds-gen"
for target in $(awk -F'\t' 'NF>=5 && $1 !~ /^#/ {print $1}' "$HERE/campaign.tsv"); do
  install -m 0755 "$FZ/build/hub/$HOST/release/$target" "$FZ/bin/$target"
  mkdir -p "$FZ/seeds/$target" "$FZ/corpus/$target" "$FZ/crashes/$target"
  rsync -a --delete "$FZ/seeds-gen/$target/" "$FZ/seeds/$target/"
  install -m 0644 "$HERE/dicts/$target.dict" "$FZ/dicts/$target.dict"
done
install -m 0644 "$HERE/campaign.tsv" "$FZ/campaign-hub.tsv"
cat "$FZ"/campaign-*.tsv > "$FZ/campaign.tsv"
echo "hub targets built into $FZ/bin (toolchain $RUSTUP_TOOLCHAIN, host $HOST)"
