#!/usr/bin/env bash
# Builds the building kit package target/addons/building-kit-<version>.kcaddon from addons/building-kit/pack.
# The kit is data only (no engine). The [[contribute]] tables are generated here from the files found
# under data/, by the file-name rule of novo_addons::manifest::CONTENT_KINDS:
#   data/examples/<id>/example.toml       kind example (the other four spec files travel beside it)
#   data/templates/*.template.toml        kind template
#   data/wizards/*.wizard.toml            kind wizard
#   data/modules/*.module.toml             kind machine-module (a machine's interface for the Factory builder)
# More kinds are added here as the kit's content threads add folders (see scripts/build-mcc-kit-addon.sh).
# Environment: BUILDING_KIT_STAGE (work folder), BUILDING_KIT_DIST (output folder, default target/addons),
# BUILDING_KIT_CLI (path of a built kopercad-cli; default: cargo run -p novo-cli).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
stage="${BUILDING_KIT_STAGE:-$(mktemp -d)}"
dist="${BUILDING_KIT_DIST:-$root/target/addons}"
mkdir -p "$stage" "$dist"
cp -r "$root/addons/building-kit/pack/." "$stage/"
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
scan example example.toml
scan template '*.template.toml'
scan wizard '*.wizard.toml'
scan machine-module '*.module.toml'
echo "contributions: $n"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$stage/manifest.toml" | head -1)
out="$dist/building-kit-$version.kcaddon"
sign=()
if [ -n "${KOPERCAD_SIGN_KEY_ID:-}" ] && [ -n "${KOPERCAD_SIGN_SEED_FILE:-}" ]; then
  sign=(--key-id "$KOPERCAD_SIGN_KEY_ID" --seed-file "$KOPERCAD_SIGN_SEED_FILE")
fi
if [ -n "${BUILDING_KIT_CLI:-}" ]; then
  "$BUILDING_KIT_CLI" addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
else
  cargo run -q -p novo-cli --manifest-path "$root/Cargo.toml" -- addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
fi
echo "$out"
