#!/usr/bin/env bash
# Regenerates the ArtCraft Fonts index and sources.json from a craft-font-mirror checkout.
# Run by hand; review `git diff --stat` and commit.
#
#   scripts/regenerate-mirror.sh <craft-font-mirror checkout>
#
# The checkout should be clean and at the commit to record: the index's `commit` is its HEAD.
# GOOGLE_FONTS_CHECKOUT is the google/fonts checkout whose gflanguages data gives language and
# sample texts (default under ~/.cache/craft-font-index/); it is created, sparse, if missing.
set -euo pipefail
cd "$(dirname "$0")/.."
mirror=${1:?usage: scripts/regenerate-mirror.sh <craft-font-mirror checkout>}
cache="${XDG_CACHE_HOME:-$HOME/.cache}/craft-font-index"
checkout="${GOOGLE_FONTS_CHECKOUT:-$cache/google-fonts}"
# The google index's commit, so the language data is the one the other indexes use.
commit=$(grep -o '"commit":"[0-9a-f]\{40\}"' indexes/google-fonts.json | head -1 | cut -d'"' -f4)

if [ -n "$(git -C "$mirror" status --porcelain -- families removed.toml)" ]; then
  echo "regenerate-mirror: $mirror has uncommitted changes in families/ or removed.toml" >&2
  exit 2
fi
if [ ! -d "$checkout/.git" ]; then
  mkdir -p "$checkout"
  git -C "$checkout" init -q
  git -C "$checkout" remote add origin https://github.com/google/fonts.git
fi
git -C "$checkout" sparse-checkout set --no-cone '/lang/Lib/gflanguages/data/'
if [ "$(git -C "$checkout" rev-parse HEAD 2>/dev/null)" != "$commit" ]; then
  git -C "$checkout" fetch -q --depth 1 --filter=blob:none origin "$commit"
  git -C "$checkout" checkout -q --detach FETCH_HEAD
fi

cargo run --release -q -- mirror --manifests "$mirror/families" --repo "$checkout" \
  --out indexes/artcraft-fonts.json
cargo run --release -q -- sources --out sources.json indexes/google-fonts.json indexes/noto.json \
  indexes/artcraft-fonts.json
cargo test --release -q
git diff --stat
