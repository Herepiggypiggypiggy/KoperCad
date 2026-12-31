#!/usr/bin/env bash
# Builds target/addons/maker-parts-<version>.kcaddon from addons/maker-parts/pack (data only).
# The [[contribute]] tables are generated from data/parts/*.parts.toml. Used by CI and by hand; no
# admin rights, no network.
# Environment: MAKER_PARTS_STAGE, MAKER_PARTS_DIST (default target/addons), MAKER_PARTS_CLI.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
stage="${MAKER_PARTS_STAGE:-$(mktemp -d)}"
dist="${MAKER_PARTS_DIST:-$root/target/addons}"
mkdir -p "$stage" "$dist"
cp -r "$root/addons/maker-parts/pack/." "$stage/"
find "$stage" -name .gitkeep -delete
find "$stage" -type d -empty -delete

contribute() { # kind, file relative to the stage
  printf '\n[[contribute]]\nkind = "%s"\nfile = "%s"\n' "$1" "$2" >> "$stage/manifest.toml"
}
n=0
scan() { # kind, find pattern
  local kind="$1" pat="$2" f
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    contribute "$kind" "${f#"$stage"/}"
    n=$((n + 1))
  done < <(find "$stage/data" -type f -name "$pat" 2>/dev/null | LC_ALL=C sort)
}
scan parts '*.parts.toml'
echo "contributions: $n"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$stage/manifest.toml" | head -1)
out="$dist/maker-parts-$version.kcaddon"
sign=()
if [ -n "${KOPERCAD_SIGN_KEY_ID:-}" ] && [ -n "${KOPERCAD_SIGN_SEED_FILE:-}" ]; then
  sign=(--key-id "$KOPERCAD_SIGN_KEY_ID" --seed-file "$KOPERCAD_SIGN_SEED_FILE")
fi
if [ -n "${MAKER_PARTS_CLI:-}" ]; then
  "$MAKER_PARTS_CLI" addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
else
  cargo run -q -p novo-cli --manifest-path "$root/Cargo.toml" -- addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
fi
echo "$out"
